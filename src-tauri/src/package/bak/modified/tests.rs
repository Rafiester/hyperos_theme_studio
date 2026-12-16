use super::*;
use crate::package::archive::Limits;
use crate::package::bak::{
    descriptor::{self, DescriptorSchema},
    tests::{append_component, append_metadata, envelope, finish, tar_entry},
    writer::{Companion, ExportMode},
    ROOT,
};
use serde_json::{json, Value};
use std::{fs, io::Cursor, path::Path};
use zip::{
    write::{FullFileOptions, SimpleFileOptions},
    CompressionMethod, ZipWriter,
};

const TARGET: &str = "res/light/indicator.png";
const DARK: &str = "res/dark/indicator.png";
const XML: &str = "res/theme_values.xml";
const UNKNOWN: &str = "res/opaque.module";
const MRM: &str = "meta/statusbar/fixture-icon.mrm";
const MRC: &str = "content/statusbar/fixture-icon.mrc";

fn selection<'a>(archive_path: &'a str, entry_path: &'a str) -> ModifiedSelection<'a> {
    ModifiedSelection {
        theme_local_id: "a",
        resource_code: "statusbar",
        local_id: "fixture-icon",
        archive_path,
        entry_path,
    }
}

fn png(width: u32, height: u32, complexity: usize, mixed_alpha: bool) -> Vec<u8> {
    let mut pixels = Vec::new();
    let mut random = 0x2831_bd19_u32;
    for i in 0..width * height {
        for channel in 0..3 {
            random ^= random << 13;
            random ^= random >> 17;
            random ^= random << 5;
            pixels.push(if channel < complexity { random as u8 } else { 44 });
        }
        pixels.push(if mixed_alpha && i % 4 == 0 { 128 } else { 255 });
    }
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
    }
    bytes
}

