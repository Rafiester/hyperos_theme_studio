//! Surgical ZIP component rebuilder that preserves all unrelated entries
//! byte-for-byte — including Android `ZipOutputStream` bit-3 Data Descriptors
//! (`0x0808`), UTF-8 flags, local file headers, raw deflate streams, and
//! Central Directory metadata — while updating only the single target entry.

use super::{sha1, verification_error};
use crate::error::{AppError, AppResult};
use crate::package::archive::Limits;
use serde::Serialize;
use std::io::{Cursor, Read, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

const SIG_LFH: [u8; 4] = *b"PK\x03\x04";
const SIG_CD: [u8; 4] = *b"PK\x01\x02";
const SIG_EOCD: [u8; 4] = *b"PK\x05\x06";
const SIG_DD: [u8; 4] = *b"PK\x07\x08";
const SIG_ZIP64_LOC: [u8; 4] = *b"PK\x06\x07";
const FLAG_DATA_DESCRIPTOR: u16 = 0x0008;

fn component_limits() -> Limits {
    Limits {
        max_entry_bytes: super::super::MAX_ASSET_BYTES,
        max_total_bytes: super::super::MAX_DECODED_BYTES,
        max_entries: super::super::MAX_ENTRIES,
    }
}

fn u16_le(bytes: &[u8], offset: usize) -> AppResult<u16> {
    let slice = bytes.get(offset..offset + 2).ok_or_else(super::super::zip_error)?;
    Ok(u16::from_le_bytes([slice[0], slice[1]]))
}

fn u32_le(bytes: &[u8], offset: usize) -> AppResult<u32> {
    let slice = bytes.get(offset..offset + 4).ok_or_else(super::super::zip_error)?;
    Ok(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

struct ParsedEntry {
    cd_start: usize,
    cd_end: usize,
    local_start: usize,
    local_end: usize,
    data_start: usize,
    data_end: usize,
    dd_len: usize,
    flags: u16,
    method: u16,
    crc32: u32,
    comp_size: u32,
    uncomp_size: u32,
    name_raw: Vec<u8>,
    extra_len: u16,
    comment_len: u16,
    local_extra_len: u16,
}

struct ParsedZip {
    eocd_offset: usize,
    cd_offset: usize,
    cd_size: usize,
    entries: Vec<ParsedEntry>,
}

fn parse_surgical_layout(bytes: &[u8]) -> AppResult<ParsedZip> {
    if bytes.len() < 22 {
        return Err(super::super::zip_error());
    }
    let min_eocd = bytes.len().saturating_sub(65_557);
    let eocd_offset = (min_eocd..=bytes.len() - 22)
        .rev()
        .find(|&i| {
            bytes.get(i..i + 4) == Some(&SIG_EOCD)
                && u16_le(bytes, i + 20).ok().is_some_and(|cl| i + 22 + usize::from(cl) == bytes.len())
        })
        .ok_or_else(super::super::zip_error)?;

    if eocd_offset >= 20 && bytes.get(eocd_offset - 20..eocd_offset - 16) == Some(&SIG_ZIP64_LOC) {
        return Err(AppError::new("bak_zip_target", "ZIP64 components are not supported by surgical rebuild."));
    }
    let disk = u16_le(bytes, eocd_offset + 4)?;
    let cd_disk = u16_le(bytes, eocd_offset + 6)?;
    let entries_disk = u16_le(bytes, eocd_offset + 8)?;
    let entries_total = u16_le(bytes, eocd_offset + 10)?;
    let cd_size = u32_le(bytes, eocd_offset + 12)?;
    let cd_offset = u32_le(bytes, eocd_offset + 16)?;
    if disk != 0
        || cd_disk != 0
        || entries_disk != entries_total
        || entries_total == u16::MAX
        || cd_size == u32::MAX
        || cd_offset == u32::MAX
    {
        return Err(AppError::new("bak_zip_target", "ZIP64 or multi-disk components are not supported."));
    }
    let cd_offset = cd_offset as usize;
    let cd_size = cd_size as usize;
    if cd_offset.checked_add(cd_size) != Some(eocd_offset) {
        return Err(super::super::zip_error());
    }

    let mut pos = cd_offset;
    let mut entries = Vec::with_capacity(usize::from(entries_total));
    for _ in 0..entries_total {
        if bytes.get(pos..pos + 4) != Some(&SIG_CD) {
            return Err(super::super::zip_error());
        }
        let flags = u16_le(bytes, pos + 8)?;
        let method = u16_le(bytes, pos + 10)?;
        let crc32 = u32_le(bytes, pos + 16)?;
        let comp_size = u32_le(bytes, pos + 20)?;
        let uncomp_size = u32_le(bytes, pos + 24)?;
        let name_len = u16_le(bytes, pos + 28)?;
        let extra_len = u16_le(bytes, pos + 30)?;
        let comment_len = u16_le(bytes, pos + 32)?;
        let disk_start = u16_le(bytes, pos + 34)?;
        let local_offset = u32_le(bytes, pos + 42)?;
        if disk_start != 0 || local_offset == u32::MAX {
            return Err(AppError::new("bak_zip_target", "Unsupported ZIP Central Directory offset or disk number."));
        }
        let cd_end = pos
            .checked_add(46)
            .and_then(|v| v.checked_add(usize::from(name_len)))
            .and_then(|v| v.checked_add(usize::from(extra_len)))
            .and_then(|v| v.checked_add(usize::from(comment_len)))
            .ok_or_else(super::super::zip_error)?;
        if cd_end > eocd_offset {
            return Err(super::super::zip_error());
        }
        let name_raw = bytes[pos + 46..pos + 46 + usize::from(name_len)].to_vec();
        entries.push(ParsedEntry {
            cd_start: pos,
            cd_end,
            local_start: local_offset as usize,
            local_end: 0,
            data_start: 0,
            data_end: 0,
            dd_len: 0,
            flags,
            method,
            crc32,
            comp_size,
            uncomp_size,
            name_raw,
            extra_len,
            comment_len,
            local_extra_len: 0,
        });
        pos = cd_end;
    }
    if pos != eocd_offset {
        return Err(super::super::zip_error());
    }

    // Validate strictly contiguous sequential local records starting at byte 0.
    if !entries.is_empty() && entries[0].local_start != 0 {
        return Err(AppError::new("bak_zip_target", "Unsupported non-zero ZIP preamble before first entry."));
    }
    for i in 0..entries.len() {
        let local_start = entries[i].local_start;
        let local_end = if i + 1 < entries.len() {
            entries[i + 1].local_start
        } else {
            cd_offset
        };
        if local_start >= local_end || local_end > cd_offset {
            return Err(AppError::new("bak_zip_target", "ZIP local entries are not sequentially ordered."));
        }
        if bytes.get(local_start..local_start + 4) != Some(&SIG_LFH) {
            return Err(super::super::zip_error());
        }
        let l_flags = u16_le(bytes, local_start + 6)?;
        let l_method = u16_le(bytes, local_start + 8)?;
        let l_name_len = u16_le(bytes, local_start + 26)?;
        let l_extra_len = u16_le(bytes, local_start + 28)?;
        let data_start = local_start
            .checked_add(30)
            .and_then(|v| v.checked_add(usize::from(l_name_len)))
            .and_then(|v| v.checked_add(usize::from(l_extra_len)))
            .ok_or_else(super::super::zip_error)?;
        let data_end = data_start
            .checked_add(entries[i].comp_size as usize)
            .ok_or_else(super::super::zip_error)?;
        if data_end > local_end {
            return Err(super::super::zip_error());
        }
        let dd_len = local_end - data_end;
        if (l_flags & FLAG_DATA_DESCRIPTOR) != 0 {
            match dd_len {
                16 => {
                    if bytes.get(data_end..data_end + 4) != Some(&SIG_DD)
                        || u32_le(bytes, data_end + 4)? != entries[i].crc32
                        || u32_le(bytes, data_end + 8)? != entries[i].comp_size
                        || u32_le(bytes, data_end + 12)? != entries[i].uncomp_size
                    {
                        return Err(super::super::zip_error());
                    }
                }
                12 => {
                    if u32_le(bytes, data_end)? != entries[i].crc32
                        || u32_le(bytes, data_end + 4)? != entries[i].comp_size
                        || u32_le(bytes, data_end + 8)? != entries[i].uncomp_size
                    {
                        return Err(super::super::zip_error());
                    }
                }
                _ => {
                    return Err(AppError::new(
                        "bak_zip_target",
                        "Unsupported ZIP Data Descriptor length or inter-entry gap.",
                    ));
                }
            }
        } else if dd_len != 0 {
            return Err(AppError::new(
                "bak_zip_target",
                "Unsupported inter-entry gap in component ZIP.",
            ));
        }

        if l_method != entries[i].method || usize::from(l_name_len) != entries[i].name_raw.len() {
            return Err(super::super::zip_error());
        }
        entries[i].local_end = local_end;
        entries[i].data_start = data_start;
        entries[i].data_end = data_end;
        entries[i].dd_len = dd_len;
        entries[i].local_extra_len = l_extra_len;
    }

    Ok(ParsedZip {
        eocd_offset,
        cd_offset,
        cd_size,
        entries,
    })
}

/// Extract the exact target entry bytes from a component ZIP while enforcing
/// duplicate/overlapping and decoded size bounds.
pub(super) fn extract_entry(archive: &[u8], target: &str) -> AppResult<Vec<u8>> {
    let mut zip = ZipArchive::new(Cursor::new(archive)).map_err(|_| super::super::zip_error())?;
    if zip.has_duplicate_names() || zip.has_overlapping_entries().map_err(|_| super::super::zip_error())? {
        return Err(super::super::zip_error());
    }
    let mut found = None;
    for index in 0..zip.len() {
        let entry = zip.by_index(index).map_err(|_| super::super::zip_error())?;
        let name = super::super::tar::safe_path(&entry.name().map_err(|_| super::super::zip_error())?)?;
        if name == target {
            if found.is_some() || !entry.is_file() || entry.encrypted() {
                return Err(AppError::new("bak_zip_target", "The selected ZIP entry is ambiguous or unsupported."));
            }
            let declared = entry.size();
            if declared > super::super::MAX_ASSET_BYTES {
                return Err(super::super::tar::limit());
            }
            let mut data = Vec::with_capacity(declared as usize);
            entry
                .take(super::super::MAX_ASSET_BYTES + 1)
                .read_to_end(&mut data)
                .map_err(|_| super::super::zip_error())?;
            if data.len() as u64 != declared {
                return Err(super::super::zip_error());
            }
            found = Some(data);
        }
    }
    found.ok_or_else(|| AppError::not_found("The selected PNG is missing from the component ZIP."))
}

fn encode_payload(method: u16, replacement: &[u8]) -> AppResult<(u32, Vec<u8>)> {
    let compression = match method {
        0 => CompressionMethod::Stored,
        8 => CompressionMethod::Deflated,
        _ => return Err(AppError::new("bak_zip_target", "Unsupported ZIP compression method.")),
    };
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer.start_file("p", SimpleFileOptions::default().compression_method(compression))?;
    writer.write_all(replacement)?;
    let mini = writer.finish()?.into_inner();
    let mut archive = ZipArchive::new(Cursor::new(mini))?;
    let mut raw = archive.by_index_raw(0)?;
    let crc32 = raw.crc32();
    let mut compressed = Vec::with_capacity(raw.compressed_size() as usize);
    raw.read_to_end(&mut compressed)?;
    Ok((crc32, compressed))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ZipDiffSummary {
    pub total_entries: usize,
    pub unrelated_entries_preserved: usize,
    pub target_index: usize,
    pub target_flags_before: u16,
    pub target_flags_after: u16,
    pub target_data_descriptor_bytes_before: usize,
    pub target_data_descriptor_bytes_after: usize,
    pub target_method: u16,
    pub target_comp_size_before: u32,
    pub target_comp_size_after: u32,
    pub target_uncomp_size_before: u32,
    pub target_uncomp_size_after: u32,
    pub target_crc32_before: u32,
    pub target_crc32_after: u32,
    pub original_zip_bytes: usize,
    pub rebuilt_zip_bytes: usize,
    pub original_zip_sha1: String,
    pub rebuilt_zip_sha1: String,
    pub zip_byte_identical: bool,
}

pub(super) fn rebuild_with_summary(
    original: &[u8],
    target: &str,
    replacement: &[u8],
) -> AppResult<(Vec<u8>, ZipDiffSummary)> {
    // First validate original archive through zip crate (duplicate names, overlaps, CRCs).
    let mut source = ZipArchive::new(Cursor::new(original)).map_err(|_| super::super::zip_error())?;
    if source.has_duplicate_names() || source.has_overlapping_entries().map_err(|_| super::super::zip_error())? {
        return Err(super::super::zip_error());
    }

    let layout = parse_surgical_layout(original)?;
    if layout.entries.len() != source.len() {
        return Err(super::super::zip_error());
    }

    let mut selected = None;
    for (index, entry) in layout.entries.iter().enumerate() {
        if entry.name_raw == target.as_bytes() {
            if selected.is_some() {
                return Err(AppError::new("bak_zip_target", "Duplicate target PNG entry in component ZIP."));
            }
            let file = source.by_index(index).map_err(|_| super::super::zip_error())?;
            if !file.is_file()
                || file.encrypted()
                || !matches!(entry.method, 0 | 8)
                || entry.comment_len != 0
                || entry.extra_len != 0
                || entry.local_extra_len != 0
            {
                return Err(AppError::new(
                    "bak_zip_target",
                    "The PNG ZIP entry's metadata cannot be preserved by the modified writer.",
                ));
            }
            let l_flags = u16_le(original, entry.local_start + 6)?;
            if l_flags != entry.flags {
                return Err(AppError::new(
                    "bak_zip_target",
                    "Mismatched local and Central Directory flags on target PNG ZIP entry.",
                ));
            }
            selected = Some(index);
        }
    }
    let selected = selected.ok_or_else(|| AppError::not_found("The PNG was not found in the component ZIP."))?;
    let target_entry = &layout.entries[selected];

    let (new_crc32, new_comp_bytes) = encode_payload(target_entry.method, replacement)?;
    let new_comp_size = u32::try_from(new_comp_bytes.len()).map_err(|_| super::super::tar::limit())?;
    let new_uncomp_size = u32::try_from(replacement.len()).map_err(|_| super::super::tar::limit())?;

    // Stream-construct the surgical ZIP: copy all unrelated local records verbatim.
    let mut out = Vec::with_capacity(original.len().saturating_add(new_comp_bytes.len()));
    let mut new_local_offsets = Vec::with_capacity(layout.entries.len());

    for (index, entry) in layout.entries.iter().enumerate() {
        let new_offset = u32::try_from(out.len()).map_err(|_| super::super::tar::limit())?;
        new_local_offsets.push(new_offset);
        if index != selected {
            out.extend_from_slice(&original[entry.local_start..entry.local_end]);
        } else {
            let mut lfh = original[entry.local_start..entry.data_start].to_vec();
            let has_dd = (entry.flags & FLAG_DATA_DESCRIPTOR) != 0;
            if !has_dd {
                lfh[14..18].copy_from_slice(&new_crc32.to_le_bytes());
                lfh[18..22].copy_from_slice(&new_comp_size.to_le_bytes());
                lfh[22..26].copy_from_slice(&new_uncomp_size.to_le_bytes());
            }
            out.extend_from_slice(&lfh);
            out.extend_from_slice(&new_comp_bytes);
            if has_dd {
                if entry.dd_len == 16 {
                    out.extend_from_slice(&SIG_DD);
                }
                out.extend_from_slice(&new_crc32.to_le_bytes());
                out.extend_from_slice(&new_comp_size.to_le_bytes());
                out.extend_from_slice(&new_uncomp_size.to_le_bytes());
            }
        }
    }

    let new_cd_offset = u32::try_from(out.len()).map_err(|_| super::super::tar::limit())?;
    for (index, entry) in layout.entries.iter().enumerate() {
        let mut cd = original[entry.cd_start..entry.cd_end].to_vec();
        if index == selected {
            cd[16..20].copy_from_slice(&new_crc32.to_le_bytes());
            cd[20..24].copy_from_slice(&new_comp_size.to_le_bytes());
            cd[24..28].copy_from_slice(&new_uncomp_size.to_le_bytes());
        }
        cd[42..46].copy_from_slice(&new_local_offsets[index].to_le_bytes());
        out.extend_from_slice(&cd);
    }

    let mut eocd = original[layout.eocd_offset..].to_vec();
    eocd[16..20].copy_from_slice(&new_cd_offset.to_le_bytes());
    out.extend_from_slice(&eocd);

    if out.len() as u64 > super::super::MAX_ASSET_BYTES {
        return Err(super::super::tar::limit());
    }

    verify(original, &out, &layout, target, selected, replacement)?;

    let after_layout = parse_surgical_layout(&out)?;
    let after_target = &after_layout.entries[selected];
    let orig_sha1 = sha1(original);
    let new_sha1 = sha1(&out);
    let summary = ZipDiffSummary {
        total_entries: layout.entries.len(),
        unrelated_entries_preserved: layout.entries.len() - 1,
        target_index: selected,
        target_flags_before: target_entry.flags,
        target_flags_after: after_target.flags,
        target_data_descriptor_bytes_before: target_entry.dd_len,
        target_data_descriptor_bytes_after: after_target.dd_len,
        target_method: target_entry.method,
        target_comp_size_before: target_entry.comp_size,
        target_comp_size_after: after_target.comp_size,
        target_uncomp_size_before: target_entry.uncomp_size,
        target_uncomp_size_after: after_target.uncomp_size,
        target_crc32_before: target_entry.crc32,
        target_crc32_after: after_target.crc32,
        original_zip_bytes: original.len(),
        rebuilt_zip_bytes: out.len(),
        zip_byte_identical: original == out.as_slice(),
        original_zip_sha1: orig_sha1,
        rebuilt_zip_sha1: new_sha1,
    };
    Ok((out, summary))
}

fn verify(
    original: &[u8],
    rebuilt: &[u8],
    before_layout: &ParsedZip,
    target: &str,
    selected: usize,
    replacement: &[u8],
) -> AppResult<()> {
    // 1. Full decompression & CRC verification via independent zip reader.
    let limits = component_limits();
    let mut before_budget = super::super::Budget { entries: 0, bytes: 0, limits };
    let before_files = super::super::unzip(original, &mut before_budget)?;
    let mut after_budget = super::super::Budget { entries: 0, bytes: 0, limits };
    let after_files = super::super::unzip(rebuilt, &mut after_budget)?;

    if before_files.len() != after_files.len() {
        return Err(verification_error());
    }
    for ((old_path, old_file), (path, file)) in before_files.iter().zip(&after_files) {
        let expected = if old_path == target {
            replacement
        } else {
            old_file.data.as_slice()
        };
        if old_path != path || file.data.as_slice() != expected || sha1(&file.data) != sha1(expected) {
            return Err(verification_error());
        }
    }

    // 2. Exact surgical byte-level verification of every unrelated local record and CD entry.
    let after_layout = parse_surgical_layout(rebuilt)?;
    if before_layout.entries.len() != after_layout.entries.len()
        || before_layout.cd_size != after_layout.cd_size
        || original[before_layout.eocd_offset + 20..] != rebuilt[after_layout.eocd_offset + 20..]
    {
        return Err(verification_error());
    }

    for (index, (a, b)) in before_layout.entries.iter().zip(&after_layout.entries).enumerate() {
        if a.name_raw != b.name_raw || a.flags != b.flags || a.method != b.method || a.dd_len != b.dd_len {
            return Err(verification_error());
        }
        if index != selected {
            if original[a.local_start..a.local_end] != rebuilt[b.local_start..b.local_end] {
                return Err(verification_error());
            }
            let cd_a = &original[a.cd_start..a.cd_end];
            let cd_b = &rebuilt[b.cd_start..b.cd_end];
            if cd_a.len() != cd_b.len() || cd_a[..42] != cd_b[..42] || cd_a[46..] != cd_b[46..] {
                return Err(verification_error());
            }
        }
    }
    Ok(())
}
