//! Chunk header, index entries and footer (spec §5.4), shared by writer and reader.

use std::io::{Read, Seek, SeekFrom};

use crate::LogError;

/// Magic at the start of every chunk.
pub(crate) const CHUNK_MAGIC: [u8; 4] = *b"CHNK";
/// Length of a chunk header, in bytes.
pub(crate) const CHUNK_HEADER_LEN: usize = 40;
/// Offset of the CRC field inside the chunk header.
const CHUNK_CRC_OFFSET: usize = 36;
/// Magic at the start of the footer.
pub(crate) const FOOTER_MAGIC: [u8; 8] = *b"BGIDX\0\r\n";
/// Length of the footer, in bytes.
pub(crate) const FOOTER_LEN: usize = 36;
/// Length of one index entry, in bytes.
pub(crate) const INDEX_ENTRY_LEN: usize = 28;

/// Index entry of one chunk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChunkInfo {
    /// Byte offset of the chunk in the file.
    pub offset: u64,
    /// Smallest timestamp (frames and gap markers) of the chunk, in microseconds.
    pub ts_min: u64,
    /// Largest timestamp (frames and gap markers) of the chunk, in microseconds.
    pub ts_max: u64,
    /// Number of frames in the chunk (gap markers excluded).
    pub frame_count: u32,
}

/// Decoded chunk header.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ChunkHeader {
    pub seq: u32,
    pub record_count: u32,
    pub frame_count: u32,
    pub payload_len: u32,
    pub ts_min: u64,
    pub ts_max: u64,
    pub crc: u32,
}

impl ChunkHeader {
    /// Serialises the header with `crc` computed over header and `payload`.
    pub(crate) fn encode(&self, payload: &[u8]) -> [u8; CHUNK_HEADER_LEN] {
        let mut out = [0u8; CHUNK_HEADER_LEN];
        out[0..4].copy_from_slice(&CHUNK_MAGIC);
        out[4..8].copy_from_slice(&self.seq.to_le_bytes());
        out[8..12].copy_from_slice(&self.record_count.to_le_bytes());
        out[12..16].copy_from_slice(&self.frame_count.to_le_bytes());
        out[16..20].copy_from_slice(&self.payload_len.to_le_bytes());
        out[20..28].copy_from_slice(&self.ts_min.to_le_bytes());
        out[28..36].copy_from_slice(&self.ts_max.to_le_bytes());
        let crc = chunk_crc(&out[..CHUNK_CRC_OFFSET], payload);
        out[CHUNK_CRC_OFFSET..].copy_from_slice(&crc.to_le_bytes());
        out
    }

    fn parse(raw: &[u8; CHUNK_HEADER_LEN], offset: u64) -> Result<Self, LogError> {
        if raw[0..4] != CHUNK_MAGIC {
            return Err(LogError::Corrupt {
                offset,
                reason: "bad chunk magic",
            });
        }
        let u32_at = |i: usize| u32::from_le_bytes(raw[i..i + 4].try_into().expect("4 bytes"));
        let u64_at = |i: usize| u64::from_le_bytes(raw[i..i + 8].try_into().expect("8 bytes"));
        Ok(Self {
            seq: u32_at(4),
            record_count: u32_at(8),
            frame_count: u32_at(12),
            payload_len: u32_at(16),
            ts_min: u64_at(20),
            ts_max: u64_at(28),
            crc: u32_at(CHUNK_CRC_OFFSET),
        })
    }
}

fn chunk_crc(header_without_crc: &[u8], payload: &[u8]) -> u32 {
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(header_without_crc);
    hasher.update(payload);
    hasher.finalize()
}

/// Reads and verifies the chunk starting at `offset`.
///
/// Fails with [`LogError::Corrupt`] when the chunk is truncated, has a bad magic or a bad
/// CRC. A sequential scan (recovery) can call this repeatedly, advancing by
/// `CHUNK_HEADER_LEN + payload_len`.
pub(crate) fn read_chunk<R: Read + Seek>(
    file: &mut R,
    offset: u64,
) -> Result<(ChunkHeader, Vec<u8>), LogError> {
    file.seek(SeekFrom::Start(offset))?;
    let mut raw = [0u8; CHUNK_HEADER_LEN];
    read_exact_or_corrupt(file, &mut raw, offset, "truncated chunk header")?;
    let header = ChunkHeader::parse(&raw, offset)?;
    let mut payload = Vec::new();
    let wanted = u64::from(header.payload_len);
    file.take(wanted).read_to_end(&mut payload)?;
    if payload.len() as u64 != wanted {
        return Err(LogError::Corrupt {
            offset,
            reason: "truncated chunk payload",
        });
    }
    if chunk_crc(&raw[..CHUNK_CRC_OFFSET], &payload) != header.crc {
        return Err(LogError::Corrupt {
            offset,
            reason: "chunk CRC mismatch",
        });
    }
    Ok((header, payload))
}

