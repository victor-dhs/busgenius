//! Reader of native log files (spec §5.4).

use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use busgenius_core::CanFrame;

use crate::chunk::{
    CHUNK_HEADER_LEN, ChunkHeader, ChunkInfo, FOOTER_LEN, Footer, index_crc, parse_index,
    read_chunk, read_exact_or_corrupt,
};
use crate::{LogError, LogEvent, LogHeader, decode_event};

/// An opened native log file.
///
/// Chunks are read on demand; the file is never loaded entirely nor modified.
#[derive(Debug)]
pub struct LogReader {
    path: PathBuf,
    header: LogHeader,
    chunks: Vec<ChunkInfo>,
    recovered: bool,
    ignored_bytes: u64,
    total_frames: u64,
    total_lost: u64,
}

impl LogReader {
    /// Opens `path`: reads the file header, then the footer and the index.
    ///
    /// When the footer or the index is missing or invalid (crashed recording), the chunks are
    /// scanned sequentially from the end of the header up to the first incomplete or
    /// CRC-invalid chunk; the reader is then in recovered mode (see [`LogReader::recovered`]).
    /// The file is never modified.
    ///
    /// A file whose first 8 bytes are not the magic (including a file shorter than 8 bytes)
    /// fails with [`LogError::BadMagic`]; a correct magic followed by a truncated header fails
    /// with [`LogError::Corrupt`].
    ///
    /// A chunk with a bad CRC in the middle of a file with a valid footer is not detected here:
    /// [`LogReader::events`] yields `Err(Corrupt)` when it reaches that chunk and never a wrong
    /// frame.
    pub fn open(path: &Path) -> Result<Self, LogError> {
        let mut file = BufReader::new(File::open(path)?);
        let (header, header_len) = LogHeader::read(&mut file)?;
        let file_len = file.get_ref().metadata()?.len();
        match read_footer_and_index(&mut file, header_len, file_len) {
            Ok((chunks, total_frames, total_lost)) => Ok(Self {
                path: path.to_path_buf(),
                header,
                chunks,
                recovered: false,
                ignored_bytes: 0,
                total_frames,
                total_lost,
            }),
            Err(LogError::Corrupt { .. }) => {
                let scan = scan_chunks(&mut file, header_len, file_len)?;
                Ok(Self {
                    path: path.to_path_buf(),
                    header,
                    chunks: scan.chunks,
                    recovered: true,
                    ignored_bytes: file_len - scan.end,
                    total_frames: scan.frames,
                    total_lost: scan.lost,
                })
            }
            Err(e) => Err(e),
        }
    }

    /// The file header.
    #[must_use]
    pub fn header(&self) -> &LogHeader {
        &self.header
    }

    /// The chunk index, in file order.
    #[must_use]
    pub fn chunks(&self) -> &[ChunkInfo] {
        &self.chunks
    }

    /// Whether the index was rebuilt by scanning an unfinished file.
    #[must_use]
    pub fn recovered(&self) -> bool {
        self.recovered
    }

    /// Bytes at the end of an unfinished file that could not be used.
    #[must_use]
    pub fn ignored_bytes(&self) -> u64 {
        self.ignored_bytes
    }

    /// Total number of frames in the file.
    #[must_use]
    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    /// Total number of frames lost, as the sum of the gap markers.
    #[must_use]
    pub fn total_lost(&self) -> u64 {
        self.total_lost
    }

    /// All events (frames and gap markers) in file order.
    ///
    /// After the first error the iterator ends.
    pub fn events(&self) -> impl Iterator<Item = Result<LogEvent, LogError>> + '_ {
        EventIter::new(&self.path, &self.chunks)
    }

    /// Frames only, in file order; gap markers are skipped.
    pub fn frames(&self) -> impl Iterator<Item = Result<CanFrame, LogError>> + '_ {
        self.events().filter_map(|event| match event {
            Ok(LogEvent::Frame(frame)) => Some(Ok(frame)),
            Ok(LogEvent::Gap { .. }) => None,
            Err(e) => Some(Err(e)),
        })
    }
}

/// Reads the footer at the end of the file, then the index it points to.
fn read_footer_and_index<R: Read + Seek>(
    file: &mut R,
    header_len: u64,
    file_len: u64,
) -> Result<(Vec<ChunkInfo>, u64, u64), LogError> {
    let footer_len = FOOTER_LEN as u64;
    if file_len < header_len + footer_len {
        return Err(LogError::Corrupt {
            offset: file_len,
            reason: "missing footer",
        });
    }
    let footer_offset = file_len - footer_len;
    file.seek(SeekFrom::Start(footer_offset))?;
    let mut raw = [0u8; FOOTER_LEN];
    read_exact_or_corrupt(file, &mut raw, footer_offset, "truncated footer")?;
    let corrupt = |reason| LogError::Corrupt {
        offset: footer_offset,
        reason,
    };
    let footer = Footer::parse(&raw).ok_or_else(|| corrupt("missing or invalid footer"))?;
    if footer.index_offset < header_len || footer.index_offset > footer_offset {
        return Err(corrupt("footer points outside the file"));
    }
    let mut index_bytes = vec![0u8; (footer_offset - footer.index_offset) as usize];
    file.seek(SeekFrom::Start(footer.index_offset))?;
    read_exact_or_corrupt(
        file,
        &mut index_bytes,
        footer.index_offset,
        "truncated index",
    )?;
    if index_crc(&index_bytes) != footer.index_crc {
        return Err(LogError::Corrupt {
            offset: footer.index_offset,
            reason: "index CRC mismatch",
        });
    }
    let chunks = parse_index(&index_bytes, footer.index_offset)?;
    Ok((chunks, footer.total_frames, footer.total_lost))
}

