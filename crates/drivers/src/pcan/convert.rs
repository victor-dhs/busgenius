//! Pure conversions between PCAN-Basic structures and busgenius types.

// Off Windows only channel names and bit rates are used (no `PcanInterface` I/O).
#![cfg_attr(not(windows), allow(dead_code))]

use busgenius_core::{CanFrame, CanId, Direction};

use super::ffi::*;
use crate::{BusState, DriverError};

const CHANNEL_PREFIX: &str = "pcan:usb";

/// Handles of `PCAN_USBBUS1..=16`, indexed by channel number minus one.
const USB_HANDLES: [u16; 16] = [
    PCAN_USBBUS1,
    PCAN_USBBUS2,
    PCAN_USBBUS3,
    PCAN_USBBUS4,
    PCAN_USBBUS5,
    PCAN_USBBUS6,
    PCAN_USBBUS7,
    PCAN_USBBUS8,
    PCAN_USBBUS9,
    PCAN_USBBUS10,
    PCAN_USBBUS11,
    PCAN_USBBUS12,
    PCAN_USBBUS13,
    PCAN_USBBUS14,
    PCAN_USBBUS15,
    PCAN_USBBUS16,
];

const BUS_BITS: u32 =
    PCAN_ERROR_BUSLIGHT | PCAN_ERROR_BUSHEAVY | PCAN_ERROR_BUSPASSIVE | PCAN_ERROR_BUSOFF;

/// Maps `"pcan:usb1"`..`"pcan:usb16"` (lowercase, no leading zero) to a PCAN channel handle.
pub(crate) fn parse_channel_name(name: &str) -> Option<u16> {
    let digits = name.strip_prefix(CHANNEL_PREFIX)?;
    if digits.is_empty() || digits.starts_with('0') || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: usize = digits.parse().ok()?;
    USB_HANDLES.get(n.checked_sub(1)?).copied()
}

/// Inverse of [`parse_channel_name`].
pub(crate) fn channel_name(handle: u16) -> Option<String> {
    let index = USB_HANDLES.iter().position(|&h| h == handle)?;
    Some(format!("{CHANNEL_PREFIX}{}", index + 1))
}

/// Maps a classic CAN bit rate to its BTR0BTR1 value.
pub(crate) fn btr0btr1(bitrate: u32) -> Option<u16> {
    match bitrate {
        1_000_000 => Some(PCAN_BAUD_1M),
        500_000 => Some(PCAN_BAUD_500K),
        250_000 => Some(PCAN_BAUD_250K),
        125_000 => Some(PCAN_BAUD_125K),
        _ => None,
    }
}

/// Converts a PCAN timestamp to microseconds, unwrapping the millisecond overflow counter.
pub(crate) fn timestamp_us(ts: &TpcanTimestamp) -> u64 {
    let millis = (u64::from(ts.millis_overflow) << 32) + u64::from(ts.millis);
    millis * 1000 + u64::from(ts.micros)
}

/// Result of converting a received PCAN message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Received {
    /// A frame to deliver.
    Frame(CanFrame),
    /// A status message without overrun: nothing to deliver (the bus state is read on
    /// demand).
    Skip,
}

