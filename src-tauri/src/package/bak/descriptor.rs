//! Read-only companion `descript.xml` inspection and strictly scoped
//! OS3.0.303.0 archive-size variant generation for controlled experiments.

use crate::error::{AppError, AppResult};
use crate::package::metadata::check_well_formed;
use quick_xml::{events::Event, Reader};
use serde::Serialize;
use std::collections::HashMap;

const MAX_DESCRIPTOR_BYTES: usize = 1024 * 1024;
const SIZE_TAGS: [&str; 3] = ["bakFileSize", "completedSize", "transingTotalSize"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DescriptorSchema {
    /// Observed on HyperOS OS3.0.303.0 backups (Samples D, E, F):
    /// `bakFileSize == completedSize == transingTotalSize == file_bytes - tar_offset - terminator_len` (> 0).
    Os303030Exact,
    /// Observed on HyperOS OS3.0.301.0 backup (Sample A):
    /// `bakFileSize == 0` while `completedSize` and `transingTotalSize` mirror `pkgSize`.
    LegacyZeroBakFileSize,
    /// Unrecognized or inconsistent tag layout; never adjusted automatically.
    Unsupported,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DescriptorInfo {
    pub bytes: usize,
    pub miui_version: Option<String>,
    pub package_name: Option<String>,
    pub bak_file: Option<String>,
    pub pkg_size: Option<u64>,
    pub bak_file_size: Option<u64>,
    pub completed_size: Option<u64>,
    pub transing_total_size: Option<u64>,
    pub expected_archive_payload_bytes: Option<u64>,
    pub has_archive_checksum: bool,
    pub schema: DescriptorSchema,
    pub size_adjustment_supported: bool,
}

fn schema_error(message: impl Into<String>) -> AppError {
    AppError::new("bak_descriptor_schema", message)
}

fn parse_leaf_tags(text: &str) -> AppResult<(HashMap<String, String>, HashMap<String, usize>)> {
    check_well_formed(text).map_err(|e| schema_error(format!("Malformed companion descriptor XML: {e}")))?;
    let trimmed = text.trim_start_matches('\u{feff}');
    let mut reader = Reader::from_str(trimmed);
    let mut stack: Vec<(String, String, bool)> = Vec::new();
    let mut values: HashMap<String, String> = HashMap::new();
    let mut counts: HashMap<String, usize> = HashMap::new();

    loop {
        match reader.read_event().map_err(|_| schema_error("Failed to parse companion descriptor XML."))? {
            Event::DocType(_) => return Err(schema_error("Companion descriptor XML must not contain a DOCTYPE.")),
            Event::Start(start) => {
                if let Some(parent) = stack.last_mut() {
                    parent.2 = true;
                }
                let qname = start.name();
                let name: &str = qname.as_ref();
                stack.push((name.to_owned(), String::new(), false));
            }
            Event::Empty(empty) => {
                if let Some(parent) = stack.last_mut() {
                    parent.2 = true;
                }
                let qname = empty.name();
                let name: &str = qname.as_ref();
                *counts.entry(name.to_owned()).or_default() += 1;
                values.entry(name.to_owned()).or_default();
            }
            Event::Text(chunk) => {
                if let Some(top) = stack.last_mut() {
                    top.1.push_str(&chunk.xml10_content());
                }
            }
            Event::CData(chunk) => {
                if let Some(top) = stack.last_mut() {
                    let s: &str = &chunk;
                    top.1.push_str(s);
                }
            }
            Event::End(_) => {
                if let Some((name, value, has_children)) = stack.pop() {
                    if !has_children {
                        *counts.entry(name.clone()).or_default() += 1;
                        values.insert(name, value.trim().to_owned());
                    }
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok((values, counts))
}

fn parse_u64(map: &HashMap<String, String>, key: &str) -> Option<u64> {
    map.get(key).and_then(|v| v.parse::<u64>().ok())
}

fn non_empty(map: &HashMap<String, String>, key: &str) -> Option<String> {
    map.get(key).filter(|v| !v.is_empty()).cloned()
}

/// Inspect a companion `descript.xml` buffer read-only without mutating it.
pub fn inspect(
    bytes: &[u8],
    source_file_bytes: u64,
    tar_offset: usize,
    terminator_len: usize,
) -> AppResult<DescriptorInfo> {
    if bytes.is_empty() || bytes.len() > MAX_DESCRIPTOR_BYTES {
        return Err(schema_error("Companion descriptor XML is empty or exceeds size limits."));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|_| schema_error("Companion descriptor XML is not valid UTF-8."))?;
    let (values, counts) = parse_leaf_tags(text)?;

    let expected_archive_payload_bytes = source_file_bytes
        .checked_sub((tar_offset as u64).saturating_add(terminator_len as u64));

    let bak_file_size = parse_u64(&values, "bakFileSize");
    let completed_size = parse_u64(&values, "completedSize");
    let transing_total_size = parse_u64(&values, "transingTotalSize");
    let pkg_size = parse_u64(&values, "pkgSize");

    let has_archive_checksum = counts.keys().any(|tag| {
        let lower = tag.to_ascii_lowercase();
        lower.contains("hash")
            || lower.contains("sha")
            || lower.contains("md5")
            || lower.contains("crc")
            || lower.contains("digest")
            || lower.contains("checksum")
    });

    let unique_size_tags = SIZE_TAGS.iter().all(|tag| counts.get(*tag) == Some(&1));

    let schema = match (bak_file_size, completed_size, transing_total_size, expected_archive_payload_bytes) {
        (Some(bfs), Some(cs), Some(tts), Some(expected))
            if bfs > 0 && bfs == cs && bfs == tts && bfs == expected && unique_size_tags =>
        {
            let all_spans_unique = SIZE_TAGS.iter().all(|tag| {
                let needle = format!("<{tag}>{bfs}</{tag}>");
                text.matches(&needle).count() == 1
            });
            if all_spans_unique {
                DescriptorSchema::Os303030Exact
            } else {
                DescriptorSchema::Unsupported
            }
        }
        (Some(0), _, _, _) => DescriptorSchema::LegacyZeroBakFileSize,
        _ => DescriptorSchema::Unsupported,
    };

    Ok(DescriptorInfo {
        bytes: bytes.len(),
        miui_version: non_empty(&values, "miuiVersion"),
        package_name: non_empty(&values, "packageName"),
        bak_file: non_empty(&values, "bakFile"),
        pkg_size,
        bak_file_size,
        completed_size,
        transing_total_size,
        expected_archive_payload_bytes,
        has_archive_checksum,
        size_adjustment_supported: schema == DescriptorSchema::Os303030Exact,
        schema,
    })
}

/// Produce an adjusted companion descriptor variant for the verified OS3.0.303.0
/// schema only, updating `bakFileSize`, `completedSize`, and `transingTotalSize`
/// in place while preserving every other tag and byte verbatim.
pub fn adjust_archive_size(
    original: &[u8],
    source_file_bytes: u64,
    tar_offset: usize,
    terminator_len: usize,
    new_file_bytes: u64,
) -> AppResult<Vec<u8>> {
    let info = inspect(original, source_file_bytes, tar_offset, terminator_len)?;
    if info.schema != DescriptorSchema::Os303030Exact {
        return Err(schema_error(
            "Companion descriptor does not match the verified OS3.0.303.0 size schema; leaving unchanged.",
        ));
    }
    let old_payload = info
        .expected_archive_payload_bytes
        .ok_or_else(|| schema_error("Invalid source archive size arithmetic."))?;
    let new_payload = new_file_bytes
        .checked_sub((tar_offset as u64).saturating_add(terminator_len as u64))
        .filter(|&v| v > 0)
        .ok_or_else(|| schema_error("Invalid modified archive size arithmetic."))?;

    let mut text = std::str::from_utf8(original)
        .map_err(|_| schema_error("Companion descriptor XML is not valid UTF-8."))?
        .to_owned();

    for tag in SIZE_TAGS {
        let needle = format!("<{tag}>{old_payload}</{tag}>");
        let replacement = format!("<{tag}>{new_payload}</{tag}>");
        if text.matches(&needle).count() != 1 {
            return Err(schema_error(format!(
                "Companion descriptor tag <{tag}> could not be updated unambiguously."
            )));
        }
        text = text.replacen(&needle, &replacement, 1);
    }

    let output = text.into_bytes();
    let verified = inspect(&output, new_file_bytes, tar_offset, terminator_len)?;
    if verified.schema != DescriptorSchema::Os303030Exact
        || verified.bak_file_size != Some(new_payload)
        || verified.completed_size != Some(new_payload)
        || verified.transing_total_size != Some(new_payload)
        || verified.pkg_size != info.pkg_size
        || verified.miui_version != info.miui_version
        || verified.package_name != info.package_name
        || verified.bak_file != info.bak_file
    {
        return Err(schema_error("Adjusted companion descriptor failed post-write verification."));
    }
    Ok(output)
}
