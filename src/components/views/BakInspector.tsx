import { useEffect, useMemo, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { api, errorMessage, newOpId, resourceUrl } from '../../lib/api';
import { formatBytes } from '../../lib/format';
import { splitNested } from '../../lib/paths';
import { FolderTree } from 'lucide-react';
import type { BackupAssetInfo, BackupExportResult, BackupIntegrityResult, BackupProgress, BackupSnapshot, FileInfo, ProjectSnapshot } from '../../lib/types';
import * as actions from '../../state/actions';
import { updateLayout, useStore } from '../../state/store';
import { TitleBar } from '../shell/TitleBar';
import { StatusBar } from '../shell/StatusBar';
import { WorkspacePanels } from '../shell/WorkspacePanels';
import { FileView } from './FileView';
import { MamlFit } from './MamlPreview';
import { StatusBarPreview } from './StatusBarPreview';
import { ControlCenterPreview } from './ControlCenterPreview';
import { PhoneLayoutPreview } from './PhoneLayoutPreview';
import { PreviewWorkspace } from './PreviewWorkspace';
import { ResourcePath } from '../common/ResourcePath';
import { BakTools } from './BakTools';
import { openWallpaperCrop } from './WallpaperCrop';
import { ProjectRail, type ProjectDestination } from '../shell/Rail';
import { BakLibrary } from './BakLibrary';
import { BakExplorer } from './BakExplorer';
import { BakChanges } from './BakChanges';
import { BakExportDialog } from './BakExportDialog';
import { SHARED_PREVIEW_MODES } from './PreviewControls';
import { TextDiffView } from './TextDiffView';
import type { MenuItem } from '../common/Menu';
import { fileName } from '../../lib/paths';

const PREVIEW_MODES = [
  ...SHARED_PREVIEW_MODES,
  ['package', 'Package Images'],
] as const;

function integrity(result: boolean | null, pending = 'Unavailable') {
  if (result === null) return pending;
  return result ? 'Matches' : 'Mismatch';
}

export function BakInspector({ project, backup }: { project: ProjectSnapshot; backup: BackupSnapshot }) {
  const [destination, setDestination] = useState<ProjectDestination>('library');
  const [component, setComponent] = useState<number>();
  const [previewMaml, setPreviewMaml] = useState(false);
  const [previewMode, setPreviewMode] = useState<(typeof PREVIEW_MODES)[number][0]>('statusbar');
  const [includeCompanion, setIncludeCompanion] = useState(true);
  const [exportResult, setExportResult] = useState<BackupExportResult>();
  const [operation, setOperation] = useState<string>();
  const [progress, setProgress] = useState<BackupProgress>();
  const [verification, setVerification] = useState<BackupIntegrityResult['integrity']>();
  const [inspected, setInspected] = useState<{ projection: number; file: BackupAssetInfo }>();
  const [editing, setEditing] = useState(false);
  const [tools, setTools] = useState<'batch' | 'mix' | 'image'>();
  const [exportDialogOpen, setExportDialogOpen] = useState(false);
  const [xmlEditingPath, setXmlEditingPath] = useState('');
  const [comparison, setComparison] = useState<{ projection: number; path: string; rev: number; before?: string; after?: string; error?: string }>();
  const [resourceError, setResourceError] = useState<{ projection: number; path: string; rev: number; message: string }>();
  const selected = useStore((s) => s.selection[0]);
  const busy = useStore((s) => s.busy);
  const fileIndex = useStore((s) => s.fileIndex);
  const info = selected ? fileIndex.get(selected) : undefined;
  const active = component === undefined ? undefined : backup.modules[component];
  const projection = backup.draft.projection;
  const activeRoot = backup.themes[backup.activeTheme]?.localId;
  const images = useMemo(() => {
    const paths = new Set(backup.previews);
    return project.files.filter((file) => paths.has(file.path));
  }, [backup.previews, project.files]);
  const current = inspected?.projection === projection && info?.path === inspected.file.path && info.rev === inspected.file.rev ? inspected.file : undefined;
  const displayInfo = current ?? info;
  const changed = current?.status === 'modified';
  const showComparison = changed && comparison?.projection === projection && comparison.path === current.path && comparison.rev === current.rev;
  const isMaml = !!displayInfo && displayInfo.kind === 'xml' && /(?:^|!\/|\/)manifest\.xml$/i.test(displayInfo.path);
  const [, originalZipPath] = info ? splitNested(info.path) : ['', null];

  useEffect(() => {
    if (!info) return;
    let live = true;
    void api.bakFileInfo(info.path, info.rev).then((file) => {
      if (live) setInspected({ projection, file });
    }, (error) => {
      if (live) setResourceError({ projection, path: info.path, rev: info.rev, message: errorMessage(error) });
    });
    return () => { live = false; };
  }, [info, projection]);

  async function runOperation<T>(run: (id: string) => Promise<T>): Promise<T> {
    const id = newOpId('bak');
    setOperation(id);
    setProgress(undefined);
    const unlisten = await listen<BackupProgress>('bak-progress', ({ payload }) => {
      if (payload.opId === id) setProgress(payload);
    }).catch(() => undefined);
    try { return await run(id); }
    finally {
      unlisten?.();
      setOperation(undefined);
      setProgress(undefined);
    }
  }

  async function exportOriginal() {
    if (!project.sourcePath) return;
    const source = project.sourcePath;
    const result = await runOperation((id) => actions.exportUnmodifiedBackup(source, includeCompanion, id));
    if (result) setExportResult(result);
  }

  function selectTheme(index: number) {
    if (index === backup.activeTheme) return;
    setComponent(undefined);
    setPreviewMaml(false);
    void actions.selectBackupTheme(index);
  }

  function openResource(path: string, editXml = false) {
    setComponent(undefined);
    setDestination('files');
    actions.openFile(path);
    if (editXml && activeRoot) {
      setPreviewMaml(false);
      setXmlEditingPath(`${activeRoot}/${path}`);
    }
  }

  async function compareResource(file: FileInfo) {
    const anchor = { projection, path: file.path, rev: file.rev };
    if (file.kind !== 'xml') { setComparison(anchor); return; }
    try {
      const [original, effective] = await Promise.all([api.bakOriginalText(file.path, file.rev), api.fileText(file.path, 'main', file.rev)]);
      setComparison({ ...anchor, before: original, after: effective.text });
    } catch (error) { setComparison({ ...anchor, error: errorMessage(error) }); }
  }

  function componentMenu(module: BackupSnapshot['modules'][number], index: number): MenuItem[] {
    const paths = [...(module.resources ? [module.alias] : []), ...(module.metadataPath ? ['metadata/' + module.alias + '.mrm'] : [])];
    const modifiedPath = module.files.find((path) => fileIndex.get(path)?.status === 'modified');
    const modified = modifiedPath ? fileIndex.get(modifiedPath) : undefined;
    const items: MenuItem[] = [
      { label: 'Component details', onSelect: () => { setComponent(index); updateLayout({ inspector: true }); } },
      { label: 'Extract original MRC…', disabled: !!busy || !module.contentPath, onSelect: () => void actions.extractBackupComponent(backup.activeTheme, index, module.alias) },
      { label: 'Extract original component resources…', disabled: !!busy || !paths.length, onSelect: () => void actions.exportPaths(paths) },
    ];
    if (modified) items.push({ label: 'Reset component', disabled: !!busy, onSelect: () => void actions.changeBackupDraft('resetComponent', modified) });
    return items;
  }

  const fileMenu = (file: FileInfo): MenuItem[] => [
    { label: 'Inspect resource', onSelect: () => openResource(file.path) },
    { label: 'Extract original…', disabled: !!busy, onSelect: () => void actions.extractFile(file.path) },
  ];

  return (
    <>
      <TitleBar panels={destination === "files"} inspectorContext={!!displayInfo || !!active} backup={{
        menu: [
          { label: 'Open package…', shortcut: 'Ctrl+O', disabled: !!busy, onSelect: () => void actions.openPackage() },
          { label: 'Open Draft…', disabled: !!busy, onSelect: () => void actions.openBackupDraft() },
          { label: 'Export Unmodified BAK…', disabled: !!busy || !project.sourcePath, onSelect: () => void exportOriginal() },
          { label: 'Export Options & Readiness…', disabled: !!busy || !project.sourcePath, onSelect: () => setExportDialogOpen(true) },
          { label: 'Close backup', disabled: !!busy, onSelect: () => void actions.closeProject() },
        ],
        actions: <>
          <button className="btn" disabled={!!busy} aria-pressed={editing} onClick={() => setEditing(!editing)}>{editing ? 'Exit draft mode' : 'Edit draft'}</button>
          <button className="btn btn-primary" disabled={!!busy} onClick={() => void actions.saveBackupDraft()}>Save Draft…</button>
        </>,
      }} />
      <div className="main">
        <ProjectRail active={destination} onSelect={setDestination} />
        <main className="bak-workspace stage">
          {exportResult && (
            <p role="status" className="surface surface-pad">
              {exportResult.mode === 'reconstruct' ? 'Reconstructed backup' : 'Original backup copy'} verified byte-for-byte.
              {' '}{formatBytes(exportResult.bytes)} · {exportResult.durationMs} ms.
              {exportResult.companionBytes !== null ? ' Companion XML verified.' : ' Companion XML omitted.'}
            </p>
          )}
          {operation && busy && (
            <div className="surface surface-pad bak-operation">
              {progress && <>
                <span role="status">{({ write: 'Writing backup', sourceHash: 'Hashing source', verify: 'Verifying output', components: 'Checking components' })[progress.phase]}</span>
                <progress value={progress.completed} max={Math.max(progress.total, 1)} aria-label="Backup operation progress" />
              </>}
              <button className="btn btn-sm" onClick={() => void api.adbCancel(operation)}>Cancel</button>
            </div>
          )}
          {destination === 'library' && <BakLibrary
            backup={backup}
            thumbnail={images.find((file) => file.kind === 'image' && file.status === 'original')}
            rootMetadataFile={fileIndex.get(backup.rootMetadata)}
            activeThemeBytes={project.totalBytes}
            busy={!!busy}
            onSelect={selectTheme}
            onOpenResources={() => setDestination('files')}
            onOpenPreview={() => setDestination('preview')}
          >
            <details>
              <summary>Backup information</summary>
              <dl className="kv">
                <dt>Application</dt><dd>{backup.header.label} ({backup.header.package})</dd>
                <dt>Backup versions</dt><dd>MIUI {backup.header.miuiVersion}, Android {backup.header.androidVersion}</dd>
                <dt>Payload</dt><dd>Uncompressed TAR at byte {backup.header.payloadOffset}</dd>
                <dt>Backup size</dt><dd>{formatBytes(backup.archiveBytes)}</dd>
                <dt>Archive inventory</dt><dd>{backup.regularFiles} files, {backup.directories} directories</dd>
                <dt>Root MRC</dt><dd>{backup.rootContent}</dd>
                <dt>descript.xml</dt><dd>{backup.companionStatus === 'available' ? 'Adjacent companion available' : backup.companionStatus === 'missing' ? 'Missing' : 'Unavailable'}</dd>
              </dl>
              <button className="btn btn-sm" onClick={() => openResource(backup.rootMetadata)}>Inspect theme metadata</button>
              <button className="btn btn-sm" disabled={!!busy || !!operation} onClick={async () => {
                const result = await runOperation(actions.verifyBackupComponents);
                if (result) setVerification(result);
              }}>Verify component integrity</button>
              {verification && <p role="status">{verification.verified} verified · {verification.mismatched} mismatched · {verification.unavailable} unavailable</p>}
            </details>
            {backup.companionStatus === 'available' && (
              <label><input type="checkbox" checked={includeCompanion} onChange={(event) => setIncludeCompanion(event.target.checked)} /> Include descript.xml in export</label>
            )}
          </BakLibrary>}
          {destination === 'preview' && <section className="bak-preview-workspace" aria-label="Preview">
            <div className="preview-mode-bar" role="group" aria-label="Preview mode">
              {PREVIEW_MODES.map(([mode, label]) => <button key={mode} type="button" className="preview-mode" aria-pressed={previewMode === mode} onClick={() => setPreviewMode(mode)}>{label}</button>)}
            </div>
            <PreviewWorkspace key={previewMode === "package" ? "package" : "simulation"} comparison={previewMode !== "package"} maxFit={previewMode === "package" ? 1 : 2}>
              {previewMode === 'statusbar' && <StatusBarPreview project={project} />}
              {previewMode === 'controlcenter' && <ControlCenterPreview project={project} />}
              {(previewMode === 'lock' || previewMode === 'launcher' || previewMode === 'aod') && <PhoneLayoutPreview key={previewMode} mode={previewMode} project={project} />}
              {previewMode === 'package' && (
                <section className="view-pad bak-previews">
                  <h2>Original theme previews ({images.length})</h2>
                  {images.length > 0 ? (
                    <div className="bak-previews-grid">
                      {images.map((file) => (
                        <button className="btn btn-ghost" key={file.path} onClick={() => openResource(file.path)}>
                          <img loading="lazy" src={resourceUrl('main', file.path, file.rev)} alt={file.path.slice('preview/'.length)} />
                        </button>
                      ))}
                    </div>
                  ) : <p className="muted">No built-in preview images were found for this theme.</p>}
                </section>
              )}
            </PreviewWorkspace>
          </section>}
          {destination === 'changes' && (
            <BakChanges
              backup={backup}
              fileIndex={fileIndex}
              busy={!!busy}
              editing={editing}
              onSelectTheme={selectTheme}
              onOpenResource={openResource}
              onOpenResourcesSection={() => setDestination('files')}
              onOpenTools={(mode) => setTools(mode)}
            />
          )}
          {destination === 'files' && <WorkspacePanels inspectorContext={!!displayInfo || !!active}
            explorer={<BakExplorer key={activeRoot} backup={backup} files={project.files} fileIndex={fileIndex} selected={selected} busy={!!busy}
              onTheme={selectTheme} openFile={openResource} componentMenu={componentMenu} fileMenu={fileMenu} themeMenu={[
                { label: 'Extract original theme resources…', disabled: !!busy, onSelect: () => void actions.exportPaths([]) },
                { label: 'Backup information', onSelect: () => setDestination('library') },
              ]} />}
            inspector={<div className="bak-details">
              <h2 className="panel-heading">Inspector</h2>
              {active ? (
                <>
                  <h3>{active.resourceCode}</h3>
                  <dl className="kv bak-component">
                    <dt>Local ID</dt><dd>{active.localId}</dd>
                    <dt>Virtual module</dt><dd>{active.alias}</dd>
                    <dt>Content</dt><dd>{active.kind}</dd>
                    {active.owners > 1 && <><dt>Shared component</dt><dd>Read-only · {active.owners} themes</dd></>}
                    <dt>MRM path</dt><dd>{active.metadataPath ?? 'Missing'}</dd>
                    <dt>MRC path</dt><dd>{active.contentPath ?? 'Missing'}</dd>
                    <dt>Size</dt><dd>{integrity(active.sizeMatches)}</dd>
                    <dt>SHA-1</dt><dd>{integrity(active.sha1Matches, active.metadataPath && active.contentPath ? 'Not checked' : 'Unavailable')}</dd>
                  </dl>
                </>
              ) : displayInfo ? (
                <>
                  <div className="insp-section">
                    <div className="insp-title">{fileName(displayInfo.path)}</div>
                    <ResourcePath path={displayInfo.path} />
                  </div>
                  <div className="insp-section">
                    <h3>Properties</h3>
                    <dl className="kv">
                      <dt>Format</dt><dd>{displayInfo.format ?? displayInfo.kind}</dd>
                      {displayInfo.width && displayInfo.height ? <><dt>Dimensions</dt><dd>{displayInfo.width} × {displayInfo.height} px</dd></> : null}
                      {displayInfo.density && <><dt>Density</dt><dd>{displayInfo.density}</dd></>}
                      <dt>Size</dt><dd>{formatBytes(displayInfo.size)}</dd>
                      {current && current.owners <= 1 && !current.editKind && <><dt>Access</dt><dd>Read-only {current.ninePatch ? 'nine-patch' : 'resource'}</dd></>}
                      {current && current.owners > 1 && <><dt>Access</dt><dd className="status-shared">Shared · read-only</dd></>}
                    </dl>
                  </div>
                  {changed && current && (
                    <div className="insp-section">
                      <h3>Validation &amp; draft</h3>
                      <dl className="kv bak-component">
                        <dt>Validation</dt><dd><span className="badge badge-ok">Validated</span></dd>
                        <dt>Theme</dt><dd>{project.title} · {current.identity?.theme}</dd>
                        <dt>Component</dt><dd>{current.identity?.code} · {current.identity?.localId}</dd>
                        <dt>Original MRC</dt><dd>{current.identity?.archive}</dd>
                        <dt>Original member</dt><dd>{current.identity?.entry ?? 'Raw module payload'}</dd>
                        <dt>Revision</dt><dd>{current.rev}</dd>
                        <dt>Size</dt><dd>{formatBytes(current.original.size)} → {formatBytes(current.size)}</dd>
                        {!!current.original.width && <><dt>Dimensions</dt><dd>{current.original.width} × {current.original.height} → {current.width} × {current.height} px</dd></>}
                      </dl>
                    </div>
                  )}
                  <div className="insp-section">
                    <h3>Actions</h3>
                    <div className="insp-actions">
                      <button type="button" className="btn btn-sm" disabled={!!busy} title="Extract original resource file" onClick={() => void actions.extractFile(displayInfo.path)}><span>Extract original</span></button>
                      {changed && current && (
                        <>
                          <button type="button" className="btn btn-sm" title="Compare original backup against effective draft" onClick={() => showComparison ? setComparison(undefined) : void compareResource(current)}>
                            <span>{showComparison ? 'Hide compare' : 'Compare'}</span>
                          </button>
                          <button type="button" className="btn btn-sm btn-danger" disabled={!!busy} title="Reset resource back to original backup" onClick={() => void actions.changeBackupDraft('reset', current)}><span>Reset resource</span></button>
                        </>
                      )}
                    </div>
                  </div>
                </>
              ) : <p className="muted">Select a resource to inspect its properties.</p>}
            </div>}>
            <div className="bak-content">
              {info && <div className="toolbar resource-toolbar">
                <span className="grow mono ellipsis" title={info.path}>{fileName(info.path)}</span>
                {isMaml && <button className="btn btn-sm" aria-pressed={previewMaml} onClick={() => setPreviewMaml(!previewMaml)}>MAML preview</button>}
                <button className="btn btn-sm" disabled={!!busy} onClick={() => void actions.extractFile(info.path)}>Extract original…</button>
              </div>}
              {originalZipPath && <div className="toolbar mono ellipsis" title={originalZipPath}>ZIP entry {originalZipPath}</div>}
              {current && (editing || changed) && <div className="toolbar bak-draft-toolbar">
                {current.owners > 1 && <span>Read-only · shared by {current.owners} themes</span>}
                {editing && current.editKind === 'image' && <button className="btn btn-sm" disabled={!!busy} onClick={() => void actions.replaceBackupImage(current)}>Replace asset…</button>}
                {editing && current.editKind === 'image' && <button className="btn btn-sm" disabled={!!busy} onClick={() => setTools('image')}>Image tools…</button>}
                {editing && current.editKind === 'image' && current.component === 'wallpapers' && !!current.original.width && !!current.original.height &&
                  <button className="btn btn-sm" disabled={!!busy} onClick={() => openWallpaperCrop(current.path, current.original)}>Crop wallpaper…</button>}
                {editing && current.editKind === 'xml' && <button className="btn btn-sm" disabled={!!busy} onClick={() => { setPreviewMaml(false); setXmlEditingPath(`${activeRoot}/${current.path}`); }}>Edit XML</button>}
                {editing && !current.editKind && current.owners <= 1 && <span className="muted">{current.ninePatch ? 'Nine-patch inspection only' : 'Resource is read-only'}</span>}
                {changed && <>
                  <span className="badge badge-ok">Validated draft</span>
                  <button className="btn btn-sm" aria-pressed={showComparison} onClick={() => showComparison ? setComparison(undefined) : void compareResource(current)}>Compare with original</button>
                  <button className="btn btn-sm" disabled={!!busy} onClick={() => void actions.changeBackupDraft('reset', current)}>Reset to original</button>
                  <button className="btn btn-sm" disabled={!!busy} onClick={() => void actions.exportBackupDraftAsset(current)}>Export draft asset…</button>
                </>}
              </div>}
              {showComparison && <section className="bak-comparison" aria-label="Original resource comparison">
                {current.editKind === 'image' ? <>
                  <figure><figcaption>Original · {current.original.width} × {current.original.height}</figcaption><div className="batch-thumb checker"><img src={`${resourceUrl('main', current.path, current.original.rev)}&original=1`} alt="Original resource" /></div></figure>
                  <figure><figcaption>Draft · {current.width} × {current.height}</figcaption><div className="batch-thumb checker"><img src={resourceUrl('main', current.path, current.rev)} alt="Draft resource" /></div></figure>
                </> : comparison.before !== undefined && comparison.after !== undefined ? (
                  <TextDiffView compact before={comparison.before} after={comparison.after} originalLabel="Original" effectiveLabel="Effective draft" />
                ) : <pre>{comparison.error ?? 'Loading comparison…'}</pre>}
              </section>}
              {info ? (
                resourceError?.projection === projection && resourceError.path === info.path && resourceError.rev === info.rev && !current ? <p className="view-pad" role="alert">{resourceError.message}</p> :
                isMaml && previewMaml ?
                  <MamlFit key={info.rev} componentId={info.component} path={info.path} /> :
                  <FileView key={info.rev} path={info.path} slot="main" inspected={current} backupEditable={editing && current?.editKind === 'xml' && xmlEditingPath === `${activeRoot}/${info.path}` && !busy} />
              ) : <div className="empty resource-empty"><FolderTree /><h3>Select a resource</h3><p>Open a component in the explorer to inspect its files.</p></div>}
            </div>
          </WorkspacePanels>}
        </main>
      </div>
      <StatusBar backup={{ editing, total: backup.draft.total, showChanges: () => setDestination('changes') }} />
      {tools && <BakTools mode={tools} project={project} initial={current} onClose={() => setTools(undefined)} />}
      {exportDialogOpen && (
        <BakExportDialog
          backup={backup}
          sourcePath={project.sourcePath}
          includeCompanion={includeCompanion}
          onIncludeCompanionChange={setIncludeCompanion}
          busy={!!busy}
          operation={operation}
          progress={progress}
          lastUnmodifiedResult={exportResult}
          onExportUnmodified={() => void exportOriginal()}
          onOpenChanges={() => setDestination('changes')}
          onSaveDraft={() => void actions.saveBackupDraft()}
          onCancelOperation={() => { if (operation) void api.adbCancel(operation); }}
          onClose={() => setExportDialogOpen(false)}
        />
      )}
    </>
  );
}
