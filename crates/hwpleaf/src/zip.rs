use std::collections::HashMap;

use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::DecompressorOxide;
use miniz_oxide::inflate::core::decompress;
use miniz_oxide::inflate::core::inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;

use crate::budget::Budget;
use crate::error::Error;
use crate::error::ErrorKind;
use crate::le;
use crate::limits::Limits;

const END_OF_CENTRAL_DIRECTORY: u32 = 0x0605_4b50;
const ZIP64_LOCATOR: u32 = 0x0706_4b50;
const ZIP64_END_OF_CENTRAL_DIRECTORY: u32 = 0x0606_4b50;
const CENTRAL_HEADER: u32 = 0x0201_4b50;
const LOCAL_HEADER: u32 = 0x0403_4b50;
const END_RECORD_LENGTH: usize = 22;
const LOCATOR_LENGTH: usize = 20;
const MAX_COMMENT_LENGTH: usize = 65535;
const CENTRAL_HEADER_LENGTH: usize = 46;
const LOCAL_HEADER_LENGTH: usize = 30;
const ZIP64_EXTRA_ID: u16 = 1;
const SATURATED_16: u16 = 0xFFFF;
const SATURATED_32: u32 = 0xFFFF_FFFF;
const FLAG_ENCRYPTED: u16 = 1;
const METHOD_STORED: u16 = 0;
const METHOD_DEFLATED: u16 = 8;
const MOST_EXPANSION: usize = 1032;
const WORK_BYTES: usize = 64;

#[derive(Debug)]
struct Entry {
    name: String,
    method: u16,
    flags: u16,
    crc: u32,
    compressed_size: u64,
    uncompressed_size: u64,
    local_offset: u64,
}

/// A ZIP archive whose entries are read within the [`Limits`].
#[derive(Debug)]
pub(crate) struct Archive<'a> {
    bytes: &'a [u8],
    entries: Vec<Entry>,
    index: HashMap<String, usize>,
    max_stream_bytes: u64,
    max_total_bytes: u64,
    produced: u64,
}

struct Directory {
    entries: u64,
    offset: u64,
}

impl<'a> Archive<'a> {
    /// Reads the central directory of `bytes`, charging each entry to `budget` as a record and
    /// at the size of its name and its place in the index.
    pub(crate) fn open(
        bytes: &'a [u8],
        limits: &Limits,
        budget: &mut Budget,
    ) -> Result<Self, Error> {
        let end = find_end_record(bytes)?;
        let directory = read_directory_location(bytes, end)?;
        let entries = read_entries(bytes, &directory, budget)?;
        let index = index_entries(&entries);
        Ok(Self {
            bytes,
            entries,
            index,
            max_stream_bytes: limits.max_stream_bytes,
            max_total_bytes: limits.max_total_bytes,
            produced: 0,
        })
    }

    /// The names of the entries in central directory order.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.name.as_str())
    }

    /// Whether the archive has an entry of that name, ignoring case and a leading slash.
    pub(crate) fn contains(&self, name: &str) -> bool {
        self.index.contains_key(&key(name))
    }

    /// The bytes of the entry, checked against its size and CRC, or `None` when there is none.
    pub(crate) fn read(&mut self, name: &str) -> Result<Option<Vec<u8>>, Error> {
        let Some(entry) = self
            .index
            .get(&key(name))
            .and_then(|at| self.entries.get(*at))
        else {
            return Ok(None);
        };
        let data = self.extract(entry)?;
        self.produced = self.produced.saturating_add(data.len() as u64);
        Ok(Some(data))
    }

    fn extract(&self, entry: &Entry) -> Result<Vec<u8>, Error> {
        let name = &entry.name;
        if entry.flags & FLAG_ENCRYPTED != 0 {
            return Err(bad_zip(format!("the entry {name} is encrypted")));
        }
        if entry.method != METHOD_STORED && entry.method != METHOD_DEFLATED {
            return Err(bad_zip(format!(
                "the entry {name} uses compression method {}, which is not supported",
                entry.method
            )));
        }
        let size = entry.uncompressed_size;
        self.check_size(name, size)?;
        let data = compressed_data(self.bytes, entry)?;
        let output = if entry.method == METHOD_STORED {
            data.to_vec()
        } else {
            let cap = usize::try_from(size).unwrap_or(usize::MAX);
            inflate(data, cap, name)?
        };
        if output.len() as u64 != size {
            return Err(bad_zip(format!(
                "the entry {name} decompresses to {} bytes, not the {size} it declares",
                output.len()
            )));
        }
        crate::work::add(output.len() / WORK_BYTES + 1);
        if crc32(&output) != entry.crc {
            return Err(bad_zip(format!("the entry {name} fails its CRC-32 check")));
        }
        Ok(output)
    }

    fn check_size(&self, name: &str, size: u64) -> Result<(), Error> {
        if size > self.max_stream_bytes {
            return Err(limit(format!(
                "the entry {name} decompresses to {size} bytes, more than the part limit of {}",
                self.max_stream_bytes
            )));
        }
        let remaining = self.max_total_bytes.saturating_sub(self.produced);
        if size > remaining {
            return Err(limit(format!(
                "reading the entry {name} would pass the total limit of {} bytes",
                self.max_total_bytes
            )));
        }
        Ok(())
    }
}

