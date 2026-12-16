//! Session-local BAK transactions. The archive and its component indexes stay immutable.
use super::{BackupProject, Project};
use crate::error::{AppError, AppResult};
use crate::package::bak::ContentKind;
use crate::package::blob::{Blob, BlobRef, Compression};
use crate::package::{metadata, ninepatch, paths};
use serde::Serialize;
use std::collections::{BTreeMap, VecDeque};
use std::io::Cursor;
use std::sync::atomic::{AtomicU64, Ordering};
pub(crate) mod persistence;

pub(crate) const ASSET_LIMIT: usize = 8 * 1024 * 1024;
pub(crate) const XML_LIMIT: usize = 1024 * 1024;
pub(crate) const DRAFT_LIMIT: usize = 32 * 1024 * 1024;
const HISTORY_LIMIT: usize = 64 * 1024 * 1024;
const MAX_TRANSACTIONS: usize = 64;
const MAX_CHANGES: usize = 256;
static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Identity {
    pub theme: String,
    pub code: String,
    pub local_id: String,
    pub archive: String,
    pub entry: Option<String>,
}

#[derive(Clone)]
struct Edit {
    path: String,
    blob: BlobRef,
}

struct Delta {
    identity: Identity,
    before: Option<Edit>,
    after: Option<Edit>,
}

struct Transaction {
    changes: Vec<Delta>,
    cost: usize,
}

pub(crate) struct Draft {
    pub session: u64,
    pub projection: u64,
    pub generation: u64,
    edits: BTreeMap<Identity, Edit>,
    undo: VecDeque<Transaction>,
    redo: Vec<Transaction>,
    undo_bytes: usize,
    projected: Vec<String>,
    saved: BTreeMap<Identity, u64>,
    pub(crate) plan: Option<Plan>,
}

pub(crate) struct Candidate {
    pub path: String,
    pub rev: u64,
    pub identity: Identity,
    pub replacement: Option<BlobRef>,
}