/// Converts a received `TPCANMsg` into a frame stamped with `timestamp_us`.
///
/// A status message whose error code carries `PCAN_ERROR_OVERRUN` or
/// `PCAN_ERROR_QOVERRUN` is returned as [`DriverError::Overrun`].
pub(crate) fn msg_to_frame(msg: &TpcanMsg, timestamp_us: u64) -> Result<Received, DriverError> {
    let kind = msg.msgtype;
    if kind & PCAN_MESSAGE_STATUS != 0 {
        // Status message format, PCAN-Basic help (PCANBasic_enu.chm, page CAN_Read.html,
        // "About bus errors / Status messages", lines 185-187 of the decompiled page):
        // "The ID and LEN fields do not contain valid data. The first 4 data bytes of the
        // message contain the Error Code. The MSB of the Error Code is in data byte 0, the
        // LSB is in data byte 3", with PCAN_ERROR_OVERRUN = 00 00 00 02h as an example.
        // The same page says CAN_Read then also returns that code, so `classify_read`
        // normally reports the overrun first; this is the fallback if it did not.
        let code = u32::from_be_bytes([msg.data[0], msg.data[1], msg.data[2], msg.data[3]]);
        if code & (PCAN_ERROR_OVERRUN | PCAN_ERROR_QOVERRUN) != 0 {
            return Err(DriverError::Overrun);
        }
        return Ok(Received::Skip);
    }
    if kind & PCAN_MESSAGE_ERRFRAME != 0 {
        return Ok(Received::Frame(
            CanFrame::error(0).with_timestamp_us(timestamp_us),
        ));
    }
    if kind & PCAN_MESSAGE_FD != 0 {
        return Err(DriverError::Unsupported("CAN FD"));
    }
    let len = usize::from(msg.len);
    if len > msg.data.len() {
        return Err(busgenius_core::FrameError::PayloadTooLong(len).into());
    }
    let id = if kind & PCAN_MESSAGE_EXTENDED != 0 {
        CanId::extended(msg.id)?
    } else {
        let raw =
            u16::try_from(msg.id).map_err(|_| busgenius_core::FrameError::IdOutOfRange(msg.id))?;
        CanId::standard(raw)?
    };
    let frame = if kind & PCAN_MESSAGE_RTR != 0 {
        CanFrame::remote(id, msg.len)?
    } else {
        CanFrame::classic(id, &msg.data[..len])?
    };
    let frame = frame.with_timestamp_us(timestamp_us);
    Ok(Received::Frame(if kind & PCAN_MESSAGE_ECHO != 0 {
        frame.with_direction(Direction::Tx)
    } else {
        frame
    }))
}

/// Converts a frame to a `TPCANMsg` ready for `CAN_Write`.
pub(crate) fn frame_to_msg(frame: &CanFrame) -> Result<TpcanMsg, DriverError> {
    if frame.is_fd() {
        return Err(DriverError::Unsupported("CAN FD"));
    }
    if frame.is_error() {
        return Err(DriverError::Unsupported("error frame transmission"));
    }
    let id = frame.id();
    let mut msgtype = PCAN_MESSAGE_STANDARD;
    if id.is_extended() {
        msgtype |= PCAN_MESSAGE_EXTENDED;
    }
    let mut data = [0_u8; 8];
    let len = if frame.is_remote() {
        msgtype |= PCAN_MESSAGE_RTR;
        frame.dlc()
    } else {
        let payload = frame.data();
        data[..payload.len()].copy_from_slice(payload);
        u8::try_from(payload.len()).expect("classic payload is at most 8 bytes")
    };
    Ok(TpcanMsg {
        id: id.raw(),
        msgtype,
        len,
        data,
    })
}

/// Outcome of a `CAN_Read` status code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReadOutcome {
    /// A message was read.
    Message,
    /// The receive queue is empty.
    Empty,
    /// Frames were lost.
    Overrun,
    /// The adapter went away.
    Disconnected,
    /// Only bus-state bits: not an error, read again.
    Bus,
    /// Any other error.
    Failed(u32),
}

/// Classifies the status code returned by `CAN_Read`.
pub(crate) fn classify_read(code: u32) -> ReadOutcome {
    if code & (PCAN_ERROR_OVERRUN | PCAN_ERROR_QOVERRUN) != 0 {
        ReadOutcome::Overrun
    } else if code == PCAN_ERROR_OK {
        ReadOutcome::Message
    } else if code == PCAN_ERROR_QRCVEMPTY {
        ReadOutcome::Empty
    } else if is_disconnect(code) {
        ReadOutcome::Disconnected
    } else if code & !BUS_BITS == 0 {
        ReadOutcome::Bus
    } else {
        ReadOutcome::Failed(code)
    }
}