fn inflate(mut data: &[u8], cap: usize, name: &str) -> Result<Vec<u8>, Error> {
    let too_long = || {
        bad_zip(format!(
            "the entry {name} decompresses to more than the size it declares"
        ))
    };
    let mut output = vec![0; cap.min(data.len().saturating_mul(MOST_EXPANSION))];
    let mut state = Box::<DecompressorOxide>::default();
    let mut written = 0;
    loop {
        let (status, read, wrote) = decompress(
            &mut state,
            data,
            &mut output,
            written,
            TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF,
        );
        written += wrote;
        match status {
            TINFLStatus::Done => {
                output.truncate(written);
                return Ok(output);
            }
            TINFLStatus::HasMoreOutput => {
                data = data.get(read..).ok_or_else(too_long)?;
                if output.len() >= cap {
                    return Err(too_long());
                }
                output.resize(output.len().saturating_mul(2).min(cap), 0);
            }
            _ => {
                return Err(bad_zip(format!(
                    "the entry {name} is not valid deflate data"
                )));
            }
        }
    }
}

fn find_end_record(bytes: &[u8]) -> Result<usize, Error> {
    let not_zip = || {
        Error::new(
            ErrorKind::NotHwp,
            "the file is not a ZIP archive, so it is not an HWPX document",
        )
    };
    let last = bytes
        .len()
        .checked_sub(END_RECORD_LENGTH)
        .ok_or_else(not_zip)?;
    let first = last.saturating_sub(MAX_COMMENT_LENGTH);
    (first..=last)
        .rev()
        .find(|&at| le::u32_at(bytes, at) == Some(END_OF_CENTRAL_DIRECTORY))
        .ok_or_else(not_zip)
}

fn read_directory_location(bytes: &[u8], end: usize) -> Result<Directory, Error> {
    let truncated = || bad_zip("the end of central directory record is cut short");
    let entries = le::u16_at(bytes, end.saturating_add(10)).ok_or_else(truncated)?;
    let size = le::u32_at(bytes, end.saturating_add(12)).ok_or_else(truncated)?;
    let offset = le::u32_at(bytes, end.saturating_add(16)).ok_or_else(truncated)?;
    let saturated = entries == SATURATED_16 || size == SATURATED_32 || offset == SATURATED_32;
    if saturated && let Some(directory) = read_zip64_location(bytes, end)? {
        return Ok(directory);
    }
    Ok(Directory {
        entries: u64::from(entries),
        offset: u64::from(offset),
    })
}

fn read_zip64_location(bytes: &[u8], end: usize) -> Result<Option<Directory>, Error> {
    let Some(locator) = end.checked_sub(LOCATOR_LENGTH) else {
        return Ok(None);
    };
    if le::u32_at(bytes, locator) != Some(ZIP64_LOCATOR) {
        return Ok(None);
    }
    let truncated = || bad_zip("the ZIP64 end of central directory record is cut short");
    let record = le::u64_at(bytes, locator.saturating_add(8)).ok_or_else(truncated)?;
    let record = usize::try_from(record).map_err(|_| truncated())?;
    if le::u32_at(bytes, record) != Some(ZIP64_END_OF_CENTRAL_DIRECTORY) {
        return Err(bad_zip("the ZIP64 locator points at no ZIP64 end record"));
    }
    let entries = le::u64_at(bytes, record.saturating_add(32)).ok_or_else(truncated)?;
    let offset = le::u64_at(bytes, record.saturating_add(48)).ok_or_else(truncated)?;
    Ok(Some(Directory { entries, offset }))
}

