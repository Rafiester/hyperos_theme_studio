use super::*;
use crate::package::archive::{zip_to_vec, WriteEntry};
use crate::package::format::{detect, PackageFormat};
use crate::project::{snapshot::snapshot, Project};
use serde_json::json;
use std::fs;

pub(super) fn envelope(label: &str) -> Vec<u8> {
    format!("MIUI BACKUP\n2\ncom.android.thememanager {label}\n-1\n0\nANDROID BACKUP\n5\n0\nnone\n").into_bytes()
}

pub(super) fn tar_entry(out: &mut Vec<u8>, path: &str, kind: u8, data: &[u8]) {
    let mut header = [0; 512];
    let (prefix, name) = if path.len() > 100 { path.rsplit_once('/').unwrap() } else { ("", path) };
    header[..name.len()].copy_from_slice(name.as_bytes());
    header[100..108].copy_from_slice(b"0000640\0");
    header[108..116].copy_from_slice(b"0000242\0");
    header[116..124].copy_from_slice(b"0000424\0");
    header[345..345 + prefix.len()].copy_from_slice(prefix.as_bytes());
    header[124..136].copy_from_slice(format!("{:011o}\0", data.len()).as_bytes());
    header[136..148].copy_from_slice(b"14661233477\0");
    header[148..156].fill(b' ');
    header[156] = kind;
    header[257..265].copy_from_slice(b"ustar\0\x30\x30");
    let sum: usize = header.iter().map(|&b| b as usize).sum();
    header[148..156].copy_from_slice(format!("{sum:06o}\0 ").as_bytes());
    out.extend(header);
    out.extend_from_slice(data);
    out.resize(out.len() + (512 - data.len() % 512) % 512, 0);
}

pub(super) fn finish(mut out: Vec<u8>) -> Vec<u8> {
    out.resize(out.len() + 1024, 0);
    out
}

pub(super) fn append_metadata(out: &mut Vec<u8>, code: &str, id: &str, value: Value) {
    tar_entry(out, &format!("{ROOT}meta/{code}/{id}.mrm"), b'0', &serde_json::to_vec(&value).unwrap());
}

pub(super) fn append_component(out: &mut Vec<u8>, code: &str, id: &str, data: &[u8], valid: bool) {
    append_metadata(out, code, id, json!({
        "localId": id, "size": data.len() + usize::from(!valid),
        "hash": if valid { sha1_smol::Sha1::from(data).digest().to_string() } else { "wrong".into() },
    }));
    tar_entry(out, &format!("{ROOT}content/{code}/{id}.mrc"), b'0', data);
}

fn fixture() -> Vec<u8> {
    let mut out = envelope("Temalar — テーマ");
    tar_entry(&mut out, "apps/", b'5', b"");
    let pax = b"9 size=3\n";
    tar_entry(&mut out, "pax", b'x', pax);
    tar_entry(&mut out, "apps/private/prefs:android", b'0', b"raw");
    let jpeg = b"\xff\xd8\xff\xd9";
    let zip = zip_to_vec(&[WriteEntry { path: "res/manifest.xml", data: b"<Lockscreen/>", compression: Compression::Stored }]).unwrap();
    append_metadata(&mut out, "theme", "root-a", json!({
        "titles":{"en_US":"Synthetic A"}, "size": 100, "hash": "undefined-root-semantics",
        "subResources":[
            {"resourceCode":"lockstyle","localId":"shared"},
            {"resourceCode":"lockscreen","localId":"jpeg"},
            {"resourceCode":"unknown","localId":"absent"},
            {"resourceCode":"unmapped","localId":"raw"},
        ]
    }));
    append_metadata(&mut out, "theme", "root-b", json!({
        "titles":{"fallback":"Synthetic B"},
        "subResources":[{"resourceCode":"lockstyle","localId":"shared"}, {"resourceCode":"lockstyle","localId":"shared"}]
    }));
    tar_entry(&mut out, &format!("{ROOT}content/theme/root-a.mrc"), b'0', b"");
    tar_entry(&mut out, &format!("{ROOT}preview/theme/root-a/example.jpg"), b'0', jpeg);
    append_component(&mut out, "lockstyle", "shared", &zip, true);
    append_component(&mut out, "lockscreen", "jpeg", jpeg, true);
    append_component(&mut out, "unmapped", "raw", b"opaque", false);
    finish(out)
}

