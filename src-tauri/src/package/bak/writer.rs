//! Unmodified backup export. Every source byte stays local.

use super::Backup;
use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

pub(super) const COMPANION_NAME: &str = "descript.xml";
const MAX_COMPANION_BYTES: u64 = 1024 * 1024;
static NEXT_STAGE: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Default)]
pub enum Companion {
    #[default]
    Missing,
    Unavailable,
    Available(Arc<[u8]>),
}

impl Companion {
    pub fn adjacent(source: &Path) -> Self {
        let path = source.with_file_name(COMPANION_NAME);
        match Self::read(&path) {
            Ok(bytes) => Self::Available(bytes.into()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Self::Missing,
            Err(_) => Self::Unavailable,
        }
    }

    fn read(path: &Path) -> std::io::Result<Vec<u8>> {
        let metadata = fs::symlink_metadata(path)?;
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            if metadata.file_attributes() & 0x400 != 0 {
                return Err(std::io::ErrorKind::InvalidData.into());
            }
        }
        if !metadata.is_file() || metadata.len() > MAX_COMPANION_BYTES {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        let mut bytes = Vec::new();
        File::open(path)?.take(MAX_COMPANION_BYTES + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_COMPANION_BYTES {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        Ok(bytes)
    }

    pub fn status(&self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Unavailable => "unavailable",
            Self::Available(_) => "available",
        }
    }

    pub fn bytes(&self) -> Option<&[u8]> {
        match self {
            Self::Available(bytes) => Some(bytes.as_ref()),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportMode {
    Original,
    Reconstruct,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportResult {
    pub mode: ExportMode,
    pub bytes: usize,
    pub tar_records: usize,
    pub companion_bytes: Option<usize>,
    pub companion_status: &'static str,
    pub duration_ms: u64,
    pub byte_identical: bool,
}

impl Backup {
    pub(super) fn write_unmodified(&self, mode: ExportMode, output: &mut impl Write) -> AppResult<()> {
        match mode {
            ExportMode::Original => self.for_chunks(0..self.len(), |data| Ok(output.write_all(data)?))?,
            ExportMode::Reconstruct => self.write_structure(output, |_, record, output| {
                self.write_original_record(record, output)
            })?,
        }
        Ok(())
    }

    pub(super) fn write_structure<W: Write>(
        &self, output: &mut W, mut write_record: impl FnMut(usize, &super::tar::Record, &mut W) -> AppResult<()>,
    ) -> AppResult<()> {
        output.write_all(&self.envelope)?;
        for (index, record) in self.records.iter().enumerate() {
            write_record(index, record, output)?;
        }
        self.for_chunks(self.terminator.clone(), |data| Ok(output.write_all(data)?))?;
        Ok(())
    }

    pub(super) fn write_original_record(&self, record: &super::tar::Record, output: &mut impl Write) -> AppResult<()> {
        output.write_all(&record.header)?;
        self.for_chunks(record.payload.start..record.padding.end, |data| Ok(output.write_all(data)?))?;
        Ok(())
    }

    pub fn export_unmodified(
        &self, name: &str, destination: &Path, mode: ExportMode, companion: &Companion, include_companion: bool,
    ) -> AppResult<ExportResult> {
        self.export_with_progress(name, destination, mode, companion, include_companion, |_, _, _| Ok(()))
    }

    pub fn export_with_progress(
        &self, name: &str, destination: &Path, mode: ExportMode, companion: &Companion, include_companion: bool,
        mut progress: impl FnMut(&'static str, u64, u64) -> AppResult<()>,
    ) -> AppResult<ExportResult> {
        let started = Instant::now();
        self.check_source()?;
        let name = single_name(name)?;
        let (parent, folder) = output_directory(destination)?;
        let companion_bytes = match (companion, include_companion) {
            (Companion::Available(bytes), true) => {
                if name.eq_ignore_ascii_case(COMPANION_NAME) {
                    return Err(AppError::conflict("The backup filename conflicts with descript.xml."));
                }
                Some(bytes.as_ref())
            }
            _ => None,
        };
        let total = self.len() as u64;
        let required = total.checked_add(companion_bytes.map_or(0, |data| data.len() as u64)).ok_or_else(super::tar::limit)?;
        if available_space(&parent)? < required {
            return Err(AppError::new("disk_space", "The destination volume has insufficient space for the backup."));
        }
        progress("write", 0, total)?;
        let stage = Stage::new(&parent, &name, companion_bytes.is_some().then_some(COMPANION_NAME))?;
        let staged_backup = stage.path.join(&name);
        write_synced(&staged_backup, |output| {
            let mut tracked = TrackedWriter { output, report: |bytes| progress("write", bytes, total), written: 0, failure: None };
            let result = self.write_unmodified(mode, &mut tracked);
            tracked.failure.map_or(result, Err)
        })?;
        let mut original_hash = Sha256::new();
        let mut read = 0u64;
        self.for_chunks(0..self.len(), |data| {
            progress("sourceHash", read, total)?;
            original_hash.update(data);
            read += data.len() as u64;
            Ok(())
        })?;
        self.check_source()?;
        verify_backup(&staged_backup, total, original_hash.finalize().as_slice(), |bytes| progress("verify", bytes, total))?;
        if let Some(bytes) = companion_bytes {
            let path = stage.path.join(COMPANION_NAME);
            write_synced(&path, |output| Ok(output.write_all(bytes)?))?;
            verify_exact(&path, bytes, "Companion XML")?;
        }
        // The verified files share one same-volume rename. A prior backup
        // directory (including the source directory) is never an export target.
        self.check_source()?;
        progress("verify", total, total)?;
        stage.publish(&folder)?;
        Ok(ExportResult {
            mode,
            bytes: self.len(),
            tar_records: self.records.len(),
            companion_bytes: companion_bytes.map(<[u8]>::len),
            companion_status: companion.status(),
            duration_ms: started.elapsed().as_millis() as u64,
            byte_identical: true,
        })
    }
}

pub(super) struct TrackedWriter<'a, W, F> {
    pub(super) output: &'a mut W,
    pub(super) report: F,
    pub(super) written: u64,
    pub(super) failure: Option<AppError>,
}

impl<W: Write, F: FnMut(u64) -> AppResult<()>> Write for TrackedWriter<'_, W, F> {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        if let Err(error) = (self.report)(self.written) {
            self.failure = Some(error);
            return Err(std::io::Error::other("Backup export interrupted"));
        }
        let written = self.output.write(buffer)?;
        self.written += written as u64;
        Ok(written)
    }

    fn flush(&mut self) -> std::io::Result<()> { self.output.flush() }
}

fn verify_backup(path: &Path, length: u64, expected: &[u8], mut progress: impl FnMut(u64) -> AppResult<()>) -> AppResult<()> {
    let mut file = File::open(path)?;
    let mismatch = || AppError::new("bak_verify", "The reconstructed backup differs from the source size or SHA-256.");
    if file.metadata()?.len() != length { return Err(mismatch()); }
    let mut chunk = [0; super::source::CHUNK];
    let mut hash = Sha256::new();
    let mut offset = 0;
    while offset < length {
        progress(offset)?;
        let count = (length - offset).min(chunk.len() as u64) as usize;
        file.read_exact(&mut chunk[..count])?;
        hash.update(&chunk[..count]);
        offset += count as u64;
    }
    if file.read(&mut chunk[..1])? != 0 || hash.finalize().as_slice() != expected { return Err(mismatch()); }
    Ok(())
}

#[cfg(windows)]
pub(super) fn available_space(path: &Path) -> std::io::Result<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if !wide.ends_with(&[b'\\' as u16]) { wide.push(b'\\' as u16); }
    wide.push(0);
    let mut bytes = 0;
    // The directory is NUL-terminated and bytes points to a writable u64.
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut bytes, std::ptr::null_mut(), std::ptr::null_mut()) };
    if ok == 0 { Err(std::io::Error::last_os_error()) } else { Ok(bytes) }
}

