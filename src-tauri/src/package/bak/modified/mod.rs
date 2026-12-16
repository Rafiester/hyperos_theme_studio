//! Narrowly scoped, file-backed single-PNG modified BAK writer.
//!
//! Production export remains disabled until controlled HyperOS device restore
//! validation resolves runtime root-MRM and `.mra` rights enforcement.
mod metadata;
mod mrc;
#[cfg(test)]
mod tests;

use super::descriptor::{self, DescriptorInfo};
use super::rights::{self, RightsBindingInfo};
use super::writer::{
    available_space, output_directory, single_name, verify_exact, write_synced, Companion, Stage,
    TrackedWriter, COMPANION_NAME,
};
use super::{source, tar, Backup, ContentKind, MAX_ASSET_BYTES, MAX_FILE_BYTES, MAX_MRM_BYTES, ROOT};
pub use mrc::ZipDiffSummary;
use crate::error::{AppError, AppResult};
use crate::package::{ninepatch::inspect_experimental_png, paths};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Write;
use std::ops::Range;
use std::path::Path;
use std::time::Instant;

pub const MANIFEST_NAME: &str = "change-manifest.json";
pub const ADJUSTED_COMPANION_NAME: &str = "descript.adjusted-size.xml";
pub const MODIFIED_EXPORT_GATE_REASON: &str =
    "Modified BAK export is disabled in production builds. Physical HyperOS 3 testing confirmed Theme Manager rights validation rejected a modified icons component (DRM_ERROR_ASSET_NOT_MATCH / error: check|exceed times).";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportAuthorization {
    /// Production application path: unconditionally rejected.
    DisabledInProduction,
    /// Isolated development/test harness path only.
    #[cfg(any(test, feature = "experimental-bak-harness"))]
    ExperimentalHarness,
}