pub(crate) struct Plan {
    pub id: u64,
    pub candidates: Vec<Candidate>,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct DraftChangeView {
    identity: Identity,
    path: String,
    bytes: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DraftView {
    session: u64,
    projection: u64,
    generation: u64,
    total: usize,
    can_undo: bool,
    can_redo: bool,
    themes: BTreeMap<String, usize>,
    bytes: usize,
    changes: Vec<DraftChangeView>,
}

impl Default for Draft {
    fn default() -> Self {
        Self { session: NEXT_SESSION.fetch_add(1, Ordering::Relaxed), projection: 0, generation: 0, edits: BTreeMap::new(), undo: VecDeque::new(), redo: Vec::new(), undo_bytes: 0, projected: Vec::new(), saved: BTreeMap::new(), plan: None }
    }
}

impl Draft {
    pub fn dirty(&self) -> bool { !self.edits.is_empty() }

    pub fn unsaved(&self) -> bool {
        self.saved.len() != self.edits.len() || self.edits.iter().any(|(id, edit)| self.saved.get(id) != Some(&edit.blob.rev))
    }

    pub fn view(&self) -> DraftView {
        let mut themes = BTreeMap::new();
        for identity in self.edits.keys() { *themes.entry(identity.theme.clone()).or_default() += 1; }
        DraftView { session: self.session, projection: self.projection, generation: self.generation, total: self.edits.len(), can_undo: !self.undo.is_empty(), can_redo: !self.redo.is_empty(), themes,
            bytes: self.edits.values().map(|edit| edit.blob.len()).sum(),
            changes: self.edits.iter().map(|(identity, edit)| DraftChangeView { identity: identity.clone(), path: edit.path.clone(), bytes: edit.blob.len() }).collect(),
        }
    }

    pub fn projected_paths(&self) -> &[String] { &self.projected }

    pub(crate) fn draft_entries(&self) -> Vec<(Identity, String, BlobRef)> {
        self.edits.iter().map(|(id, edit)| (id.clone(), edit.path.clone(), edit.blob.clone())).collect()
    }

    fn apply(&mut self, transaction: &Transaction, forward: bool) {
        for delta in &transaction.changes {
            let value = if forward { &delta.after } else { &delta.before };
            match value {
                Some(value) => { self.edits.insert(delta.identity.clone(), value.clone()); }
                None => { self.edits.remove(&delta.identity); }
            }
        }
    }

    fn check_budget(&self, changes: &[Delta]) -> AppResult<()> {
        let count = self.edits.len() + changes.iter().filter(|c| c.before.is_none()).count() - changes.iter().filter(|c| c.after.is_none()).count();
        let bytes = self.edits.values().map(|e| e.blob.data.capacity()).sum::<usize>()
            + changes.iter().filter_map(|c| c.after.as_ref()).map(|e| e.blob.data.capacity()).sum::<usize>()
            - changes.iter().filter_map(|c| c.before.as_ref()).map(|e| e.blob.data.capacity()).sum::<usize>();
        if bytes > DRAFT_LIMIT || count > MAX_CHANGES {
            return Err(AppError::new("limit", "The draft limit is 32 MiB and 256 changed resources. Export or reset some changes first."));
        }
        Ok(())
    }

    fn commit(&mut self, changes: Vec<Delta>) -> AppResult<()> {
        if changes.is_empty() { return Ok(()); }
        self.check_budget(&changes)?;
        let cost = changes.iter().flat_map(|c| [&c.before, &c.after]).filter_map(Option::as_ref).map(|e| e.blob.data.capacity()).sum();
        let transaction = Transaction { changes, cost };
        self.apply(&transaction, true);
        self.plan = None;
        self.redo.clear();
        self.undo_bytes += cost;
        self.undo.push_back(transaction);
        while self.undo_bytes > HISTORY_LIMIT || self.undo.len() > MAX_TRANSACTIONS {
            self.undo_bytes -= self.undo.pop_front().unwrap().cost;
        }
        Ok(())
    }
}

impl BackupProject {
    pub fn resource_identity(&self, path: &str) -> Option<(Identity, usize)> {
        resource_identity(self.source.theme_id(self.theme), &self.modules, path)
    }
}

fn resource_identity(theme: &str, modules: &[crate::package::bak::ModuleView], path: &str) -> Option<(Identity, usize)> {
        let (outer, entry) = paths::split_nested(path);
        let alias = if entry.is_some() { outer } else { outer.split_once('/')?.0 };
        let module = modules.iter().find(|m| m.alias == alias && m.files.iter().any(|p| p == path))?;
        match (&module.kind, entry) {
            (ContentKind::Zip, Some(_)) | (ContentKind::Jpeg | ContentKind::Png | ContentKind::Unknown, None) => {},
            _ => return None,
        }
        Some((Identity {
            theme: theme.to_owned(), code: module.resource_code.clone(),
            local_id: module.local_id.clone(), archive: module.content_path.clone()?, entry: entry.map(str::to_owned),
        }, module.owners))
}

impl Project {
    pub(crate) fn draft_target(&self, path: &str, rev: u64) -> AppResult<(Identity, BlobRef)> {
        let backup = self.backup.as_ref().ok_or_else(AppError::no_project)?;
        backup.source.check_source()?;
        let (identity, owners) = backup.resource_identity(path).ok_or_else(|| AppError::new("read_only", "This backup resource is read-only."))?;
        if identity.entry.as_deref().is_some_and(|entry| !safe_member(entry)) { return Err(AppError::new("read_only", "This backup resource is read-only.")); }
        if owners > 1 {
            return Err(AppError::new("bak_shared_component", format!("This component is shared by {owners} themes and is read-only.")));
        }
        if self.files.get(path).is_none_or(|blob| blob.rev != rev) { return Err(stale()); }
        Ok((identity, self.baseline.get(path).cloned().ok_or_else(stale)?))
    }

    pub(crate) fn apply_bak_resource(&mut self, path: &str, rev: u64, expected: &Identity, replacement: Option<BlobRef>) -> AppResult<()> {
        self.apply_candidates(&[Candidate { path: path.to_owned(), rev, identity: expected.clone(), replacement }])
    }

    fn deltas(&self, candidates: &[Candidate]) -> AppResult<Vec<Delta>> {
        let mut seen = std::collections::BTreeSet::new();
        let mut changes = Vec::new();
        let draft = &self.backup.as_ref().ok_or_else(stale)?.draft;
        for candidate in candidates {
            let (identity, _) = self.draft_target(&candidate.path, candidate.rev)?;
            if identity != candidate.identity { return Err(stale()); }
            if !seen.insert(identity.clone()) { return Err(AppError::invalid("The plan repeats a destination resource.")); }
            let before = draft.edits.get(&identity).cloned();
            if before.is_none() && candidate.replacement.is_none() { continue; }
            let after = candidate.replacement.as_ref().map(|blob| Edit { path: candidate.path.clone(), blob: blob.clone() });
            changes.push(Delta { identity, before, after });
        }
        Ok(changes)
    }

    pub(crate) fn stage_candidates(&mut self, candidates: Vec<Candidate>) -> AppResult<u64> {
        let changes = self.deltas(&candidates)?;
        let draft = &mut self.backup.as_mut().unwrap().draft;
        draft.check_budget(&changes)?;
        let preview = candidates.iter().filter_map(|item| item.replacement.as_ref()).map(|blob| blob.data.capacity()).sum::<usize>();
        let active = draft.edits.values().map(|edit| edit.blob.data.capacity()).sum::<usize>();
        if preview + active > DRAFT_LIMIT { return Err(AppError::new("limit", "The draft and preview together exceed 32 MiB.")); }
        let id = NEXT_SESSION.fetch_add(1, Ordering::Relaxed);
        draft.plan = Some(Plan { id, candidates });
        Ok(id)
    }

    pub(crate) fn apply_candidates(&mut self, candidates: &[Candidate]) -> AppResult<()> {
        let changes = self.deltas(candidates)?;
        self.backup.as_mut().unwrap().draft.commit(changes)?;
        self.project_bak_draft();
        Ok(())
    }

    pub(crate) fn change_bak_draft(&mut self, session: u64, action: DraftAction, target: Option<(&str, u64)>) -> AppResult<()> {
        let backup = self.backup.as_ref().filter(|b| b.draft.session == session).ok_or_else(stale)?;
        backup.source.check_source()?;
        let identity = if matches!(action, DraftAction::Reset | DraftAction::ResetComponent) {
            let (path, rev) = target.ok_or_else(stale)?;
            Some(self.draft_target(path, rev)?.0)
        } else { None };
        let theme = backup.source.theme_id(backup.theme).to_owned();
        let draft = &mut self.backup.as_mut().unwrap().draft;
        draft.plan = None;
        match action {
            DraftAction::Undo => if let Some(transaction) = draft.undo.pop_back() {
                draft.undo_bytes -= transaction.cost;
                draft.apply(&transaction, false);
                draft.redo.push(transaction);
            },
            DraftAction::Redo => if let Some(transaction) = draft.redo.pop() {
                draft.apply(&transaction, true);
                draft.undo_bytes += transaction.cost;
                draft.undo.push_back(transaction);
            },
            DraftAction::Reset | DraftAction::ResetComponent => {
                let identity = identity.as_ref().unwrap();
                let changes = draft.edits.iter().filter(|(key, _)| {
                    if matches!(action, DraftAction::ResetComponent) {
                        key.theme == identity.theme && key.code == identity.code && key.local_id == identity.local_id && key.archive == identity.archive
                    } else { *key == identity }
                }).map(|(key, edit)| Delta { identity: key.clone(), before: Some(edit.clone()), after: None }).collect();
                draft.commit(changes)?;
            },
            DraftAction::Discard => {
                draft.edits.clear();
                draft.undo.clear();
                draft.redo.clear();
                draft.undo_bytes = 0;
                draft.saved.clear();
            }
            DraftAction::ResetTheme => {
                let changes = draft.edits.iter().filter(|(id, _)| id.theme == theme)
                    .map(|(id, edit)| Delta { identity: id.clone(), before: Some(edit.clone()), after: None }).collect();
                draft.commit(changes)?;
            }
        }
        self.project_bak_draft();
        Ok(())
    }

    pub(super) fn project_bak_draft(&mut self) {
        let backup = self.backup.as_mut().unwrap();
        backup.draft.generation += 1;
        for path in backup.draft.projected.drain(..) {
            if let Some(original) = self.baseline.get(&path) { self.files.insert(path, original.clone()); }
        }
        let mut projected = Vec::new();
        for (identity, edit) in &backup.draft.edits {
            if backup.source.theme_id(backup.theme) == identity.theme
                && backup.resource_identity(&edit.path).is_some_and(|(candidate, _)| candidate == *identity) {
                self.files.insert(edit.path.clone(), edit.blob.clone());
                projected.push(edit.path.clone());
            }
        }
        backup.draft.projected = projected;
    }
}

#[derive(Clone, Copy, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum DraftAction { Undo, Redo, Reset, ResetComponent, ResetTheme, Discard }

pub(crate) fn stale() -> AppError { AppError::new("bak_stale", "The selected backup resource changed. Select it again.") }

pub(crate) fn editable_xml(identity: &Identity) -> bool {
    identity.entry.as_ref().is_some_and(|entry| {
        matches!(paths::extension(entry).as_str(), "xml" | "maml") && safe_member(entry)
    })
}

pub(crate) fn safe_member(path: &str) -> bool {
    !path.split('/').any(|segment| {
        matches!(segment.split('.').next().unwrap_or_default().to_ascii_lowercase().as_str(),
            "rights" | "entitlement" | "entitlements" | "accounts" | "cookies" | "preferences" | "shared_prefs" | "databases")
    })
}

fn image_info(data: &[u8], format: &str) -> AppResult<(u32, u32, u8)> {
    if format == "PNG" {
        let (width, height, rgba) = ninepatch::inspect_experimental_png(data)?;
        let alpha = rgba.chunks_exact(4).map(|p| match p[3] { 255 => 0, 0 => 1, _ => 2 }).max().unwrap_or(0);
        Ok((width, height, alpha))
    } else {
        let mut reader = image::ImageReader::with_format(Cursor::new(data), image::ImageFormat::Jpeg);
        let (width, height) = image::ImageReader::with_format(Cursor::new(data), image::ImageFormat::Jpeg).into_dimensions()
            .map_err(|_| AppError::invalid("Invalid JPEG header."))?;
        if u64::from(width) * u64::from(height) > 4 * 1024 * 1024 { return Err(AppError::new("limit", "The image exceeds four megapixels.")); }
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(width);
        limits.max_image_height = Some(height);
        limits.max_alloc = Some(64 * 1024 * 1024);
        reader.limits(limits);
        reader.decode().map_err(|_| AppError::invalid("Invalid JPEG image."))?;
        Ok((width, height, 0))
    }
}

pub(crate) fn replace_image(path: &str, original: &BlobRef, bytes: Vec<u8>) -> AppResult<Option<BlobRef>> {
    if path.to_ascii_lowercase().ends_with(".9.png") {
        return Err(AppError::new("bak_ninepatch", "Nine-patch images are read-only."));
    }
    let original = original.load(ASSET_LIMIT as u64)?;
    let format = original.probe().format.filter(|format| matches!(*format, "PNG" | "JPEG"))
        .ok_or_else(|| AppError::invalid("Choose an existing PNG or JPEG resource."))?;
    if bytes.len() > ASSET_LIMIT || crate::package::blob::probe_bytes(&bytes).format != Some(format) {
        return Err(AppError::invalid("The replacement must use the original image format and be at most 8 MiB."));
    }
    let (width, height, alpha) = image_info(&original.data, format)?;
    let (new_w, new_h, new_alpha) = image_info(&bytes, format)?;
    if (width, height) != (new_w, new_h) {
        return Err(AppError::new("bak_dimensions", format!("Choose an image with dimensions {width} × {height}.")));
    }
    if alpha != new_alpha { return Err(AppError::new("bak_transparency", "The image must preserve the original transparency class.")); }
    Ok((original.data != bytes).then(|| Blob::new(bytes, Compression::Stored)))
}

fn validate_xml(text: &str) -> AppResult<()> {
    use quick_xml::{events::Event, Reader};
    let invalid = |message| AppError::new("xml_invalid", message);
    metadata::check_well_formed(text).map_err(invalid)?;
    let invalid = || AppError::new("xml_invalid", "Use well-formed UTF-8 XML without a document type or external entities.");
    if text.chars().any(|c| matches!(c, '\0'..='\u{8}' | '\u{b}' | '\u{c}' | '\u{e}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}')) {
        return Err(invalid());
    }
    let invalid_attributes = |element: &quick_xml::events::BytesStart<'_>| element.attributes().any(|attribute| {
        attribute.ok().is_none_or(|attribute| {
            attribute.value.contains('<') || quick_xml::escape::unescape(&attribute.value).is_err()
        })
    });
    let mut reader = Reader::from_str(text.trim_start_matches('\u{feff}'));
    let mut depth = 0usize;
    loop {
        match reader.read_event().map_err(|_| invalid())? {
            Event::Start(e) => {
                depth += 1;
                if depth > 128 || invalid_attributes(&e) { return Err(invalid()); }
            }
            Event::Empty(e) if invalid_attributes(&e) => return Err(invalid()),
            Event::End(_) => depth -= 1,
            Event::Text(e) if depth == 0 && e.as_ref().bytes().any(|b| !b.is_ascii_whitespace()) => return Err(invalid()),
            Event::CData(_) | Event::GeneralRef(_) if depth == 0 => return Err(invalid()),
            Event::GeneralRef(e) => {
                let name = e.as_ref();
                if quick_xml::escape::unescape(&format!("&{name};")).is_err() { return Err(invalid()); }
            }
            Event::Decl(e) => {
                if let Some(encoding) = e.encoding() {
                    if !encoding.map_err(|_| invalid())?.eq_ignore_ascii_case("UTF-8") { return Err(invalid()); }
                }
            }
            Event::DocType(_) => return Err(invalid()),
            Event::Eof => break,
            _ => {},
        }
    }
    Ok(())
}

