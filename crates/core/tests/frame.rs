//! Tests for `CanFrame`.

use busgenius_core::{CanFrame, CanId, Direction, FrameError, FrameFlags};

fn sid(raw: u16) -> CanId {
    CanId::standard(raw).unwrap()
}

#[test]
fn classic_frame_holds_its_payload_and_defaults() {
    let frame = CanFrame::classic(sid(0x123), &[1, 2, 3]).unwrap();
    assert_eq!(frame.id(), sid(0x123));
    assert_eq!(frame.data(), &[1, 2, 3]);
    assert_eq!(frame.len(), 3);
    assert_eq!(frame.dlc(), 3);
    assert!(!frame.is_empty());
    assert!(!frame.is_fd());
    assert_eq!(frame.flags(), FrameFlags::empty());
    assert_eq!(frame.direction(), Direction::Rx);
    assert_eq!(frame.timestamp_us(), 0);
    assert_eq!(frame.channel(), 0);
}

#[test]
fn classic_frame_accepts_8_bytes() {
    assert!(CanFrame::classic(sid(1), &[0; 8]).is_ok());
}

#[test]
fn classic_frame_rejects_9_bytes() {
    assert_eq!(
        CanFrame::classic(sid(1), &[0; 9]),
        Err(FrameError::PayloadTooLong(9))
    );
}

#[test]
fn fd_frame_accepts_every_valid_length() {
    for len in [0_usize, 1, 2, 3, 4, 5, 6, 7, 8, 12, 16, 20, 24, 32, 48, 64] {
        let payload = vec![0xAA; len];
        let frame = CanFrame::fd(sid(1), &payload, false).unwrap();
        assert_eq!(frame.data(), payload.as_slice(), "len {len}");
        assert!(frame.is_fd());
    }
}

#[test]
fn fd_frame_of_64_bytes_has_dlc_15() {
    assert_eq!(CanFrame::fd(sid(1), &[0; 64], false).unwrap().dlc(), 15);
}

#[test]
fn fd_frame_rejects_lengths_without_dlc() {
    for len in [9_usize, 13, 63] {
        assert_eq!(
            CanFrame::fd(sid(1), &vec![0; len], false),
            Err(FrameError::InvalidFdLength(len))
        );
    }
}

#[test]
fn fd_frame_rejects_more_than_64_bytes() {
    assert_eq!(
        CanFrame::fd(sid(1), &[0; 65], false),
        Err(FrameError::PayloadTooLong(65))
    );
}

#[test]
fn fd_frame_flags_follow_brs() {
    let with_brs = CanFrame::fd(sid(1), &[0; 12], true).unwrap();
    assert_eq!(with_brs.flags(), FrameFlags::FD | FrameFlags::BRS);
    let without_brs = CanFrame::fd(sid(1), &[0; 12], false).unwrap();
    assert_eq!(without_brs.flags(), FrameFlags::FD);
}

#[test]
fn remote_frame_has_dlc_but_no_data() {
    let frame = CanFrame::remote(sid(0x10), 4).unwrap();
    assert!(frame.is_remote());
    assert_eq!(frame.flags(), FrameFlags::RTR);
    assert_eq!(frame.dlc(), 4);
    assert!(frame.data().is_empty());
    assert_eq!(frame.len(), 0);
    assert!(frame.is_empty());
}

#[test]
fn remote_frame_accepts_dlc_8() {
    assert_eq!(CanFrame::remote(sid(0x10), 8).unwrap().dlc(), 8);
}

#[test]
fn classic_frame_can_be_empty() {
    let frame = CanFrame::classic(sid(1), &[]).unwrap();
    assert!(frame.is_empty());
    assert_eq!(frame.dlc(), 0);
}

#[test]
fn frame_keeps_an_extended_id() {
    let id = CanId::extended(0x18FE_F100).unwrap();
    let frame = CanFrame::classic(id, &[1]).unwrap();
    assert_eq!(frame.id(), id);
    assert!(frame.id().is_extended());
}

#[test]
fn remote_frame_rejects_dlc_above_8() {
    assert_eq!(
        CanFrame::remote(sid(0x10), 9),
        Err(FrameError::InvalidDlc(9))
    );
}

#[test]
fn error_frame_has_error_flag_and_no_payload() {
    let frame = CanFrame::error(2);
    assert!(frame.is_error());
    assert_eq!(frame.id(), sid(0));
    assert_eq!(frame.flags(), FrameFlags::ERROR);
    assert_eq!(frame.channel(), 2);
    assert!(frame.data().is_empty());
    assert!(frame.is_empty());
}

#[test]
fn builders_set_metadata() {
    let frame = CanFrame::classic(sid(1), &[7])
        .unwrap()
        .with_timestamp_us(42)
        .with_channel(3)
        .with_direction(Direction::Tx);
    assert_eq!(frame.timestamp_us(), 42);
    assert_eq!(frame.channel(), 3);
    assert_eq!(frame.direction(), Direction::Tx);
    assert_eq!(frame.data(), &[7]);
}

#[test]
fn esi_can_be_set_on_an_fd_frame() {
    let frame = CanFrame::fd(sid(0x10), &[0; 12], true)
        .unwrap()
        .with_esi(true)
        .unwrap();
    assert!(frame.is_esi());
    assert!(
        frame
            .flags()
            .contains(FrameFlags::ESI | FrameFlags::BRS | FrameFlags::FD)
    );
    assert!(!frame.with_esi(false).unwrap().is_esi());
}

#[test]
fn esi_is_rejected_on_a_classic_frame() {
    let frame = CanFrame::classic(sid(0x10), &[1]).unwrap();
    assert_eq!(frame.with_esi(true), Err(FrameError::EsiWithoutFd));
}