#[derive(Debug, Clone)]
pub struct ModifiedSelection<'a> {
    pub theme_local_id: &'a str,
    pub resource_code: &'a str,
    pub local_id: &'a str,
    pub archive_path: &'a str,
    pub entry_path: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInfo {
    pub width: u32,
    pub height: u32,
    pub alpha: Alpha,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Alpha {
    Opaque,
    Binary,
    Partial,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentIntegrity {
    pub bytes: usize,
    pub sha1: String,
}

impl ComponentIntegrity {
    fn from_bytes(bytes: &[u8]) -> Self {
        Self {
            bytes: bytes.len(),
            sha1: sha1(bytes),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeManifest {
    pub scope: &'static str,
    pub theme_local_id: String,
    pub resource_code: String,
    pub local_id: String,
    pub archive_path: String,
    pub metadata_path: String,
    pub resource_path: String,
    pub source_sha256: String,
    pub output_sha256: String,
    pub source_bytes: u64,
    pub output_bytes: u64,
    pub original_image: ImageInfo,
    pub replacement_image: ImageInfo,
    pub original_mrc: ComponentIntegrity,
    pub rebuilt_mrc: ComponentIntegrity,
    pub zip_diff: ZipDiffSummary,
    pub rights_binding: RightsBindingInfo,
    pub changed_tar_entries: [String; 2],
    pub total_tar_records: usize,
    pub unchanged_tar_records: usize,
    pub unchanged_entries_verified: bool,
    pub root_metadata_preserved: bool,
    pub rights_records_verified: usize,
    pub rights_records_preserved: bool,
    pub source_integrity_verified: bool,
    pub companion: Option<DescriptorInfo>,
    pub adjusted_companion_written: bool,
    pub warnings: [&'static str; 3],
    pub validation: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModifiedExportResult {
    pub backup_filename: String,
    pub bytes: u64,
    pub duration_ms: u64,
    pub manifest: ChangeManifest,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfflineVerificationReport {
    pub ok: bool,
    pub source_sha256: String,
    pub output_sha256: String,
    pub source_bytes: u64,
    pub output_bytes: u64,
    pub total_tar_records: usize,
    pub changed_tar_records: usize,
    pub unchanged_tar_records: usize,
    pub root_metadata_preserved: bool,
    pub rights_records_verified: usize,
    pub rights_records_preserved: bool,
    pub target_component_verified: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoopZipDiagnostic {
    pub scope: &'static str,
    pub theme_local_id: String,
    pub resource_code: String,
    pub local_id: String,
    pub archive_path: String,
    pub resource_path: String,
    pub original_png_bytes: usize,
    pub original_png_sha1: String,
    pub original_image: ImageInfo,
    pub zip_diff: ZipDiffSummary,
    pub mrc_sha1_changed: bool,
    pub rights_binding: RightsBindingInfo,
    pub source_bytes: u64,
    pub output_bytes: u64,
    pub source_sha256: String,
    pub output_sha256: Option<String>,
    pub tar_byte_identical: bool,
    pub wrote_output: bool,
}

pub fn inspect_png_asset(bytes: &[u8]) -> AppResult<ImageInfo> {
    let (width, height, rgba) = inspect_experimental_png(bytes)?;
    let mut alpha = Alpha::Opaque;
    for pixel in rgba.chunks_exact(4) {
        match pixel[3] {
            255 => {}
            0 => alpha = Alpha::Binary,
            _ => {
                alpha = Alpha::Partial;
                break;
            }
        }
    }
    Ok(ImageInfo { width, height, alpha })
}

pub fn validate_png_pair(entry_path: &str, original: &[u8], replacement: &[u8]) -> AppResult<(ImageInfo, ImageInfo)> {
    if tar::safe_path(entry_path)? != entry_path || paths::extension(entry_path) != "png" {
        return Err(AppError::invalid("Choose the original path of an ordinary PNG."));
    }
    if entry_path.to_ascii_lowercase().ends_with(".9.png") {
        return Err(AppError::new("bak_ninepatch", "Nine-patch assets are outside the single-PNG scope."));
    }
    let original_image = inspect_png_asset(original)?;
    let replacement_image = inspect_png_asset(replacement)?;
    if (original_image.width, original_image.height) != (replacement_image.width, replacement_image.height) {
        return Err(AppError::new("bak_dimensions", "The replacement PNG must have matching dimensions."));
    }
    if original_image.alpha != replacement_image.alpha {
        return Err(AppError::new("bak_transparency", "The replacement PNG must have the same transparency class."));
    }
    if original == replacement {
        return Err(AppError::invalid("The replacement PNG is identical to the original."));
    }
    Ok((original_image, replacement_image))
}

struct ResolvedTarget {
    key: (String, String),
    mrc_entry: usize,
    mrm_entry: usize,
    mrc_record: usize,
    mrm_record: usize,
}

fn resolve_target(source: &Backup, selection: &ModifiedSelection<'_>) -> AppResult<ResolvedTarget> {
    let matching_themes: Vec<_> = source
        .themes
        .iter()
        .filter(|theme| theme.info.local_id == selection.theme_local_id)
        .collect();
    if matching_themes.is_empty() {
        return Err(AppError::not_found("Unknown backup theme identifier."));
    }
    if matching_themes.len() > 1 {
        return Err(AppError::new("bak_ambiguous_identity", "Ambiguous backup theme identifier."));
    }
    let theme = matching_themes[0];
    let key = (selection.resource_code.to_owned(), selection.local_id.to_owned());
    if selection.resource_code == "theme" || !theme.references.contains(&key) {
        return Err(AppError::not_found("The selected theme has no such component."));
    }
    let owner_count = source
        .themes
        .iter()
        .filter(|candidate| candidate.references.contains(&key))
        .count();
    if owner_count != 1 {
        return Err(AppError::new("bak_shared_component", "The selected component is shared between themes."));
    }
    let module = source
        .modules
        .get(&key)
        .ok_or_else(|| AppError::not_found("The selected component was not found."))?;
    if !matches!(module.kind, ContentKind::Zip) {
        return Err(AppError::invalid("The selected component is not a ZIP-based MRC."));
    }
    let (Some(mrc_entry), Some((mrm_entry, _))) = (module.content, &module.metadata) else {
        return Err(integrity_error());
    };
    let mrm_entry = *mrm_entry;
    if source.entries[mrc_entry].path != selection.archive_path {
        return Err(AppError::new(
            "bak_ambiguous_identity",
            "The selected component archive path does not match the resolved backup entry.",
        ));
    }
    if module.size_matches != Some(true) {
        return Err(integrity_error());
    }
    if module.sha1_matches == Some(false) {
        return Err(integrity_error());
    }
    let mrc_record = replaceable_record(source, mrc_entry)?;
    let mrm_record = replaceable_record(source, mrm_entry)?;
    Ok(ResolvedTarget {
        key,
        mrc_entry,
        mrm_entry,
        mrc_record,
        mrm_record,
    })
}

/// Check whether a TAR entry can be patched cleanly without PAX metadata.
pub(crate) fn is_replaceable_tar_path(source: &Backup, path: &str) -> bool {
    let Some(entry_index) = source.entries.iter().position(|e| e.path == path && !e.directory) else {
        return false;
    };
    replaceable_record(source, entry_index).is_ok()
}

#[allow(unreachable_code, clippy::too_many_arguments)]
pub fn export_single_png(
    source: &Backup,
    source_name: &str,
    expected_source_sha256: &str,
    selection: &ModifiedSelection<'_>,
    replacement_png: &[u8],
    destination: &Path,
    companion: &Companion,
    include_adjusted_companion_variant: bool,
    authorization: ExportAuthorization,
    mut progress: impl FnMut(&'static str, u64, u64) -> AppResult<()>,
) -> AppResult<ModifiedExportResult> {
    match authorization {
        ExportAuthorization::DisabledInProduction => {
            return Err(AppError::new("bak_modified_export_disabled", MODIFIED_EXPORT_GATE_REASON));
        }
        #[cfg(any(test, feature = "experimental-bak-harness"))]
        ExportAuthorization::ExperimentalHarness => {}
    }

    let started = Instant::now();
    source.check_source()?;
    let backup_filename = single_name(source_name)?;
    if backup_filename.eq_ignore_ascii_case(COMPANION_NAME)
        || backup_filename.eq_ignore_ascii_case(MANIFEST_NAME)
        || backup_filename.eq_ignore_ascii_case(ADJUSTED_COMPANION_NAME)
    {
        return Err(AppError::conflict("The backup filename conflicts with a reserved output file."));
    }

    // 1. Explicit source SHA-256 verification before any output work.
    let source_bytes = source.len() as u64;
    progress("sourceHash", 0, source_bytes)?;
    let actual_source_sha256 = hash_backup_with_progress(source, |done| progress("sourceHash", done, source_bytes))?;
    if !actual_source_sha256.eq_ignore_ascii_case(expected_source_sha256.trim()) {
        return Err(AppError::new(
            "bak_source_hash_mismatch",
            "The source backup SHA-256 does not match the expected digest.",
        ));
    }
    source.check_source()?;

    // 2. Resolve and validate target component + PNG pair (bounded to the single component).
    let target = resolve_target(source, selection)?;
    let original_mrc_bytes = source.read_entry_bytes(target.mrc_entry, MAX_ASSET_BYTES)?;
    let original_mrm_bytes = source.read_entry_bytes(target.mrm_entry, MAX_MRM_BYTES as u64)?;
    let original_mrc = ComponentIntegrity::from_bytes(&original_mrc_bytes);
    let rights_binding = rights::inspect_component_binding(source, &target.key.0, Some(&original_mrc.sha1))?;

    let original_png_bytes = mrc::extract_entry(&original_mrc_bytes, selection.entry_path)?;
    let (original_image, replacement_image) =
        validate_png_pair(selection.entry_path, &original_png_bytes, replacement_png)?;

    // 3. Rebuild only the single target component MRC ZIP and patch only size/hash in its MRM JSON.
    let (rebuilt_mrc_bytes, zip_diff) =
        mrc::rebuild_with_summary(&original_mrc_bytes, selection.entry_path, replacement_png)?;
    let rebuilt_mrc = ComponentIntegrity::from_bytes(&rebuilt_mrc_bytes);
    let updated_mrm_bytes = metadata::replace_integrity(
        &original_mrm_bytes,
        original_mrc.bytes,
        &original_mrc.sha1,
        rebuilt_mrc.bytes,
        &rebuilt_mrc.sha1,
    )?;

    let patches = [
        (target.mrc_record, rebuilt_mrc_bytes.as_slice()),
        (target.mrm_record, updated_mrm_bytes.as_slice()),
    ];
    let output_bytes = expected_output_length(source, &patches)?;

    // 4. Inspect companion descriptor read-only and prepare optional adjusted variant when schema allows.
    let companion_bytes = companion.bytes();
    let companion_info = match companion_bytes {
        Some(bytes) => Some(descriptor::inspect(
            bytes,
            source_bytes,
            source.header.payload_offset,
            source.terminator.len(),
        )?),
        None => None,
    };
    let adjusted_companion = if include_adjusted_companion_variant {
        match (companion_bytes, &companion_info) {
            (Some(bytes), Some(info)) if info.size_adjustment_supported => Some(
                descriptor::adjust_archive_size(
                    bytes,
                    source_bytes,
                    source.header.payload_offset,
                    source.terminator.len(),
                    output_bytes,
                )?,
            ),
            _ => None,
        }
    } else {
        None
    };

    // 5. Check destination absence, disk space, and stage atomically.
    let (parent, folder) = output_directory(destination)?;
    let required = output_bytes
        .saturating_add(companion_bytes.map_or(0, |b| b.len() as u64))
        .saturating_add(adjusted_companion.as_ref().map_or(0, |b| b.len() as u64))
        .saturating_add(64 * 1024);
    if available_space(&parent)? < required {
        return Err(AppError::new(
            "disk_space",
            "The destination volume has insufficient space for the modified backup.",
        ));
    }

    let mut stage = Stage::new(&parent, &backup_filename, Some(MANIFEST_NAME))?;
    if companion_bytes.is_some() {
        stage.add_file(COMPANION_NAME);
    }
    if adjusted_companion.is_some() {
        stage.add_file(ADJUSTED_COMPANION_NAME);
    }

    // 6. Stream modified archive to staged output file with progress and cancellation support.
    let staged_backup = stage.path.join(&backup_filename);
    progress("write", 0, output_bytes)?;
    write_synced(&staged_backup, |output| {
        let mut tracked = TrackedWriter {
            output,
            report: |written| progress("write", written, output_bytes),
            written: 0,
            failure: None,
        };
        let result = write_patched_structure(source, &patches, &mut tracked);
        tracked.failure.map_or(result, Err)
    })?;

    // 7. Independently reopen staged output and verify every TAR record, ZIP CRC, MRM, root, and rights record.
    progress("verify", 0, output_bytes)?;
    let reopened = Backup::open(&staged_backup)?;
    let verify_stats = verify_staged_output(
        source,
        &reopened,
        &patches,
        &target,
        selection.entry_path,
        replacement_png,
        &rebuilt_mrc,
        |done| progress("verify", done, output_bytes),
    )?;
    if reopened.len() as u64 != output_bytes {
        return Err(verification_error());
    }
    let output_sha256 = reopened.fingerprint()?;
    // Explicitly verify source was untouched throughout the entire operation.
    source.check_source()?;
    let post_source_sha256 = source.fingerprint()?;
    if post_source_sha256 != actual_source_sha256 {
        return Err(AppError::new(
            "bak_source_mutated",
            "The source backup digest changed during export.",
        ));
    }

    // 8. Write verified companion XML(s) and change manifest.
    if let Some(bytes) = companion_bytes {
        let path = stage.path.join(COMPANION_NAME);
        write_synced(&path, |out| Ok(out.write_all(bytes)?))?;
        verify_exact(&path, bytes, "Companion XML")?;
    }
    if let Some(bytes) = &adjusted_companion {
        let path = stage.path.join(ADJUSTED_COMPANION_NAME);
        write_synced(&path, |out| Ok(out.write_all(bytes)?))?;
        verify_exact(&path, bytes, "Adjusted companion XML")?;
    }

    let manifest = ChangeManifest {
        scope: "single ordinary PNG in unique unshared ZIP component",
        theme_local_id: selection.theme_local_id.to_owned(),
        resource_code: target.key.0,
        local_id: target.key.1,
        archive_path: source.entries[target.mrc_entry].path.clone(),
        metadata_path: source.entries[target.mrm_entry].path.clone(),
        resource_path: selection.entry_path.to_owned(),
        source_sha256: actual_source_sha256,
        output_sha256,
        source_bytes,
        output_bytes,
        original_image,
        replacement_image,
        original_mrc,
        rebuilt_mrc,
        zip_diff,
        rights_binding,
        changed_tar_entries: [
            source.entries[target.mrc_entry].path.clone(),
            source.entries[target.mrm_entry].path.clone(),
        ],
        total_tar_records: source.records.len(),
        unchanged_tar_records: source.records.len() - 2,
        unchanged_entries_verified: true,
        root_metadata_preserved: verify_stats.root_metadata_preserved,
        rights_records_verified: verify_stats.rights_records_verified,
        rights_records_preserved: verify_stats.rights_records_preserved,
        source_integrity_verified: true,
        companion: companion_info,
        adjusted_companion_written: adjusted_companion.is_some(),
        warnings: [
            "Root theme hash and size runtime enforcement is unverified on-device.",
            "Signed .mra rights bind original component SHA-1 hashes on stock HyperOS 3 builds.",
            "Device restore/apply compatibility is unverified until controlled testing passes.",
        ],
        validation: "reopened and verified",
    };

    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|_| AppError::invalid("Could not encode the change manifest."))?;
    let manifest_path = stage.path.join(MANIFEST_NAME);
    write_synced(&manifest_path, |out| Ok(out.write_all(&manifest_bytes)?))?;
    verify_exact(&manifest_path, &manifest_bytes, "Change manifest")?;

    drop(reopened);
    progress("verify", output_bytes, output_bytes)?;
    stage.publish(&folder)?;

    Ok(ModifiedExportResult {
        backup_filename,
        bytes: output_bytes,
        duration_ms: started.elapsed().as_millis() as u64,
        manifest,
    })
}

/// Development-only no-op diagnostic that runs the exact surgical ZIP rebuild
/// pipeline using the ORIGINAL PNG bytes extracted from the component. Does NOT
/// weaken production validation (`validate_png_pair` still rejects identical PNGs).
#[cfg(any(test, feature = "experimental-bak-harness"))]
pub fn diagnostic_noop_zip(
    source: &Backup,
    source_name: &str,
    selection: &ModifiedSelection<'_>,
    destination: Option<&Path>,
    companion: &Companion,
) -> AppResult<NoopZipDiagnostic> {
    source.check_source()?;
    let source_bytes = source.len() as u64;
    let source_sha256 = source.fingerprint()?;
    let target = resolve_target(source, selection)?;
    let original_mrc_bytes = source.read_entry_bytes(target.mrc_entry, MAX_ASSET_BYTES)?;
    let original_mrm_bytes = source.read_entry_bytes(target.mrm_entry, MAX_MRM_BYTES as u64)?;
    let original_mrc = ComponentIntegrity::from_bytes(&original_mrc_bytes);
    let rights_binding = rights::inspect_component_binding(source, &target.key.0, Some(&original_mrc.sha1))?;

    if tar::safe_path(selection.entry_path)? != selection.entry_path || paths::extension(selection.entry_path) != "png" {
        return Err(AppError::invalid("Choose the original path of an ordinary PNG."));
    }
    if selection.entry_path.to_ascii_lowercase().ends_with(".9.png") {
        return Err(AppError::new("bak_ninepatch", "Nine-patch assets are outside the single-PNG scope."));
    }
    let original_png_bytes = mrc::extract_entry(&original_mrc_bytes, selection.entry_path)?;
    let original_image = inspect_png_asset(&original_png_bytes)?;
    let original_png_sha1 = sha1(&original_png_bytes);

    let (rebuilt_mrc_bytes, zip_diff) =
        mrc::rebuild_with_summary(&original_mrc_bytes, selection.entry_path, &original_png_bytes)?;
    let rebuilt_mrc = ComponentIntegrity::from_bytes(&rebuilt_mrc_bytes);
    let updated_mrm_bytes = metadata::replace_integrity(
        &original_mrm_bytes,
        original_mrc.bytes,
        &original_mrc.sha1,
        rebuilt_mrc.bytes,
        &rebuilt_mrc.sha1,
    )?;

    let patches = [
        (target.mrc_record, rebuilt_mrc_bytes.as_slice()),
        (target.mrm_record, updated_mrm_bytes.as_slice()),
    ];
    let output_bytes = expected_output_length(source, &patches)?;
    let mrc_sha1_changed = original_mrc.sha1 != rebuilt_mrc.sha1;

    let mut output_sha256 = None;
    let mut wrote_output = false;
    if let Some(dest) = destination {
        let backup_filename = single_name(source_name)?;
        let (parent, folder) = output_directory(dest)?;
        let mut stage = Stage::new(&parent, &backup_filename, None)?;
        if companion.bytes().is_some() {
            stage.add_file(COMPANION_NAME);
        }
        let staged_backup = stage.path.join(&backup_filename);
        write_synced(&staged_backup, |out| write_patched_structure(source, &patches, out))?;
        let reopened = Backup::open(&staged_backup)?;
        verify_staged_output(
            source,
            &reopened,
            &patches,
            &target,
            selection.entry_path,
            &original_png_bytes,
            &rebuilt_mrc,
            |_| Ok(()),
        )?;
        let sha = reopened.fingerprint()?;
        if let Some(bytes) = companion.bytes() {
            let path = stage.path.join(COMPANION_NAME);
            write_synced(&path, |out| Ok(out.write_all(bytes)?))?;
            verify_exact(&path, bytes, "Companion XML")?;
        }
        drop(reopened);
        stage.publish(&folder)?;
        output_sha256 = Some(sha);
        wrote_output = true;
    }

    let tar_byte_identical = !mrc_sha1_changed && output_bytes == source_bytes && zip_diff.zip_byte_identical;
    Ok(NoopZipDiagnostic {
        scope: "no-op internal ZIP rebuild using original PNG bytes",
        theme_local_id: selection.theme_local_id.to_owned(),
        resource_code: target.key.0,
        local_id: target.key.1,
        archive_path: source.entries[target.mrc_entry].path.clone(),
        resource_path: selection.entry_path.to_owned(),
        original_png_bytes: original_png_bytes.len(),
        original_png_sha1,
        original_image,
        zip_diff,
        mrc_sha1_changed,
        rights_binding,
        source_bytes,
        output_bytes,
        source_sha256,
        output_sha256,
        tar_byte_identical,
        wrote_output,
    })
}

/// Independently verify a modified BAK against its original source BAK and manifest.
pub fn verify_modified_files(
    source_path: &Path,
    modified_path: &Path,
    expected_changed_entries: &[String; 2],
    target_key: (&str, &str),
    target_entry_path: &str,
    expected_replacement_png: &[u8],
) -> AppResult<OfflineVerificationReport> {
    let source = Backup::open(source_path)?;
    let modified = Backup::open(modified_path)?;
    if source.envelope != modified.envelope
        || source.records.len() != modified.records.len()
        || !ranges_equal(&source, source.terminator.clone(), &modified, modified.terminator.clone())?
        || !source
            .entries
            .iter()
            .map(|e| (&e.path, e.directory))
            .eq(modified.entries.iter().map(|e| (&e.path, e.directory)))
    {
        return Err(verification_error());
    }

    let mut changed_indices = Vec::new();
    for path in expected_changed_entries {
        let entry_idx = source
            .entries
            .iter()
            .position(|e| &e.path == path && !e.directory)
            .ok_or_else(verification_error)?;
        let rec_idx = replaceable_record(&source, entry_idx)?;
        changed_indices.push(rec_idx);
    }

    let mut changed_count = 0usize;
    let mut unchanged_count = 0usize;
    let mut root_metadata_preserved = true;
    let mut rights_records_verified = 0usize;
    let mut rights_records_preserved = true;

    let entry_by_payload_start: std::collections::HashMap<usize, &str> = source
        .entries
        .iter()
        .map(|e| (e.data.start, e.path.as_str()))
        .collect();

    for (index, (old, new)) in source.records.iter().zip(&modified.records).enumerate() {
        let entry_path = entry_by_payload_start.get(&old.payload.start).copied();
        let is_root_mrm = entry_path.is_some_and(|p| p.starts_with(&format!("{ROOT}meta/theme/")) && p.ends_with(".mrm"));
        let is_rights = entry_path.is_some_and(|p| p.starts_with(&format!("{ROOT}rights/")));

        if changed_indices.contains(&index) {
            if is_root_mrm || is_rights {
                return Err(verification_error());
            }
            if new.header != patched_header(old, new.payload.len())?
                || !range_all_zero(&modified, new.padding.clone())?
            {
                return Err(verification_error());
            }
            changed_count += 1;
        } else {
            let eq = old.header == new.header
                && ranges_equal(&source, old.payload.clone(), &modified, new.payload.clone())?
                && ranges_equal(&source, old.padding.clone(), &modified, new.padding.clone())?;
            if !eq {
                if is_root_mrm {
                    root_metadata_preserved = false;
                }
                if is_rights {
                    rights_records_preserved = false;
                }
                return Err(verification_error());
            }
            if is_rights {
                rights_records_verified += 1;
            }
            unchanged_count += 1;
        }
    }

    let key = (target_key.0.to_owned(), target_key.1.to_owned());
    let module = modified.modules.get(&key).ok_or_else(verification_error)?;
    let mrc_entry = module.content.ok_or_else(verification_error)?;
    let mrc_bytes = modified.read_entry_bytes(mrc_entry, MAX_ASSET_BYTES)?;
    let expected_sha1 = module.expected_sha1.as_deref().ok_or_else(verification_error)?;
    let actual_sha1 = sha1(&mrc_bytes);
    if module.size_matches != Some(true) || !expected_sha1.eq_ignore_ascii_case(&actual_sha1) {
        return Err(verification_error());
    }
    let extracted_png = mrc::extract_entry(&mrc_bytes, target_entry_path)?;
    if extracted_png != expected_replacement_png {
        return Err(verification_error());
    }

    Ok(OfflineVerificationReport {
        ok: changed_count == 2 && root_metadata_preserved && rights_records_preserved,
        source_sha256: source.fingerprint()?,
        output_sha256: modified.fingerprint()?,
        source_bytes: source.len() as u64,
        output_bytes: modified.len() as u64,
        total_tar_records: source.records.len(),
        changed_tar_records: changed_count,
        unchanged_tar_records: unchanged_count,
        root_metadata_preserved,
        rights_records_verified,
        rights_records_preserved,
        target_component_verified: true,
    })
}

struct VerifyStats {
    root_metadata_preserved: bool,
    rights_records_verified: usize,
    rights_records_preserved: bool,
}

#[allow(clippy::too_many_arguments)]
fn verify_staged_output(
    source: &Backup,
    rebuilt: &Backup,
    patches: &[(usize, &[u8]); 2],
    target: &ResolvedTarget,
    entry_path: &str,
    replacement_png: &[u8],
    rebuilt_mrc: &ComponentIntegrity,
    mut progress: impl FnMut(u64) -> AppResult<()>,
) -> AppResult<VerifyStats> {
    if source.envelope != rebuilt.envelope
        || source.records.len() != rebuilt.records.len()
        || !ranges_equal(source, source.terminator.clone(), rebuilt, rebuilt.terminator.clone())?
        || !source
            .entries
            .iter()
            .map(|e| (&e.path, e.directory))
            .eq(rebuilt.entries.iter().map(|e| (&e.path, e.directory)))
    {
        return Err(verification_error());
    }

    let entry_by_payload_start: std::collections::HashMap<usize, &str> = source
        .entries
        .iter()
        .map(|e| (e.data.start, e.path.as_str()))
        .collect();

    let mut verified_bytes = source.envelope.len() as u64;
    let mut rights_records_verified = 0usize;

    for (index, (old, new)) in source.records.iter().zip(&rebuilt.records).enumerate() {
        progress(verified_bytes)?;
        let path_opt = entry_by_payload_start.get(&old.payload.start).copied();
        let is_root_mrm = path_opt.is_some_and(|p| p.starts_with(&format!("{ROOT}meta/theme/")) && p.ends_with(".mrm"));
        let is_rights = path_opt.is_some_and(|p| p.starts_with(&format!("{ROOT}rights/")));

        if let Some((_, expected)) = patches.iter().find(|(id, _)| *id == index) {
            if is_root_mrm || is_rights {
                return Err(verification_error());
            }
            if new.header != patched_header(old, expected.len())?
                || new.payload.len() != expected.len()
                || !range_matches_slice(rebuilt, new.payload.clone(), expected)?
                || !range_all_zero(rebuilt, new.padding.clone())?
            {
                return Err(verification_error());
            }
        } else {
            if old.header != new.header
                || !ranges_equal(source, old.payload.clone(), rebuilt, new.payload.clone())?
                || !ranges_equal(source, old.padding.clone(), rebuilt, new.padding.clone())?
            {
                return Err(verification_error());
            }
            if is_rights {
                rights_records_verified += 1;
            }
        }
        verified_bytes = verified_bytes
            .saturating_add(512)
            .saturating_add(new.payload.len() as u64)
            .saturating_add(new.padding.len() as u64);
    }

    // Reopen target component from rebuilt backup and validate integrity + PNG bytes.
    let module = rebuilt.modules.get(&target.key).ok_or_else(verification_error)?;
    let mrc_entry = module.content.ok_or_else(verification_error)?;
    let mrc_bytes = rebuilt.read_entry_bytes(mrc_entry, MAX_ASSET_BYTES)?;
    if module.size_matches != Some(true)
        || module.expected_sha1.as_deref().is_none_or(|h| !h.eq_ignore_ascii_case(&rebuilt_mrc.sha1))
        || sha1(&mrc_bytes) != rebuilt_mrc.sha1
    {
        return Err(verification_error());
    }
    let extracted_png = mrc::extract_entry(&mrc_bytes, entry_path)?;
    if extracted_png != replacement_png {
        return Err(verification_error());
    }
    Ok(VerifyStats {
        root_metadata_preserved: true,
        rights_records_verified,
        rights_records_preserved: true,
    })
}

fn hash_backup_with_progress(source: &Backup, mut report: impl FnMut(u64) -> AppResult<()>) -> AppResult<String> {
    let mut digest = Sha256::new();
    let mut read = 0u64;
    source.for_chunks(0..source.len(), |buf| {
        report(read)?;
        digest.update(buf);
        read += buf.len() as u64;
        Ok(())
    })?;
    report(read)?;
    Ok(format!("{:x}", digest.finalize()))
}

fn replaceable_record(backup: &Backup, entry_index: usize) -> AppResult<usize> {
    let entry = &backup.entries[entry_index];
    let index = backup
        .records
        .iter()
        .position(|record| record.payload == entry.data)
        .ok_or_else(verification_error)?;
    if entry.directory
        || !matches!(backup.records[index].header[156], 0 | b'0')
        || index
            .checked_sub(1)
            .is_some_and(|previous| backup.records[previous].header[156] == b'x')
    {
        return Err(AppError::new(
            "bak_tar_target",
            "The selected TAR record uses an unsupported replacement layout.",
        ));
    }
    Ok(index)
}

fn padded_length(len: usize) -> AppResult<usize> {
    len.checked_add((512 - len % 512) % 512).ok_or_else(tar::limit)
}

fn patched_header(record: &tar::Record, payload_len: usize) -> AppResult<[u8; 512]> {
    if payload_len as u64 > MAX_ASSET_BYTES {
        return Err(tar::limit());
    }
    let mut header = record.header;
    header[124..136].copy_from_slice(format!("{payload_len:011o}\0").as_bytes());
    header[148..156].fill(b' ');
    let checksum = header.iter().map(|&byte| usize::from(byte)).sum::<usize>();
    header[148..156].copy_from_slice(format!("{checksum:06o}\0 ").as_bytes());
    Ok(header)
}

fn expected_output_length(source: &Backup, patches: &[(usize, &[u8]); 2]) -> AppResult<u64> {
    let mut length = source.len() as u64;
    for &(index, payload) in patches {
        let record = &source.records[index];
        let old_total = (record.payload.len() + record.padding.len()) as u64;
        let new_total = padded_length(payload.len())? as u64;
        length = length
            .checked_sub(old_total)
            .and_then(|len| len.checked_add(new_total))
            .ok_or_else(tar::limit)?;
    }
    if length > MAX_FILE_BYTES {
        return Err(tar::limit());
    }
    Ok(length)
}

fn write_patched_structure<W: Write>(
    source: &Backup,
    patches: &[(usize, &[u8]); 2],
    output: &mut W,
) -> AppResult<()> {
    source.write_structure(output, |index, record, out| {
        if let Some((_, payload)) = patches.iter().find(|(id, _)| *id == index) {
            out.write_all(&patched_header(record, payload.len())?)?;
            out.write_all(payload)?;
            let pad = padded_length(payload.len())? - payload.len();
            out.write_all(&[0; 512][..pad])?;
        } else {
            source.write_original_record(record, out)?;
        }
        Ok(())
    })
}

fn ranges_equal(a: &Backup, ar: Range<usize>, b: &Backup, br: Range<usize>) -> AppResult<bool> {
    if ar.len() != br.len() {
        return Ok(false);
    }
    let mut pos = 0usize;
    let len = ar.len();
    while pos < len {
        let step = (len - pos).min(source::CHUNK);
        let ca = a.read_range_bytes(ar.start + pos..ar.start + pos + step, source::CHUNK as u64)?;
        let cb = b.read_range_bytes(br.start + pos..br.start + pos + step, source::CHUNK as u64)?;
        if ca != cb {
            return Ok(false);
        }
        pos += step;
    }
    Ok(true)
}

fn range_matches_slice(backup: &Backup, range: Range<usize>, expected: &[u8]) -> AppResult<bool> {
    if range.len() != expected.len() {
        return Ok(false);
    }
    let mut pos = 0usize;
    let len = range.len();
    while pos < len {
        let step = (len - pos).min(source::CHUNK);
        let chunk = backup.read_range_bytes(range.start + pos..range.start + pos + step, source::CHUNK as u64)?;
        if chunk.as_slice() != &expected[pos..pos + step] {
            return Ok(false);
        }
        pos += step;
    }
    Ok(true)
}

fn range_all_zero(backup: &Backup, range: Range<usize>) -> AppResult<bool> {
    let mut all_zero = true;
    backup.for_chunks(range, |chunk| {
        if chunk.iter().any(|&b| b != 0) {
            all_zero = false;
        }
        Ok(())
    })?;
    Ok(all_zero)
}

fn sha1(bytes: &[u8]) -> String {
    sha1_smol::Sha1::from(bytes).digest().to_string()
}

fn integrity_error() -> AppError {
    AppError::new(
        "bak_component_integrity",
        "The component MRM hash and size do not unambiguously describe its original MRC.",
    )
}

fn verification_error() -> AppError {
    AppError::new(
        "bak_modified_verify",
        "The rebuilt component or backup did not preserve the expected structure and data.",
    )
}
