//! Trace filters and parsing of the user's filter text.

use std::ops::RangeInclusive;

use busgenius_core::{CanFrame, Direction};

/// Highest valid extended CAN identifier.
const MAX_ID: u32 = 0x1FFF_FFFF;

/// Which identifier format passes the filter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum IdFormat {
    /// Standard and extended identifiers.
    #[default]
    Any,
    /// Standard (11-bit) identifiers only.
    Standard,
    /// Extended (29-bit) identifiers only.
    Extended,
}

/// Which frame direction passes the filter.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DirectionFilter {
    /// Received and transmitted frames.
    #[default]
    Any,
    /// Received frames only.
    Rx,
    /// Transmitted frames only.
    Tx,
}

/// Which kinds of frames pass the filter. An FD frame counts as data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameKinds {
    /// Data frames (classic or FD).
    pub data: bool,
    /// Remote frames.
    pub remote: bool,
    /// Error frames.
    pub error: bool,
}

impl Default for FrameKinds {
    fn default() -> Self {
        Self {
            data: true,
            remote: true,
            error: true,
        }
    }
}

/// Criteria applied to trace frames; all criteria must match. The default lets
/// everything through. Error frames ignore `ids`, `mask` and `format`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TraceFilter {
    /// Accepted identifier ranges on the raw id; empty means no constraint.
    pub ids: Vec<RangeInclusive<u32>>,
    /// Optional `(value, mask)`: a frame passes when `raw & mask == value & mask`.
    pub mask: Option<(u32, u32)>,
    /// Identifier format constraint.
    pub format: IdFormat,
    /// Accepted channels; empty means all.
    pub channels: Vec<u8>,
    /// Direction constraint.
    pub direction: DirectionFilter,
    /// Frame kind constraint.
    pub kinds: FrameKinds,
}

impl TraceFilter {
    /// Returns whether `frame` passes every criterion of the filter.
    pub fn matches(&self, frame: &CanFrame) -> bool {
        if !self.channels.is_empty() && !self.channels.contains(&frame.channel()) {
            return false;
        }
        match (self.direction, frame.direction()) {
            (DirectionFilter::Rx, Direction::Tx) | (DirectionFilter::Tx, Direction::Rx) => {
                return false;
            }
            _ => {}
        }
        if frame.is_error() {
            return self.kinds.error;
        }
        let kind_ok = if frame.is_remote() {
            self.kinds.remote
        } else {
            self.kinds.data
        };
        if !kind_ok {
            return false;
        }
        let id = frame.id();
        let raw = id.raw();
        match self.format {
            IdFormat::Any => {}
            IdFormat::Standard if id.is_extended() => return false,
            IdFormat::Extended if !id.is_extended() => return false,
            _ => {}
        }
        if !self.ids.is_empty() && !self.ids.iter().any(|r| r.contains(&raw)) {
            return false;
        }
        match self.mask {
            Some((value, mask)) => raw & mask == value & mask,
            None => true,
        }
    }
}

/// Error parsing the filter text typed by the user.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FilterError {
    /// A token is not a valid hexadecimal identifier.
    #[error("invalid hexadecimal id \"{0}\"")]
    InvalidHex(String),
    /// A range ends before it starts.
    #[error("range \"{0}\" ends before it starts")]
    ReversedRange(String),
    /// An identifier is larger than 0x1FFFFFFF.
    #[error("id \"{0}\" exceeds 0x1FFFFFFF")]
    OutOfRange(String),
    /// The mask is not `VALUE/MASK` in hexadecimal.
    #[error("mask \"{0}\" must be VALUE/MASK in hexadecimal")]
    InvalidMask(String),
}

/// Parses a hexadecimal number with an optional `0x`/`0X` prefix. The outer
/// `None` is a syntax error; the inner `None` is a `u32` overflow.
fn parse_hex_checked(text: &str) -> Option<Option<u32>> {
    let digits = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(u32::from_str_radix(digits, 16).ok())
}

/// Like [`parse_hex_checked`], saturating on overflow so that huge ids report
/// as out of range.
fn parse_hex(text: &str) -> Option<u32> {
    parse_hex_checked(text).map(|v| v.unwrap_or(u32::MAX))
}

fn parse_id(part: &str, token: &str) -> Result<u32, FilterError> {
    let value = parse_hex(part).ok_or_else(|| FilterError::InvalidHex(token.to_owned()))?;
    if value > MAX_ID {
        return Err(FilterError::OutOfRange(token.to_owned()));
    }
    Ok(value)
}

/// Parses identifiers and ranges (`100-1FF, 7DF 0x18FF50E5`) separated by commas
/// and/or whitespace. Empty text gives an empty list.
pub fn parse_id_list(text: &str) -> Result<Vec<RangeInclusive<u32>>, FilterError> {
    let mut ranges = Vec::new();
    for token in text
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|t| !t.is_empty())
    {
        match token.split_once('-') {
            Some((a, b)) => {
                let start = parse_id(a, token)?;
                let end = parse_id(b, token)?;
                if end < start {
                    return Err(FilterError::ReversedRange(token.to_owned()));
                }
                ranges.push(start..=end);
            }
            None => {
                let id = parse_id(token, token)?;
                ranges.push(id..=id);
            }
        }
    }
    Ok(ranges)
}

/// Parses a `VALUE/MASK` hexadecimal pair. Empty text gives `None`.
pub fn parse_mask(text: &str) -> Result<Option<(u32, u32)>, FilterError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let invalid = || FilterError::InvalidMask(text.to_owned());
    let (value, mask) = text.split_once('/').ok_or_else(invalid)?;
    let value = parse_hex_checked(value.trim())
        .flatten()
        .ok_or_else(invalid)?;
    let mask = parse_hex_checked(mask.trim())
        .flatten()
        .ok_or_else(invalid)?;
    Ok(Some((value, mask)))
}