#[test]
fn file_backed_draft_isolates_themes_and_preserves_the_source_export() {
    use crate::project::bak_draft::{self, DraftAction};
    use crate::project::snapshot::{draft_reply, DraftAnchor, DraftBefore};
    fn png(pixel: u8, alpha: u8, width: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        let mut encoder = png::Encoder::new(&mut bytes, width, 1);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[pixel, 20, 30, alpha].repeat(width as usize)).unwrap();
        writer.finish().unwrap();
        bytes
    }
    let original_img = png(10, 255, 1);
    let replacement = png(40, 255, 1);
    let second_img = png(50, 255, 1);
    let mut bytes = envelope("Draft test");
    for (root_id, id, image) in [("a", "first", &original_img), ("b", "second", &second_img)] {
        append_metadata(&mut bytes, "theme", root_id, json!({ "subResources": [
            {"resourceCode":"statusbar","localId":id},{"resourceCode":"fonts","localId":"shared"},
        ] }));
        let zip = zip_to_vec(&[
            WriteEntry { path: "a.png", data: image, compression: Compression::Stored },
            WriteEntry { path: "values.xml", data: b"\xef\xbb\xbf<color>#ffffff</color>", compression: Compression::Stored },
        ]).unwrap();
        append_component(&mut bytes, "statusbar", id, &zip, true);
    }
    append_component(&mut bytes, "fonts", "shared", b"font bytes", true);
    let bytes = finish(bytes);
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("fixture.bak");
    fs::write(&source, &bytes).unwrap();
    let mut project = Project::open_backup(source.clone(), "fixture.bak").unwrap();
    let session = project.backup.as_ref().unwrap().draft.session;
    let image = "com.android.systemui!/a.png";
    let xml = "com.android.systemui!/values.xml";
    let shared = "fonts/content.mrc";
    assert_eq!(project.draft_target(shared, project.files[shared].rev).err().unwrap().code, "bak_shared_component");
    assert_eq!(project.draft_target("metadata/theme.mrm", project.files["metadata/theme.mrm"].rev).err().unwrap().code, "read_only");
    let revision = project.files[image].rev;
    let (identity, original) = project.draft_target(image, revision).unwrap();
    assert_eq!(bak_draft::replace_image(image, &original, png(10, 255, 2)).unwrap_err().code, "bak_dimensions");
    assert_eq!(bak_draft::replace_image(image, &original, png(10, 0, 1)).unwrap_err().code, "bak_transparency");
    assert_eq!(bak_draft::replace_image("a.9.png", &original, replacement.clone()).unwrap_err().code, "bak_ninepatch");
    let replaced = bak_draft::replace_image(image, &original, replacement.clone()).unwrap();
    let anchor = DraftAnchor::from(&project.backup.as_ref().unwrap().draft);
    let before = DraftBefore::capture(&project, Some(anchor)).unwrap();
    project.apply_bak_resource(image, revision, &identity, replaced).unwrap();
    let update = serde_json::to_value(draft_reply(&project, Some(before))).unwrap();
    assert_eq!(update["files"].as_array().unwrap().len(), 1);
    assert_eq!(update["files"][0]["path"], image);
    assert_eq!(update["files"][0]["status"], "modified");
    assert_eq!(update["byteDelta"], replacement.len() as i64 - original_img.len() as i64);
    assert!(DraftBefore::capture(&project, Some(anchor)).is_none());
    assert!(project.is_dirty());
    assert_ne!(project.files[image].rev, revision);
    assert_eq!(project.files[image].data, replacement);
    assert_eq!(project.baseline[image].load(1024).unwrap().data, original_img);
    assert_eq!(project.draft_target(image, revision).err().unwrap().code, "bak_stale");
    let revision = project.files[xml].rev;
    let (xml_identity, original) = project.draft_target(xml, revision).unwrap();
    assert!(bak_draft::replace_xml(&xml_identity, &original, "<color>".into()).is_err());
    assert!(bak_draft::replace_xml(&xml_identity, &original, "<color>&external;</color>".into()).is_err());
    let changed = bak_draft::replace_xml(&xml_identity, &original, "<color>#345678</color>".into()).unwrap();
    project.apply_bak_resource(xml, revision, &xml_identity, changed).unwrap();
    assert_eq!(project.files[xml].data, b"\xef\xbb\xbf<color>#345678</color>");
    project.change_bak_draft(session, DraftAction::Undo, None).unwrap();
    assert!(project.files[xml].data.is_empty()); // Deferred original descriptor.
    project.change_bak_draft(session, DraftAction::Redo, None).unwrap();
    let anchor = DraftAnchor::from(&project.backup.as_ref().unwrap().draft);
    let before = DraftBefore::capture(&project, Some(anchor)).unwrap();
    project.select_backup_theme(1).unwrap();
    assert!(DraftBefore::capture(&project, Some(anchor)).is_none());
    let full = serde_json::to_value(draft_reply(&project, Some(before))).unwrap();
    assert_eq!(full["bak"]["activeTheme"], 1);
    assert!(full.get("base").is_none());
    assert_eq!(project.files[image].load(1024).unwrap().data, second_img);
    assert_ne!(project.draft_target(image, project.files[image].rev).unwrap().0, identity);
    let image_rev = project.files[image].rev;
    let xml_rev = project.files[xml].rev;
    let (id, original) = project.draft_target(image, image_rev).unwrap();
    let (other_xml, source_xml) = project.draft_target(xml, xml_rev).unwrap();
    let proposed_xml = bak_draft::replace_xml(&other_xml, &source_xml, "<color>#abcdef</color>".into()).unwrap();
    let mut batch = vec![
        bak_draft::Candidate { path: image.into(), rev: image_rev, identity: id, replacement: bak_draft::replace_image(image, &original, replacement.clone()).unwrap() },
        bak_draft::Candidate { path: xml.into(), rev: xml_rev + 1, identity: other_xml, replacement: proposed_xml },
    ];
    assert_eq!(project.apply_candidates(&batch).unwrap_err().code, "bak_stale");
    assert_eq!(project.files[image].rev, image_rev);
    batch[1].rev = xml_rev;
    let before = DraftBefore::capture(&project, Some(DraftAnchor::from(&project.backup.as_ref().unwrap().draft))).unwrap();
    project.apply_candidates(&batch).unwrap();
    let update = serde_json::to_value(draft_reply(&project, Some(before))).unwrap();
    assert_eq!(update["files"].as_array().unwrap().len(), 2);
    assert_ne!(project.files[image].rev, image_rev);
    assert_ne!(project.files[xml].rev, xml_rev);
    project.change_bak_draft(session, DraftAction::Undo, None).unwrap();
    assert_eq!(project.files[image].rev, image_rev);
    assert_eq!(project.files[xml].rev, xml_rev);
    project.change_bak_draft(session, DraftAction::Redo, None).unwrap();
    let draft_path = directory.path().join("multiple.mtsdraft");
    let saved = bak_draft::persistence::SaveDraft::capture(&project).unwrap();
    saved.write(&draft_path).unwrap();
    saved.write(&draft_path).unwrap();
    saved.mark_saved(&mut project);
    assert!(!project.is_dirty());
    let mut loaded = bak_draft::persistence::open(&draft_path, source.clone()).unwrap();
    assert_eq!(loaded.files[xml].data, b"\xef\xbb\xbf<color>#abcdef</color>");
    loaded.select_backup_theme(0).unwrap();
    assert_eq!(loaded.files[xml].data, b"\xef\xbb\xbf<color>#345678</color>");
    let different = directory.path().join("wrong.bak");
    let mut modified_source = bytes.clone();
    modified_source.extend_from_slice(&[0; 512]);
    fs::write(&different, modified_source).unwrap();
    assert_eq!(bak_draft::persistence::open(&draft_path, different).err().unwrap().code, "bak_fingerprint");
    let mut corrupted = fs::read(&draft_path).unwrap();
    *corrupted.last_mut().unwrap() ^= 1;
    fs::write(&draft_path, corrupted).unwrap();
    assert_eq!(bak_draft::persistence::open(&draft_path, source.clone()).err().unwrap().code, "bak_draft_file");
    project.change_bak_draft(session, DraftAction::ResetTheme, None).unwrap();
    assert_eq!(project.files[image].rev, image_rev);
    project.select_backup_theme(0).unwrap();
    assert_eq!(project.files[image].data, replacement);
    project.change_bak_draft(session, DraftAction::Reset, Some((xml, project.files[xml].rev))).unwrap();
    assert_eq!(project.files[image].data, replacement);
    project.change_bak_draft(session, DraftAction::ResetComponent, Some((image, project.files[image].rev))).unwrap();
    assert!(project.is_dirty()); // The saved file held changes in both themes.
    project.change_bak_draft(session, DraftAction::Undo, None).unwrap();
    let backup = project.backup.as_ref().unwrap();
    let target = directory.path().join("reconstructed");
    backup.source.export_unmodified("fixture.bak", &target, writer::ExportMode::Reconstruct, &backup.companion, true).unwrap();
    assert_eq!(fs::read(target.join("fixture.bak")).unwrap(), bytes);
    assert_eq!(fs::read(source).unwrap(), bytes);
    assert_eq!(project.export_entries().err().unwrap().code, "read_only");
    project.change_bak_draft(session, DraftAction::Discard, None).unwrap();
    assert!(!project.is_dirty());
    project.change_bak_draft(session, DraftAction::Undo, None).unwrap();
    assert!(!project.is_dirty());
}