/// Outcome of a `CAN_Write` status code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WriteOutcome {
    /// The message was queued.
    Sent,
    /// The transmit queue is full.
    Full,
    /// The adapter went away.
    Disconnected,
    /// Any other error.
    Failed(u32),
}

/// Classifies the status code returned by `CAN_Write`.
pub(crate) fn classify_write(code: u32) -> WriteOutcome {
    if code == PCAN_ERROR_OK {
        WriteOutcome::Sent
    } else if code & (PCAN_ERROR_XMTFULL | PCAN_ERROR_QXMTFULL) != 0 {
        WriteOutcome::Full
    } else if is_disconnect(code) {
        WriteOutcome::Disconnected
    } else {
        WriteOutcome::Failed(code)
    }
}

fn is_disconnect(code: u32) -> bool {
    matches!(
        code,
        PCAN_ERROR_ILLHW | PCAN_ERROR_ILLNET | PCAN_ERROR_ILLCLIENT
    )
}

/// Derives the bus state from a status code.
pub(crate) fn bus_state(code: u32) -> BusState {
    if code & PCAN_ERROR_BUSOFF != 0 {
        BusState::BusOff
    } else if code & PCAN_ERROR_BUSPASSIVE != 0 {
        BusState::ErrorPassive
    } else {
        BusState::ErrorActive
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ts(millis: u32, millis_overflow: u16, micros: u16) -> TpcanTimestamp {
        TpcanTimestamp {
            millis,
            millis_overflow,
            micros,
        }
    }

    fn msg(id: u32, msgtype: u8, len: u8, data: [u8; 8]) -> TpcanMsg {
        TpcanMsg {
            id,
            msgtype,
            len,
            data,
        }
    }

    #[test]
    fn channel_names_round_trip() {
        assert_eq!(parse_channel_name("pcan:usb1"), Some(0x51));
        assert_eq!(parse_channel_name("pcan:usb8"), Some(0x58));
        assert_eq!(parse_channel_name("pcan:usb9"), Some(0x509));
        assert_eq!(parse_channel_name("pcan:usb16"), Some(0x510));
        for bad in [
            "pcan:usb0",
            "pcan:usb17",
            "pcan:usb01",
            "PCAN:USB1",
            "pcan:usb",
            "usb1",
            "pcan:usb1 ",
        ] {
            assert_eq!(parse_channel_name(bad), None, "{bad}");
        }
        for n in 1..=16 {
            let h = parse_channel_name(&format!("pcan:usb{n}")).unwrap();
            assert_eq!(channel_name(h).unwrap(), format!("pcan:usb{n}"));
        }
        assert_eq!(channel_name(0x21), None);
    }

    #[test]
    fn bitrates_map_to_btr0btr1() {
        assert_eq!(btr0btr1(1_000_000), Some(0x0014));
        assert_eq!(btr0btr1(500_000), Some(0x001C));
        assert_eq!(btr0btr1(250_000), Some(0x011C));
        assert_eq!(btr0btr1(125_000), Some(0x031C));
        assert_eq!(btr0btr1(333_333), None);
    }

    #[test]
    fn timestamps_unwrap_millis_overflow() {
        assert_eq!(timestamp_us(&ts(0, 0, 0)), 0);
        assert_eq!(timestamp_us(&ts(1, 0, 999)), 1_999);
        assert_eq!(
            timestamp_us(&ts(u32::MAX, 0, 999)),
            u64::from(u32::MAX) * 1000 + 999
        );
        assert_eq!(timestamp_us(&ts(0, 1, 0)), (1u64 << 32) * 1000);
        assert_eq!(
            timestamp_us(&ts(u32::MAX, u16::MAX, 999)),
            ((u64::from(u16::MAX) << 32) + u64::from(u32::MAX)) * 1000 + 999
        );
    }

    fn frame_of(received: Received) -> CanFrame {
        match received {
            Received::Frame(f) => f,
            Received::Skip => panic!("expected a frame"),
        }
    }

    #[test]
    fn messages_convert_to_frames() {
        for len in 0..=8u8 {
            let data = [1, 2, 3, 4, 5, 6, 7, 8];
            let m = msg(0x123, PCAN_MESSAGE_STANDARD, len, data);
            let f = frame_of(msg_to_frame(&m, 42).unwrap());
            assert_eq!(f.id(), CanId::standard(0x123).unwrap());
            assert_eq!(f.data(), &data[..usize::from(len)]);
            assert_eq!(f.timestamp_us(), 42);
            assert_eq!(f.direction(), Direction::Rx);
            assert!(!f.is_fd() && !f.is_remote() && !f.is_error());
        }

        let m = msg(
            0x1ABCDEF,
            PCAN_MESSAGE_EXTENDED,
            2,
            [9, 8, 0, 0, 0, 0, 0, 0],
        );
        let f = frame_of(msg_to_frame(&m, 0).unwrap());
        assert_eq!(f.id(), CanId::extended(0x1ABCDEF).unwrap());
        assert!(f.id().is_extended());
        assert_eq!(f.data(), &[9, 8]);

        let m = msg(0x321, PCAN_MESSAGE_RTR, 4, [0; 8]);
        let f = frame_of(msg_to_frame(&m, 0).unwrap());
        assert!(f.is_remote());
        assert_eq!(f.dlc(), 4);
        assert_eq!(f.id(), CanId::standard(0x321).unwrap());

        let m = msg(
            0x1ABCDEF,
            PCAN_MESSAGE_RTR | PCAN_MESSAGE_EXTENDED,
            3,
            [0; 8],
        );
        let f = frame_of(msg_to_frame(&m, 0).unwrap());
        assert!(f.is_remote() && f.id().is_extended());
        assert_eq!(f.dlc(), 3);

        let m = msg(0, PCAN_MESSAGE_ERRFRAME, 0, [0; 8]);
        assert!(frame_of(msg_to_frame(&m, 7).unwrap()).is_error());

        let m = msg(0x100, PCAN_MESSAGE_ECHO, 1, [5, 0, 0, 0, 0, 0, 0, 0]);
        let f = frame_of(msg_to_frame(&m, 0).unwrap());
        assert_eq!(f.direction(), Direction::Tx);

        let m = msg(0, PCAN_MESSAGE_STATUS, 4, [0; 8]);
        assert!(matches!(msg_to_frame(&m, 0), Ok(Received::Skip)));

        let m = msg(0, PCAN_MESSAGE_STATUS, 4, [0, 0, 0, 0x04, 0, 0, 0, 0]);
        assert!(matches!(msg_to_frame(&m, 0), Ok(Received::Skip)));
    }

    #[test]
    fn status_messages_carrying_an_overrun_are_overruns() {
        // Error code big-endian in DATA[0..4] (PCANBasic_enu.chm, CAN_Read).
        for data in [
            [0, 0, 0, 0x02, 0, 0, 0, 0],
            [0, 0, 0, 0x40, 0, 0, 0, 0],
            [0, 0, 0, 0x02 | 0x08, 0, 0, 0, 0],
        ] {
            let m = msg(0xFFFF, PCAN_MESSAGE_STATUS, 0xFF, data);
            assert!(
                matches!(msg_to_frame(&m, 0), Err(DriverError::Overrun)),
                "{data:?}"
            );
        }
        // Little-endian placement is not an overrun.
        let m = msg(0, PCAN_MESSAGE_STATUS, 4, [0x02, 0, 0, 0, 0, 0, 0, 0]);
        assert!(matches!(msg_to_frame(&m, 0), Ok(Received::Skip)));

        let m = msg(0x100, PCAN_MESSAGE_FD, 8, [0; 8]);
        assert!(matches!(
            msg_to_frame(&m, 0),
            Err(DriverError::Unsupported("CAN FD"))
        ));

        let m = msg(0x100, PCAN_MESSAGE_STANDARD, 9, [0; 8]);
        assert!(matches!(msg_to_frame(&m, 0), Err(DriverError::Frame(_))));
    }

    #[test]
    fn frames_convert_to_messages() {
        let std = CanFrame::classic(CanId::standard(0x123).unwrap(), &[1, 2, 3]).unwrap();
        let m = frame_to_msg(&std).unwrap();
        assert_eq!((m.id, m.msgtype, m.len), (0x123, PCAN_MESSAGE_STANDARD, 3));
        assert_eq!(&m.data[..3], &[1, 2, 3]);
        assert_eq!(frame_of(msg_to_frame(&m, 0).unwrap()), std);

        let ext = CanFrame::classic(CanId::extended(0x1ABCDEF).unwrap(), &[0xAA; 8]).unwrap();
        let m = frame_to_msg(&ext).unwrap();
        assert_eq!(m.msgtype, PCAN_MESSAGE_EXTENDED);
        assert_eq!(frame_of(msg_to_frame(&m, 0).unwrap()), ext);

        let rtr = CanFrame::remote(CanId::standard(0x7FF).unwrap(), 5).unwrap();
        let m = frame_to_msg(&rtr).unwrap();
        assert_eq!((m.msgtype, m.len), (PCAN_MESSAGE_RTR, 5));
        assert_eq!(frame_of(msg_to_frame(&m, 0).unwrap()), rtr);

        let ext_rtr = CanFrame::remote(CanId::extended(0x123456).unwrap(), 2).unwrap();
        let m = frame_to_msg(&ext_rtr).unwrap();
        assert_eq!(m.msgtype, PCAN_MESSAGE_RTR | PCAN_MESSAGE_EXTENDED);
        assert_eq!(frame_of(msg_to_frame(&m, 0).unwrap()), ext_rtr);

        let fd = CanFrame::fd(CanId::standard(1).unwrap(), &[0; 12], false).unwrap();
        assert!(matches!(
            frame_to_msg(&fd),
            Err(DriverError::Unsupported("CAN FD"))
        ));
        assert!(matches!(
            frame_to_msg(&CanFrame::error(0)),
            Err(DriverError::Unsupported(_))
        ));
    }

    #[test]
    fn read_codes_are_classified() {
        assert_eq!(classify_read(0x0), ReadOutcome::Message);
        assert_eq!(classify_read(0x20), ReadOutcome::Empty);
        assert_eq!(classify_read(0x2), ReadOutcome::Overrun);
        assert_eq!(classify_read(0x40), ReadOutcome::Overrun);
        assert_eq!(classify_read(0x40 | 0x4), ReadOutcome::Overrun);
        assert_eq!(classify_read(0x1400), ReadOutcome::Disconnected);
        assert_eq!(classify_read(0x1800), ReadOutcome::Disconnected);
        assert_eq!(classify_read(0x1C00), ReadOutcome::Disconnected);
        assert_eq!(classify_read(0x4 | 0x40000), ReadOutcome::Bus);
        assert_eq!(classify_read(0x4000000), ReadOutcome::Failed(0x4000000));
    }

    #[test]
    fn write_codes_are_classified() {
        assert_eq!(classify_write(0), WriteOutcome::Sent);
        assert_eq!(classify_write(0x1), WriteOutcome::Full);
        assert_eq!(classify_write(0x80), WriteOutcome::Full);
        assert_eq!(classify_write(0x1400), WriteOutcome::Disconnected);
        assert_eq!(classify_write(0x8000000), WriteOutcome::Failed(0x8000000));
    }

    #[test]
    fn status_codes_map_to_bus_state() {
        assert_eq!(bus_state(0x0), BusState::ErrorActive);
        assert_eq!(bus_state(0x4), BusState::ErrorActive);
        assert_eq!(bus_state(0x40000), BusState::ErrorPassive);
        assert_eq!(bus_state(0x10 | 0x40000), BusState::BusOff);
    }
}