fn read_entries(
    bytes: &[u8],
    directory: &Directory,
    budget: &mut Budget,
) -> Result<Vec<Entry>, Error> {
    let truncated = || bad_zip("the central directory is cut short");
    let mut at = usize::try_from(directory.offset).map_err(|_| truncated())?;
    let mut entries = Vec::new();
    for _ in 0..directory.entries {
        if le::u32_at(bytes, at) != Some(CENTRAL_HEADER) {
            return Err(bad_zip("a central directory header is missing or damaged"));
        }
        let flags = le::u16_at(bytes, at.saturating_add(8)).ok_or_else(truncated)?;
        let method = le::u16_at(bytes, at.saturating_add(10)).ok_or_else(truncated)?;
        let crc = le::u32_at(bytes, at.saturating_add(16)).ok_or_else(truncated)?;
        let compressed = le::u32_at(bytes, at.saturating_add(20)).ok_or_else(truncated)?;
        let uncompressed = le::u32_at(bytes, at.saturating_add(24)).ok_or_else(truncated)?;
        let name_length =
            usize::from(le::u16_at(bytes, at.saturating_add(28)).ok_or_else(truncated)?);
        let extra_length =
            usize::from(le::u16_at(bytes, at.saturating_add(30)).ok_or_else(truncated)?);
        let comment_length =
            usize::from(le::u16_at(bytes, at.saturating_add(32)).ok_or_else(truncated)?);
        let local_offset = le::u32_at(bytes, at.saturating_add(42)).ok_or_else(truncated)?;
        let name_start = at
            .checked_add(CENTRAL_HEADER_LENGTH)
            .ok_or_else(truncated)?;
        let extra_start = name_start.checked_add(name_length).ok_or_else(truncated)?;
        let comment_start = extra_start
            .checked_add(extra_length)
            .ok_or_else(truncated)?;
        let next = comment_start
            .checked_add(comment_length)
            .ok_or_else(truncated)?;
        let name = bytes.get(name_start..extra_start).ok_or_else(truncated)?;
        let extra = bytes
            .get(extra_start..comment_start)
            .ok_or_else(truncated)?;
        if bytes.get(comment_start..next).is_none() {
            return Err(truncated());
        }
        let name = normalize_name(name);
        budget.record();
        budget.node::<Entry>(name.len());
        budget.node::<(String, usize)>(name.len());
        budget.check()?;
        let mut sizes = Zip64Fields::new(extra);
        let uncompressed_size = sizes.resolve(uncompressed, &name)?;
        let compressed_size = sizes.resolve(compressed, &name)?;
        let local_offset = sizes.resolve(local_offset, &name)?;
        entries.push(Entry {
            name,
            method,
            flags,
            crc,
            compressed_size,
            uncompressed_size,
            local_offset,
        });
        at = next;
    }
    Ok(entries)
}

fn compressed_data<'b>(bytes: &'b [u8], entry: &Entry) -> Result<&'b [u8], Error> {
    let name = &entry.name;
    let truncated = || bad_zip(format!("the entry {name} runs past the end of the archive"));
    let offset = usize::try_from(entry.local_offset).map_err(|_| truncated())?;
    if le::u32_at(bytes, offset) != Some(LOCAL_HEADER) {
        return Err(bad_zip(format!("the entry {name} has no local header")));
    }
    let name_length = le::u16_at(bytes, offset.saturating_add(26)).ok_or_else(truncated)?;
    let extra_length = le::u16_at(bytes, offset.saturating_add(28)).ok_or_else(truncated)?;
    let start = offset
        .checked_add(LOCAL_HEADER_LENGTH)
        .and_then(|at| at.checked_add(usize::from(name_length)))
        .and_then(|at| at.checked_add(usize::from(extra_length)))
        .ok_or_else(truncated)?;
    let length = usize::try_from(entry.compressed_size).map_err(|_| truncated())?;
    let end = start.checked_add(length).ok_or_else(truncated)?;
    bytes.get(start..end).ok_or_else(truncated)
}