#[test]
fn file_backing_indexes_only_projected_modules_and_loads_single_assets() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.bak");
    fs::write(&input, fixture()).unwrap();
    let backup = Backup::open(&input).unwrap();
    let lazy = backup.lazy.as_ref().unwrap();
    assert!(backup.bytes.is_empty());
    assert_eq!(lazy.cache_counts(), (0, 0));
    let theme = backup.theme_files(0).unwrap();
    assert_eq!(lazy.cache_counts(), (1, 0));
    let module = &theme.modules[0];
    assert_eq!((module.resources, module.owners), (1, 2));
    assert_eq!(module.size_matches, Some(true));
    assert_eq!(module.sha1_matches, None);
    assert_eq!(theme.modules[1].alias, "lockscreen-2");
    let entry = &theme.files["lockscreen!/res/manifest.xml"];
    assert!(entry.data.is_empty());
    assert_eq!(entry.len(), b"<Lockscreen/>".len());
    assert_eq!(entry.load(1).unwrap_err().code, "limit");
    assert_eq!(entry.load(100).unwrap().data, b"<Lockscreen/>");
    assert_eq!(lazy.cache_counts(), (1, 1));
    let other = backup.theme_files(1).unwrap();
    assert!(std::sync::Arc::ptr_eq(entry, &other.files["lockscreen!/res/manifest.xml"]));
    let summary = backup.verify_components(|_, _| Ok(())).unwrap();
    assert_eq!((summary.verified, summary.mismatched, summary.unavailable), (2, 1, 0));
    assert_eq!(backup.theme_files(1).unwrap().modules[0].sha1_matches, Some(true));
    assert_eq!(lazy.cache_counts(), (1, 1));
}