#[cfg(unix)]
pub(super) fn available_space(path: &Path) -> std::io::Result<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes())?;
    let mut info = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // statvfs initializes the supplied structure on success.
    if unsafe { libc::statvfs(path.as_ptr(), info.as_mut_ptr()) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    let info = unsafe { info.assume_init() };
    Ok((info.f_bavail as u64).saturating_mul(info.f_frsize as u64))
}

pub(super) fn single_name(name: &str) -> AppResult<String> {
    if name.contains('/') {
        return Err(AppError::invalid("Choose a single filename or folder name."));
    }
    super::tar::safe_path(name)
}

pub(crate) fn destination(parent: &Path, folder: &str) -> AppResult<PathBuf> {
    Ok(parent.join(single_name(folder)?))
}

fn require_absent(path: &Path) -> AppResult<()> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(AppError::io("Could not check the output folder", error)),
        Ok(_) => Err(AppError::conflict("Choose a new output folder. Existing files and folders are protected.")),
    }
}

pub(super) fn output_directory(destination: &Path) -> AppResult<(PathBuf, PathBuf)> {
    let invalid = || AppError::invalid("Choose an absolute path to a new backup folder.");
    if !destination.is_absolute() {
        return Err(invalid());
    }
    let folder = single_name(destination.file_name().and_then(|name| name.to_str()).ok_or_else(invalid)?)?;
    let parent = destination.parent().ok_or_else(invalid)?.canonicalize()?;
    if !parent.is_dir() {
        return Err(invalid());
    }
    let target = parent.join(folder);
    require_absent(&target)?;
    Ok((parent, target))
}

