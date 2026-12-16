//! Serializable views of a project for the UI. File contents are never sent
//! here; previews load through the `themeres:` protocol and text through
//! dedicated commands.

use super::classify::{component_of, density_of, kind_of, ComponentDef, COMPONENTS};
use super::history::HistoryItem;
use super::{Attribution, Project};
use crate::package::archive::ImportReport;
use crate::package::bak::{BackupView, ContentKind, ModuleView};
use crate::package::blob::{Blob, Compression};
use crate::package::format::PackageFormat;
use crate::package::paths::NESTED_SEP;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileInfo {
    pub path: String,
    pub size: usize,
    pub kind: &'static str,
    pub component: &'static str,
    pub format: Option<&'static str>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub nine_patch: bool,
    pub density: Option<&'static str>,
    /// `original`, `modified` or `added` relative to the last open/save.
    pub status: &'static str,
    pub rev: u64,
    pub compression: Compression,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContainerInfo {
    pub name: String,
    pub component: &'static str,
    pub files: usize,
    pub bytes: usize,
    pub status: &'static str,
    pub original_bytes: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectSnapshot {
    pub format: PackageFormat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bak: Option<BackupSnapshot>,
    pub slot: &'static str,
    pub name: String,
    pub title: String,
    pub source_path: Option<String>,
    pub dirty: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_label: Option<String>,
    pub redo_label: Option<String>,
    pub files: Vec<FileInfo>,
    pub containers: Vec<ContainerInfo>,
    pub removed: Vec<String>,
    pub total_bytes: usize,
    pub history: Vec<HistoryItem>,
    pub import_report: Option<ImportReport>,
    pub attributions: Vec<Attribution>,
    pub components: &'static [ComponentDef],
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupSnapshot {
    #[serde(flatten)]
    pub source: BackupView,
    pub active_theme: usize,
    pub companion_status: &'static str,
    pub modules: Vec<ModuleView>,
    pub previews: Vec<String>,
    pub root_metadata: String,
    pub root_content: ContentKind,
    pub(crate) draft: super::bak_draft::DraftView,
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DraftAnchor {
    session: u64,
    projection: u64,
    generation: u64,
}

impl From<&super::bak_draft::Draft> for DraftAnchor {
    fn from(draft: &super::bak_draft::Draft) -> Self {
        Self { session: draft.session, projection: draft.projection, generation: draft.generation }
    }
}

pub(crate) struct DraftBefore {
    anchor: DraftAnchor,
    files: BTreeMap<String, crate::package::blob::BlobRef>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DraftUpdate {
    base: DraftAnchor,
    draft: super::bak_draft::DraftView,
    files: Vec<FileInfo>,
    byte_delta: i64,
    dirty: bool,
}

#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum DraftReply {
    Update(DraftUpdate),
    Full(Box<ProjectSnapshot>),
}

impl DraftBefore {
    pub fn capture(project: &Project, base: Option<DraftAnchor>) -> Option<Self> {
        let anchor = base?;
        let draft = &project.backup.as_ref()?.draft;
        if anchor != DraftAnchor::from(draft) || !project.containers.is_empty() {
            return None;
        }
        let files = draft.projected_paths().iter()
            .filter_map(|path| project.files.get(path).map(|blob| (path.clone(), blob.clone())))
            .collect();
        Some(Self { anchor, files })
    }

    fn update(self, project: &Project) -> Option<DraftUpdate> {
        let draft = &project.backup.as_ref()?.draft;
        if draft.session != self.anchor.session || draft.projection != self.anchor.projection { return None; }
        let paths = self.files.keys().chain(draft.projected_paths()).collect::<BTreeSet<_>>();
        let mut files = Vec::new();
        let mut byte_delta = 0;
        for path in paths {
            let baseline = project.baseline.get(path)?;
            let before = self.files.get(path).unwrap_or(baseline);
            let after = project.files.get(path)?;
            if Arc::ptr_eq(before, after) { continue; }
            let status = if Arc::ptr_eq(after, baseline) { "original" } else { "modified" };
            byte_delta += after.len() as i64 - before.len() as i64;
            files.push(file_info(path, after, after.rev, status));
        }
        Some(DraftUpdate { base: self.anchor, draft: draft.view(), files, byte_delta, dirty: project.is_dirty() })
    }
}

pub(crate) fn draft_reply(project: &Project, before: Option<DraftBefore>) -> DraftReply {
    match before.and_then(|before| before.update(project)) {
        Some(update) => DraftReply::Update(update),
        None => DraftReply::Full(Box::new(snapshot(project, "main"))),
    }
}

pub fn file_info(path: &str, blob: &Blob, revision: u64, status: &'static str) -> FileInfo {
    let probe = blob.probe();
    FileInfo {
        path: path.to_owned(), size: blob.len(), kind: kind_of(path, probe), component: component_of(path),
        format: probe.format, width: probe.width, height: probe.height,
        nine_patch: path.to_ascii_lowercase().ends_with(".9.png"), density: density_of(path),
        status, rev: revision, compression: blob.compression,
    }
}

pub fn snapshot(project: &Project, slot: &'static str) -> ProjectSnapshot {
    let mut total = 0usize;
    let files: Vec<FileInfo> = project
        .files
        .iter()
        .map(|(path, blob)| {
            total += blob.len();
            let status = match project.baseline.get(path) {
                Some(base) if Arc::ptr_eq(base, blob) => "original",
                Some(_) => "modified",
                None => "added",
            };
            file_info(path, blob, blob.rev, status)
        })
        .collect();
    let containers = project
        .containers
        .iter()
        .map(|(name, container)| {
            let prefix = format!("{name}{NESTED_SEP}");
            let children: Vec<&FileInfo> = files
                .iter()
                .filter(|f| f.path.starts_with(&prefix))
                .collect();
            let changed = children.iter().any(|f| f.status != "original")
                || children.len() != container.original_children.len();
            ContainerInfo {
                name: name.clone(),
                component: component_of(name),
                files: children.len(),
                bytes: children.iter().map(|f| f.size).sum(),
                status: if container.original.is_none() {
                    "added"
                } else if changed {
                    "modified"
                } else {
                    "original"
                },
                original_bytes: container.original.as_ref().map(|b| b.data.len()),
            }
        })
        .collect();
    let mut removed: Vec<String> = project
        .baseline
        .keys()
        .filter(|k| !project.files.contains_key(*k))
        .cloned()
        .collect();
    removed.sort();
    ProjectSnapshot {
        format: project.format,
        bak: project.backup.as_ref().map(|backup| BackupSnapshot {
            source: backup.source.view(),
            active_theme: backup.theme,
            companion_status: backup.companion.status(),
            modules: backup.modules.clone(),
            previews: backup.previews.clone(),
            root_metadata: backup.root_metadata.clone(),
            root_content: backup.root_content,
            draft: backup.draft.view(),
        }),
        slot,
        name: project.name.clone(),
        title: project.title(),
        source_path: project
            .source_path
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned()),
        dirty: slot == "main" && project.is_dirty(),
        can_undo: !project.history.undo.is_empty(),
        can_redo: !project.history.redo.is_empty(),
        undo_label: project.history.undo.last().map(|c| c.label.clone()),
        redo_label: project.history.redo.last().map(|c| c.label.clone()),
        files,
        containers,
        removed,
        total_bytes: total,
        history: project.history.items(),
        import_report: project.import_report.clone(),
        attributions: project.attributions.clone(),
        components: COMPONENTS,
    }
}
