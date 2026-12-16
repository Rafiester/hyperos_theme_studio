use super::source::{RangeReader, Source};
use super::{tar, zip_error, MAX_ASSET_BYTES, MAX_DECODED_BYTES, MAX_ENTRIES};
use crate::error::AppResult;
use crate::package::blob::{Blob, BlobRef, Compression, Probe};
use crate::state::lock;
use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;
use std::sync::{Arc, Mutex};

const ZIP_DIRECTORY_BYTES: usize = 8 * 1024 * 1024;
const ZIP_CACHE_BYTES: usize = 16 * 1024 * 1024;
const DECODE_CACHE_BYTES: usize = 16 * 1024 * 1024;
const DECODE_CACHE_ENTRIES: usize = 64;

struct Cache<K, V> {
    entries: VecDeque<(K, V, usize)>,
    weight: usize,
    max_weight: usize,
    max_entries: usize,
}

impl<K: Eq, V: Clone> Cache<K, V> {
    fn new(max_weight: usize, max_entries: usize) -> Self {
        Self { entries: VecDeque::new(), weight: 0, max_weight, max_entries }
    }

    fn get(&mut self, key: &K) -> Option<V> {
        let index = self.entries.iter().position(|(cached, ..)| cached == key)?;
        let entry = self.entries.remove(index)?;
        let value = entry.1.clone();
        self.entries.push_back(entry);
        Some(value)
    }

    fn insert(&mut self, key: K, value: V, weight: usize) {
        if weight > self.max_weight { return; }
        while self.weight + weight > self.max_weight || self.entries.len() >= self.max_entries {
            let Some((_, _, old_weight)) = self.entries.pop_front() else { return };
            self.weight -= old_weight;
        }
        self.weight += weight;
        self.entries.push_back((key, value, weight));
    }
}

type Reader = zip::ZipArchive<RangeReader>;
type AssetKey = (u64, Option<usize>);
type Decoded = Arc<Mutex<Cache<AssetKey, BlobRef>>>;

pub(super) struct ZipIndex {
    pub children: Vec<(String, BlobRef)>,
    pub entries: usize,
    pub bytes: u64,
}

pub(super) struct LazyAssets {
    pub source: Arc<Source>,
    indexes: Mutex<Cache<u64, Arc<ZipIndex>>>,
    decoded: Decoded,
}

pub(super) fn as_range(range: &Range<usize>) -> Range<u64> {
    range.start as u64..range.end as u64
}

impl LazyAssets {
    pub fn new(source: Arc<Source>) -> Self {
        Self {
            source,
            indexes: Mutex::new(Cache::new(ZIP_CACHE_BYTES, 128)),
            decoded: Arc::new(Mutex::new(Cache::new(DECODE_CACHE_BYTES, DECODE_CACHE_ENTRIES))),
        }
    }

    pub fn raw(&self, range: &Range<usize>, probe: Probe) -> BlobRef {
        let source = self.source.clone();
        let cache = self.decoded.clone();
        let len = range.len();
        let range = as_range(range);
        Blob::deferred(len, probe, move || {
            cached_read(&source, &cache, (range.start, None), || source.read_range(range.clone(), MAX_ASSET_BYTES))
        })
    }

    pub fn zip(&self, range: &Range<usize>) -> AppResult<Arc<ZipIndex>> {
        let mut indexes = lock(&self.indexes);
        let key = range.start as u64;
        if let Some(index) = indexes.get(&key) { return Ok(index); }
        let mut reader = self.source.range(as_range(range))?;
        let (declared_entries, directory_bytes) = directory_limits(&mut reader, range.len() as u64)?;
        let mut zip = zip::ZipArchive::new(reader).map_err(|_| zip_error())?;
        if zip.len() != declared_entries || zip.has_duplicate_names() || zip.has_overlapping_entries().map_err(|_| zip_error())? {
            return Err(zip_error());
        }
        let mut paths = tar::Paths::default();
        let mut files = Vec::new();
        let mut total = 0u64;
        for index in 0..zip.len() {
            let entry = zip.by_index_data(index).map_err(|_| zip_error())?;
            let name = tar::safe_path(&entry.name().map_err(|_| zip_error())?)?;
            let directory = entry.is_dir();
            let mode = entry.unix_mode().unwrap_or(0) & 0o170000;
            if entry.encrypted() || (!matches!(mode, 0 | 0o100000) && !(directory && mode == 0o040000))
                || (directory && entry.size() != 0)
            {
                return Err(zip_error());
            }
            paths.add(&name, directory)?;
            total = total.checked_add(entry.size()).ok_or_else(tar::limit)?;
            if entry.size() > MAX_ASSET_BYTES || total > MAX_DECODED_BYTES { return Err(tar::limit()); }
            if !directory { files.push((name, index, entry.size() as usize)); }
        }
        let entries = zip.len();
        let archive = Arc::new(zip);
        let children = files.into_iter().map(|(name, index, size)| {
            let source = self.source.clone();
            let cache = self.decoded.clone();
            let archive = archive.clone();
            let probe = extension_probe(&name);
            let blob = Blob::deferred(size, probe, move || {
                cached_read(&source, &cache, (key, Some(index)), || read_zip_file(&archive, index, size))
            });
            (name, blob)
        }).collect();
        self.source.check()?;
        let result = Arc::new(ZipIndex { children, entries, bytes: total });
        // Account for retained library metadata as well as projected names and blobs.
        indexes.insert(key, result.clone(), directory_bytes + entries * 512);
        Ok(result)
    }
}

