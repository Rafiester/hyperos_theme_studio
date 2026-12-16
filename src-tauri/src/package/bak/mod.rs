//! Read-only Xiaomi Theme Manager backup support. Only the verified local
//! envelope and narrowly scoped theme-resource paths are interpreted.
mod tar;
mod source;
mod lazy;
pub mod descriptor;
pub mod modified;
pub mod rights;
pub mod writer;
#[cfg(test)]
mod tests;

use super::archive::Limits;
use super::blob::{is_zip_magic, probe_bytes, Blob, BlobRef, Compression};
use super::paths::join_nested;
use crate::error::{AppError, AppResult};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::io::{Cursor, Read};
use std::path::Path;
use std::ops::Range;
use std::sync::OnceLock;
use std::time::Instant;

const ROOT: &str = "apps/com.android.thememanager/ef/MIUI/theme/.data/";
const PACKAGE: &str = "com.android.thememanager";
const MAX_HEADER: usize = 4096;
const MAX_BACKUP_BYTES: u64 = 256 * 1024 * 1024;
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
const MAX_DECODED_BYTES: u64 = 256 * 1024 * 1024;
const MAX_ASSET_BYTES: u64 = 64 * 1024 * 1024;
const MAX_MRM_BYTES: usize = 1024 * 1024;
const MAX_MRM_TOTAL: u64 = 32 * 1024 * 1024;
const MAX_ENTRIES: usize = 25_000;
const MAX_REFERENCES: usize = 2048;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Header {
    pub miui_version: u8,
    pub android_version: u8,
    pub package: String,
    pub label: String,
    pub payload_offset: usize,
}

fn header_error(message: &'static str) -> AppError {
    AppError::new("bak_header", message)
}

