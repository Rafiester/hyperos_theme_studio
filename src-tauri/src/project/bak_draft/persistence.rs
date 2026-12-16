//! Local draft container. Metadata identifies resources; payloads contain replacements only.
use super::{editable_xml, replace_image, replace_xml, resource_identity, Edit, Identity, ASSET_LIMIT, DRAFT_LIMIT, MAX_CHANGES, NEXT_SESSION};
use crate::error::{AppError, AppResult};
use crate::package::bak::Backup;
use crate::project::Project;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

const MAGIC: &[u8; 8] = b"MTSDRFT\x01";
const MAX_MANIFEST: usize = 1024 * 1024;
pub(crate) const EXTENSION: &str = "mtsdraft";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    source_sha256: String,
    source_name: String,
    active_theme: String,
    resources: Vec<Record>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    identity: Identity,
    size: usize,
    sha256: String,
}

pub(crate) struct SaveDraft {
    pub session: u64,
    source: Arc<Backup>,
    name: String,
    active_theme: String,
    edits: BTreeMap<Identity, Edit>,
}

fn invalid(message: &'static str) -> AppError { AppError::new("bak_draft_file", message) }

fn check_path(path: &Path) -> AppResult<()> {
    if !path.is_absolute() || !path.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case(EXTENSION)) {
        return Err(invalid("Choose a local .mtsdraft project file."));
    }
    Ok(())
}

fn digest(bytes: &[u8]) -> String { format!("{:x}", Sha256::digest(bytes)) }

fn check_destination(path: &Path) -> AppResult<()> {
    match fs::symlink_metadata(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Ok(metadata) if metadata.is_file() => {
            let mut magic = [0; MAGIC.len()];
            if File::open(path)?.read_exact(&mut magic).is_err() || &magic != MAGIC {
                return Err(invalid("The destination already exists and is not a draft project."));
            }
            Ok(())
        }
        Ok(_) => Err(invalid("The draft destination must be a regular file.")),
        Err(error) => Err(error.into()),
    }
}

impl SaveDraft {
    pub fn capture(project: &Project) -> AppResult<Self> {
        let backup = project.backup.as_ref().ok_or_else(AppError::no_project)?;
        backup.source.check_source()?;
        Ok(Self { session: backup.draft.session, source: backup.source.clone(), name: project.name.clone(),
            active_theme: backup.source.theme_id(backup.theme).to_owned(), edits: backup.draft.edits.clone() })
    }

    pub fn write(&self, destination: &Path) -> AppResult<()> {
        check_path(destination)?;
        check_destination(destination)?;
        let manifest = Manifest {
            source_sha256: self.source.fingerprint()?, source_name: self.name.clone(), active_theme: self.active_theme.clone(),
            resources: self.edits.iter().map(|(id, edit)| Record { identity: id.clone(), size: edit.blob.len(), sha256: digest(&edit.blob.data) }).collect(),
        };
        let header = serde_json::to_vec(&manifest).map_err(|_| invalid("Could not encode the draft manifest."))?;
        if header.len() > MAX_MANIFEST { return Err(invalid("The draft manifest exceeds its size limit.")); }
        let parent = destination.parent().filter(|p| p.is_dir()).ok_or_else(|| invalid("The draft destination folder is missing."))?;
        let (temp, file) = loop {
            let temp = parent.join(format!(".mtsdraft-{}-{}.tmp", std::process::id(), NEXT_SESSION.fetch_add(1, Ordering::Relaxed)));
            match OpenOptions::new().write(true).create_new(true).open(&temp) {
                Ok(file) => break (temp, file),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error.into()),
            }
        };
        let write = (|| -> AppResult<()> {
            let mut output = BufWriter::new(file);
            output.write_all(MAGIC)?;
            output.write_all(&(header.len() as u32).to_le_bytes())?;
            output.write_all(&header)?;
            for edit in self.edits.values() { output.write_all(&edit.blob.data)?; }
            output.flush()?;
            output.get_ref().sync_all()?;
            drop(output);
            self.source.check_source()?;
            check_destination(destination)?;
            fs::rename(&temp, destination)?;
            Ok(())
        })();
        if write.is_err() { let _ = fs::remove_file(temp); }
        write
    }

    pub fn mark_saved(&self, project: &mut Project) {
        if let Some(backup) = project.backup.as_mut().filter(|b| b.draft.session == self.session) {
            backup.draft.saved = self.edits.iter().map(|(id, edit)| (id.clone(), edit.blob.rev)).collect();
            backup.draft.generation += 1;
        }
    }
}

