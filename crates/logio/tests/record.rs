//! Round trips and rejection of inconsistent native log records.

use busgenius_core::{CanFrame, CanId, Direction};
use busgenius_logio::{FLAG_GAP, LogEvent, RECORD_HEADER_LEN, decode_event, encode_event};

fn round_trip(event: LogEvent) {
    let mut buf = Vec::new();
    encode_event(&event, &mut buf);
    let (decoded, used) = decode_event(&buf).unwrap();
    assert_eq!(decoded, event);
    assert_eq!(used, buf.len());
}

#[test]
fn every_kind_of_frame_round_trips_exactly() {
    let std_max = CanId::standard(0x7FF).unwrap();
    let ext_max = CanId::extended(0x1FFF_FFFF).unwrap();
    for len in 0..=8 {
        round_trip(LogEvent::Frame(
            CanFrame::classic(std_max, &vec![0xA5; len])
                .unwrap()
                .with_timestamp_us(u64::MAX)
                .with_channel(3),
        ));
    }
    for len in [0, 1, 8, 12, 16, 20, 24, 32, 48, 64] {
        for (brs, esi) in [(false, false), (true, false), (true, true), (false, true)] {
            round_trip(LogEvent::Frame(
                CanFrame::fd(ext_max, &vec![7; len], brs)
                    .unwrap()
                    .with_esi(esi)
                    .unwrap()
                    .with_direction(Direction::Tx),
            ));
        }
    }
    for dlc in 0..=8 {
        round_trip(LogEvent::Frame(CanFrame::remote(ext_max, dlc).unwrap()));
    }
    round_trip(LogEvent::Frame(CanFrame::error(5).with_timestamp_us(42)));
}

#[test]
fn classic_eight_byte_frame_takes_23_bytes() {
    let mut buf = Vec::new();
    encode_event(
        &LogEvent::Frame(CanFrame::classic(CanId::standard(1).unwrap(), &[0; 8]).unwrap()),
        &mut buf,
    );
    assert_eq!(buf.len(), 23);
}

#[test]
fn gap_marker_round_trips() {
    round_trip(LogEvent::Gap {
        channel: 1,
        timestamp_us: 123_456,
        lost: u32::MAX,
    });
}

#[test]
fn inconsistent_records_are_rejected() {
    let mut buf = Vec::new();
    encode_event(
        &LogEvent::Frame(CanFrame::classic(CanId::standard(1).unwrap(), &[1, 2]).unwrap()),
        &mut buf,
    );
    assert!(decode_event(&buf[..buf.len() - 1]).is_err()); // truncated data
    let mut rtr_fd = buf.clone();
    rtr_fd[13] = 0b1001; // FD | RTR
    assert!(decode_event(&rtr_fd).is_err());
    let mut gap_plus = buf.clone();
    gap_plus[13] = FLAG_GAP | 1;
    assert!(decode_event(&gap_plus).is_err());
    let mut fd_bad_len = buf.clone();
    fd_bad_len[13] = 1;
    fd_bad_len[14] = 9; // FD, 9 bytes
    assert!(decode_event(&fd_bad_len).is_err());
}

fn encoded(event: &LogEvent) -> Vec<u8> {
    let mut buf = Vec::new();
    encode_event(event, &mut buf);
    buf
}

fn set_id(buf: &mut [u8], raw: u32) {
    buf[8..12].copy_from_slice(&raw.to_le_bytes());
}

#[test]
fn every_inconsistent_record_is_rejected() {
    let classic = encoded(&LogEvent::Frame(
        CanFrame::classic(CanId::standard(1).unwrap(), &[1, 2]).unwrap(),
    ));
    let error = encoded(&LogEvent::Frame(CanFrame::error(0)));
    let remote = encoded(&LogEvent::Frame(
        CanFrame::remote(CanId::standard(1).unwrap(), 2).unwrap(),
    ));
    let gap = encoded(&LogEvent::Gap {
        channel: 0,
        timestamp_us: 1,
        lost: 3,
    });
    // Valid records first: the table below only breaks one rule at a time.
    for valid in [&classic, &error, &remote, &gap] {
        assert!(decode_event(valid).is_ok());
    }

    type Mutation = fn(&mut Vec<u8>);
    let cases: [(&str, &Vec<u8>, Mutation); 13] = [
        ("reserved flag bit 5", &classic, |b| b[13] |= 1 << 5),
        ("id bit 29", &classic, |b| set_id(b, 1 | 1 << 29)),
        ("id bit 30", &classic, |b| set_id(b, 1 | 1 << 30)),
        ("BRS without FD", &classic, |b| b[13] = 0b10),
        ("ESI without FD", &classic, |b| b[13] = 0b100),
        ("error frame with an id", &error, |b| set_id(b, 1)),
        ("error frame with the extended bit", &error, |b| {
            set_id(b, 1 << 31);
        }),
        ("error frame with a length", &error, |b| b[14] = 1),
        ("error frame with FD", &error, |b| b[13] = 0b1_0001),
        ("standard id above 0x7FF", &classic, |b| set_id(b, 0x800)),
        ("remote DLC above 8", &remote, |b| b[14] = 9),
        ("gap marker with a length", &gap, |b| b[14] = 1),
        ("gap marker with a direction bit", &gap, |b| {
            b[13] |= 1 << 7;
        }),
    ];
    for (name, original, mutate) in cases {
        let mut buf = original.clone();
        mutate(&mut buf);
        assert!(decode_event(&buf).is_err(), "{name} was accepted");
    }
    for len in 0..RECORD_HEADER_LEN {
        assert!(
            decode_event(&classic[..len]).is_err(),
            "header truncated to {len} bytes was accepted"
        );
    }
}

#[test]
fn decoding_two_concatenated_records_consumes_only_the_first() {
    let first = LogEvent::Frame(CanFrame::classic(CanId::standard(1).unwrap(), &[1, 2]).unwrap());
    let second = LogEvent::Gap {
        channel: 2,
        timestamp_us: 9,
        lost: 4,
    };
    let mut buf = encoded(&first);
    let first_len = buf.len();
    buf.extend(encoded(&second));

    let (decoded, used) = decode_event(&buf).unwrap();

    assert_eq!(decoded, first);
    assert_eq!(used, first_len);
    assert_eq!(decode_event(&buf[used..]).unwrap().0, second);
}
