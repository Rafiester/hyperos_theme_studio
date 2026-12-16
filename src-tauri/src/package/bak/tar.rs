use super::super::archive::Limits;
use super::super::paths::{sanitize_archive_path, validate_name};
use crate::error::{AppError, AppResult};
use std::collections::HashMap;
use std::io::{Cursor, Read, Seek, SeekFrom};
use std::ops::Range;

const BLOCK: usize = 512;
const MAX_PAX_BYTES: usize = 16 * 1024;

pub struct Entry {
    pub path: String,
    pub data: Range<usize>,
    pub directory: bool,
}

pub(super) struct Record {
    pub header: [u8; BLOCK],
    pub payload: Range<usize>,
    pub padding: Range<usize>,
}

pub(super) struct Inventory {
    pub entries: Vec<Entry>,
    pub records: Vec<Record>,
    pub terminator: Range<usize>,
}

fn invalid(message: &'static str) -> AppError {
    AppError::new("bak_tar", message)
}

pub(super) fn limit() -> AppError {
    AppError::new("limit", "The backup exceeds the inspection limits.")
}

fn text(bytes: &[u8]) -> AppResult<&str> {
    let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
    std::str::from_utf8(&bytes[..end]).map_err(|_| invalid("Invalid UTF-8 in a TAR header."))
}

fn octal(bytes: &[u8]) -> AppResult<u64> {
    u64::from_str_radix(text(bytes)?.trim(), 8).map_err(|_| invalid("Invalid TAR numeric field."))
}

fn windows_segment(segment: &str) -> bool {
    let stem = segment.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let numbered_device = ["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(*prefix).is_some_and(|suffix| matches!(suffix, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"))
    });
    validate_name(segment).is_ok()
        && segment.encode_utf16().count() <= 255
        && !segment.ends_with([' ', '.'])
        && !matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        && !numbered_device
}

fn relative_path(raw: &str) -> AppResult<String> {
    let raw = raw.strip_suffix('/').unwrap_or(raw);
    let clean = sanitize_archive_path(raw).map_err(|_| invalid("Unsafe archive path."))?;
    if clean != raw || clean.split('/').count() > 32 {
        return Err(invalid("Unsafe or noncanonical archive path."));
    }
    Ok(clean)
}

pub(super) fn safe_path(raw: &str) -> AppResult<String> {
    let clean = relative_path(raw)?;
    if !clean.split('/').all(windows_segment) {
        return Err(invalid("Archive resource path is unsafe for Windows extraction."));
    }
    Ok(clean)
}

#[derive(Default)]
pub(super) struct Paths {
    names: HashMap<String, (String, bool, bool)>,
    indexed_bytes: usize,
}

impl Paths {
    pub(super) fn add(&mut self, path: &str, directory: bool) -> AppResult<()> {
        for (prefix, is_dir, explicit) in path.match_indices('/').map(|(index, _)| (&path[..index], true, false))
            .chain(std::iter::once((path, directory, true)))
        {
            use std::collections::hash_map::Entry;
            let folded = prefix.to_lowercase();
            let weight = folded.len() + prefix.len() + 96;
            let entry = match self.names.entry(folded) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => {
                    self.indexed_bytes = self.indexed_bytes.checked_add(weight).ok_or_else(limit)?;
                    if self.indexed_bytes > 32 * 1024 * 1024 { return Err(limit()); }
                    entry.insert((prefix.to_owned(), is_dir, false))
                }
            };
            if entry.0 != prefix || entry.1 != is_dir || (entry.2 && explicit) {
                return Err(invalid("Duplicate or Windows-colliding archive path."));
            }
            entry.2 |= explicit;
        }
        Ok(())
    }
}

#[derive(Default)]
struct Pax<'a> {
    path: Option<&'a str>,
    size: Option<u64>,
}

fn pax_records(mut data: &[u8]) -> AppResult<Pax<'_>> {
    let mut pax = Pax::default();
    while !data.is_empty() {
        let split = data.iter().position(|b| *b == b' ').ok_or_else(|| invalid("Invalid local PAX record."))?;
        let len = std::str::from_utf8(&data[..split]).ok().and_then(|s| s.parse::<usize>().ok())
            .ok_or_else(|| invalid("Invalid local PAX length."))?;
        let record = data.get(split + 1..len).and_then(|r| r.strip_suffix(b"\n"))
            .ok_or_else(|| invalid("Truncated local PAX record."))?;
        let (key, value) = std::str::from_utf8(record).ok().and_then(|r| r.split_once('='))
            .ok_or_else(|| invalid("Invalid local PAX field."))?;
        match key {
            "path" if pax.path.is_none() => pax.path = Some(value),
            "size" if pax.size.is_none() => {
                pax.size = Some(value.parse().map_err(|_| invalid("Invalid local PAX size."))?);
            }
            _ => return Err(invalid("Unsupported or duplicate local PAX field.")),
        }
        data = &data[len..];
    }
    Ok(pax)
}