fn component(asset_name: &str, asset: &[u8], duplicate: bool) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    zip.set_comment("Synthetic archive comment").unwrap();
    let time = zip::DateTime::from_date_and_time(2024, 3, 4, 5, 6, 8).unwrap();
    let stored = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .last_modified_time(time)
        .unix_permissions(0o640);
    let deflated = stored.compression_method(CompressionMethod::Deflated);
    zip.add_directory("res/", stored).unwrap();
    zip.start_file(asset_name, stored).unwrap();
    zip.write_all(asset).unwrap();
    zip.start_file(DARK, deflated).unwrap();
    zip.write_all(&png(64, 64, 0, true)).unwrap();
    zip.start_file(XML, deflated).unwrap();
    zip.write_all(b"<theme_values><color name='fixture'>#123456</color></theme_values>").unwrap();
    let mut options = FullFileOptions::default().compression_method(CompressionMethod::Stored);
    options.add_extra_field(0xbeef, b"synthetic extra field", false).unwrap();
    zip.start_file(UNKNOWN, options).unwrap();
    zip.write_all(b"\x00\xff\x01opaque synthetic module").unwrap();
    if duplicate {
        zip.start_file(asset_name.to_ascii_uppercase(), stored).unwrap();
        zip.write_all(asset).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn fixture(
    asset_name: &str,
    shared: bool,
    duplicate: bool,
    duplicate_integrity: bool,
    pax_target: bool,
) -> Vec<u8> {
    let mut bytes = envelope("Synthetic – テーマ");
    tar_entry(&mut bytes, "apps/", b'5', b"");
    tar_entry(&mut bytes, "pax", b'x', b"9 size=3\n");
    tar_entry(&mut bytes, "apps/opaque/private:android", b'0', b"raw");
    *bytes.last_mut().unwrap() = 0xa6;
    let reference = json!({"resourceCode":"statusbar","localId":"fixture-icon"});
    append_metadata(
        &mut bytes,
        "theme",
        "a",
        json!({
            "titles":{"en_US":"Synthetic theme A"},
            "size": 99001,
            "hash":"opaque-root",
            "subResources":[reference.clone(), {"resourceCode":"wallpaper","localId":"wall"}],
        }),
    );
    let other_references = if shared {
        vec![reference]
    } else {
        vec![json!({"resourceCode":"other","localId":"unknown"})]
    };
    append_metadata(
        &mut bytes,
        "theme",
        "b",
        json!({"titles":{"en_US":"Synthetic theme B"},"subResources":other_references}),
    );
    tar_entry(&mut bytes, &format!("{ROOT}content/theme/a.mrc"), b'0', b"");
    tar_entry(&mut bytes, &format!("{ROOT}preview/theme/a/preview.jpg"), b'0', b"\xff\xd8\xff\xd9");
    let original = component(asset_name, &png(64, 64, 1, true), duplicate);
    let mut metadata = format!(
        "{{\r\n  \"localId\" : \"fixture-icon\", \"keep\" : {{\"size\": 99, \"hash\":\"opaque\"}},\r\n  \"h\\u0061sh\" : \"{}\",  \"size\" : {}",
        sha1(&original),
        original.len()
    );
    if duplicate_integrity {
        metadata.push_str(&format!(", \"size\": {}", original.len()));
    }
    metadata.push_str("\r\n}\r\n");
    tar_entry(&mut bytes, &format!("{ROOT}{MRM}"), b'0', metadata.as_bytes());
    if pax_target {
        let value = format!("size={}\n", original.len());
        let length = value.len() + 3;
        tar_entry(&mut bytes, "pax-component", b'x', format!("{length} {value}").as_bytes());
    }
    tar_entry(&mut bytes, &format!("{ROOT}{MRC}"), b'0', &original);
    append_component(&mut bytes, "wallpaper", "wall", b"\xff\xd8\xff\xd9", true);
    append_component(&mut bytes, "other", "unknown", b"\x00\x01unmapped synthetic data", true);
    tar_entry(&mut bytes, &format!("{ROOT}rights/synthetic.mra"), b'0', b"opaque synthetic rights");
    tar_entry(&mut bytes, &format!("{ROOT}import/synthetic.bin"), b'0', b"opaque synthetic import");
    tar_entry(&mut bytes, "apps/opaque/database.db", b'0', b"opaque synthetic database");
    let mut bytes = finish(bytes);
    bytes.extend([0; 512]);
    bytes
}

fn os303030_descriptor(bak_payload: u64) -> String {
    format!(
        "<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>\n<MIUI-backup>\n  <miuiVersion>OS3.0.303.0.WOEIDXM</miuiVersion>\n  <packageName>com.android.thememanager</packageName>\n  <bakFile>Themes(com.android.thememanager).bak</bakFile>\n  <pkgSize>1211503616</pkgSize>\n  <completedSize>{bak_payload}</completedSize>\n  <bakFileSize>{bak_payload}</bakFileSize>\n  <transingTotalSize>{bak_payload}</transingTotalSize>\n</MIUI-backup>\n"
    )
}

fn os301000_descriptor(pkg_size: u64) -> String {
    format!(
        "<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>\n<MIUI-backup>\n  <miuiVersion>OS3.0.301.0.WOEIDXM</miuiVersion>\n  <packageName>com.android.thememanager</packageName>\n  <bakFile>Themes(com.android.thememanager).bak</bakFile>\n  <pkgSize>{pkg_size}</pkgSize>\n  <completedSize>{pkg_size}</completedSize>\n  <bakFileSize>0</bakFileSize>\n  <transingTotalSize>{pkg_size}</transingTotalSize>\n</MIUI-backup>\n"
    )
}

fn write_source(dir: &Path, bytes: &[u8], descriptor_xml: Option<&str>) -> (std::path::PathBuf, Backup, String, Companion) {
    let bak_path = dir.join("Themes(com.android.thememanager).bak");
    fs::write(&bak_path, bytes).unwrap();
    if let Some(xml) = descriptor_xml {
        fs::write(dir.join("descript.xml"), xml.as_bytes()).unwrap();
    }
    let source = Backup::open(&bak_path).unwrap();
    let digest = source.fingerprint().unwrap();
    let companion = Companion::adjacent(&bak_path);
    (bak_path, source, digest, companion)
}

#[test]
fn file_backed_rebuilds_larger_and_smaller_png_and_preserves_unrelated_records() {
    let dir = tempfile::tempdir().unwrap();
    let original = fixture(TARGET, false, false, false, false);
    let parsed = Backup::parse(&original, Limits::default()).unwrap();
    let payload_bytes = (original.len() - parsed.header.payload_offset - parsed.terminator.len()) as u64;
    let xml = os303030_descriptor(payload_bytes);
    let (source_path, source, digest, companion) = write_source(dir.path(), &original, Some(&xml));

    let mut no_op = Vec::new();
    source.write_unmodified(ExportMode::Reconstruct, &mut no_op).unwrap();
    assert_eq!(no_op, original);

    let archive_path = format!("{ROOT}{MRC}");
    for (idx, complexity) in [0usize, 3usize].into_iter().enumerate() {
        let input = png(64, 64, complexity, true);
        let dest = dir.path().join(format!("out-{idx}"));
        let result = export_single_png(
            &source,
            "Themes(com.android.thememanager).bak",
            &digest,
            &selection(&archive_path, TARGET),
            &input,
            &dest,
            &companion,
            true,
            ExportAuthorization::ExperimentalHarness,
            |_, _, _| Ok(()),
        )
        .unwrap();

        let out_bak = dest.join("Themes(com.android.thememanager).bak");
        let reopened = Backup::open(&out_bak).unwrap();
        assert_eq!(reopened.len() as u64, result.bytes);
        assert_eq!(result.bytes > original.len() as u64, complexity == 3);
        assert_eq!(result.manifest.changed_tar_entries, [format!("{ROOT}{MRC}"), format!("{ROOT}{MRM}")]);
        assert!(result.manifest.unchanged_entries_verified);
        assert!(result.manifest.root_metadata_preserved);
        assert!(result.manifest.rights_records_preserved);
        assert_eq!(result.manifest.rights_records_verified, 1);
        assert!(result.manifest.source_integrity_verified);
        assert!(result.manifest.adjusted_companion_written);

        // Original companion unchanged; adjusted companion has updated archive payload size.
        assert_eq!(fs::read_to_string(dest.join("descript.xml")).unwrap(), xml);
        let adjusted_xml = fs::read(dest.join(ADJUSTED_COMPANION_NAME)).unwrap();
        let adj_info = descriptor::inspect(
            &adjusted_xml,
            result.bytes,
            reopened.header.payload_offset,
            reopened.terminator.len(),
        )
        .unwrap();
        assert_eq!(adj_info.schema, DescriptorSchema::Os303030Exact);
        assert_eq!(adj_info.pkg_size, Some(1211503616));

        // Independent offline verification on the file pair passes.
        let verified = verify_modified_files(
            &source_path,
            &out_bak,
            &result.manifest.changed_tar_entries,
            ("statusbar", "fixture-icon"),
            TARGET,
            &input,
        )
        .unwrap();
        assert!(verified.ok);
        assert_eq!(verified.changed_tar_records, 2);
        assert_eq!(verified.rights_records_verified, 1);

        // Exact surgical MRM span preservation check.
        let mrm_entry = reopened.entries.iter().position(|e| e.path == format!("{ROOT}{MRM}")).unwrap();
        let old_mrm_entry = source.entries.iter().position(|e| e.path == format!("{ROOT}{MRM}")).unwrap();
        let old_mrm = source.read_entry_bytes(old_mrm_entry, MAX_MRM_BYTES as u64).unwrap();
        let new_mrm = reopened.read_entry_bytes(mrm_entry, MAX_MRM_BYTES as u64).unwrap();
        let expected_mrm = std::str::from_utf8(&old_mrm)
            .unwrap()
            .replace(&result.manifest.original_mrc.sha1, &result.manifest.rebuilt_mrc.sha1)
            .replace(
                &format!("\"size\" : {}\r\n", result.manifest.original_mrc.bytes),
                &format!("\"size\" : {}\r\n", result.manifest.rebuilt_mrc.bytes),
            );
        assert_eq!(new_mrm, expected_mrm.as_bytes());

        // Manifest never leaks opaque database bytes.
        let manifest_text = fs::read_to_string(dest.join(MANIFEST_NAME)).unwrap();
        let manifest_json: Value = serde_json::from_str(&manifest_text).unwrap();
        assert_eq!(manifest_json["validation"], "reopened and verified");
        assert!(!manifest_text.contains("opaque synthetic database"));
    }

    // Source file completely untouched.
    assert_eq!(fs::read(&source_path).unwrap(), original);
}

#[test]
fn production_authorization_remains_strictly_disabled() {
    let dir = tempfile::tempdir().unwrap();
    let original = fixture(TARGET, false, false, false, false);
    let (_, source, digest, companion) = write_source(dir.path(), &original, None);
    let archive_path = format!("{ROOT}{MRC}");
    let dest = dir.path().join("blocked");
    let err = export_single_png(
        &source,
        "Themes(com.android.thememanager).bak",
        &digest,
        &selection(&archive_path, TARGET),
        &png(64, 64, 3, true),
        &dest,
        &companion,
        false,
        ExportAuthorization::DisabledInProduction,
        |_, _, _| Ok(()),
    )
    .unwrap_err();
    assert_eq!(err.code, "bak_modified_export_disabled");
    assert!(!dest.exists());
}

#[test]
fn rejects_wrong_source_hash_shared_ambiguous_ninepatch_invalid_png_and_pax() {
    let dir = tempfile::tempdir().unwrap();
    let original = fixture(TARGET, false, false, false, false);
    let (_, source, digest, companion) = write_source(dir.path(), &original, None);
    let archive_path = format!("{ROOT}{MRC}");
    let good_png = png(64, 64, 3, true);

    // Wrong source hash.
    let err = export_single_png(
        &source,
        "Themes(com.android.thememanager).bak",
        "0000000000000000000000000000000000000000000000000000000000000000",
        &selection(&archive_path, TARGET),
        &good_png,
        &dir.path().join("bad-hash"),
        &companion,
        false,
        ExportAuthorization::ExperimentalHarness,
        |_, _, _| Ok(()),
    )
    .unwrap_err();
    assert_eq!(err.code, "bak_source_hash_mismatch");

    // Ambiguous / mismatched archive path.
    let err = export_single_png(
        &source,
        "Themes(com.android.thememanager).bak",
        &digest,
        &selection("apps/com.android.thememanager/ef/MIUI/theme/.data/content/statusbar/other.mrc", TARGET),
        &good_png,
        &dir.path().join("bad-archive"),
        &companion,
        false,
        ExportAuthorization::ExperimentalHarness,
        |_, _, _| Ok(()),
    )
    .unwrap_err();
    assert_eq!(err.code, "bak_ambiguous_identity");

    // Invalid PNG / dimensions / transparency / compiled 9-patch chunk.
    for (input, expected_code) in [
        (b"not a png".to_vec(), None),
        (png(32, 64, 3, true), Some("bak_dimensions")),
        (png(64, 64, 3, false), Some("bak_transparency")),
    ] {
        let err = export_single_png(
            &source,
            "Themes(com.android.thememanager).bak",
            &digest,
            &selection(&archive_path, TARGET),
            &input,
            &dir.path().join("bad-img"),
            &companion,
            false,
            ExportAuthorization::ExperimentalHarness,
            |_, _, _| Ok(()),
        )
        .unwrap_err();
        if let Some(code) = expected_code {
            assert_eq!(err.code, code);
        }
    }

    let mut compiled_9patch = png(64, 64, 3, true);
    let end = compiled_9patch.len() - 12;
    compiled_9patch.splice(end..end, [0, 0, 0, 0, b'n', b'p', b'T', b'c', 0, 0, 0, 0]);
    let err = export_single_png(
        &source,
        "Themes(com.android.thememanager).bak",
        &digest,
        &selection(&archive_path, TARGET),
        &compiled_9patch,
        &dir.path().join("bad-9p"),
        &companion,
        false,
        ExportAuthorization::ExperimentalHarness,
        |_, _, _| Ok(()),
    )
    .unwrap_err();
    assert_eq!(err.code, "bak_ninepatch");

    // Nine-patch filename, shared component, duplicate MRM integrity, PAX target.
    let patch_name = "res/light/indicator.9.PNG";
    let patch_dir = tempfile::tempdir().unwrap();
    let (_, patch_src, patch_sha, _) = write_source(patch_dir.path(), &fixture(patch_name, false, false, false, false), None);
    let err = export_single_png(
        &patch_src,
        "Themes(com.android.thememanager).bak",
        &patch_sha,
        &selection(&archive_path, patch_name),
        &good_png,
        &patch_dir.path().join("out"),
        &Companion::Missing,
        false,
        ExportAuthorization::ExperimentalHarness,
        |_, _, _| Ok(()),
    )
    .unwrap_err();
    assert_eq!(err.code, "bak_ninepatch");

    for (shared, dup_integrity, pax, code) in [
        (true, false, false, "bak_shared_component"),
        (false, true, false, "bak_component_integrity"),
        (false, false, true, "bak_tar_target"),
    ] {
        let sub = tempfile::tempdir().unwrap();
        let (_, src, sha, _) = write_source(sub.path(), &fixture(TARGET, shared, false, dup_integrity, pax), None);
        let err = export_single_png(
            &src,
            "Themes(com.android.thememanager).bak",
            &sha,
            &selection(&archive_path, TARGET),
            &good_png,
            &sub.path().join("out"),
            &Companion::Missing,
            false,
            ExportAuthorization::ExperimentalHarness,
            |_, _, _| Ok(()),
        )
        .unwrap_err();
        assert_eq!(err.code, code);
    }

    // Duplicate ZIP path rejected at parse/open.
    let ambiguous = Backup::parse(&fixture(TARGET, false, true, false, false), Limits::default());
    assert_eq!(ambiguous.err().unwrap().code, "bak_tar");
}

#[test]
fn cancellation_leaves_no_partial_output_or_stage_folders() {
    let dir = tempfile::tempdir().unwrap();
    let original = fixture(TARGET, false, false, false, false);
    let (source_path, source, digest, companion) = write_source(dir.path(), &original, None);
    let archive_path = format!("{ROOT}{MRC}");
    let good_png = png(64, 64, 3, true);

    for cancel_phase in ["sourceHash", "write", "verify"] {
        let dest = dir.path().join(format!("cancelled-{cancel_phase}"));
        let err = export_single_png(
            &source,
            "Themes(com.android.thememanager).bak",
            &digest,
            &selection(&archive_path, TARGET),
            &good_png,
            &dest,
            &companion,
            false,
            ExportAuthorization::ExperimentalHarness,
            |phase, _, _| {
                if phase == cancel_phase {
                    Err(AppError::new("cancelled", "Cancelled for test"))
                } else {
                    Ok(())
                }
            },
        )
        .unwrap_err();
        assert_eq!(err.code, "cancelled");
        assert!(!dest.exists());
    }

    // Only the untouched source file remains in `dir`.
    let entries: Vec<_> = fs::read_dir(dir.path()).unwrap().map(|e| e.unwrap().path()).collect();
    assert_eq!(entries, vec![source_path]);
}

#[test]
fn descriptor_schema_guards_legacy_os301_and_adjusts_os303_only() {
    // OS3.0.303.0 exact match
    let xml303 = os303030_descriptor(891_239_936);
    let info303 = descriptor::inspect(xml303.as_bytes(), 891_241_035, 75, 1024).unwrap();
    assert_eq!(info303.schema, DescriptorSchema::Os303030Exact);
    assert!(info303.size_adjustment_supported);
    assert!(!info303.has_archive_checksum);

    let adjusted = descriptor::adjust_archive_size(xml303.as_bytes(), 891_241_035, 75, 1024, 891_245_131).unwrap();
    let adj_text = std::str::from_utf8(&adjusted).unwrap();
    assert!(adj_text.contains("<bakFileSize>891244032</bakFileSize>"));
    assert!(adj_text.contains("<completedSize>891244032</completedSize>"));
    assert!(adj_text.contains("<transingTotalSize>891244032</transingTotalSize>"));
    assert!(adj_text.contains("<pkgSize>1211503616</pkgSize>"));

    // OS3.0.301.0 Sample A style (bakFileSize = 0) MUST NOT be adjusted
    let xml301 = os301000_descriptor(875_980_288);
    let info301 = descriptor::inspect(xml301.as_bytes(), 18_352_204, 76, 1024).unwrap();
    assert_eq!(info301.schema, DescriptorSchema::LegacyZeroBakFileSize);
    assert!(!info301.size_adjustment_supported);
    let err = descriptor::adjust_archive_size(xml301.as_bytes(), 18_352_204, 76, 1024, 18_354_252).unwrap_err();
    assert_eq!(err.code, "bak_descriptor_schema");

    // In export_single_png with OS3.0.301.0 companion, unchanged descript.xml is preserved and NO adjusted variant is written
    let dir = tempfile::tempdir().unwrap();
    let original = fixture(TARGET, false, false, false, false);
    let (_, source, digest, companion) = write_source(dir.path(), &original, Some(&xml301));
    let dest = dir.path().join("legacy-desc");
    let res = export_single_png(
        &source,
        "Themes(com.android.thememanager).bak",
        &digest,
        &selection(&format!("{ROOT}{MRC}"), TARGET),
        &png(64, 64, 3, true),
        &dest,
        &companion,
        true,
        ExportAuthorization::ExperimentalHarness,
        |_, _, _| Ok(()),
    )
    .unwrap();
    assert!(!res.manifest.adjusted_companion_written);
    assert!(dest.join("descript.xml").is_file());
    assert!(!dest.join(ADJUSTED_COMPANION_NAME).exists());
}

#[test]
fn streaming_handles_large_synthetic_archive_with_bounded_patch() {
    let dir = tempfile::tempdir().unwrap();
    let mut bytes = envelope("Synthetic Large");
    tar_entry(&mut bytes, "apps/", b'5', b"");
    // Add 8 MiB of unrelated opaque payload across two files to exercise streaming chunk paths.
    let opaque = vec![0x5au8; 4 * 1024 * 1024];
    tar_entry(&mut bytes, "apps/opaque/blob-a.bin", b'0', &opaque);
    tar_entry(&mut bytes, "apps/opaque/blob-b.bin", b'0', &opaque);
    let reference = json!({"resourceCode":"statusbar","localId":"fixture-icon"});
    append_metadata(&mut bytes, "theme", "a", json!({"titles":{"en_US":"Large Synth"},"subResources":[reference]}));
    let orig_comp = component(TARGET, &png(64, 64, 1, true), false);
    append_metadata(&mut bytes, "statusbar", "fixture-icon", json!({"localId":"fixture-icon","size":orig_comp.len(),"hash":sha1(&orig_comp)}));
    tar_entry(&mut bytes, &format!("{ROOT}{MRC}"), b'0', &orig_comp);
    tar_entry(&mut bytes, &format!("{ROOT}rights/large.mra"), b'0', b"synthetic rights");
    let bytes = finish(bytes);

    let (source_path, source, digest, companion) = write_source(dir.path(), &bytes, None);
    let dest = dir.path().join("large-out");
    let input = png(64, 64, 3, true);
    let res = export_single_png(
        &source,
        "Themes(com.android.thememanager).bak",
        &digest,
        &selection(&format!("{ROOT}{MRC}"), TARGET),
        &input,
        &dest,
        &companion,
        false,
        ExportAuthorization::ExperimentalHarness,
        |_, _, _| Ok(()),
    )
    .unwrap();

    assert!(res.bytes > 8 * 1024 * 1024);
    assert!(res.manifest.unchanged_entries_verified);
    let verified = verify_modified_files(
        &source_path,
        &dest.join("Themes(com.android.thememanager).bak"),
        &res.manifest.changed_tar_entries,
        ("statusbar", "fixture-icon"),
        TARGET,
        &input,
    )
    .unwrap();
    assert!(verified.ok);
}

/// Build an Android `ZipOutputStream`-style ZIP where every entry uses
/// general-purpose flags `0x0808` (bit 3 Data Descriptor + bit 11 UTF-8)
/// and a 16-byte `PK\x07\x08` Data Descriptor after its deflated stream.
fn android_dd_zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut cds = Vec::new();
    for (name, data) in entries {
        let mut mini = ZipWriter::new(Cursor::new(Vec::new()));
        mini.start_file("p", SimpleFileOptions::default().compression_method(CompressionMethod::Deflated))
            .unwrap();
        mini.write_all(data).unwrap();
        let mini_bytes = mini.finish().unwrap().into_inner();
        let mut arch = zip::ZipArchive::new(Cursor::new(mini_bytes)).unwrap();
        let mut raw = arch.by_index_raw(0).unwrap();
        let crc = raw.crc32();
        let mut comp = Vec::new();
        std::io::Read::read_to_end(&mut raw, &mut comp).unwrap();
        let comp_len = comp.len() as u32;
        let uncomp_len = data.len() as u32;
        let flags: u16 = 0x0808;
        let method: u16 = 8;
        let local_offset = out.len() as u32;
        let name_bytes = name.as_bytes();
        // LFH with crc/sizes zeroed (Data Descriptor mode)
        out.extend_from_slice(b"PK\x03\x04");
        out.extend_from_slice(&20u16.to_le_bytes());
        out.extend_from_slice(&flags.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&35764u16.to_le_bytes());
        out.extend_from_slice(&23733u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(&comp);
        // 16-byte Data Descriptor
        out.extend_from_slice(b"PK\x07\x08");
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&comp_len.to_le_bytes());
        out.extend_from_slice(&uncomp_len.to_le_bytes());
        // Central Directory record
        let mut cd = Vec::new();
        cd.extend_from_slice(b"PK\x01\x02");
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes());
        cd.extend_from_slice(&flags.to_le_bytes());
        cd.extend_from_slice(&method.to_le_bytes());
        cd.extend_from_slice(&35764u16.to_le_bytes());
        cd.extend_from_slice(&23733u16.to_le_bytes());
        cd.extend_from_slice(&crc.to_le_bytes());
        cd.extend_from_slice(&comp_len.to_le_bytes());
        cd.extend_from_slice(&uncomp_len.to_le_bytes());
        cd.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes());
        cd.extend_from_slice(&0u32.to_le_bytes());
        cd.extend_from_slice(&local_offset.to_le_bytes());
        cd.extend_from_slice(name_bytes);
        cds.push(cd);
    }
    let cd_offset = out.len() as u32;
    for cd in &cds {
        out.extend_from_slice(cd);
    }
    let cd_size = out.len() as u32 - cd_offset;
    let count = cds.len() as u16;
    out.extend_from_slice(b"PK\x05\x06");
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out
}