#[cfg(test)]
impl LazyAssets {
    pub fn cache_counts(&self) -> (usize, usize) {
        (lock(&self.indexes).entries.len(), lock(&self.decoded).entries.len())
    }
}

#[cfg(test)]
#[test]
fn cache_evicts_least_recently_used_and_skips_oversized_entries() {
    let mut cache = Cache::new(5, 2);
    cache.insert(1, "one", 2);
    cache.insert(2, "two", 2);
    assert_eq!(cache.get(&1), Some("one"));
    cache.insert(3, "three", 2);
    cache.insert(4, "large", 6);
    assert_eq!(cache.get(&2), None);
    assert_eq!(cache.get(&4), None);
    assert_eq!(cache.get(&1), Some("one"));
    assert_eq!(cache.get(&3), Some("three"));
    assert_eq!(cache.weight, 4);
}

fn cached_read(source: &Source, cache: &Decoded, key: AssetKey, read: impl FnOnce() -> AppResult<Vec<u8>>) -> AppResult<BlobRef> {
    // Serialize inflation for a backup, including concurrent browser requests.
    let mut cache = lock(cache);
    source.check()?;
    if let Some(blob) = cache.get(&key) { return Ok(blob); }
    let data = read()?;
    source.check()?;
    let size = data.capacity();
    let blob = Blob::new(data, Compression::Stored);
    cache.insert(key, blob.clone(), size);
    Ok(blob)
}

fn read_zip_file(archive: &Reader, index: usize, size: usize) -> AppResult<Vec<u8>> {
    let mut zip = archive.clone();
    let entry = zip.by_index(index).map_err(|_| zip_error())?;
    let mut data = Vec::new();
    entry.take(size as u64 + 1).read_to_end(&mut data).map_err(|_| zip_error())?;
    if data.len() != size { return Err(zip_error()); }
    Ok(data)
}

fn extension_probe(name: &str) -> Probe {
    use crate::package::paths::extension;
    let format = match extension(name).as_str() {
        "png" => Some("PNG"),
        "jpg" | "jpeg" => Some("JPEG"),
        "webp" => Some("WEBP"),
        "gif" => Some("GIF"),
        "bmp" => Some("BMP"),
        "avif" => Some("AVIF"),
        _ => None,
    };
    Probe { format, ..Probe::default() }
}

// Preflight the end directory before allowing the ZIP library to allocate its
// index. The library still validates the directory and the local entry ranges.
fn directory_limits(reader: &mut RangeReader, length: u64) -> AppResult<(usize, usize)> {
    let tail_length = length.min(65_557) as usize;
    let mut tail = vec![0; tail_length];
    let tail_start = length - tail_length as u64;
    reader.seek(SeekFrom::Start(tail_start))?;
    reader.read_exact(&mut tail)?;
    let u16_at = |bytes: &[u8], i| u16::from_le_bytes(bytes[i..i + 2].try_into().unwrap());
    let u32_at = |bytes: &[u8], i| u32::from_le_bytes(bytes[i..i + 4].try_into().unwrap());
    let u64_at = |bytes: &[u8], i| u64::from_le_bytes(bytes[i..i + 8].try_into().unwrap());
    let end = (0..tail_length.saturating_sub(21)).rev().find(|&i| {
        &tail[i..i + 4] == b"PK\x05\x06" && i + 22 + usize::from(u16_at(&tail, i + 20)) == tail_length
    }).ok_or_else(zip_error)?;
    let end_record = &tail[end..];
    if u32_at(end_record, 4) != 0 || u16_at(end_record, 8) != u16_at(end_record, 10) { return Err(zip_error()); }
    let end_offset = tail_start + end as u64;
    let count = u16_at(end_record, 10);
    let size = u32_at(end_record, 12);
    let offset = u32_at(end_record, 16);
    let classic = count != u16::MAX && size != u32::MAX && offset != u32::MAX;
    let locator = end_offset.checked_sub(20).map(|position| -> AppResult<[u8; 20]> {
        let mut locator = [0; 20];
        reader.seek(SeekFrom::Start(position))?;
        reader.read_exact(&mut locator)?;
        Ok(locator)
    }).transpose()?;
    let (count, size, offset, boundary) = match locator.filter(|b| &b[..4] == b"PK\x06\x07") {
        Some(locator) => {
            if u32_at(&locator, 4) != 0 || u32_at(&locator, 16) != 1 { return Err(zip_error()); }
            let start = u64_at(&locator, 8);
            let locator_position = end_offset - 20;
            if start.checked_add(56).is_none_or(|end| end > locator_position) { return Err(zip_error()); }
            let mut record = [0; 56];
            reader.seek(SeekFrom::Start(start))?;
            reader.read_exact(&mut record)?;
            if &record[..4] != b"PK\x06\x06" || start.checked_add(12).and_then(|s| s.checked_add(u64_at(&record, 4))) != Some(locator_position)
                || u64_at(&record, 16) != 0 || u64_at(&record, 24) != u64_at(&record, 32)
            { return Err(zip_error()); }
            (u64_at(&record, 32), u64_at(&record, 40), u64_at(&record, 48), start)
        }
        None if classic => (count.into(), size.into(), offset.into(), end_offset),
        None => return Err(zip_error()),
    };
    if offset.checked_add(size) != Some(boundary) || count > size / 46 { return Err(zip_error()); }
    if count > MAX_ENTRIES as u64 || size > ZIP_DIRECTORY_BYTES as u64 { return Err(tar::limit()); }
    reader.seek(SeekFrom::Start(0))?;
    Ok((count as usize, size as usize))
}