/// Result of a sequential chunk scan.
struct Scan {
    chunks: Vec<ChunkInfo>,
    frames: u64,
    lost: u64,
    /// End offset of the last valid chunk (the header end when there is none).
    end: u64,
}

/// Scans chunks from `header_len`, stopping at the first incomplete or invalid one.
fn scan_chunks<R: Read + Seek>(
    file: &mut R,
    header_len: u64,
    file_len: u64,
) -> Result<Scan, LogError> {
    let mut scan = Scan {
        chunks: Vec::new(),
        frames: 0,
        lost: 0,
        end: header_len,
    };
    while scan.end + CHUNK_HEADER_LEN as u64 <= file_len {
        let offset = scan.end;
        let (header, payload) = match read_chunk(file, offset) {
            Ok(chunk) => chunk,
            Err(LogError::Corrupt { .. }) => break,
            Err(e) => return Err(e),
        };
        // A chunk whose records do not decode or do not match its header is not trusted.
        let Some(lost) = count_lost(&header, &payload) else {
            break;
        };
        scan.chunks.push(ChunkInfo {
            offset,
            ts_min: header.ts_min,
            ts_max: header.ts_max,
            frame_count: header.frame_count,
        });
        scan.frames += u64::from(header.frame_count);
        scan.lost += lost;
        scan.end = offset + CHUNK_HEADER_LEN as u64 + payload.len() as u64;
    }
    Ok(scan)
}

/// Decodes the records of a verified chunk; returns the sum of its gap markers, or `None` when
/// the records are inconsistent with the chunk header.
fn count_lost(header: &ChunkHeader, payload: &[u8]) -> Option<u64> {
    let mut pos = 0;
    let mut frames = 0u32;
    let mut lost = 0u64;
    for _ in 0..header.record_count {
        let (event, used) = decode_event(payload.get(pos..)?).ok()?;
        pos += used;
        match event {
            LogEvent::Frame(_) => frames += 1,
            LogEvent::Gap { lost: n, .. } => lost += u64::from(n),
        }
    }
    (pos == payload.len() && frames == header.frame_count).then_some(lost)
}

/// Iterator over the events of all chunks, reading one chunk at a time.
struct EventIter<'a> {
    path: &'a Path,
    chunks: &'a [ChunkInfo],
    file: Option<BufReader<File>>,
    next_chunk: usize,
    /// Verified payload of the current chunk.
    payload: Vec<u8>,
    pos: usize,
    remaining_records: u32,
    frames_in_chunk: u32,
    chunk_offset: u64,
    expected_frames: u32,
    failed: bool,
}

impl<'a> EventIter<'a> {
    fn new(path: &'a Path, chunks: &'a [ChunkInfo]) -> Self {
        Self {
            path,
            chunks,
            file: None,
            next_chunk: 0,
            payload: Vec::new(),
            pos: 0,
            remaining_records: 0,
            frames_in_chunk: 0,
            chunk_offset: 0,
            expected_frames: 0,
            failed: false,
        }
    }

    fn load_next_chunk(&mut self) -> Result<bool, LogError> {
        let Some(info) = self.chunks.get(self.next_chunk) else {
            return Ok(false);
        };
        if self.file.is_none() {
            self.file = Some(BufReader::new(File::open(self.path)?));
        }
        let file = self.file.as_mut().expect("opened above");
        let (header, payload) = read_chunk(file, info.offset)?;
        if header.frame_count != info.frame_count {
            return Err(LogError::Corrupt {
                offset: info.offset,
                reason: "chunk does not match the index",
            });
        }
        self.next_chunk += 1;
        self.payload = payload;
        self.pos = 0;
        self.remaining_records = header.record_count;
        self.frames_in_chunk = 0;
        self.chunk_offset = info.offset;
        self.expected_frames = header.frame_count;
        Ok(true)
    }

    fn step(&mut self) -> Result<Option<LogEvent>, LogError> {
        loop {
            if self.remaining_records == 0 {
                if self.pos != self.payload.len() || self.frames_in_chunk != self.expected_frames {
                    return Err(LogError::Corrupt {
                        offset: self.chunk_offset,
                        reason: "chunk record counts do not match its payload",
                    });
                }
                if !self.load_next_chunk()? {
                    return Ok(None);
                }
                continue;
            }
            let (event, used) =
                decode_event(&self.payload[self.pos..]).map_err(|reason| LogError::Corrupt {
                    offset: self.chunk_offset,
                    reason,
                })?;
            self.pos += used;
            self.remaining_records -= 1;
            if matches!(event, LogEvent::Frame(_)) {
                self.frames_in_chunk += 1;
            }
            return Ok(Some(event));
        }
    }
}

impl Iterator for EventIter<'_> {
    type Item = Result<LogEvent, LogError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed {
            return None;
        }
        match self.step() {
            Ok(event) => event.map(Ok),
            Err(e) => {
                self.failed = true;
                Some(Err(e))
            }
        }
    }
}