#[test]
fn on_demand_zip_read_checks_crc_and_bounded_expansion() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("corrupt.bak");
    let mut bytes = fixture();
    let data = b"<Lockscreen/>";
    let index = bytes.windows(data.len()).position(|window| window == data).unwrap();
    bytes[index] ^= 1;
    fs::write(&input, &bytes).unwrap();
    let backup = Backup::open(&input).unwrap();
    let theme = backup.theme_files(0).unwrap();
    assert_eq!(theme.files["lockscreen!/res/manifest.xml"].load(100).unwrap_err().code, "bak_zip");
    drop(theme);
    drop(backup);

    let central = bytes.windows(4).position(|window| window == b"PK\x01\x02").unwrap();
    bytes[central + 24..central + 28].copy_from_slice(&(MAX_ASSET_BYTES as u32 + 1).to_le_bytes());
    fs::write(&input, bytes).unwrap();
    let oversized = Backup::open(&input).unwrap();
    assert_eq!(oversized.theme_files(0).err().unwrap().code, "limit");
}

#[test]
fn file_ranges_reject_outside_bounds_and_source_is_guarded() {
    use std::io::{Read, Seek, SeekFrom};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("source.bak");
    let fixture = fixture();
    fs::write(&path, &fixture).unwrap();
    let source = source::Source::open(&path).unwrap();
    assert!(source.range(0..source.len() + 1).is_err());
    let mut reader = source.range(0..4).unwrap();
    let mut other = reader.clone();
    assert!(reader.seek(SeekFrom::Current(-1)).is_err());
    reader.seek(SeekFrom::End(-1)).unwrap();
    let mut data = Vec::new();
    reader.read_to_end(&mut data).unwrap();
    assert_eq!(data, b"I");
    other.read_to_end(&mut data).unwrap();
    assert_eq!(data, b"IMIUI");
    #[cfg(windows)]
    {
        assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
        assert!(fs::rename(&path, dir.path().join("renamed.bak")).is_err());
        source.check().unwrap();
    }
    #[cfg(unix)]
    {
        fs::write(&path, b"truncated").unwrap();
        assert_eq!(source.check().unwrap_err().code, "bak_stale");
        fs::rename(&path, dir.path().join("old.bak")).unwrap();
        fs::write(&path, fixture).unwrap();
        assert_eq!(source.check().unwrap_err().code, "bak_stale");
    }
}

