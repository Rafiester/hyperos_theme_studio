import { useEffect, useState } from 'react';
import { api, originalPreviewFiles, resourceUrl } from '../../lib/api';
import type { FileInfo, ProjectSnapshot } from '../../lib/types';

export function previewImageUrl(file: FileInfo, mode: 'statusbar' | 'controlcenter' | 'screenasset' | 'wallpaper' | 'screenfont' = 'statusbar') {
  return `${resourceUrl('main', file.path, file.rev)}&${mode}=1`;
}

/** Preview metadata only. BAK bytes stay in the native decoded cache. */
function memoByRevision<T>(limit: number, load: (file: FileInfo, original: boolean) => Promise<T>) {
  const entries = new Map<string, Promise<T>>();
  return (file: FileInfo, original: boolean) => {
    const key = `${file.rev}:${file.path}`;
    const known = entries.get(key);
    if (known) {
      entries.delete(key);
      entries.set(key, known);
      return known;
    }
    const pending = load(file, original).catch(error => {
      if (entries.get(key) === pending) entries.delete(key);
      throw error;
    });
    entries.set(key, pending);
    const oldest = entries.keys().next().value;
    if (entries.size > limit && oldest !== undefined) entries.delete(oldest);
    return pending;
  };
}

export const readPreviewText = memoByRevision(8, async (file, original) => {
  const text = await api.fileText(file.path, 'main', file.rev, original);
  if (text.rev !== file.rev) throw new Error('The resource revision changed.');
  return text;
});

export const readPreviewNinePatch = memoByRevision(64, (file, original) =>
  api.ninepatchInfo('main', file.path, file.rev, original, true));

export function backupPreviewScope(project: ProjectSnapshot) {
  return project.bak ? `${project.bak.draft.session}:${project.bak.draft.projection}` : project.sourcePath ?? project.name;
}

export function useOriginalPreview(project: ProjectSnapshot, enabled: boolean, relevant: (path: string) => boolean) {
  // A draft edit never changes the BAK baseline. MTZ saving can change its baseline.
  const scope = project.bak ? backupPreviewScope(project) : project;
  const active = project.bak?.themes[project.bak.activeTheme]?.localId;
  const pristine = project.bak ? !project.bak.draft.themes[active ?? ''] : !project.dirty && project.removed.length === 0;
  const [baseline, setBaseline] = useState<{ scope: typeof scope; files?: FileInfo[] }>();
  useEffect(() => {
    if (!enabled) {
      setBaseline(undefined);
      return;
    }
    let current = true;
    async function load() {
      if (pristine) {
        setBaseline({ scope, files: project.files });
        return;
      }
      const files = project.files.filter(file => file.status === 'original' && relevant(file.path));
      const paths = [...project.removed, ...project.files.filter(file => file.status === 'modified').map(file => file.path)].filter(relevant);
      for (let i = 0; i < paths.length && current; i += 256) files.push(...await originalPreviewFiles(paths.slice(i, i + 256)));
      if (current) setBaseline({ scope, files });
    }
    void load().catch(() => { if (current) setBaseline({ scope }); });
    return () => { current = false; };
  }, [enabled, scope, relevant]);
  return {
    files: enabled ? (baseline?.scope === scope ? baseline.files : pristine ? project.files : undefined) : undefined,
    failed: enabled && baseline?.scope === scope && !baseline.files,
  };
}