/// `read_exact` that reports a short read as corruption at `offset`.
pub(crate) fn read_exact_or_corrupt<R: Read>(
    file: &mut R,
    buf: &mut [u8],
    offset: u64,
    reason: &'static str,
) -> Result<(), LogError> {
    file.read_exact(buf).map_err(|e| {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            LogError::Corrupt { offset, reason }
        } else {
            LogError::Io(e)
        }
    })
}

/// Serialises the index entries followed by nothing else; returns the bytes.
pub(crate) fn encode_index(chunks: &[ChunkInfo]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + chunks.len() * INDEX_ENTRY_LEN);
    out.extend_from_slice(
        &u32::try_from(chunks.len())
            .expect("fewer than 2^32 chunks")
            .to_le_bytes(),
    );
    for c in chunks {
        out.extend_from_slice(&c.offset.to_le_bytes());
        out.extend_from_slice(&c.ts_min.to_le_bytes());
        out.extend_from_slice(&c.ts_max.to_le_bytes());
        out.extend_from_slice(&c.frame_count.to_le_bytes());
    }
    out
}

/// Parses index bytes (as written by [`encode_index`]).
pub(crate) fn parse_index(bytes: &[u8], offset: u64) -> Result<Vec<ChunkInfo>, LogError> {
    let bad = |reason| LogError::Corrupt { offset, reason };
    let count_bytes: [u8; 4] = bytes
        .get(..4)
        .ok_or_else(|| bad("truncated index"))?
        .try_into()
        .expect("4 bytes");
    let count = u32::from_le_bytes(count_bytes) as usize;
    if bytes.len() != 4 + count * INDEX_ENTRY_LEN {
        return Err(bad("index length does not match entry count"));
    }
    Ok(bytes[4..]
        .chunks_exact(INDEX_ENTRY_LEN)
        .map(|e| ChunkInfo {
            offset: u64::from_le_bytes(e[0..8].try_into().expect("8 bytes")),
            ts_min: u64::from_le_bytes(e[8..16].try_into().expect("8 bytes")),
            ts_max: u64::from_le_bytes(e[16..24].try_into().expect("8 bytes")),
            frame_count: u32::from_le_bytes(e[24..28].try_into().expect("4 bytes")),
        })
        .collect())
}

/// Decoded footer.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Footer {
    pub index_offset: u64,
    pub total_frames: u64,
    pub total_lost: u64,
    pub index_crc: u32,
}

impl Footer {
    pub(crate) fn encode(&self) -> [u8; FOOTER_LEN] {
        let mut out = [0u8; FOOTER_LEN];
        out[0..8].copy_from_slice(&FOOTER_MAGIC);
        out[8..16].copy_from_slice(&self.index_offset.to_le_bytes());
        out[16..24].copy_from_slice(&self.total_frames.to_le_bytes());
        out[24..32].copy_from_slice(&self.total_lost.to_le_bytes());
        out[32..36].copy_from_slice(&self.index_crc.to_le_bytes());
        out
    }

    /// Returns `None` when the magic is wrong.
    pub(crate) fn parse(raw: &[u8; FOOTER_LEN]) -> Option<Self> {
        if raw[0..8] != FOOTER_MAGIC {
            return None;
        }
        Some(Self {
            index_offset: u64::from_le_bytes(raw[8..16].try_into().expect("8 bytes")),
            total_frames: u64::from_le_bytes(raw[16..24].try_into().expect("8 bytes")),
            total_lost: u64::from_le_bytes(raw[24..32].try_into().expect("8 bytes")),
            index_crc: u32::from_le_bytes(raw[32..36].try_into().expect("4 bytes")),
        })
    }
}

/// CRC32 of the serialised index.
pub(crate) fn index_crc(index_bytes: &[u8]) -> u32 {
    crc32fast::hash(index_bytes)
}
