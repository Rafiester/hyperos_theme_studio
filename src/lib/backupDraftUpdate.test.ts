import { describe, expect, it } from 'vitest';
import { mergeBackupDraft } from './backupDraftUpdate';
import type { BackupDraftUpdate, BackupDraftView, FileInfo, ProjectSnapshot } from './types';

const a = { path: 'icons!/a.png', rev: 11, size: 7 } as FileInfo;
const b = { path: 'icons!/b.png', rev: 12, size: 5 } as FileInfo;
const draft: BackupDraftView = { session: 1, projection: 2, generation: 3, total: 0, canUndo: false, canRedo: false, themes: {}, bytes: 0, changes: [] };
const project = { bak: { draft }, dirty: false, files: [a, b], totalBytes: 12 } as ProjectSnapshot;
const edit: BackupDraftUpdate = {
  base: draft, draft: { ...draft, generation: 4, total: 1, canUndo: true },
  files: [{ ...a, rev: 13, size: 10 }], dirty: true, byteDelta: 3,
};

describe('backup draft updates', () => {
  it('changes only supplied files and preserves the original order and unaffected objects', () => {
    const changed = mergeBackupDraft(project, edit)!;
    expect(changed.files.map(file => file.rev)).toEqual([13, 12]);
    expect(changed.files[1]).toBe(b);
    expect(changed.bak?.draft).toBe(edit.draft);
    expect(changed.totalBytes).toBe(15);
    const undone = mergeBackupDraft(changed, { ...edit, base: edit.draft, draft: { ...draft, generation: 5, canRedo: true },
      files: [a], byteDelta: -3, dirty: false });
    expect(undone?.files[0]).toBe(a);
    expect(undone?.totalBytes).toBe(12);
  });

  it('rejects late revisions and a different projection with identical virtual paths', () => {
    expect(mergeBackupDraft(mergeBackupDraft(project, edit)!, edit)).toBeUndefined();
    expect(mergeBackupDraft(project, { ...edit, base: { ...draft, projection: 9 } })).toBeUndefined();
    expect(mergeBackupDraft(project, { ...edit, draft: { ...edit.draft, session: 3 } })).toBeUndefined();
  });

  it('keeps the file array when history only changes for another backup theme', () => {
    const changed = mergeBackupDraft(project, { ...edit, files: [], byteDelta: 0 });
    expect(changed?.files).toBe(project.files);
    expect(changed?.dirty).toBe(true);
  });
});