#[test]
fn indexed_tar_skips_large_logical_payloads_and_checks_their_offsets() {
    use std::io::{self, Read, Seek, SeekFrom};
    struct Sparse { position: u64, header: Vec<u8> }
    impl Seek for Sparse {
        fn seek(&mut self, position: SeekFrom) -> io::Result<u64> {
            let SeekFrom::Start(position) = position else { unreachable!() };
            self.position = position;
            Ok(position)
        }
    }
    impl Read for Sparse {
        fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
            bytes.fill(0);
            if self.position < self.header.len() as u64 {
                let start = self.position as usize;
                let count = (self.header.len() - start).min(bytes.len());
                bytes[..count].copy_from_slice(&self.header[start..start + count]);
            }
            self.position += bytes.len() as u64;
            Ok(bytes.len())
        }
    }
    let mut header = Vec::new();
    tar_entry(&mut header, "opaque", b'0', b"");
    let logical = 512 * 1024 * 1024u64;
    header[124..136].copy_from_slice(format!("{logical:011o}\0").as_bytes());
    header[148..156].fill(b' ');
    let checksum: usize = header.iter().map(|byte| usize::from(*byte)).sum();
    header[148..156].copy_from_slice(format!("{checksum:06o}\0 ").as_bytes());
    let mut file = Sparse { position: 0, header };
    let inventory = tar::index(&mut file, logical + 1536, 0, Limits::default()).unwrap();
    assert_eq!(inventory.entries[0].data, 512..512 + logical as usize);
    assert_eq!(inventory.terminator.len(), 1024);
    assert_eq!(tar::index(&mut file, logical, 0, Limits::default()).err().unwrap().code, "bak_tar");
    assert_eq!(tar::index(&mut file, logical + 1536, 0, Limits { max_entry_bytes: MAX_ASSET_BYTES, ..Limits::default() }).err().unwrap().code, "limit");
}

#[test]
fn file_backed_export_streams_both_modes_and_cleans_cancelled_stage() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("source.bak");
    let mut bytes = fixture();
    let offset = header(&bytes).unwrap().payload_offset;
    let records = tar::inventory(&bytes, offset, Limits::default()).unwrap().records;
    let padded = records.iter().find(|r| !r.padding.is_empty()).unwrap();
    bytes[padded.padding.start] = 0xa5;
    bytes.extend([0; 512]);
    fs::write(&input, &bytes).unwrap();
    let backup = Backup::open(&input).unwrap();
    let companion = writer::Companion::Available(std::sync::Arc::from(b"<backup/>".as_slice()));
    for (name, mode) in [("copy", writer::ExportMode::Original), ("reconstruct", writer::ExportMode::Reconstruct)] {
        let out = dir.path().join(name);
        assert!(backup.export_unmodified("source.bak", &out, mode, &companion, true).unwrap().byte_identical);
        assert_eq!(fs::read(out.join("source.bak")).unwrap(), bytes);
        assert_eq!(fs::read(out.join("descript.xml")).unwrap(), b"<backup/>");
    }
    for phase_to_cancel in ["write", "sourceHash", "verify"] {
        let out = dir.path().join("cancelled");
        let result = backup.export_with_progress("source.bak", &out, writer::ExportMode::Reconstruct, &companion, true, |phase, done, _| {
            if phase == phase_to_cancel && (phase != "write" || done > 0) {
                Err(AppError::new("cancelled", "Cancelled test export"))
            } else { Ok(()) }
        });
        assert_eq!(result.err().unwrap().code, "cancelled");
        assert!(!out.exists());
    }
    assert!(!fs::read_dir(dir.path()).unwrap().any(|item| item.unwrap().file_name().to_string_lossy().starts_with(".mts-bak-")));
}

