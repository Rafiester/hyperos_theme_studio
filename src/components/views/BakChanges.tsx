import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import {
  Archive, Download, ExternalLink, FileClock, FolderTree, Layers, Redo2, RotateCcw, Search, Trash2, Undo2,
} from 'lucide-react';
import { api, errorMessage, resourceUrl } from '../../lib/api';
import { dimensions, formatBytes, plural } from '../../lib/format';
import { fileName } from '../../lib/paths';
import type { BackupAssetInfo, BackupSnapshot, FileInfo } from '../../lib/types';
import * as actions from '../../state/actions';
import { kindIcon } from '../common/icons';
import { ResourcePath } from '../common/ResourcePath';
import { ViewportZoom } from '../common/ViewportZoom';
import { backupThemeName } from './BakLibrary';
import { TextDiffView } from './TextDiffView';

type ChangeEntry = BackupSnapshot['draft']['changes'][number];
type KindFilter = 'all' | 'image' | 'xml';
type CompareMode = 'compare' | 'original' | 'effective';

function changeKey(change: ChangeEntry) {
  return `${change.identity.theme}\0${change.identity.code}\0${change.identity.localId}\0${change.path}`;
}

export function BakChanges({
  backup,
  fileIndex,
  busy,
  editing,
  onSelectTheme,
  onOpenResource,
  onOpenResourcesSection,
  onOpenTools,
}: {
  backup: BackupSnapshot;
  fileIndex: Map<string, FileInfo>;
  busy: boolean;
  editing: boolean;
  onSelectTheme: (index: number) => void;
  onOpenResource: (path: string, editXml?: boolean) => void;
  onOpenResourcesSection: () => void;
  onOpenTools: (mode: 'batch' | 'mix') => void;
}) {
  const activeRoot = backup.themes[backup.activeTheme]?.localId ?? '';
  const [scope, setScope] = useState<'active' | 'all'>('active');
  const [search, setSearch] = useState('');
  const [kindFilter, setKindFilter] = useState<KindFilter>('all');
  const [selectedKey, setSelectedKey] = useState<string>('');
  const [assetInfo, setAssetInfo] = useState<{ projection: number; file: BackupAssetInfo }>();
  const [assetError, setAssetError] = useState<{ projection: number; key: string; message: string }>();
  const [textState, setTextState] = useState<{
    projection: number;
    path: string;
    rev: number;
    before?: string;
    after?: string;
    error?: string;
  }>();
  const [compareMode, setCompareMode] = useState<CompareMode>('compare');
  const [bg, setBg] = useState<'checker' | 'bg-dark' | 'bg-light'>('checker');
  const [zoom, setZoom] = useState<number | 'fit'>('fit');
  const stageRef = useRef<HTMLDivElement>(null);
  const [box, setBox] = useState({ w: 640, h: 420 });

  const projection = backup.draft.projection;
  const query = search.trim().toLowerCase();

  const themeTitleByLocalId = useMemo(() => {
    const map = new Map<string, { title: string; index: number }>();
    backup.themes.forEach((theme, index) => map.set(theme.localId, { title: backupThemeName(theme, index), index }));
    return map;
  }, [backup.themes]);

  const filtered = useMemo(() => {
    return backup.draft.changes.filter((change) => {
      if (scope === 'active' && change.identity.theme !== activeRoot) return false;
      const file = change.identity.theme === activeRoot ? fileIndex.get(change.path) : undefined;
      if (kindFilter === 'image' && file && file.kind !== 'image') return false;
      if (kindFilter === 'image' && !file && !/\.(png|jpe?g|webp)$/i.test(change.path)) return false;
      if (kindFilter === 'xml' && file && file.kind !== 'xml') return false;
      if (kindFilter === 'xml' && !file && !/\.xml$/i.test(change.path)) return false;
      if (query) {
        const hay = `${change.path}\n${change.identity.code}\n${change.identity.archive}\n${change.identity.entry ?? ''}`.toLowerCase();
        if (!hay.includes(query)) return false;
      }
      return true;
    });
  }, [backup.draft.changes, scope, activeRoot, fileIndex, kindFilter, query]);

  const selected = useMemo(() => {
    const exact = filtered.find((c) => changeKey(c) === selectedKey);
    return exact ?? filtered[0];
  }, [filtered, selectedKey]);

  const selectedActiveKey = selected ? changeKey(selected) : '';
  const selectedIsActiveTheme = !!selected && selected.identity.theme === activeRoot;
  const selectedFile = selectedIsActiveTheme ? fileIndex.get(selected.path) : undefined;
  const selectedThemeMeta = selected ? themeTitleByLocalId.get(selected.identity.theme) : undefined;

  const grouped = useMemo(() => {
    const groups = new Map<string, { id: string; title: string; subtitle?: string; items: ChangeEntry[] }>();
    for (const change of filtered) {
      const themeName = themeTitleByLocalId.get(change.identity.theme)?.title ?? change.identity.theme;
      const groupId = `${change.identity.theme}\0${change.identity.code}`;
      const existing = groups.get(groupId);
      if (existing) existing.items.push(change);
      else {
        groups.set(groupId, {
          id: groupId,
          title: change.identity.code || 'Component',
          subtitle: scope === 'all' ? themeName : undefined,
          items: [change],
        });
      }
    }
    return [...groups.values()];
  }, [filtered, scope, themeTitleByLocalId]);

  useEffect(() => {
    if (!selectedFile || !selectedIsActiveTheme) return;
    let live = true;
    void api.bakFileInfo(selectedFile.path, selectedFile.rev).then(
      (file) => {
        if (live) {
          setAssetInfo({ projection, file });
          setAssetError(undefined);
        }
      },
      (error) => {
        if (live) setAssetError({ projection, key: selectedActiveKey, message: errorMessage(error) });
      },
    );
    return () => {
      live = false;
    };
  }, [selectedFile, selectedIsActiveTheme, projection, selectedActiveKey]);

  const current =
    assetInfo?.projection === projection &&
    selectedFile &&
    assetInfo.file.path === selectedFile.path &&
    assetInfo.file.rev === selectedFile.rev
      ? assetInfo.file
      : undefined;

  useEffect(() => {
    if (!current || current.editKind !== 'xml') return;
    let live = true;
    void Promise.all([api.bakOriginalText(current.path, current.rev), api.fileText(current.path, 'main', current.rev)]).then(
      ([before, after]) => {
        if (live) setTextState({ projection, path: current.path, rev: current.rev, before, after: after.text });
      },
      (error) => {
        if (live) setTextState({ projection, path: current.path, rev: current.rev, error: errorMessage(error) });
      },
    );
    return () => {
      live = false;
    };
  }, [current, projection]);

  useLayoutEffect(() => {
    const el = stageRef.current;
    if (!el) return;
    const measure = () => setBox({ w: Math.max(120, el.clientWidth - 40), h: Math.max(120, el.clientHeight - 40) });
    const observer = new ResizeObserver(measure);
    observer.observe(el);
    measure();
    return () => observer.disconnect();
  }, [compareMode, current?.path, current?.rev]);

  const activeThemeChangesCount = backup.draft.themes[activeRoot] ?? 0;
  const imgW = current?.width || current?.original.width || 0;
  const imgH = current?.height || current?.original.height || 0;
  const perColumnW = compareMode === 'compare' ? Math.max(100, (box.w - 32) / 2) : box.w;
  const perColumnH = Math.max(100, box.h - 32);
  const fitScale = imgW && imgH ? Math.min(perColumnW / imgW, perColumnH / imgH, 8) : 1;
  const scale = zoom === 'fit' ? Math.max(0.05, fitScale) : zoom;
  const stepScale = (factor: number) => setZoom(Math.min(16, Math.max(0.05, Number((scale * factor).toFixed(3)))));

  const loadedText =
    current?.editKind === 'xml' &&
    textState?.projection === projection &&
    textState.path === current.path &&
    textState.rev === current.rev
      ? textState
      : undefined;

  return (
    <section className="project-view changes-workspace" aria-label="Changes">
      <header className="project-view-header changes-header">
        <div>
          <h1>Changes</h1>
          <span className="muted">
            {plural(backup.draft.total, 'pending change')} · {formatBytes(backup.draft.bytes)} draft assets
            {backup.themes.length > 1 ? ` · ${plural(Object.keys(backup.draft.themes).length, 'theme')}` : ''}
          </span>
        </div>
        <div className="changes-header-actions">
          <button
            type="button"
            className="btn btn-sm"
            disabled={busy || !backup.draft.canUndo}
            onClick={() => void actions.changeBackupDraft('undo')}
            title="Undo last draft change"
          >
            <Undo2 /> Undo
          </button>
          <button
            type="button"
            className="btn btn-sm"
            disabled={busy || !backup.draft.canRedo}
            onClick={() => void actions.changeBackupDraft('redo')}
            title="Redo draft change"
          >
            <Redo2 /> Redo
          </button>
          <button
            type="button"
            className="btn btn-sm"
            disabled={busy || !activeThemeChangesCount}
            onClick={() => void actions.changeBackupDraft('resetTheme')}
          >
            <RotateCcw /> Reset theme
          </button>
          <button
            type="button"
            className="btn btn-sm btn-danger"
            disabled={busy || !(backup.draft.total || backup.draft.canUndo || backup.draft.canRedo)}
            onClick={() => void actions.changeBackupDraft('discard')}
          >
            <Trash2 /> Discard draft
          </button>
          {editing && (
            <>
              <span className="sep" />
              <button type="button" className="btn btn-sm" disabled={busy} onClick={() => onOpenTools('batch')}>
                <Layers /> Batch replace…
              </button>
              <button type="button" className="btn btn-sm" disabled={busy} onClick={() => onOpenTools('mix')}>
                <Archive /> Mix resources…
              </button>
            </>
          )}
        </div>
      </header>

      {backup.draft.total === 0 ? (
        <div className="empty" style={{ flex: 1 }}>
          <FileClock />
          <h3>No pending draft changes</h3>
          <p>
            Edits made to images, XML, or MAML layouts in draft mode appear here with side-by-side comparisons against the protected original backup.
          </p>
          <div className="row wrap" style={{ justifyContent: 'center' }}>
            <button type="button" className="btn btn-primary" onClick={onOpenResourcesSection}>
              <FolderTree /> Browse resources
            </button>
            {(backup.draft.canUndo || backup.draft.canRedo) && (
              <button type="button" className="btn" disabled={busy || !backup.draft.canRedo} onClick={() => void actions.changeBackupDraft('redo')}>
                <Redo2 /> Redo last change
              </button>
            )}
          </div>
        </div>
      ) : (
        <div className="changes-workbench">
          {/* Left: Changes Explorer */}
          <aside className="changes-explorer" aria-label="Modified resources">
            <div className="panel-tools">
              {backup.themes.length > 1 && (
                <div className="segmented" role="group" aria-label="Change scope">
                  <button type="button" aria-pressed={scope === 'active'} onClick={() => setScope('active')}>
                    Active theme ({activeThemeChangesCount})
                  </button>
                  <button type="button" aria-pressed={scope === 'all'} onClick={() => setScope('all')}>
                    All themes ({backup.draft.total})
                  </button>
                </div>
              )}
              <label className="search">
                <Search />
                <input
                  className="input"
                  type="search"
                  aria-label="Search changes"
                  placeholder="Filter modified paths"
                  value={search}
                  onChange={(event) => setSearch(event.target.value)}
                />
              </label>
              <div className="chips" role="group" aria-label="Filter change type">
                {(['all', 'image', 'xml'] as const).map((kind) => (
                  <button
                    key={kind}
                    type="button"
                    className="chip"
                    aria-pressed={kindFilter === kind}
                    onClick={() => setKindFilter(kind)}
                  >
                    {kind === 'all' ? 'All' : kind === 'image' ? 'Images' : 'XML / MAML'}
                  </button>
                ))}
              </div>
            </div>

            <div className="changes-tree" role="region" aria-label="Changed resource list">
              {grouped.length === 0 ? (
                <p className="tree-empty">
                  {activeThemeChangesCount === 0 && scope === 'active'
                    ? 'No draft changes in the active theme. Switch to All themes to inspect changes in other themes.'
                    : 'No changes match these filters.'}
                </p>
              ) : (
                grouped.map((group) => (
                  <div className="changes-group" key={group.id}>
                    <div className="changes-group-head">
                      <span className="ellipsis">{group.title}</span>
                      {group.subtitle && <span className="muted ellipsis">· {group.subtitle}</span>}
                      <small>{group.items.length}</small>
                    </div>
                    <ul className="bak-tree changes-items">
                      {group.items.map((change) => {
                        const key = changeKey(change);
                        const file = change.identity.theme === activeRoot ? fileIndex.get(change.path) : undefined;
                        const kind = file?.kind ?? (/\.xml$/i.test(change.path) ? 'xml' : /\.(png|jpe?g|webp)$/i.test(change.path) ? 'image' : 'binary');
                        const Icon = kindIcon(kind);
                        const base = fileName(change.path);
                        const duplicateName = group.items.filter((item) => fileName(item.path) === base).length > 1;
                        const isNight = /(?:^|[/_-])night(?:[/_-]|$)/i.test(change.path);
                        const folderHint = duplicateName ? change.path.split('/').slice(-2, -1)[0]?.split('!/').at(-1) : undefined;
                        return (
                          <li key={key}>
                            <button
                              type="button"
                              className="btn btn-ghost btn-sm resource-row"
                              aria-pressed={key === selectedActiveKey}
                              title={change.path}
                              onClick={() => setSelectedKey(key)}
                            >
                              <Icon />
                              <span className="grow ellipsis">
                                {base}
                                {folderHint && <span className="muted"> · {folderHint}</span>}
                              </span>
                              {isNight && <span className="muted nowrap">night</span>}
                              {file?.density && <span className="muted nowrap">{file.density}</span>}
                              <span className="status-modified" title="Modified in draft">Mod</span>
                              <span className="muted nowrap">{formatBytes(change.bytes)}</span>
                            </button>
                          </li>
                        );
                      })}
                    </ul>
                  </div>
                ))
              )}
            </div>
          </aside>

          {/* Center: Comparison Canvas */}
          <div className="changes-canvas" aria-label="Change comparison">
            {!selected ? (
              <div className="empty" style={{ flex: 1 }}>
                <FileClock />
                <p>Select a modified resource to compare original and effective draft versions.</p>
              </div>
            ) : !selectedIsActiveTheme ? (
              <div className="empty" style={{ flex: 1 }}>
                <Archive />
                <h3>Resource belongs to {selectedThemeMeta?.title ?? selected.identity.theme}</h3>
                <p>Switch to that theme’s projection to compare original and effective bytes on demand.</p>
                {selectedThemeMeta && (
                  <button type="button" className="btn btn-primary" disabled={busy} onClick={() => onSelectTheme(selectedThemeMeta.index)}>
                    Switch to {selectedThemeMeta.title}
                  </button>
                )}
              </div>
            ) : assetError?.projection === projection && assetError.key === selectedActiveKey && !current ? (
              <p className="view-pad" role="alert">{assetError.message}</p>
            ) : !current ? (
              <div className="empty" style={{ flex: 1 }}>
                <p role="status">Loading original and effective metadata…</p>
              </div>
            ) : current.editKind === 'image' ? (
              <div className="center-body">
                <div className="toolbar">
                  <div className="segmented" role="group" aria-label="Comparison view">
                    <button type="button" aria-pressed={compareMode === 'compare'} onClick={() => setCompareMode('compare')}>Compare</button>
                    <button type="button" aria-pressed={compareMode === 'original'} onClick={() => setCompareMode('original')}>Original</button>
                    <button type="button" aria-pressed={compareMode === 'effective'} onClick={() => setCompareMode('effective')}>Effective</button>
                  </div>
                  <ViewportZoom
                    zoom={zoom}
                    scale={scale}
                    fit={() => setZoom('fit')}
                    actual={() => setZoom(1)}
                    step={stepScale}
                  />
                  <select className="select" value={bg} onChange={(e) => setBg(e.target.value as typeof bg)} aria-label="Background">
                    <option value="checker">Checkerboard</option>
                    <option value="bg-dark">Black</option>
                    <option value="bg-light">Light</option>
                  </select>
                  <span className="grow" />
                  <span className="muted nowrap">{fileName(current.path)}</span>
                </div>
                <div
                  ref={stageRef}
                  className="changes-image-stage"
                  onWheel={(e) => {
                    if (!e.ctrlKey) return;
                    e.preventDefault();
                    stepScale(e.deltaY < 0 ? 1.15 : 1 / 1.15);
                  }}
                >
                  {(compareMode === 'compare' || compareMode === 'original') && (
                    <figure className="changes-image-pane">
                      <figcaption className="changes-pane-label">
                        <strong>Original</strong>
                        <span className="muted">
                          {current.original.width ? `${dimensions(current.original.width, current.original.height)} px · ` : ''}
                          {formatBytes(current.original.size)}
                        </span>
                      </figcaption>
                      <div className={`changes-image-frame ${bg}`}>
                        <img
                          src={`${resourceUrl('main', current.path, current.original.rev)}&original=1`}
                          alt={`Original ${fileName(current.path)}`}
                          className={scale >= 3 ? 'pixelated' : ''}
                          style={imgW && imgH ? { width: imgW * scale, height: imgH * scale } : undefined}
                        />
                      </div>
                    </figure>
                  )}
                  {(compareMode === 'compare' || compareMode === 'effective') && (
                    <figure className="changes-image-pane">
                      <figcaption className="changes-pane-label">
                        <strong>Effective draft</strong>
                        <span className="muted">
                          {current.width ? `${dimensions(current.width, current.height)} px · ` : ''}
                          {formatBytes(current.size)}
                        </span>
                      </figcaption>
                      <div className={`changes-image-frame ${bg}`}>
                        <img
                          src={resourceUrl('main', current.path, current.rev)}
                          alt={`Effective draft ${fileName(current.path)}`}
                          className={scale >= 3 ? 'pixelated' : ''}
                          style={imgW && imgH ? { width: imgW * scale, height: imgH * scale } : undefined}
                        />
                      </div>
                    </figure>
                  )}
                </div>
              </div>
            ) : current.editKind === 'xml' ? (
              loadedText?.error ? (
                <p className="view-pad" role="alert">{loadedText.error}</p>
              ) : loadedText?.before !== undefined && loadedText.after !== undefined ? (
                <TextDiffView
                  before={loadedText.before}
                  after={loadedText.after}
                  originalLabel="Original"
                  effectiveLabel="Effective draft"
                  onOpenEditor={() => onOpenResource(current.path, true)}
                />
              ) : (
                <div className="empty" style={{ flex: 1 }}>
                  <p role="status">Loading XML comparison…</p>
                </div>
              )
            ) : (
              <div className="empty" style={{ flex: 1 }}>
                <p>Comparison preview is available for supported PNG/JPEG and XML/MAML resources.</p>
                <button type="button" className="btn" onClick={() => onOpenResource(current.path)}>
                  <ExternalLink /> Open in Resources
                </button>
              </div>
            )}
          </div>

          {/* Right: Change Inspector */}
          <aside className="changes-inspector" aria-label="Change details">
            <h2 className="panel-heading">Change Inspector</h2>
            {selected && (
              <div className="bak-details changes-inspector-body">
                <div className="insp-section">
                  <div className="insp-title">{fileName(selected.path)}</div>
                  <ResourcePath path={selected.path} />
                </div>
                <div className="insp-section">
                  <h3>Properties</h3>
                  <dl className="kv">
                    <dt>Theme</dt>
                    <dd>{selectedThemeMeta?.title ?? selected.identity.theme}</dd>
                    <dt>Component</dt>
                    <dd>{selected.identity.code} · {selected.identity.localId}</dd>
                    <dt>Archive</dt>
                    <dd className="mono ellipsis" title={selected.identity.archive}>{fileName(selected.identity.archive)}</dd>
                    <dt>Member</dt>
                    <dd className="mono ellipsis" title={selected.identity.entry ?? 'Raw module payload'}>{selected.identity.entry ? fileName(selected.identity.entry) : 'Raw module payload'}</dd>
                    <dt>Operation</dt>
                    <dd>{current?.editKind === 'image' ? 'Image replacement' : current?.editKind === 'xml' ? 'XML / MAML edit' : 'Draft modification'}</dd>
                    {current && (
                      <>
                        <dt>Format</dt>
                        <dd>{current.format ?? current.kind}</dd>
                        {current.original.width && current.width ? (
                          <>
                            <dt>Dimensions</dt>
                            <dd>{current.original.width} × {current.original.height} → {current.width} × {current.height} px</dd>
                          </>
                        ) : null}
                        <dt>Size</dt>
                        <dd>{formatBytes(current.original.size)} → {formatBytes(current.size)}</dd>
                      </>
                    )}
                    {!current && (
                      <>
                        <dt>Draft size</dt>
                        <dd>{formatBytes(selected.bytes)}</dd>
                      </>
                    )}
                    <dt>Validation</dt>
                    <dd><span className="badge badge-ok">Validated</span></dd>
                    {current && current.owners > 1 && (
                      <>
                        <dt>Restriction</dt>
                        <dd className="status-shared">Shared · read-only</dd>
                      </>
                    )}
                  </dl>
                </div>
                <div className="insp-section">
                  <h3>Actions</h3>
                  <div className="insp-actions">
                    <button
                      type="button"
                      className="btn btn-sm"
                      disabled={busy || !selectedIsActiveTheme}
                      title="Open this resource in the Resources editor"
                      onClick={() => onOpenResource(selected.path, current?.editKind === 'xml')}
                    >
                      <ExternalLink /> <span>Open in editor</span>
                    </button>
                    {current && (
                      <>
                        <button
                          type="button"
                          className="btn btn-sm"
                          disabled={busy}
                          title="Export modified draft asset to a standalone file"
                          onClick={() => void actions.exportBackupDraftAsset(current)}
                        >
                          <Download /> <span>Export asset</span>
                        </button>
                        <button
                          type="button"
                          className="btn btn-sm btn-danger"
                          disabled={busy}
                          title="Revert this resource back to its protected original backup"
                          onClick={() => void actions.changeBackupDraft('reset', current)}
                        >
                          <RotateCcw /> <span>Reset resource</span>
                        </button>
                        <button
                          type="button"
                          className="btn btn-sm btn-danger"
                          disabled={busy}
                          title="Revert all draft changes in this component back to original"
                          onClick={() => void actions.changeBackupDraft('resetComponent', current)}
                        >
                          <RotateCcw /> <span>Reset component</span>
                        </button>
                      </>
                    )}
                  </div>
                </div>
              </div>
            )}
          </aside>
        </div>
      )}
    </section>
  );
}
