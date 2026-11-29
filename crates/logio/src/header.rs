//! File header of the native log format (spec §5.4).

use std::io::Read;

use busgenius_core::TimestampSource;

use crate::LogError;

/// Magic at the start of every native log.
pub(crate) const FILE_MAGIC: [u8; 8] = *b"BGLOG\0\r\n";
/// Format version written and understood by this build.
pub(crate) const FORMAT_VERSION: u16 = 1;
/// Length of the fixed part read first: magic, version, `header_len`.
const PREFIX_LEN: usize = 14;
/// Smallest valid header: prefix + `start_unix_us` + `channel_count`.
const MIN_HEADER_LEN: usize = PREFIX_LEN + 8 + 1;
/// Longest channel name stored, in bytes.
const MAX_NAME_LEN: usize = 255;

/// Description of one recorded channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelInfo {
    /// Channel number, as stored in the records.
    pub channel: u8,
    /// Nominal bit rate, in bit/s.
    pub bitrate: u32,
    /// Data phase bit rate, in bit/s; 0 for classic CAN.
    pub data_bitrate: u32,
    /// Quality of the time base of this channel.
    pub timestamp_source: TimestampSource,
    /// Label, e.g. `virtual:0`; truncated to 255 bytes (on a UTF-8 boundary) when written.
    pub name: String,
}

/// File header: session start and channel list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogHeader {
    /// Wall clock UTC time of the session start (t0), in microseconds since the Unix epoch.
    pub start_unix_us: i64,
    /// One entry per recorded channel (at most 255).
    pub channels: Vec<ChannelInfo>,
}

fn truncated_name(name: &str) -> &str {
    if name.len() <= MAX_NAME_LEN {
        return name;
    }
    let mut end = MAX_NAME_LEN;
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    &name[..end]
}

impl LogHeader {
    /// Serialises the header. Fails when there are more than 255 channels.
    pub(crate) fn encode(&self) -> Result<Vec<u8>, LogError> {
        let count = u8::try_from(self.channels.len()).map_err(|_| {
            LogError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "more than 255 channels in the log header",
            ))
        })?;
        let mut out = Vec::new();
        out.extend_from_slice(&FILE_MAGIC);
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // header_len, patched below
        out.extend_from_slice(&self.start_unix_us.to_le_bytes());
        out.push(count);
        for c in &self.channels {
            let name = truncated_name(&c.name);
            out.push(c.channel);
            out.extend_from_slice(&c.bitrate.to_le_bytes());
            out.extend_from_slice(&c.data_bitrate.to_le_bytes());
            out.push(c.timestamp_source.to_u8());
            out.push(u8::try_from(name.len()).expect("name truncated to 255 bytes"));
            out.extend_from_slice(name.as_bytes());
        }
        let len = u32::try_from(out.len()).expect("header is small");
        out[10..14].copy_from_slice(&len.to_le_bytes());
        Ok(out)
    }

    /// Reads and validates the header from the start of `file`.
    ///
    /// Returns the header and its total length in bytes.
    pub(crate) fn read<R: Read>(file: &mut R) -> Result<(Self, u64), LogError> {
        let mut prefix = Vec::with_capacity(PREFIX_LEN);
        file.take(PREFIX_LEN as u64).read_to_end(&mut prefix)?;
        if prefix.len() < FILE_MAGIC.len() || prefix[..8] != FILE_MAGIC {
            return Err(LogError::BadMagic);
        }
        if prefix.len() < PREFIX_LEN {
            return Err(corrupt(prefix.len() as u64, "truncated file header"));
        }
        let version = u16::from_le_bytes([prefix[8], prefix[9]]);
        if version != FORMAT_VERSION {
            return Err(LogError::UnsupportedVersion(version));
        }
        let header_len = u32::from_le_bytes(prefix[10..14].try_into().expect("4 bytes")) as usize;
        if header_len < MIN_HEADER_LEN {
            return Err(corrupt(10, "file header length too small"));
        }
        // No pre-allocation: `header_len` comes from an untrusted file.
        let mut rest = Vec::new();
        file.take((header_len - PREFIX_LEN) as u64)
            .read_to_end(&mut rest)?;
        if rest.len() != header_len - PREFIX_LEN {
            return Err(corrupt(PREFIX_LEN as u64, "truncated file header"));
        }
        let header = Self::parse_body(&rest)?;
        Ok((header, header_len as u64))
    }

    /// Parses everything after the prefix; bytes beyond the known fields are ignored
    /// (the header may be extended in later versions).
    fn parse_body(body: &[u8]) -> Result<Self, LogError> {
        let bad = || corrupt(PREFIX_LEN as u64, "inconsistent file header");
        let start_unix_us = i64::from_le_bytes(body[..8].try_into().expect("8 bytes"));
        let count = body[8] as usize;
        let mut pos = 9;
        let mut channels = Vec::with_capacity(count);
        for _ in 0..count {
            let fixed = body.get(pos..pos + 11).ok_or_else(bad)?;
            let name_len = fixed[10] as usize;
            let name_bytes = body.get(pos + 11..pos + 11 + name_len).ok_or_else(bad)?;
            let timestamp_source = TimestampSource::from_u8(fixed[9]).ok_or_else(bad)?;
            channels.push(ChannelInfo {
                channel: fixed[0],
                bitrate: u32::from_le_bytes(fixed[1..5].try_into().expect("4 bytes")),
                data_bitrate: u32::from_le_bytes(fixed[5..9].try_into().expect("4 bytes")),
                timestamp_source,
                name: String::from_utf8(name_bytes.to_vec()).map_err(|_| bad())?,
            });
            pos += 11 + name_len;
        }
        Ok(Self {
            start_unix_us,
            channels,
        })
    }
}

fn corrupt(offset: u64, reason: &'static str) -> LogError {
    LogError::Corrupt { offset, reason }
}
