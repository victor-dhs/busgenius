//! Binary encoding of log records (spec §5.4, little-endian).

use busgenius_core::{CanFrame, CanId, Direction, FrameFlags};

use crate::event::LogEvent;

/// Length of the fixed part of a record, in bytes.
pub const RECORD_HEADER_LEN: usize = 15;
/// `flags` bit 7: the frame was transmitted by this tool.
pub const FLAG_DIRECTION_TX: u8 = 1 << 7;
/// `flags` bit 6: the record is a gap marker.
pub const FLAG_GAP: u8 = 1 << 6;

const ID_EXTENDED_BIT: u32 = 1 << 31;
const ID_RESERVED_BITS: u32 = 0x6000_0000;
const FLAGS_PROTOCOL_MASK: u8 = 0x1F;
const FLAG_RESERVED: u8 = 1 << 5;

/// Appends the encoding of `event` to `out`.
pub fn encode_event(event: &LogEvent, out: &mut Vec<u8>) {
    match event {
        LogEvent::Frame(frame) => {
            let id = frame.id();
            let mut raw = id.raw();
            if id.is_extended() {
                raw |= ID_EXTENDED_BIT;
            }
            let mut flags = frame.flags().bits();
            if frame.direction() == Direction::Tx {
                flags |= FLAG_DIRECTION_TX;
            }
            let len = if frame.is_remote() {
                frame.dlc()
            } else {
                u8::try_from(frame.len()).expect("frame length is at most 64")
            };
            out.extend_from_slice(&frame.timestamp_us().to_le_bytes());
            out.extend_from_slice(&raw.to_le_bytes());
            out.push(frame.channel());
            out.push(flags);
            out.push(len);
            out.extend_from_slice(frame.data());
        }
        LogEvent::Gap {
            channel,
            timestamp_us,
            lost,
        } => {
            out.extend_from_slice(&timestamp_us.to_le_bytes());
            out.extend_from_slice(&lost.to_le_bytes());
            out.push(*channel);
            out.push(FLAG_GAP);
            out.push(0);
        }
    }
}

/// Decodes one record from the start of `bytes`.
///
/// Returns the event and the number of bytes consumed.
///
/// # Errors
///
/// The reason why the record is truncated or inconsistent.
pub fn decode_event(bytes: &[u8]) -> Result<(LogEvent, usize), &'static str> {
    let header = bytes
        .get(..RECORD_HEADER_LEN)
        .ok_or("truncated record header")?;
    let timestamp_us = u64::from_le_bytes(header[0..8].try_into().expect("8 bytes"));
    let raw_id = u32::from_le_bytes(header[8..12].try_into().expect("4 bytes"));
    let channel = header[12];
    let flags = header[13];
    let len = header[14];

    if flags & FLAG_GAP != 0 {
        if flags != FLAG_GAP || len != 0 {
            return Err("gap marker with other flags or data");
        }
        let event = LogEvent::Gap {
            channel,
            timestamp_us,
            lost: raw_id,
        };
        return Ok((event, RECORD_HEADER_LEN));
    }
    if flags & FLAG_RESERVED != 0 {
        return Err("reserved flag bit set");
    }
    if raw_id & ID_RESERVED_BITS != 0 {
        return Err("reserved identifier bits set");
    }
    let protocol = FrameFlags::from_bits(flags & FLAGS_PROTOCOL_MASK).ok_or("unknown flags")?;
    let id = if raw_id & ID_EXTENDED_BIT != 0 {
        CanId::extended(raw_id & !ID_EXTENDED_BIT)
    } else {
        let raw = u16::try_from(raw_id).map_err(|_| "standard identifier out of range")?;
        CanId::standard(raw)
    }
    .map_err(|_| "identifier out of range")?;

    let has_payload = !protocol.intersects(FrameFlags::RTR | FrameFlags::ERROR);
    let used = RECORD_HEADER_LEN + if has_payload { usize::from(len) } else { 0 };
    let data = bytes
        .get(RECORD_HEADER_LEN..used)
        .ok_or("truncated record data")?;

    let frame = if protocol.contains(FrameFlags::ERROR) {
        if protocol != FrameFlags::ERROR || raw_id != 0 || len != 0 {
            return Err("inconsistent error frame");
        }
        CanFrame::error(channel)
    } else if protocol.contains(FrameFlags::RTR) {
        if protocol != FrameFlags::RTR {
            return Err("remote frame with other protocol flags");
        }
        CanFrame::remote(id, len).map_err(|_| "invalid remote length")?
    } else if protocol.contains(FrameFlags::FD) {
        let brs = protocol.contains(FrameFlags::BRS);
        CanFrame::fd(id, data, brs)
            .and_then(|frame| frame.with_esi(protocol.contains(FrameFlags::ESI)))
            .map_err(|_| "invalid CAN FD frame")?
    } else {
        if protocol.intersects(FrameFlags::BRS | FrameFlags::ESI) {
            return Err("BRS or ESI flag without FD");
        }
        CanFrame::classic(id, data).map_err(|_| "invalid classic length")?
    };
    let direction = if flags & FLAG_DIRECTION_TX != 0 {
        Direction::Tx
    } else {
        Direction::Rx
    };
    let frame = frame
        .with_timestamp_us(timestamp_us)
        .with_channel(channel)
        .with_direction(direction);
    Ok((LogEvent::Frame(frame), used))
}
