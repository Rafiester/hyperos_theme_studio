import type { BackupDraftAnchor, BackupDraftUpdate, FileInfo, ProjectSnapshot } from './types';

export function draftAnchor(project: ProjectSnapshot | null): BackupDraftAnchor | undefined {
  const draft = project?.bak?.draft;
  return draft && { session: draft.session, projection: draft.projection, generation: draft.generation };
}

export function sameDraftProjection(a?: BackupDraftAnchor, b?: BackupDraftAnchor) {
  return !!a && !!b && a.session === b.session && a.projection === b.projection;
}

export function mergeBackupDraft(project: ProjectSnapshot | null, update: BackupDraftUpdate) {
  const current = project?.bak?.draft;
  if (!project?.bak || !sameDraftProjection(current, update.base) || current?.generation !== update.base.generation ||
      !sameDraftProjection(update.base, update.draft) || update.draft.generation <= update.base.generation) return;
  const changed = new Map<string, FileInfo>(update.files.map(file => [file.path, file]));
  const files = changed.size ? project.files.map(file => changed.get(file.path) ?? file) : project.files;
  return {
    ...project, files, bak: { ...project.bak, draft: update.draft },
    dirty: update.dirty, totalBytes: project.totalBytes + update.byteDelta,
  };
}