fn header(bytes: &[u8]) -> AppResult<Header> {
    let mut offset = 0;
    let bounded = &bytes[..bytes.len().min(MAX_HEADER)];
    let mut next = || {
        let end = bounded.get(offset..).and_then(|rest| rest.iter().position(|b| *b == b'\n'))
            .ok_or_else(|| header_error("Incomplete or oversized backup header."))? + offset;
        let value = std::str::from_utf8(&bounded[offset..end])
            .map_err(|_| header_error("The backup header is not UTF-8."))?;
        offset = end + 1;
        if value.chars().any(char::is_control) {
            return Err(header_error("Unexpected control character in backup header."));
        }
        Ok(value)
    };
    if next()? != "MIUI BACKUP" || next()? != "2" {
        return Err(header_error("Unsupported MIUI backup header or version."));
    }
    let (package, label) = next()?.split_once(' ').ok_or_else(|| header_error("Missing backup application label."))?;
    if package != PACKAGE || label.trim().is_empty() {
        return Err(header_error("This is not a supported Xiaomi Theme Manager backup."));
    }
    if next()? != "-1" || next()? != "0" || next()? != "ANDROID BACKUP" || next()? != "5" {
        return Err(header_error("Unsupported MIUI or Android backup header variant."));
    }
    let compression = next()?;
    let encryption = next()?;
    if encryption != "none" {
        return Err(AppError::new("bak_encryption", "Encrypted backups cannot be inspected."));
    }
    if compression != "0" {
        return Err(AppError::new("bak_compression", "Compressed backups cannot be inspected."));
    }
    Ok(Header { miui_version: 2, android_version: 5, package: package.into(), label: label.into(), payload_offset: offset })
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ContentKind { Zip, Jpeg, Png, Empty, Unknown, Missing }

fn content_kind(bytes: Option<&[u8]>) -> ContentKind {
    match bytes {
        None => ContentKind::Missing,
        Some([]) => ContentKind::Empty,
        Some(bytes) if is_zip_magic(bytes) => ContentKind::Zip,
        Some(bytes) if bytes.starts_with(b"\xff\xd8\xff") => ContentKind::Jpeg,
        Some(bytes) if bytes.starts_with(b"\x89PNG\r\n\x1a\n") => ContentKind::Png,
        Some(_) => ContentKind::Unknown,
    }
}

fn raw_name(kind: ContentKind) -> Option<&'static str> {
    match kind {
        ContentKind::Jpeg => Some("content.jpg"),
        ContentKind::Png => Some("content.png"),
        ContentKind::Unknown => Some("content.mrc"),
        _ => None,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModuleView {
    pub resource_code: String,
    pub local_id: String,
    pub kind: ContentKind,
    pub metadata_path: Option<String>,
    pub content_path: Option<String>,
    pub size_matches: Option<bool>,
    pub sha1_matches: Option<bool>,
    pub alias: String,
    pub files: Vec<String>,
    pub owners: usize,
    pub resources: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ThemeInfo {
    pub title: String,
    pub local_id: String,
}

type Key = (String, String);

struct Theme {
    info: ThemeInfo,
    root: Key,
    references: Vec<Key>,
    previews: Vec<(String, BlobRef)>,
}

struct Module {
    metadata: Option<(usize, BlobRef)>,
    content: Option<usize>,
    kind: ContentKind,
    size_matches: Option<bool>,
    sha1_matches: Option<bool>,
    expected_sha1: Option<String>,
    verified_sha1: OnceLock<bool>,
    owners: usize,
    children: Vec<(String, BlobRef)>,
}

pub struct Backup {
    bytes: Vec<u8>,
    lazy: Option<lazy::LazyAssets>,
    envelope: Vec<u8>,
    records: Vec<tar::Record>,
    terminator: std::ops::Range<usize>,
    entries: Vec<tar::Entry>,
    header: Header,
    themes: Vec<Theme>,
    modules: BTreeMap<Key, Module>,
    timings: [u64; 3],
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupView {
    pub header: Header,
    pub archive_bytes: usize,
    pub regular_files: usize,
    pub directories: usize,
    pub themes: Vec<ThemeInfo>,
}

pub struct ThemeFiles {
    pub files: BTreeMap<String, BlobRef>,
    pub modules: Vec<ModuleView>,
    pub previews: Vec<String>,
    pub root_metadata: String,
    pub root_content: ContentKind,
}

fn metadata_error(message: &'static str) -> AppError {
    AppError::new("bak_metadata", message)
}

fn identifier(s: &str) -> bool {
    !s.is_empty() && s.len() <= 128 && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        && tar::safe_path(s).is_ok()
}

fn theme_key(rest: &str, suffix: &str) -> Option<Key> {
    let (code, name) = rest.split_once('/')?;
    let id = name.strip_suffix(suffix)?;
    (identifier(code) && identifier(id)).then(|| (code.to_owned(), id.to_owned()))
}

fn refs(record: &Value) -> AppResult<Vec<Key>> {
    let Some(raw) = record.get("subResources") else { return Ok(Vec::new()) };
    let list = raw.as_array().ok_or_else(|| metadata_error("Invalid theme component references."))?;
    if list.len() > MAX_REFERENCES { return Err(tar::limit()); }
    let mut seen = HashSet::new();
    let mut refs = Vec::new();
    for value in list {
        let read = |name| value.get(name).and_then(Value::as_str).filter(|s| identifier(s));
        let (Some(code), Some(id)) = (read("resourceCode"), read("localId")) else {
            return Err(metadata_error("Invalid component resource code or local identifier."));
        };
        let key = (code.to_owned(), id.to_owned());
        if seen.insert(key.clone()) { refs.push(key); }
    }
    Ok(refs)
}

fn title(record: &Value) -> String {
    ["en_US", "fallback", "zh_CN"].iter()
        .find_map(|language| record.get("titles")?.get(*language)?.as_str().filter(|t| !t.trim().is_empty()))
        .unwrap_or("Untitled backup theme").chars().take(256).collect()
}

struct Budget {
    entries: usize,
    bytes: u64,
    limits: Limits,
}

impl Budget {
    fn add_entries(&mut self, count: usize) -> AppResult<()> {
        self.entries = self.entries.checked_add(count).ok_or_else(tar::limit)?;
        if self.entries > self.limits.max_entries { return Err(tar::limit()); }
        Ok(())
    }

    fn remaining(&self) -> u64 {
        self.limits.max_entry_bytes.min(self.limits.max_total_bytes - self.bytes)
    }

    fn add_bytes(&mut self, len: u64) -> AppResult<()> {
        if len > self.remaining() { return Err(tar::limit()); }
        self.bytes += len;
        Ok(())
    }
}

fn zip_error() -> AppError {
    AppError::new("bak_zip", "A theme component ZIP is invalid or failed integrity verification.")
}

fn unzip(bytes: &[u8], budget: &mut Budget) -> AppResult<Vec<(String, BlobRef)>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| zip_error())?;
    budget.add_entries(zip.len())?;
    if zip.has_duplicate_names() || zip.has_overlapping_entries().map_err(|_| zip_error())? {
        return Err(AppError::new("bak_zip", "Duplicate or overlapping theme component ZIP entries."));
    }
    let mut paths = tar::Paths::default();
    let mut out = Vec::new();
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(|_| zip_error())?;
        let path = tar::safe_path(&entry.name().map_err(|_| zip_error())?)?;
        let directory = entry.is_dir();
        let mode = entry.unix_mode().unwrap_or(0) & 0o170000;
        // A DOS-origin entry with a trailing slash is a directory even if
        // its attributes synthesize a regular-file Unix mode.
        if entry.encrypted() || (!matches!(mode, 0 | 0o100000) && !(directory && mode == 0o040000)) {
            return Err(AppError::new("bak_zip", "Unsupported theme component ZIP entry type."));
        }
        paths.add(&path, directory)?;
        let declared = entry.size();
        if directory && declared != 0 { return Err(zip_error()); }
        let allowed = budget.remaining();
        if declared > allowed { return Err(tar::limit()); }
        let mut data = Vec::new();
        entry.take(allowed + 1).read_to_end(&mut data).map_err(|_| zip_error())?;
        budget.add_bytes(data.len() as u64)?;
        if data.len() as u64 != declared { return Err(zip_error()); }
        if !directory {
            out.push((path, Blob::new(data, Compression::Stored)));
        }
    }
    Ok(out)
}

impl Backup {
    pub fn parse(bytes: &[u8], mut limits: Limits) -> AppResult<Self> {
        limits.max_entries = limits.max_entries.min(MAX_ENTRIES);
        limits.max_entry_bytes = limits.max_entry_bytes.min(MAX_ASSET_BYTES);
        limits.max_total_bytes = limits.max_total_bytes.min(MAX_DECODED_BYTES);
        if bytes.len() as u64 > limits.max_total_bytes.min(MAX_BACKUP_BYTES) { return Err(tar::limit()); }
        let header = header(bytes)?;
        let inventory = tar::inventory(bytes, header.payload_offset, limits)?;
        Self::from_inventory(bytes, None, header, inventory, limits, [0; 3])
    }

    pub fn open(path: &Path) -> AppResult<Self> {
        let started = Instant::now();
        let source = source::Source::open(path)?;
        let peek = source.read_range(0..source.len().min(MAX_HEADER as u64), MAX_HEADER as u64)?;
        let header = header(&peek)?;
        let header_ms = started.elapsed().as_millis() as u64;
        let started = Instant::now();
        let limits = Limits { max_entries: MAX_ENTRIES, max_entry_bytes: MAX_ASSET_BYTES, max_total_bytes: MAX_DECODED_BYTES };
        let mut reader = source.range(0..source.len())?;
        let inventory = tar::index(&mut reader, source.len(), header.payload_offset, limits)?;
        let index_ms = started.elapsed().as_millis() as u64;
        let backup = Self::from_inventory(&peek, Some(lazy::LazyAssets::new(source)), header, inventory, limits, [header_ms, index_ms, 0])?;
        backup.check_source()?;
        Ok(backup)
    }

    fn from_inventory(bytes: &[u8], lazy: Option<lazy::LazyAssets>, header: Header, inventory: tar::Inventory, limits: Limits, mut timings: [u64; 3]) -> AppResult<Self> {
        let started = Instant::now();
        let tar::Inventory { entries, records, terminator } = inventory;
        let mut budget = Budget { entries: records.len(), bytes: bytes.len() as u64, limits };
        let mut metadata = BTreeMap::new();
        let mut content = HashMap::new();
        let mut previews: HashMap<String, Vec<(String, usize)>> = HashMap::new();
        for (index, entry) in entries.iter().enumerate().filter(|(_, e)| !e.directory) {
            let Some(relative) = entry.path.strip_prefix(ROOT) else { continue };
            if let Some(rest) = relative.strip_prefix("meta/") {
                if let Some(key) = theme_key(rest, ".mrm") {
                    metadata.insert(key, index);
                }
            } else if let Some(rest) = relative.strip_prefix("content/") {
                if let Some(key) = theme_key(rest, ".mrc") {
                    content.insert(key, index);
                }
            } else if let Some((id, path)) = relative.strip_prefix("preview/theme/").and_then(|s| s.split_once('/')) {
                if identifier(id) {
                    previews.entry(id.to_owned()).or_default().push((tar::safe_path(path)?, index));
                }
            }
        }
        let prefix = |index: usize, length: usize| -> AppResult<std::borrow::Cow<'_, [u8]>> {
            let mut range = entries[index].data.clone();
            range.end = range.start + range.len().min(length);
            match &lazy {
                Some(lazy) => Ok(lazy.source.read_range(lazy::as_range(&range), length as u64)?.into()),
                None => Ok(bytes[range].into()),
            }
        };
        let read_mrm = |index: usize| -> AppResult<Value> {
            let entry = &entries[index];
            if entry.data.len() > MAX_MRM_BYTES { return Err(tar::limit()); }
            let value: Value = serde_json::from_slice(&prefix(index, MAX_MRM_BYTES)?)
                .map_err(|_| metadata_error("Invalid theme MRM JSON."))?;
            if !value.is_object() { return Err(metadata_error("Expected an MRM JSON object.")); }
            Ok(value)
        };
        let mut themes = Vec::new();
        let mut referenced = HashSet::new();
        let mut owners = HashMap::<Key, usize>::new();
        if lazy.is_some() {
            let total = metadata.values().try_fold(0u64, |total, index| total.checked_add(entries[*index].data.len() as u64))
                .ok_or_else(tar::limit)?;
            if total > MAX_MRM_TOTAL { return Err(tar::limit()); }
        }
        for (key, index) in metadata.iter().filter(|(key, _)| key.0 == "theme") {
            let record = read_mrm(*index)?;
            let references = refs(&record)?;
            budget.add_entries(references.len())?;
            for id in &references { *owners.entry(id.clone()).or_default() += 1; }
            referenced.extend(references.iter().cloned());
            referenced.insert(key.clone());
            let mut images = Vec::new();
            for (path, index) in previews.remove(&key.1).unwrap_or_default() {
                let data = prefix(index, if lazy.is_some() { 4096 } else { entries[index].data.len() })?;
                let probe = probe_bytes(&data);
                if matches!(probe.format, Some("PNG" | "JPEG" | "WEBP" | "GIF" | "BMP" | "AVIF")) {
                    let blob = if let Some(lazy) = &lazy {
                        lazy.raw(&entries[index].data, probe)
                    } else {
                        budget.add_bytes(data.len() as u64)?;
                        Blob::new(data.into_owned(), Compression::Stored)
                    };
                    images.push((format!("preview/{path}"), blob));
                }
            }
            themes.push(Theme { info: ThemeInfo { title: title(&record), local_id: key.1.clone() }, root: key.clone(), references, previews: images });
        }
        if themes.is_empty() { return Err(metadata_error("No root theme metadata was found.")); }
        let mut modules = BTreeMap::new();
        if lazy.is_some() {
            referenced.extend(metadata.keys().cloned());
            referenced.extend(content.keys().cloned());
        }
        for key in referenced {
            let mrm_index = metadata.get(&key).copied();
            let mrc_index = content.get(&key).copied();
            let record = mrm_index.map(read_mrm).transpose()?;
            let original = if lazy.is_none() { mrc_index.map(|i| &bytes[entries[i].data.clone()]) } else { None };
            let magic = mrc_index.map(|i| prefix(i, 32)).transpose()?;
            let kind = content_kind(magic.as_deref());
            let expected_sha1 = record.as_ref().and_then(|r| r.get("hash")).and_then(Value::as_str).map(str::to_owned);
            let (size_matches, sha1_matches) = if key.0 != "theme" {
                match (record.as_ref(), mrc_index) {
                    (Some(record), Some(index)) => (
                        record.get("size").and_then(Value::as_u64).map(|expected| expected == entries[index].data.len() as u64),
                        original.and_then(|data| expected_sha1.as_ref().map(|expected| expected.eq_ignore_ascii_case(&sha1_smol::Sha1::from(data).digest().to_string()))),
                    ),
                    _ => (None, None),
                }
            } else { (None, None) };
            let mut children = Vec::new();
            if key.0 != "theme" {
                if let (Some(lazy), Some(i), Some(magic)) = (&lazy, mrc_index, magic.as_deref()) {
                    if let Some(name) = raw_name(kind) {
                        children.push((name.into(), lazy.raw(&entries[i].data, probe_bytes(magic))));
                    }
                } else if let Some(data) = original {
                    match kind {
                        ContentKind::Zip => children = unzip(data, &mut budget)?,
                        ContentKind::Jpeg | ContentKind::Png | ContentKind::Unknown => {
                            budget.add_bytes(data.len() as u64)?;
                            children.push((raw_name(kind).unwrap().into(), Blob::new(data.to_vec(), Compression::Stored)));
                        }
                        _ => {}
                    }
                }
            }
            let metadata = if let Some(index) = mrm_index {
                let range = &entries[index].data;
                let blob = if let Some(lazy) = &lazy {
                    lazy.raw(range, super::blob::Probe { looks_like_text: true, ..Default::default() })
                } else {
                    let data = &bytes[range.clone()];
                    budget.add_bytes(data.len() as u64)?;
                    Blob::new(data.to_vec(), Compression::Stored)
                };
                Some((index, blob))
            } else { None };
            let owners = owners.get(&key).copied().unwrap_or_default();
            modules.insert(key, Module { metadata, content: mrc_index, kind, size_matches, sha1_matches, expected_sha1, verified_sha1: OnceLock::new(), owners, children });
        }
        timings[2] = started.elapsed().as_millis() as u64;
        Ok(Self {
            bytes: if lazy.is_none() { bytes.to_vec() } else { Vec::new() },
            lazy,
            envelope: bytes[..header.payload_offset].to_vec(),
            records,
            terminator,
            entries,
            header,
            themes,
            modules,
            timings,
        })
    }

    pub fn view(&self) -> BackupView {
        let directories = self.entries.iter().filter(|entry| entry.directory).count();
        BackupView { header: self.header.clone(), archive_bytes: self.len(), regular_files: self.entries.len() - directories, directories, themes: self.themes.iter().map(|theme| theme.info.clone()).collect() }
    }

    pub fn title(&self, index: usize) -> &str { &self.themes[index].info.title }

    pub fn theme_id(&self, index: usize) -> &str { &self.themes[index].info.local_id }

    pub fn refresh_integrity(&self, views: &mut [ModuleView]) {
        for view in views {
            if let Some(module) = self.modules.get(&(view.resource_code.clone(), view.local_id.clone())) {
                view.sha1_matches = module.sha1_matches.or_else(|| module.verified_sha1.get().copied());
            }
        }
    }

    pub fn theme_files(&self, index: usize) -> AppResult<ThemeFiles> {
        self.check_source()?;
        let theme = self.themes.get(index).ok_or_else(|| AppError::not_found("Unknown backup theme."))?;
        let mut files: BTreeMap<_, _> = theme.previews.iter().cloned().collect();
        let root = &self.modules[&theme.root];
        let root_metadata = "metadata/theme.mrm".to_owned();
        if let Some((_, blob)) = &root.metadata { files.insert(root_metadata.clone(), blob.clone()); }
        let mut aliases = HashSet::from(["metadata".to_owned(), "preview".to_owned(), "theme".to_owned()]);
        let mut modules = Vec::new();
        let mut entries = files.len();
        let mut declared = files.values().map(|blob| blob.len() as u64).sum::<u64>();
        if entries > MAX_ENTRIES || declared > MAX_DECODED_BYTES { return Err(tar::limit()); }
        for (code, id) in &theme.references {
            let module = &self.modules[&(code.clone(), id.clone())];
            let base = crate::adb::theme_cache::module_alias(code);
            let mut alias = base.to_owned();
            let mut suffix = 2;
            while !aliases.insert(alias.to_lowercase()) {
                alias = format!("{base}-{suffix}");
                suffix += 1;
            }
            let mut paths = Vec::new();
            if let Some((_, blob)) = &module.metadata {
                let path = format!("metadata/{alias}.mrm");
                files.insert(path.clone(), blob.clone());
                paths.push(path);
                entries += 1;
                declared += blob.len() as u64;
            }
            let zip = match (&self.lazy, module.kind, module.content) {
                (Some(lazy), ContentKind::Zip, Some(entry)) => Some(lazy.zip(&self.entries[entry].data)?),
                _ => None,
            };
            let children = match &zip {
                Some(zip) => {
                    entries += zip.entries;
                    declared += zip.bytes;
                    &zip.children
                }
                None => {
                    entries += module.children.len();
                    declared += module.children.iter().map(|(_, blob)| blob.len() as u64).sum::<u64>();
                    &module.children
                }
            };
            if entries > MAX_ENTRIES || declared > MAX_DECODED_BYTES { return Err(tar::limit()); }
            for (name, blob) in children {
                let path = if matches!(module.kind, ContentKind::Zip) { join_nested(&alias, name) } else { format!("{alias}/{name}") };
                files.insert(path.clone(), blob.clone());
                paths.push(path);
            }
            modules.push(ModuleView {
                resource_code: code.clone(), local_id: id.clone(), kind: module.kind,
                metadata_path: module.metadata.as_ref().map(|(i, _)| self.entries[*i].path.clone()),
                content_path: module.content.map(|i| self.entries[i].path.clone()),
                size_matches: module.size_matches, sha1_matches: module.sha1_matches.or_else(|| module.verified_sha1.get().copied()),
                alias, files: paths, owners: module.owners, resources: children.len(),
            });
        }
        self.check_source()?;
        Ok(ThemeFiles { files, modules, previews: theme.previews.iter().map(|(p, _)| p.clone()).collect(), root_metadata, root_content: root.kind })
    }

    fn component_range(&self, theme: usize, component: usize) -> AppResult<Range<usize>> {
        let entry = self.themes.get(theme).and_then(|theme| theme.references.get(component))
            .and_then(|key| self.modules.get(key)).and_then(|module| module.content)
            .ok_or_else(|| AppError::not_found("This component has no original content file."))?;
        Ok(self.entries[entry].data.clone())
    }

    #[cfg(test)]
    fn component_bytes(&self, theme: usize, component: usize) -> AppResult<&[u8]> {
        Ok(&self.bytes[self.component_range(theme, component)?])
    }

    pub fn write_component(&self, theme: usize, component: usize, output: &mut impl std::io::Write) -> AppResult<()> {
        self.check_source()?;
        self.for_chunks(self.component_range(theme, component)?, |bytes| Ok(output.write_all(bytes)?))?;
        self.check_source()
    }

    pub fn len(&self) -> usize { self.lazy.as_ref().map_or(self.bytes.len(), |lazy| lazy.source.len() as usize) }

    pub fn is_empty(&self) -> bool { self.len() == 0 }

    pub fn header_ref(&self) -> &Header { &self.header }

    pub fn terminator_len(&self) -> usize { self.terminator.len() }

    pub(crate) fn module_summary(&self, code: &str, local_id: &str) -> Option<(ContentKind, usize, Option<String>, Option<String>)> {
        let module = self.modules.get(&(code.to_owned(), local_id.to_owned()))?;
        Some((
            module.kind,
            module.owners,
            module.content.map(|i| self.entries[i].path.clone()),
            module.expected_sha1.clone(),
        ))
    }

    pub(super) fn read_range_bytes(&self, range: Range<usize>, max: u64) -> AppResult<Vec<u8>> {
        if range.len() as u64 > max {
            return Err(tar::limit());
        }
        if let Some(lazy) = &self.lazy {
            lazy.source.read_range(lazy::as_range(&range), max)
        } else {
            Ok(self.bytes.get(range).ok_or_else(tar::limit)?.to_vec())
        }
    }

    pub(super) fn read_entry_bytes(&self, entry_index: usize, max: u64) -> AppResult<Vec<u8>> {
        self.read_range_bytes(self.entries[entry_index].data.clone(), max)
    }

    pub(crate) fn check_source(&self) -> AppResult<()> {
        self.lazy.as_ref().map_or(Ok(()), |lazy| lazy.source.check())
    }

    pub fn fingerprint(&self) -> AppResult<String> {
        use sha2::{Digest, Sha256};
        self.check_source()?;
        let mut digest = Sha256::new();
        self.for_chunks(0..self.len(), |buf| { digest.update(buf); Ok(()) })?;
        self.check_source()?;
        Ok(format!("{:x}", digest.finalize()))
    }

    fn for_chunks(&self, range: Range<usize>, mut visit: impl FnMut(&[u8]) -> AppResult<()>) -> AppResult<()> {
        if let Some(lazy) = &self.lazy {
            let mut input = lazy.source.range(lazy::as_range(&range))?;
            let mut chunk = [0; source::CHUNK];
            let mut remaining = range.len();
            while remaining > 0 {
                let n = remaining.min(chunk.len());
                input.read_exact(&mut chunk[..n])?;
                visit(&chunk[..n])?;
                remaining -= n;
            }
        } else {
            for chunk in self.bytes.get(range).ok_or_else(tar::limit)?.chunks(source::CHUNK) { visit(chunk)?; }
        }
        Ok(())
    }

    pub fn verify_components(&self, mut progress: impl FnMut(u64, u64) -> AppResult<()>) -> AppResult<IntegritySummary> {
        self.check_source()?;
        let candidates = self.modules.iter().filter(|(key, module)| key.0 != "theme" && (module.content.is_some() || module.metadata.is_some()));
        let total = candidates.clone().count() as u64;
        let mut summary = IntegritySummary::default();
        for (i, (_, module)) in candidates.enumerate() {
            progress(i as u64, total)?;
            let (Some(entry), Some(expected)) = (module.content, &module.expected_sha1) else {
                summary.unavailable += 1;
                continue;
            };
            if module.verified_sha1.get().is_none() && module.sha1_matches.is_none() {
                let mut sha1 = sha1_smol::Sha1::new();
                self.for_chunks(self.entries[entry].data.clone(), |bytes| {
                    progress(i as u64, total)?;
                    sha1.update(bytes);
                    Ok(())
                })?;
                self.check_source()?;
                let _ = module.verified_sha1.set(expected.eq_ignore_ascii_case(&sha1.digest().to_string()));
            }
            match (module.size_matches, module.sha1_matches.or_else(|| module.verified_sha1.get().copied())) {
                (Some(true), Some(true)) => summary.verified += 1,
                (Some(false), _) | (_, Some(false)) => summary.mismatched += 1,
                _ => summary.unavailable += 1,
            }
        }
        progress(total, total)?;
        self.check_source()?;
        Ok(summary)
    }
}