pub(crate) fn replace_xml(identity: &Identity, original: &BlobRef, text: String) -> AppResult<Option<BlobRef>> {
    if !editable_xml(identity) {
        return Err(AppError::new("read_only", "Only nested theme XML and MAML resources can be edited."));
    }
    let original = original.load(XML_LIMIT as u64)?;
    let old = std::str::from_utf8(&original.data).map_err(|_| AppError::new("read_only", "Only UTF-8 XML can be edited."))?;
    validate_xml(old)?;
    if text.len() + 3 > XML_LIMIT { return Err(AppError::new("limit", "The XML draft exceeds 1 MiB.")); }
    let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
    validate_xml(text)?;
    let bytes = if old.starts_with('\u{feff}') { format!("\u{feff}{text}").into_bytes() } else { text.as_bytes().to_vec() };
    Ok((original.data != bytes).then(|| Blob::new(bytes, Compression::Stored)))
}

#[cfg(test)]
#[test]
fn draft_limits_and_history_eviction_preserve_current_changes() {
    let mut draft = Draft::default();
    let blob = Blob::new(vec![1], Compression::Stored);
    let identity = |i: usize| Identity { theme: "a".into(), code: "icons".into(), local_id: "icon".into(), archive: "source".into(), entry: Some(format!("{i}.png")) };
    let edit = || Edit { path: "icons!/image.png".into(), blob: blob.clone() };
    for i in 0..MAX_CHANGES { draft.commit(vec![Delta { identity: identity(i), before: None, after: Some(edit()) }]).unwrap(); }
    assert_eq!(draft.undo.len(), MAX_TRANSACTIONS);
    assert_eq!(draft.edits.len(), MAX_CHANGES);
    assert_eq!(draft.commit(vec![Delta { identity: identity(MAX_CHANGES), before: None, after: Some(edit()) }]).unwrap_err().code, "limit");
    assert_eq!(draft.edits.len(), MAX_CHANGES);
    let mut draft = Draft::default();
    let big = Blob::new(vec![0; ASSET_LIMIT], Compression::Stored);
    let change = |i| Delta { identity: identity(i), before: None, after: Some(Edit { path: format!("{i}.png"), blob: big.clone() }) };
    for i in 0..4 { draft.commit(vec![change(i)]).unwrap(); }
    assert_eq!(draft.commit(vec![change(4)]).unwrap_err().code, "limit");
    assert_eq!(draft.edits.len(), 4);
}