#[test]
fn local_envelope_and_inventory_are_dynamic() {
    for label in ["A", "Temalar — テーマ", "Application label with spaces"] {
        let bytes = finish(envelope(label));
        let header = header(&bytes).unwrap();
        assert_eq!(header.label, label);
        assert_eq!(header.payload_offset, envelope(label).len());
        assert_eq!(&bytes[..header.payload_offset], envelope(label));
    }
    let bytes = fixture();
    let backup = Backup::parse(&bytes, Limits::default()).unwrap();
    assert_eq!(backup.bytes, bytes);
    assert_eq!(backup.view().directories, 1);
    assert!(backup.entries.iter().any(|e| e.path == "apps/private/prefs:android"));
}

#[test]
fn theme_graph_shares_modules_and_keeps_aliases_distinct() {
    let bytes = fixture();
    let backup = Backup::parse(&bytes, Limits::default()).unwrap();
    let a = backup.theme_files(0).unwrap();
    let b = backup.theme_files(1).unwrap();
    assert_eq!(backup.view().themes.len(), 2);
    assert_eq!(backup.title(0), "Synthetic A");
    assert_eq!(backup.title(1), "Synthetic B");
    assert!(matches!(a.root_content, ContentKind::Empty));
    assert_eq!(a.modules.len(), 4);
    assert_eq!(b.modules.len(), 1);
    assert!(matches!(a.modules[0].kind, ContentKind::Zip));
    assert!(matches!(a.modules[1].kind, ContentKind::Jpeg));
    assert!(matches!(a.modules[2].kind, ContentKind::Missing));
    assert!(matches!(a.modules[3].kind, ContentKind::Unknown));
    assert_eq!(a.modules[1].alias, "lockscreen-2");
    assert_eq!(a.modules[0].sha1_matches, Some(true));
    assert_eq!(a.modules[0].size_matches, Some(true));
    assert_eq!(a.modules[2].sha1_matches, None);
    assert_eq!(a.modules[3].size_matches, Some(false));
    assert_eq!(a.modules[3].sha1_matches, Some(false));
    let nested = "lockscreen!/res/manifest.xml";
    assert!(std::sync::Arc::ptr_eq(&a.files[nested], &b.files[nested]));
    assert_eq!(backup.component_bytes(0, 1).unwrap(), b"\xff\xd8\xff\xd9");
    assert!(backup.component_bytes(0, 2).is_err());
    assert!(a.previews.contains(&"preview/example.jpg".to_owned()));
    assert!(a.files.keys().all(|path| !path.contains("private")));
}

#[test]
fn unsupported_envelopes_and_archive_entries_fail_explicitly() {
    for (old, new, code) in [
        ("none\n", "AES-256\n", "bak_encryption"),
        ("\n5\n0\n", "\n5\n1\n", "bak_compression"),
        ("\n5\n", "\n6\n", "bak_header"),
    ] {
        let input = String::from_utf8(envelope("Test")).unwrap().replace(old, new);
        assert_eq!(header(input.as_bytes()).err().unwrap().code, code);
    }
    assert_eq!(header(b"MIUI BACKUP\n").err().unwrap().code, "bak_header");
    assert_eq!(tar::safe_path("a/NUL.txt").unwrap_err().code, "bak_tar");
    assert_eq!(tar::safe_path("a/file:stream").unwrap_err().code, "bak_tar");
    for (path, kind) in [("../escape", b'0'), ("/absolute", b'0'), ("a.link", b'1'), ("a.link", b'2')] {
        let mut bytes = envelope("Test");
        tar_entry(&mut bytes, path, kind, b"");
        assert_eq!(Backup::parse(&finish(bytes), Limits::default()).err().unwrap().code, "bak_tar");
    }
    let mut bytes = envelope("Test");
    tar_entry(&mut bytes, "Dir/a", b'0', b"");
    tar_entry(&mut bytes, "dir/B", b'0', b"");
    assert_eq!(Backup::parse(&finish(bytes), Limits::default()).err().unwrap().code, "bak_tar");
    assert_eq!(Backup::parse(&fixture(), Limits { max_entries: 2, ..Limits::default() }).err().unwrap().code, "limit");
}

