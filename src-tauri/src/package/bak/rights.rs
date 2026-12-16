//! Read-only inspection of Xiaomi Theme Manager ODRL `.mra` rights files
//! inside a BAK archive.
//!
//! This module NEVER modifies, strips, or fabricates `.mra` signatures or
//! entitlements. It exists strictly to report whether a component's original
//! MRC SHA-1 is bound in a local signed rights record so users and diagnostics
//! receive accurate compatibility explanations.

use super::{Backup, ROOT};
use crate::error::AppResult;
use serde::Serialize;

const MAX_MRA_BYTES: u64 = 64 * 1024;
const MAX_MRA_FILES: usize = 1024;

/// Resource codes exempt from Theme Manager's `DrmManager.isLegal` check on
/// observed Global HyperOS 3 builds (matching `adb::theme_install::LICENSE_FREE_PARTS`).
pub const LICENSE_FREE_CODES: [&str; 7] = [
    "audioeffect",
    "wallpaper",
    "lockscreen",
    "ringtone",
    "alarm",
    "notification",
    "bootaudio",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RightsBindingKind {
    /// Component code is in the observed license-free set (e.g. wallpaper, lockscreen).
    LicenseFree,
    /// Original component MRC SHA-1 appears in one or more local ODRL `.mra` rights files.
    SignedRightsBound,
    /// Component is not in the license-free set and its SHA-1 was not found in local `.mra` files.
    UnboundLocally,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RightsBindingInfo {
    pub kind: RightsBindingKind,
    pub license_free_code: bool,
    pub scanned_rights_files: usize,
    pub matching_rights_files: usize,
    pub has_encrypted_key: bool,
    pub blocks_modified_apply_on_stock_rom: bool,
    pub summary: String,
}

pub fn is_license_free_code(resource_code: &str) -> bool {
    LICENSE_FREE_CODES.contains(&resource_code)
}

/// Inspect local `rights/theme/*.mra` entries inside `backup` read-only to
/// determine whether `original_mrc_sha1` is listed in a signed ODRL rights file.
pub fn inspect_component_binding(
    backup: &Backup,
    resource_code: &str,
    original_mrc_sha1: Option<&str>,
) -> AppResult<RightsBindingInfo> {
    let license_free = is_license_free_code(resource_code);
    let prefix = format!("{ROOT}rights/");
    let needle = original_mrc_sha1
        .filter(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_ascii_lowercase);

    let mut scanned = 0usize;
    let mut matching = 0usize;
    let mut has_encrypted_key = false;

    for (index, entry) in backup.entries.iter().enumerate() {
        if entry.directory || !entry.path.starts_with(&prefix) || !entry.path.ends_with(".mra") {
            continue;
        }
        if scanned >= MAX_MRA_FILES {
            break;
        }
        scanned += 1;
        if entry.data.len() as u64 > MAX_MRA_BYTES {
            continue;
        }
        let Ok(bytes) = backup.read_entry_bytes(index, MAX_MRA_BYTES) else {
            continue;
        };
        let Ok(text) = std::str::from_utf8(&bytes) else {
            continue;
        };
        if !text.contains("<o-ex:rights") {
            continue;
        }
        if let Some(ref sha1_hex) = needle {
            if contains_sha1_in_uid(text, sha1_hex) {
                matching += 1;
                if text.contains("xenc:EncryptedKey") || text.contains("o-ex:digest") {
                    has_encrypted_key = true;
                }
            }
        }
    }

    if license_free {
        return Ok(RightsBindingInfo {
            kind: RightsBindingKind::LicenseFree,
            license_free_code: true,
            scanned_rights_files: scanned,
            matching_rights_files: matching,
            has_encrypted_key,
            blocks_modified_apply_on_stock_rom: false,
            summary: format!(
                "Component '{resource_code}' is in the observed license-free category (exempt from local .mra DRM checks)."
            ),
        });
    }

    if matching > 0 {
        return Ok(RightsBindingInfo {
            kind: RightsBindingKind::SignedRightsBound,
            license_free_code: false,
            scanned_rights_files: scanned,
            matching_rights_files: matching,
            has_encrypted_key,
            blocks_modified_apply_on_stock_rom: true,
            summary: format!(
                "Component '{resource_code}' original SHA-1 is bound in {matching} signed ODRL .mra rights file(s). Changing its bytes invalidates local .mra matching and triggers online Theme Manager verification (e.g. error: check|exceed times) on stock HyperOS 3 builds."
            ),
        });
    }

    Ok(RightsBindingInfo {
        kind: RightsBindingKind::UnboundLocally,
        license_free_code: false,
        scanned_rights_files: scanned,
        matching_rights_files: 0,
        has_encrypted_key: false,
        blocks_modified_apply_on_stock_rom: true,
        summary: format!(
            "Component '{resource_code}' is not in the license-free category and no matching local .mra rights file was found (scanned {scanned}). Stock HyperOS 3 Theme Manager requires a valid Xiaomi-signed .mra matching the component SHA-1 to apply."
        ),
    })
}

fn contains_sha1_in_uid(xml: &str, sha1_lower: &str) -> bool {
    let mut rest = xml;
    while let Some(start) = rest.find("<o-dd:uid>") {
        let after = &rest[start + "<o-dd:uid>".len()..];
        let Some(end) = after.find("</o-dd:uid>") else {
            break;
        };
        let body = &after[..end];
        if body.to_ascii_lowercase().contains(sha1_lower) {
            return true;
        }
        rest = &after[end + "</o-dd:uid>".len()..];
    }
    false
}