#[derive(Default, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegritySummary {
    pub verified: usize,
    pub mismatched: usize,
    pub unavailable: usize,
}

/// Offline diagnostic for the built application. The report contains counts and
/// structured error codes, never source names, paths, metadata or asset bytes.
pub fn inspect_file(path: &Path, output: &Path) -> AppResult<bool> {
    use std::io::Write;
    let result: AppResult<Value> = (|| {
        let backup = Backup::open(path)?;
        let time = Instant::now();
        let integrity = backup.verify_components(|_, _| Ok(()))?;
        let integrity_ms = time.elapsed().as_millis() as u64;
        let view = backup.view();
        let mut themes = Vec::new();
        let started = Instant::now();
        for index in 0..view.themes.len() {
            let selected = Instant::now();
            let theme = backup.theme_files(index)?;
            let modules = &theme.modules;
            themes.push(serde_json::json!({
                "components": modules.len(),
                "zipModules": modules.iter().filter(|m| matches!(m.kind, ContentKind::Zip)).count(),
                "jpegModules": modules.iter().filter(|m| matches!(m.kind, ContentKind::Jpeg)).count(),
                "nestedFiles": modules.iter().filter(|m| matches!(m.kind, ContentKind::Zip)).map(|m| m.files.iter().filter(|p| p.contains("!/")).count()).sum::<usize>(),
                "verifiedComponents": modules.iter().filter(|m| m.size_matches == Some(true) && m.sha1_matches == Some(true)).count(),
                "previews": theme.previews.len(),
                "rootContent": theme.root_content,
                "projectionMs": selected.elapsed().as_millis() as u64,
            }));
        }
        Ok(serde_json::json!({
            "ok": true, "archiveBytes": view.archive_bytes, "payloadOffset": view.header.payload_offset,
            "regularFiles": view.regular_files, "directories": view.directories, "themes": themes,
            "tarRecords": backup.records.len(), "integrity": integrity,
            "sharedComponents": backup.modules.values().filter(|module| module.owners > 1).count(),
            "headerMs": backup.timings[0], "tarMs": backup.timings[1], "graphMs": backup.timings[2],
            "integrityMs": integrity_ms, "allProjectionsMs": started.elapsed().as_millis() as u64,
        }))
    })();
    let (ok, report) = match result {
        Ok(report) => (true, report),
        Err(error) => (false, serde_json::json!({ "ok": false, "code": error.code })),
    };
    let data = serde_json::to_vec_pretty(&report).map_err(|_| AppError::invalid("Could not encode diagnostic report."))?;
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(output)?;
    file.write_all(&data)?;
    Ok(ok)
}