pub(super) fn inventory(source: &[u8], start: usize, limits: Limits) -> AppResult<Inventory> {
    index(&mut Cursor::new(source), source.len() as u64, start, limits)
}

pub(super) fn index(source: &mut (impl Read + Seek), length: u64, start: usize, limits: Limits) -> AppResult<Inventory> {
    let length_usize = usize::try_from(length).map_err(|_| limit())?;
    let mut offset = start as u64;
    let mut entries = Vec::new();
    let mut records = Vec::new();
    let mut paths = Paths::default();
    let mut pending: Option<(Option<String>, Option<u64>)> = None;
    loop {
        let body = offset.checked_add(BLOCK as u64).filter(|end| *end <= length)
            .ok_or_else(|| invalid("Truncated TAR header."))?;
        let mut header = [0; BLOCK];
        source.seek(SeekFrom::Start(offset))?;
        source.read_exact(&mut header)?;
        if header.iter().all(|b| *b == 0) {
            let tail = length - offset;
            if pending.is_some() || tail < 2 * BLOCK as u64 || tail % BLOCK as u64 != 0 {
                return Err(invalid("Invalid TAR terminator."));
            }
            let mut remaining = tail - BLOCK as u64;
            let mut chunk = [0; 8192];
            while remaining != 0 {
                let count = remaining.min(chunk.len() as u64) as usize;
                source.read_exact(&mut chunk[..count])?;
                if chunk[..count].iter().any(|byte| *byte != 0) {
                    return Err(invalid("Invalid TAR terminator."));
                }
                remaining -= count as u64;
            }
            return Ok(Inventory { entries, records, terminator: offset as usize..length_usize });
        }
        if records.len() >= limits.max_entries {
            return Err(limit());
        }
        if &header[257..265] != b"ustar\0\x30\x30" {
            return Err(invalid("Unsupported TAR header variant."));
        }
        let checksum = header.iter().enumerate().map(|(i, b)| if (148..156).contains(&i) { 32 } else { u64::from(*b) }).sum::<u64>();
        if octal(&header[148..156])? != checksum {
            return Err(invalid("TAR header checksum mismatch."));
        }
        let kind = header[156];
        let legacy_size = octal(&header[124..136])?;
        let size = if kind == b'x' { legacy_size } else { pending.as_ref().and_then(|p| p.1).unwrap_or(legacy_size) };
        if size > limits.max_entry_bytes {
            return Err(limit());
        }
        let end = body.checked_add(size).ok_or_else(limit)?;
        if end > length { return Err(invalid("Truncated TAR entry.")); }
        let block = BLOCK as u64;
        offset = end.checked_add((block - size % block) % block).ok_or_else(limit)?;
        if offset > length {
            return Err(invalid("Truncated TAR padding."));
        }
        let data = body as usize..end as usize;
        match kind {
            b'x' if pending.is_none() && size <= MAX_PAX_BYTES as u64 => {
                let mut payload = vec![0; size as usize];
                source.read_exact(&mut payload)?;
                let pax = pax_records(&payload)?;
                pending = Some((pax.path.map(str::to_owned), pax.size));
            }
            b'0' | 0 | b'5' => {
                let prefix = text(&header[345..500])?;
                let name = text(&header[..100])?;
                let legacy = if prefix.is_empty() { name.to_owned() } else { format!("{prefix}/{name}") };
                // The TAR also contains opaque Android application files. Its
                // names are never used as Windows output paths.
                let extension_path = pending.take().and_then(|p| p.0);
                let path = relative_path(extension_path.as_deref().unwrap_or(&legacy))?;
                let directory = kind == b'5';
                if (directory && size != 0) || (!directory && name.ends_with('/')) {
                    return Err(invalid("Invalid TAR file or directory record."));
                }
                paths.add(&path, directory)?;
                entries.push(Entry { path, data: data.clone(), directory });
            }
            _ => return Err(invalid("Unsupported TAR entry type or local PAX record.")),
        }
        records.push(Record { header, payload: data, padding: end as usize..offset as usize });
    }
}