#[test]
fn rejects_corrupted_nested_zip() {
    let mut bytes = fixture();
    let data = b"<Lockscreen/>";
    let start = bytes.windows(data.len()).position(|window| window == data).unwrap();
    bytes[start] ^= 1;
    assert_eq!(Backup::parse(&bytes, Limits::default()).err().unwrap().code, "bak_zip");
}

#[test]
fn rejects_identical_zip_names_before_the_index_can_collapse_them() {
    let mut data = zip_to_vec(&[
        WriteEntry { path: "a.png", data: b"one", compression: Compression::Stored },
        WriteEntry { path: "b.png", data: b"two", compression: Compression::Stored },
    ]).unwrap();
    let offsets: Vec<_> = data.windows(5).enumerate().filter_map(|(i, w)| (w == b"b.png").then_some(i)).collect();
    assert_eq!(offsets.len(), 2);
    for offset in offsets { data[offset] = b'a'; }
    let mut budget = Budget { entries: 0, bytes: 0, limits: Limits::default() };
    assert_eq!(unzip(&data, &mut budget).err().unwrap().code, "bak_zip");
}

#[test]
fn reconstruction_reassembles_records_and_preserves_opaque_padding() {
    use writer::ExportMode;
    let mut original = fixture();
    let parsed = header(&original).unwrap();
    let inventory = tar::inventory(&original, parsed.payload_offset, Limits::default()).unwrap();
    let opaque = inventory.records.iter().find(|record| &original[record.payload.clone()] == b"raw").unwrap();
    original[opaque.padding.start] = 0xa5;
    original.extend([0; 512]);
    let mut backup = Backup::parse(&original, Limits::default()).unwrap();
    assert_eq!(backup.records.len(), backup.entries.len() + 1);

    // Obscure the contiguous original envelope and header copies in the backing
    // buffer while leaving the indexed payloads and padding in place.
    backup.bytes[..backup.envelope.len()].fill(0);
    for record in &backup.records {
        backup.bytes[record.payload.start - record.header.len()..record.payload.start].fill(0);
    }
    let mut rebuilt = Vec::new();
    backup.write_unmodified(ExportMode::Reconstruct, &mut rebuilt).unwrap();
    assert_eq!(rebuilt, original);
    let mut direct = Vec::new();
    backup.write_unmodified(ExportMode::Original, &mut direct).unwrap();
    assert_ne!(direct, original);
    assert_eq!(direct, backup.bytes);

    let reopened = Backup::parse(&rebuilt, Limits::default()).unwrap();
    assert_eq!(reopened.theme_files(0).unwrap().modules.len(), 4);
    assert_eq!(reopened.theme_files(1).unwrap().modules.len(), 1);
    let before = inventory.entries.iter().map(|entry| (&entry.path, entry.directory, sha1_smol::Sha1::from(&original[entry.data.clone()]).digest())).collect::<Vec<_>>();
    let after = reopened.entries.iter().map(|entry| (&entry.path, entry.directory, sha1_smol::Sha1::from(&rebuilt[entry.data.clone()]).digest())).collect::<Vec<_>>();
    assert_eq!(before, after);
    assert_eq!(reopened.bytes[opaque.padding.start], 0xa5);
}

#[test]
fn both_export_modes_preserve_backup_and_optional_companion_bytes() {
    use writer::{Companion, ExportMode};
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    fs::create_dir(&source).unwrap();
    let input = source.join("synthetic.bak");
    let original = fixture();
    let xml = b"\xEF\xBB\xBF<?xml version='1.0'?>\r\n<backup pkgSize='unresolved'/>\r\n";
    fs::write(&input, &original).unwrap();
    assert_eq!(Companion::adjacent(&input).status(), "missing");
    fs::write(source.join("descript.xml"), xml).unwrap();
    let companion = Companion::adjacent(&input);
    let backup = Backup::parse(&original, Limits::default()).unwrap();

    for (name, mode, include) in [
        ("original", ExportMode::Original, true),
        ("reconstructed", ExportMode::Reconstruct, true),
        ("omit", ExportMode::Reconstruct, false),
    ] {
        let output = root.path().join(name);
        let result = backup.export_unmodified("synthetic.bak", &output, mode, &companion, include).unwrap();
        assert!(result.byte_identical);
        assert_eq!(result.bytes, original.len());
        assert_eq!(result.tar_records, backup.records.len());
        assert_eq!(fs::read(output.join("synthetic.bak")).unwrap(), original);
        assert_eq!(result.companion_bytes, include.then_some(xml.len()));
        if include {
            assert_eq!(fs::read(output.join("descript.xml")).unwrap(), xml);
        } else {
            assert!(!output.join("descript.xml").exists());
        }
    }
    assert_eq!(fs::read(input).unwrap(), original);
    assert_eq!(fs::read(source.join("descript.xml")).unwrap(), xml);
}