pub(crate) fn key(name: &str) -> String {
    name.trim_start_matches('/').to_ascii_lowercase()
}

fn index_entries(entries: &[Entry]) -> HashMap<String, usize> {
    let mut index = HashMap::with_capacity(entries.len());
    for (position, entry) in entries.iter().enumerate() {
        index
            .entry(entry.name.to_ascii_lowercase())
            .or_insert(position);
    }
    index
}

struct Zip64Fields<'a> {
    data: &'a [u8],
    at: usize,
}

impl<'a> Zip64Fields<'a> {
    fn new(extra: &'a [u8]) -> Self {
        let mut at = 0;
        while let (Some(id), Some(size)) = (
            le::u16_at(extra, at),
            le::u16_at(extra, at.saturating_add(2)),
        ) {
            let start = at.saturating_add(4);
            let end = start.saturating_add(usize::from(size));
            if id == ZIP64_EXTRA_ID {
                let data = extra.get(start..end).unwrap_or_default();
                return Self { data, at: 0 };
            }
            at = end;
        }
        Self { data: &[], at: 0 }
    }

    fn resolve(&mut self, value: u32, name: &str) -> Result<u64, Error> {
        if value != SATURATED_32 {
            return Ok(u64::from(value));
        }
        let wide = le::u64_at(self.data, self.at).ok_or_else(|| {
            bad_zip(format!(
                "the entry {name} lacks the ZIP64 field its header calls for"
            ))
        })?;
        self.at = self.at.saturating_add(8);
        Ok(wide)
    }
}

fn normalize_name(raw: &[u8]) -> String {
    let name = String::from_utf8_lossy(raw).replace('\\', "/");
    name.trim_start_matches('/').to_string()
}

const CRC_STRIDE: usize = 8;
const CRC_TABLES: [[u32; 256]; CRC_STRIDE] = crc_tables();

const fn crc_tables() -> [[u32; 256]; CRC_STRIDE] {
    let mut tables = [[0u32; 256]; CRC_STRIDE];
    let mut index = 0;
    while index < 256 {
        let mut value = index as u32;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 == 1 {
                0xEDB8_8320 ^ (value >> 1)
            } else {
                value >> 1
            };
            bit += 1;
        }
        tables[0][index] = value;
        index += 1;
    }
    let mut table = 1;
    while table < CRC_STRIDE {
        let mut index = 0;
        while index < 256 {
            let before = tables[table - 1][index];
            tables[table][index] = tables[0][(before & 0xFF) as usize] ^ (before >> 8);
            index += 1;
        }
        table += 1;
    }
    tables
}

pub(crate) fn crc32(data: &[u8]) -> u32 {
    let [t0, t1, t2, t3, t4, t5, t6, t7] = &CRC_TABLES;
    let at =
        |table: &[u32; 256], byte: u8| table.get(usize::from(byte)).copied().unwrap_or_default();
    let mut crc = SATURATED_32;
    let (strides, rest) = data.as_chunks::<CRC_STRIDE>();
    for &[a, b, c, d, e, f, g, h] in strides {
        let [i, j, k, l] = (crc ^ u32::from_le_bytes([a, b, c, d])).to_le_bytes();
        crc = at(t7, i)
            ^ at(t6, j)
            ^ at(t5, k)
            ^ at(t4, l)
            ^ at(t3, e)
            ^ at(t2, f)
            ^ at(t1, g)
            ^ at(t0, h);
    }
    for &byte in rest {
        crc = at(t0, (crc as u8) ^ byte) ^ (crc >> 8);
    }
    !crc
}

fn bad_zip(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::Damaged, message)
}

fn limit(message: impl Into<String>) -> Error {
    Error::new(ErrorKind::LimitExceeded, message)
}

#[cfg(test)]
#[path = "zip.test.rs"]
mod tests;
