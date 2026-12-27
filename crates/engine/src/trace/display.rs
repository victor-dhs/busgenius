//! Textual formatting of trace rows.

use std::fmt::Write as _;

use busgenius_core::{CanFrame, CanId, Direction};

/// A trace frame formatted for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TraceRow {
    /// Absolute ordinal of the row in the filtered trace.
    pub ordinal: u64,
    /// Timestamp as `seconds.microseconds` (6 digits).
    pub time: String,
    /// Channel number.
    pub channel: u8,
    /// Identifier in uppercase hex (3 digits standard, 8 extended, empty for errors).
    pub id: String,
    /// Frame kind: `DATA`, `RTR`, `FD` or `ERR`.
    pub kind: &'static str,
    /// Data length code.
    pub dlc: u8,
    /// Payload bytes in uppercase hex separated by spaces.
    pub data: String,
    /// `Rx` or `Tx`.
    pub direction: &'static str,
}

/// Formats `id` in uppercase hex: 3 digits when standard, 8 when extended.
#[must_use]
pub fn id_text(id: CanId) -> String {
    if id.is_extended() {
        format!("{:08X}", id.raw())
    } else {
        format!("{:03X}", id.raw())
    }
}

/// Formats `frame` as a display row carrying `ordinal`.
#[must_use]
pub fn trace_row(frame: &CanFrame, ordinal: u64) -> TraceRow {
    let ts = frame.timestamp_us();
    let id = if frame.is_error() {
        String::new()
    } else {
        id_text(frame.id())
    };
    let kind = if frame.is_error() {
        "ERR"
    } else if frame.is_remote() {
        "RTR"
    } else if frame.is_fd() {
        "FD"
    } else {
        "DATA"
    };
    let mut data = String::new();
    if !frame.is_remote() {
        for (i, byte) in frame.data().iter().enumerate() {
            if i > 0 {
                data.push(' ');
            }
            let _ = write!(data, "{byte:02X}");
        }
    }
    TraceRow {
        ordinal,
        time: format!("{}.{:06}", ts / 1_000_000, ts % 1_000_000),
        channel: frame.channel(),
        id,
        kind,
        dlc: frame.dlc(),
        data,
        direction: match frame.direction() {
            Direction::Rx => "Rx",
            Direction::Tx => "Tx",
        },
    }
}

#[cfg(test)]
mod tests {
    use busgenius_core::CanId;

    use super::*;

    #[test]
    fn standard_data_frame() {
        let f = CanFrame::classic(CanId::standard(0x123).unwrap(), &[0xDE, 0xAD])
            .unwrap()
            .with_timestamp_us(12_034_567);
        let r = trace_row(&f, 9);
        assert_eq!(r.ordinal, 9);
        assert_eq!(r.time, "12.034567");
        assert_eq!(r.id, "123");
        assert_eq!(r.kind, "DATA");
        assert_eq!(r.dlc, 2);
        assert_eq!(r.data, "DE AD");
        assert_eq!(r.direction, "Rx");
    }

    #[test]
    fn extended_id_has_eight_digits() {
        let f = CanFrame::classic(CanId::extended(0x1ABC).unwrap(), &[]).unwrap();
        assert_eq!(trace_row(&f, 0).id, "00001ABC");
    }

    #[test]
    fn remote_frame_has_dlc_and_no_data() {
        let f = CanFrame::remote(CanId::standard(0x10).unwrap(), 4).unwrap();
        let r = trace_row(&f, 0);
        assert_eq!((r.kind, r.dlc, r.data.as_str()), ("RTR", 4, ""));
    }

    #[test]
    fn error_frame_has_no_id() {
        let r = trace_row(&CanFrame::error(1), 0);
        assert_eq!((r.kind, r.id.as_str(), r.channel), ("ERR", "", 1));
    }

    #[test]
    fn fd_frame_kind() {
        let f = CanFrame::fd(CanId::standard(0x1).unwrap(), &[0; 12], true).unwrap();
        let r = trace_row(&f, 0);
        assert_eq!((r.kind, r.dlc), ("FD", 9));
    }

    #[test]
    fn tx_direction() {
        let f = CanFrame::classic(CanId::standard(1).unwrap(), &[])
            .unwrap()
            .with_direction(Direction::Tx);
        assert_eq!(trace_row(&f, 0).direction, "Tx");
    }
}