fn read_manifest(path: &Path) -> AppResult<(Manifest, BufReader<File>)> {
    check_path(path)?;
    let file = File::open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || metadata.len() > (12 + MAX_MANIFEST + DRAFT_LIMIT) as u64 {
        return Err(invalid("The draft file exceeds its size limit."));
    }
    let mut input = BufReader::new(file);
    let mut signature = [0; 12];
    input.read_exact(&mut signature)?;
    if &signature[..8] != MAGIC { return Err(invalid("Unsupported draft file format or version.")); }
    let length = u32::from_le_bytes(signature[8..].try_into().unwrap()) as usize;
    if length > MAX_MANIFEST { return Err(invalid("The draft manifest exceeds its size limit.")); }
    let mut header = vec![0; length];
    input.read_exact(&mut header)?;
    let manifest: Manifest = serde_json::from_slice(&header).map_err(|_| invalid("The draft manifest is invalid."))?;
    if manifest.resources.len() > MAX_CHANGES || manifest.resources.windows(2).any(|pair| pair[0].identity >= pair[1].identity) {
        return Err(invalid("The draft manifest repeats a resource or exceeds its edit limit."));
    }
    let payload = manifest.resources.iter().try_fold(0usize, |total, record| {
        (record.size > 0 && record.size <= ASSET_LIMIT).then(|| total.checked_add(record.size)).flatten()
    }).ok_or_else(|| invalid("Invalid draft payload size."))?;
    if payload > DRAFT_LIMIT || (12 + length + payload) as u64 != metadata.len() { return Err(invalid("Draft payload length and manifest differ.")); }
    Ok((manifest, input))
}

pub(crate) fn open(path: &Path, source: PathBuf) -> AppResult<Project> {
    let (manifest, mut input) = read_manifest(path)?;
    let name = source.file_name().and_then(|s| s.to_str()).ok_or_else(|| invalid("Choose the original BAK."))?.to_owned();
    let backup_source = Arc::new(Backup::open(&source)?);
    if backup_source.fingerprint()? != manifest.source_sha256 {
        return Err(AppError::new("bak_fingerprint", "This draft belongs to a different source backup (SHA-256 mismatch)."));
    }
    let view = backup_source.view();
    let mut edits = BTreeMap::new();
    let mut current = None;
    for record in manifest.resources {
        if current.as_ref().is_none_or(|(key, _)| key != &record.identity.theme) {
            let index = view.themes.iter().position(|theme| theme.local_id == record.identity.theme).ok_or_else(|| invalid("A draft theme is absent from the original backup."))?;
            current = Some((record.identity.theme.clone(), backup_source.theme_files(index)?));
        }
        let (_, theme) = current.as_ref().unwrap();
        let id = &record.identity;
        let module = theme.modules.iter().find(|m| m.resource_code == id.code && m.local_id == id.local_id && m.content_path.as_deref() == Some(id.archive.as_str()))
            .ok_or_else(|| invalid("A draft component is absent from the original backup."))?;
        let path = match &id.entry {
            Some(entry) => crate::package::paths::join_nested(&module.alias, entry),
            None => module.files.iter().find(|path| !path.starts_with("metadata/")).cloned().ok_or_else(|| invalid("The original asset is missing."))?,
        };
        if id.entry.as_deref().is_some_and(|entry| !super::safe_member(entry))
            || !resource_identity(&id.theme, &theme.modules, &path).is_some_and(|(actual, count)| &actual == id && count == 1) {
            return Err(invalid("A draft points to an unsupported or shared resource."));
        }
        let original = theme.files.get(&path).ok_or_else(|| invalid("The original asset is missing."))?;
        let mut data = vec![0; record.size];
        input.read_exact(&mut data)?;
        if digest(&data) != record.sha256 { return Err(invalid("The draft asset checksum does not match.")); }
        let replacement = if editable_xml(id) {
            let text = String::from_utf8(data).map_err(|_| invalid("A draft XML asset is not UTF-8."))?;
            replace_xml(id, original, text)?
        } else { replace_image(&path, original, data)? };
        if let Some(blob) = replacement { edits.insert(record.identity, Edit { path, blob }); }
    }
    if input.read(&mut [0; 1])? != 0 { return Err(invalid("Unexpected trailing draft data.")); }
    let start = view.themes.iter().position(|theme| theme.local_id == manifest.active_theme).ok_or_else(|| invalid("The saved active theme no longer exists."))?;
    let theme = backup_source.theme_files(start)?;
    backup_source.check_source()?;
    let mut project = Project::new_empty("");
    project.format = crate::package::format::PackageFormat::Bak;
    project.name = name;
    project.source_path = Some(source.clone());
    project.install_backup_theme(backup_source, start, theme);
    let backup = project.backup.as_mut().unwrap();
    backup.companion = crate::package::bak::writer::Companion::adjacent(&source);
    backup.draft.saved = edits.iter().map(|(id, edit)| (id.clone(), edit.blob.rev)).collect();
    backup.draft.edits = edits;
    project.project_bak_draft();
    Ok(project)
}