#[test]
fn export_rejects_existing_paths_and_cleans_failed_verification() {
    use writer::{Companion, ExportMode};
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    fs::create_dir(&source).unwrap();
    let bytes = fixture();
    let input = source.join("synthetic.bak");
    fs::write(&input, &bytes).unwrap();
    let companion = Companion::Missing;
    let mut backup = Backup::parse(&bytes, Limits::default()).unwrap();
    for destination in [&source, &input] {
        let result = backup.export_unmodified("synthetic.bak", destination, ExportMode::Original, &companion, true);
        assert_eq!(result.err().unwrap().code, "conflict");
    }
    assert_eq!(fs::read(&input).unwrap(), bytes);
    backup.records.swap(0, 1);
    let output = root.path().join("failed");
    let result = backup.export_unmodified("synthetic.bak", &output, ExportMode::Reconstruct, &companion, true);
    assert_eq!(result.err().unwrap().code, "bak_verify");
    let remaining = fs::read_dir(root.path()).unwrap().map(|entry| entry.unwrap().file_name()).collect::<Vec<_>>();
    assert_eq!(remaining, vec![std::ffi::OsString::from("source")]);
}

#[test]
fn zip_directory_names_can_supply_the_dos_directory_marker() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    zip.add_directory("res/", zip::write::SimpleFileOptions::default()).unwrap();
    let mut bytes = zip.finish().unwrap().into_inner();
    let central = bytes.windows(4).position(|data| data == b"PK\x01\x02").unwrap();
    bytes[central + 5] = 0;
    bytes[central + 38..central + 42].copy_from_slice(&0x20_u32.to_le_bytes());
    let mut budget = Budget { entries: 0, bytes: 0, limits: Limits::default() };
    assert!(unzip(&bytes, &mut budget).unwrap().is_empty());
}

#[test]
fn project_is_read_only_and_detection_keeps_zip_workflows() {
    let mut project = Project::from_bytes(&fixture(), "renamed.zip", None, Limits::default()).unwrap();
    assert_eq!(project.format, PackageFormat::Bak);
    assert_eq!(project.require_editable().unwrap_err().code, "read_only");
    assert_eq!(project.transact("forbidden", |_| Ok(())).unwrap_err().code, "read_only");
    assert_eq!(project.export_entries().err().unwrap().code, "read_only");
    project.select_backup_theme(1).unwrap();
    assert_eq!(snapshot(&project, "main").title, "Synthetic B");
    assert!(project.select_backup_theme(10).is_err());
    assert_eq!(project.title(), "Synthetic B");
    let zip = zip_to_vec(&[WriteEntry { path: "description.xml", data: b"<theme/>", compression: Compression::Stored }]).unwrap();
    assert_eq!(detect(&zip, "backup.bak").unwrap(), PackageFormat::Mtz);
    for (name, format) in [("example.mtz", PackageFormat::Mtz), ("example.zip", PackageFormat::Zip)] {
        let project = Project::from_bytes(&zip, name, None, Limits::default()).unwrap();
        assert_eq!(project.format, format);
        assert!(project.require_editable().is_ok());
        assert!(project.export_entries().is_ok());
    }
}

#[test]
#[ignore = "local private sample only"]
fn inspect_private_bak() {
    let Ok(path) = std::env::var("MTS_PRIVATE_BAK") else { return };
    assert!(std::env::var_os("GITHUB_ACTIONS").is_none(), "Private sample checks must run locally.");
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(inspect_file(Path::new(&path), &dir.path().join("summary.json")).ok(), Some(true));
}