#[cfg(test)]
#[allow(clippy::single_range_in_vec_init)]
mod tests {
    use super::*;
    use busgenius_core::{CanFrame, CanId, Direction};

    fn std(id: u16) -> CanFrame {
        CanFrame::classic(CanId::standard(id).unwrap(), &[1]).unwrap()
    }
    fn ext(id: u32) -> CanFrame {
        CanFrame::classic(CanId::extended(id).unwrap(), &[1]).unwrap()
    }

    #[test]
    fn id_lists_parse_values_and_ranges() {
        assert_eq!(parse_id_list("").unwrap(), vec![]);
        assert_eq!(
            parse_id_list("100-1FF, 7df 0x18FF50E5").unwrap(),
            vec![0x100..=0x1FF, 0x7DF..=0x7DF, 0x18FF_50E5..=0x18FF_50E5]
        );
    }

    #[test]
    fn id_list_errors_are_explicit() {
        assert_eq!(
            parse_id_list("12G"),
            Err(FilterError::InvalidHex("12G".into()))
        );
        assert_eq!(
            parse_id_list("200-100"),
            Err(FilterError::ReversedRange("200-100".into()))
        );
        assert_eq!(
            parse_id_list("20000000"),
            Err(FilterError::OutOfRange("20000000".into()))
        );
    }

    #[test]
    fn masks_parse() {
        assert_eq!(parse_mask("").unwrap(), None);
        assert_eq!(
            parse_mask("18FF0000/1FFF0000").unwrap(),
            Some((0x18FF_0000, 0x1FFF_0000))
        );
        assert!(matches!(
            parse_mask("18FF0000"),
            Err(FilterError::InvalidMask(_))
        ));
    }

    #[test]
    fn mask_overflow_is_invalid() {
        assert_eq!(
            parse_mask("123456789/7FF"),
            Err(FilterError::InvalidMask("123456789/7FF".into()))
        );
        assert_eq!(
            parse_mask("7FF/123456789"),
            Err(FilterError::InvalidMask("7FF/123456789".into()))
        );
    }

    #[test]
    fn default_filter_lets_everything_through() {
        let f = TraceFilter::default();
        assert!(f.matches(&std(0x123)));
        assert!(f.matches(&ext(0x18FF_50E5)));
        assert!(f.matches(&CanFrame::remote(CanId::standard(1).unwrap(), 2).unwrap()));
        assert!(f.matches(&CanFrame::error(0)));
        assert!(f.matches(&std(5).with_direction(Direction::Tx)));
    }

    #[test]
    fn criteria_combine_with_and() {
        let f = TraceFilter {
            ids: vec![0x100..=0x1FF],
            channels: vec![1],
            ..TraceFilter::default()
        };
        assert!(f.matches(&std(0x150).with_channel(1)));
        assert!(!f.matches(&std(0x150).with_channel(0)));
        assert!(!f.matches(&std(0x250).with_channel(1)));
    }

    #[test]
    fn mask_format_direction_and_kinds() {
        let m = TraceFilter {
            mask: Some((0x100, 0x700)),
            ..TraceFilter::default()
        };
        assert!(m.matches(&std(0x123)));
        assert!(!m.matches(&std(0x223)));

        let e = TraceFilter {
            format: IdFormat::Extended,
            ..TraceFilter::default()
        };
        assert!(!e.matches(&std(0x123)));
        assert!(e.matches(&ext(0x123)));
        let s = TraceFilter {
            format: IdFormat::Standard,
            ..TraceFilter::default()
        };
        assert!(s.matches(&std(0x123)));
        assert!(!s.matches(&ext(0x123)));

        let tx = TraceFilter {
            direction: DirectionFilter::Tx,
            ..TraceFilter::default()
        };
        assert!(!tx.matches(&std(1).with_direction(Direction::Rx)));
        assert!(tx.matches(&std(1).with_direction(Direction::Tx)));
        let rx = TraceFilter {
            direction: DirectionFilter::Rx,
            ..TraceFilter::default()
        };
        assert!(rx.matches(&std(1).with_direction(Direction::Rx)));
        assert!(!rx.matches(&std(1).with_direction(Direction::Tx)));

        let k = TraceFilter {
            kinds: FrameKinds {
                remote: false,
                ..FrameKinds::default()
            },
            ..TraceFilter::default()
        };
        assert!(!k.matches(&CanFrame::remote(CanId::standard(1).unwrap(), 2).unwrap()));
        assert!(k.matches(&std(1)));
        let fd = CanFrame::fd(CanId::standard(1).unwrap(), &[1, 2], false).unwrap();
        let no_data = TraceFilter {
            kinds: FrameKinds {
                data: false,
                ..FrameKinds::default()
            },
            ..TraceFilter::default()
        };
        assert!(!no_data.matches(&fd));
    }

    #[test]
    fn error_frames_ignore_id_criteria() {
        let mut f = TraceFilter {
            ids: vec![0x100..=0x100],
            mask: Some((0x100, 0x7FF)),
            format: IdFormat::Extended,
            ..TraceFilter::default()
        };
        assert!(f.matches(&CanFrame::error(0)));
        f.kinds.error = false;
        assert!(!f.matches(&CanFrame::error(0)));
        f.kinds.error = true;
        f.channels = vec![1];
        assert!(!f.matches(&CanFrame::error(0)));
        assert!(f.matches(&CanFrame::error(1)));
    }
}
