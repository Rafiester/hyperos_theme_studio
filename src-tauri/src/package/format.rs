use super::blob::is_zip_magic;
use crate::error::{AppError, AppResult};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PackageFormat {
    Mtz,
    Zip,
    Bak,
}

pub fn detect(data: &[u8], name: &str) -> AppResult<PackageFormat> {
    if data.starts_with(b"MIUI BACKUP") || data.starts_with(b"ANDROID BACKUP") {
        return Ok(PackageFormat::Bak);
    }
    if is_zip_magic(data) {
        // MTZ and ordinary ZIP share their magic. The extension only names the ZIP dialect.
        return Ok(if super::paths::extension(name) == "zip" { PackageFormat::Zip } else { PackageFormat::Mtz });
    }
    if super::paths::extension(name) == "bak" {
        return Err(AppError::new("bak_header", "Unrecognized backup header."));
    }
    Err(AppError::new("archive", "This file is not a ZIP-based theme package or a supported Xiaomi backup."))
}
