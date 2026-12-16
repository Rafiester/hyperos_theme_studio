//! Read-only backing file and independent, bounded cursors into it.
use super::tar;
use crate::error::{AppError, AppResult};
use crate::state::lock;
use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

pub(super) const CHUNK: usize = 128 * 1024;

#[derive(Debug)]
pub(super) struct Source {
    file: Mutex<File>,
    path: PathBuf,
    canonical: PathBuf,
    original: Metadata,
}

fn same_file(a: &Metadata, b: &Metadata) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if (a.dev(), a.ino(), a.ctime(), a.ctime_nsec()) != (b.dev(), b.ino(), b.ctime(), b.ctime_nsec()) {
            return false;
        }
    }
    a.is_file() && b.is_file() && a.len() == b.len() && a.modified().ok() == b.modified().ok()
        && a.created().ok() == b.created().ok()
}

impl Source {
    pub fn open(path: &Path) -> AppResult<Arc<Self>> {
        let path = std::path::absolute(path)?;
        let canonical = path.canonicalize()?;
        let mut options = OpenOptions::new();
        options.read(true);
        // Keep the original Windows file open and deny writes and replacement
        // while a project, asset read or export holds a reference to it.
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            options.share_mode(1); // FILE_SHARE_READ
        }
        if !path.metadata()?.is_file() {
            return Err(AppError::invalid("Choose a regular backup file."));
        }
        let file = options.open(&canonical)?;
        let original = file.metadata()?;
        if !original.is_file() || original.len() > super::MAX_FILE_BYTES {
            return Err(tar::limit());
        }
        let source = Arc::new(Self { file: Mutex::new(file), path, canonical, original });
        source.check()?;
        Ok(source)
    }

    pub fn len(&self) -> u64 { self.original.len() }

    pub fn check(&self) -> AppResult<()> {
        let valid = lock(&self.file).metadata().ok().is_some_and(|m| same_file(&self.original, &m))
            && self.path.canonicalize().ok().as_ref() == Some(&self.canonical)
            && self.path.metadata().ok().is_some_and(|m| same_file(&self.original, &m));
        if !valid {
            return Err(AppError::new("bak_stale", "The backup changed on disk. Reopen it to rebuild the index."));
        }
        Ok(())
    }

    pub fn read_at(&self, offset: u64, output: &mut [u8]) -> io::Result<usize> {
        let mut file = lock(&self.file);
        if file.stream_position()? != offset {
            file.seek(SeekFrom::Start(offset))?;
        }
        file.read(output)
    }

    pub fn range(self: &Arc<Self>, range: Range<u64>) -> AppResult<RangeReader> {
        if range.start > range.end || range.end > self.len() {
            return Err(AppError::new("bak_tar", "Backup payload is outside the source file."));
        }
        Ok(RangeReader { source: self.clone(), position: 0, start: range.start, length: range.end - range.start })
    }

    pub fn read_range(self: &Arc<Self>, range: Range<u64>, max: u64) -> AppResult<Vec<u8>> {
        let mut reader = self.range(range)?;
        if reader.length > max { return Err(tar::limit()); }
        let mut data = vec![0; usize::try_from(reader.length).map_err(|_| tar::limit())?];
        reader.read_exact(&mut data)?;
        Ok(data)
    }
}

#[derive(Clone, Debug)]
pub(super) struct RangeReader {
    source: Arc<Source>,
    position: u64,
    start: u64,
    length: u64,
}

impl Read for RangeReader {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        let count = (output.len() as u64).min(self.length.saturating_sub(self.position)) as usize;
        if count == 0 { return Ok(0); }
        let read = self.source.read_at(self.start + self.position, &mut output[..count])?;
        self.position += read as u64;
        Ok(read)
    }
}

impl Seek for RangeReader {
    fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
        self.position = match position {
            SeekFrom::Start(offset) => Some(offset),
            SeekFrom::End(offset) => self.length.checked_add_signed(offset),
            SeekFrom::Current(offset) => self.position.checked_add_signed(offset),
        }.ok_or_else(|| io::Error::from(io::ErrorKind::InvalidInput))?;
        Ok(self.position)
    }
}
