import { Archive, Check, FolderTree, ImageOff, MonitorSmartphone, Search } from 'lucide-react';
import { useEffect, useMemo, useState, type ReactNode } from 'react';
import { api, resourceUrl } from '../../lib/api';
import type { BackupSnapshot, FileInfo } from '../../lib/types';
import { formatBytes, plural } from '../../lib/format';

export function backupThemeName(theme: BackupSnapshot['themes'][number], index: number) {
  return theme.title.trim() || `Untitled theme ${index + 1}`;
}

function pickLocalized(map: unknown): string | undefined {
  if (!map || typeof map !== 'object') return undefined;
  const record = map as Record<string, unknown>;
  for (const key of ['en_US', 'fallback', 'zh_CN']) {
    const val = record[key];
    if (typeof val === 'string' && val.trim()) return val.trim();
  }
  for (const val of Object.values(record)) {
    if (typeof val === 'string' && val.trim()) return val.trim();
  }
  return undefined;
}

export function BakLibrary({ backup, thumbnail, rootMetadataFile, activeThemeBytes, busy, onSelect, onOpenResources, onOpenPreview, children }: {
  backup: BackupSnapshot;
  thumbnail?: FileInfo;
  rootMetadataFile?: FileInfo;
  activeThemeBytes: number;
  busy: boolean;
  onSelect: (index: number) => void;
  onOpenResources: () => void;
  onOpenPreview: () => void;
  children: ReactNode;
}) {
  const [search, setSearch] = useState('');
  const [authorState, setAuthorState] = useState<{ key: string; author: string | null }>();
  const query = search.trim().toLowerCase();
  const active = backup.themes[backup.activeTheme];
  const titles = new Map<string, number>();
  backup.themes.forEach((theme, index) => { const title = backupThemeName(theme, index); titles.set(title, (titles.get(title) ?? 0) + 1); });
  const results = useMemo(
    () => backup.themes.map((theme, index) => ({ theme, index })).filter(({ theme, index }) =>
      backupThemeName(theme, index).toLowerCase().includes(query) || theme.localId.toLowerCase().includes(query)),
    [backup.themes, query],
  );

  const metaKey = rootMetadataFile ? `${active?.localId ?? ''}:${rootMetadataFile.path}:${rootMetadataFile.rev}` : '';
  useEffect(() => {
    if (!rootMetadataFile || !metaKey) return;
    let live = true;
    void api.fileText(rootMetadataFile.path, 'main', rootMetadataFile.rev).then(
      (res) => {
        if (!live) return;
        try {
          const parsed = JSON.parse(res.text) as Record<string, unknown>;
          const author = pickLocalized(parsed.authors) ?? pickLocalized(parsed.designers) ?? null;
          setAuthorState({ key: metaKey, author });
        } catch {
          setAuthorState({ key: metaKey, author: null });
        }
      },
      () => { if (live) setAuthorState({ key: metaKey, author: null }); },
    );
    return () => { live = false; };
  }, [metaKey, rootMetadataFile]);

  const author = metaKey && authorState?.key === metaKey ? authorState.author : undefined;
  const activePending = active ? (backup.draft.themes[active.localId] ?? 0) : 0;

  return (
    <section className="project-view" aria-label="Theme Library">
      <header className="project-view-header">
        <h1>Theme Library</h1>
        <span className="muted">{results.length} of {plural(backup.themes.length, 'theme')}</span>
        <label className="search library-search">
          <Search />
          <input className="input" type="search" aria-label="Search themes" placeholder="Search themes" value={search} onChange={(event) => setSearch(event.target.value)} />
        </label>
      </header>
      <div className="library-workbench">
        <div className="library-theme-list" aria-label="Backup themes">
          {results.map(({ theme, index }) => {
            const name = backupThemeName(theme, index);
            const selected = index === backup.activeTheme;
            const changes = backup.draft.themes[theme.localId] ?? 0;
            return (
              <button className="library-theme-row" key={theme.localId} type="button" aria-current={selected ? 'true' : undefined} disabled={busy}
                onClick={() => { if (!selected) onSelect(index); }}>
                {selected ? <Check /> : <Archive />}
                <span className="grow ellipsis" title={theme.localId}>{name}{(titles.get(name) ?? 0) > 1 && <small className="muted"> ({index + 1})</small>}</span>
                {changes > 0 && <span className="status-modified">{plural(changes, 'change')}</span>}
              </button>
            );
          })}
          {!results.length && <p className="tree-empty">No themes match this search.</p>}
        </div>
        {active && <section className="library-theme-details" aria-label="Active theme">
          <div className="library-detail-head">
            <div>
              <h2>{backupThemeName(active, backup.activeTheme)}</h2>
              <p className="muted">{active.localId}</p>
            </div>
            <div className="library-detail-actions">
              <button type="button" className="btn btn-sm btn-primary" disabled={busy} onClick={onOpenResources}>
                <FolderTree /> Resources
              </button>
              <button type="button" className="btn btn-sm" disabled={busy} onClick={onOpenPreview}>
                <MonitorSmartphone /> Preview
              </button>
            </div>
          </div>
          {thumbnail ? (
            <div className="library-cover">
              <img src={resourceUrl('main', thumbnail.path, thumbnail.rev)} loading="lazy" alt="Original theme preview" />
            </div>
          ) : (
            <div className="library-cover library-cover-empty"><ImageOff /> No original preview in this theme</div>
          )}
          <dl className="kv library-meta-kv">
            <dt>Author</dt>
            <dd>{author === undefined && rootMetadataFile ? 'Reading metadata…' : author ?? 'Not provided in backup metadata'}</dd>
            <dt>Components</dt>
            <dd>{plural(backup.modules.length, 'component')}</dd>
            <dt>Theme resources</dt>
            <dd>{formatBytes(activeThemeBytes)}</dd>
            <dt>Pending changes</dt>
            <dd>{activePending > 0 ? <span className="status-modified">{plural(activePending, 'pending change')}</span> : 'None in draft'}</dd>
          </dl>
          {children}
        </section>}
      </div>
    </section>
  );
}