#[test]
fn surgical_zip_preserves_android_data_descriptors_flags_and_noop_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let orig_target_png = png(64, 64, 1, true);
    let other_png = png(64, 64, 0, true);
    let dd_mrc = android_dd_zip(&[
        ("res/other.png", &other_png),
        (TARGET, &orig_target_png),
        (XML, b"<theme_values><color name='a'>#112233</color></theme_values>"),
    ]);
    let dd_sha1 = sha1(&dd_mrc);

    let mut bytes = envelope("Synthetic Android DD");
    tar_entry(&mut bytes, "apps/", b'5', b"");
    let reference = json!({"resourceCode":"icons","localId":"dd-icons"});
    append_metadata(&mut bytes, "theme", "a", json!({"titles":{"en_US":"DD Theme"},"subResources":[reference]}));
    append_metadata(&mut bytes, "icons", "dd-icons", json!({"localId":"dd-icons","size":dd_mrc.len(),"hash":dd_sha1}));
    tar_entry(&mut bytes, &format!("{ROOT}content/icons/dd-icons.mrc"), b'0', &dd_mrc);
    let mra = format!(
        "<o-ex:rights xmlns:o-ex=\"http://odrl.net/1.1/ODRL-EX\"><o-ex:asset><o-ex:context><o-dd:uid>{dd_sha1}</o-dd:uid></o-ex:context><o-ex:digest><ds:DigestMethod/></o-ex:digest><ds:KeyInfo><xenc:EncryptedKey/></ds:KeyInfo></o-ex:asset></o-ex:rights>"
    );
    tar_entry(&mut bytes, &format!("{ROOT}rights/theme/dd.mra"), b'0', mra.as_bytes());
    let bytes = finish(bytes);

    let (_, source, digest, companion) = write_source(dir.path(), &bytes, None);
    let archive_path = format!("{ROOT}content/icons/dd-icons.mrc");
    let sel = ModifiedSelection {
        theme_local_id: "a",
        resource_code: "icons",
        local_id: "dd-icons",
        archive_path: &archive_path,
        entry_path: TARGET,
    };

    // 1. No-op diagnostic with original PNG bytes preserves 0x0808 flags, 16-byte DD, and 100% byte-identity when same encoder!
    let noop_dir = dir.path().join("noop-out");
    let noop = diagnostic_noop_zip(&source, "Themes(com.android.thememanager).bak", &sel, Some(&noop_dir), &companion).unwrap();
    assert_eq!(noop.zip_diff.total_entries, 3);
    assert_eq!(noop.zip_diff.unrelated_entries_preserved, 2);
    assert_eq!(noop.zip_diff.target_flags_before, 0x0808);
    assert_eq!(noop.zip_diff.target_flags_after, 0x0808);
    assert_eq!(noop.zip_diff.target_data_descriptor_bytes_before, 16);
    assert_eq!(noop.zip_diff.target_data_descriptor_bytes_after, 16);
    assert!(noop.zip_diff.zip_byte_identical);
    assert!(noop.tar_byte_identical);
    assert_eq!(noop.rights_binding.kind, rights::RightsBindingKind::SignedRightsBound);
    assert!(noop.rights_binding.blocks_modified_apply_on_stock_rom);
    assert_eq!(noop.rights_binding.matching_rights_files, 1);

    // 2. Real replacement preserves 0x0808 flags and 16-byte DD on target AND leaves both unrelated entries byte-identical.
    let repl = png(64, 64, 3, true);
    let mod_dir = dir.path().join("mod-out");
    let res = export_single_png(
        &source,
        "Themes(com.android.thememanager).bak",
        &digest,
        &sel,
        &repl,
        &mod_dir,
        &companion,
        false,
        ExportAuthorization::ExperimentalHarness,
        |_, _, _| Ok(()),
    )
    .unwrap();
    assert_eq!(res.manifest.zip_diff.unrelated_entries_preserved, 2);
    assert_eq!(res.manifest.zip_diff.target_flags_before, 0x0808);
    assert_eq!(res.manifest.zip_diff.target_flags_after, 0x0808);
    assert_eq!(res.manifest.zip_diff.target_data_descriptor_bytes_after, 16);
    assert_eq!(res.manifest.rights_binding.kind, rights::RightsBindingKind::SignedRightsBound);

    // 3. Rights inspector distinguishes license-free codes from signed/unbound components.
    let wall_rights = rights::inspect_component_binding(&source, "wallpaper", Some(&dd_sha1)).unwrap();
    assert_eq!(wall_rights.kind, rights::RightsBindingKind::LicenseFree);
    assert!(!wall_rights.blocks_modified_apply_on_stock_rom);

    let unbound = rights::inspect_component_binding(&source, "statusbar", Some(&"f".repeat(40))).unwrap();
    assert_eq!(unbound.kind, rights::RightsBindingKind::UnboundLocally);
    assert!(unbound.blocks_modified_apply_on_stock_rom);
}