pub(super) struct Stage {
    pub(super) path: PathBuf,
    files: Vec<String>,
    published: bool,
}

impl Stage {
    pub(super) fn new(parent: &Path, name: &str, sidecar: Option<&'static str>) -> AppResult<Self> {
        loop {
            let sequence = NEXT_STAGE.fetch_add(1, Ordering::Relaxed);
            let path = parent.join(format!(".mts-bak-{}-{sequence}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => {
                    let mut files = vec![name.to_owned()];
                    if let Some(s) = sidecar {
                        files.push(s.to_owned());
                    }
                    return Ok(Self { path, files, published: false });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(AppError::io("Could not create a temporary backup folder", error)),
            }
        }
    }

    pub(super) fn add_file(&mut self, name: impl Into<String>) {
        self.files.push(name.into());
    }

    pub(super) fn publish(mut self, folder: &Path) -> AppResult<()> {
        require_absent(folder)?;
        fs::rename(&self.path, folder).map_err(|error| AppError::io("Could not publish the verified backup folder", error))?;
        self.published = true;
        Ok(())
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        if self.published { return; }
        for file in &self.files {
            let _ = fs::remove_file(self.path.join(file));
        }
        let _ = fs::remove_dir(&self.path);
    }
}

pub(super) fn write_synced(path: &Path, write: impl FnOnce(&mut BufWriter<File>) -> AppResult<()>) -> AppResult<()> {
    let file = OpenOptions::new().write(true).create_new(true).open(path)?;
    let mut output = BufWriter::new(file);
    write(&mut output)?;
    output.flush()?;
    output.get_ref().sync_all()?;
    Ok(())
}

pub(super) fn verify_exact(path: &Path, expected: &[u8], label: &str) -> AppResult<()> {
    let file = File::open(path)?;
    let length = file.metadata()?.len();
    if length != expected.len() as u64 {
        return Err(AppError::new("bak_verify", format!("{label} length mismatch. Expected {} bytes, wrote {length}.", expected.len())));
    }
    let mut input = BufReader::new(file);
    let mut offset = 0;
    loop {
        let bytes = input.fill_buf()?;
        if bytes.is_empty() { break; }
        let source = expected.get(offset..offset + bytes.len())
            .ok_or_else(|| AppError::new("bak_verify", format!("{label} changed length during verification.")))?;
        if let Some(index) = bytes.iter().zip(source).position(|(a, b)| a != b) {
            return Err(AppError::new("bak_verify", format!("{label} differs at byte {}.", offset + index)));
        }
        let count = bytes.len();
        offset += count;
        input.consume(count);
    }
    if offset != expected.len() {
        return Err(AppError::new("bak_verify", format!("{label} ended before byte {}.", expected.len())));
    }
    Ok(())
}

/// Offline verification path for the distributed Windows executable.
pub fn export_file(input: &Path, destination: &Path, output: &Path, mode: ExportMode) -> AppResult<bool> {
    let mut report = OpenOptions::new().write(true).create_new(true).open(output)?;
    let result = (|| {
        let backup = Backup::open(input)?;
        let name = input.file_name().and_then(|name| name.to_str())
            .ok_or_else(|| AppError::invalid("The original backup filename is not supported."))?;
        backup.export_unmodified(name, destination, mode, &Companion::adjacent(input), true)
    })();
    let (ok, json) = match result {
        Ok(export) => (true, serde_json::json!({ "ok": true, "export": export })),
        Err(error) if error.code == "bak_verify" => (false, serde_json::json!({ "ok": false, "code": error.code, "message": error.message })),
        Err(error) => (false, serde_json::json!({ "ok": false, "code": error.code })),
    };
    serde_json::to_writer_pretty(&mut report, &json).map_err(|_| AppError::invalid("Could not write the verification report."))?;
    Ok(ok)
}
