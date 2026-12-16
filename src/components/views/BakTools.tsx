import { useEffect, useMemo, useState } from 'react';
import { open } from '@tauri-apps/plugin-dialog';
import { api, backupProposalUrl, errorMessage, resourceUrl } from '../../lib/api';
import { dimensions, formatBytes, plural } from '../../lib/format';
import { fileName } from '../../lib/paths';
import type { BackupPlan, BackupPlanInput, BackupPlanRequest, BackupTransform, FileInfo, ProjectSnapshot } from '../../lib/types';
import { applyBackupPlan, openReference } from '../../state/actions';
import { useStore } from '../../state/store';
import { Modal } from '../common/Modal';
import { ResourcePath } from '../common/ResourcePath';
import { TextDiffView } from './TextDiffView';

const PAGE = 30;
const IMAGES = [{ name: 'PNG or JPEG', extensions: ['png', 'jpg', 'jpeg'] }];
type Mode = 'batch' | 'mix' | 'image';

function pageButtons(offset: number, total: number, size: number, change: (offset: number) => void) {
  if (total <= size) return null;
  return <div className="bak-pages">
    <button className="btn btn-sm" disabled={!offset} onClick={() => change(Math.max(0, offset - size))}>Previous</button>
    <span>{offset + 1}–{Math.min(offset + size, total)} of {total}</span>
    <button className="btn btn-sm" disabled={offset + size >= total} onClick={() => change(offset + size)}>Next</button>
  </div>;
}

function image(file: FileInfo) { return file.kind === 'image' && !file.ninePatch && /\.(png|jpe?g)$/i.test(file.path); }
function destination(file: FileInfo, mode: Mode) { return !file.path.startsWith('preview/') && (image(file) || mode === 'mix' && file.kind === 'xml'); }

function describeSource(input: BackupPlanInput | undefined, backup: NonNullable<ProjectSnapshot['bak']>): string {
  if (!input) return 'Not assigned';
  if (input.kind === 'file') return fileName(input.file.replaceAll('\\', '/'));
  if (input.kind === 'theme') {
    const themeTitle = backup.themes[input.theme]?.title.trim() || `Theme ${input.theme + 1}`;
    return `${themeTitle}: ${fileName(input.path)}`;
  }
  if (input.kind === 'reference') return `Reference: ${fileName(input.path)}`;
  return `${input.operation.kind}${input.file ? ` (${fileName(input.file.replaceAll('\\', '/'))})` : ' (current asset)'}`;
}

function DraftDiff({ id, index, row }: { id: number; index: number; row: BackupPlan['rows'][number] }) {
  const [textPair, setTextPair] = useState<{ before: string; after: string }>();
  const [textError, setTextError] = useState('');
  useEffect(() => {
    if (!row.original || row.proposed?.kind !== 'xml') return;
    let live = true;
    async function read(url: string) {
      const response = await fetch(url);
      if (!response.ok) throw new Error('The preview is no longer available.');
      return response.text();
    }
    const original = `${resourceUrl('main', row.path, row.original.rev)}&original=1`;
    void Promise.all([read(original), read(row.proposed.rev === row.original.rev ? original : backupProposalUrl(id, index))])
      .then(([before, after]) => { if (live) { setTextPair({ before, after }); setTextError(''); } })
      .catch((error) => { if (live) setTextError(errorMessage(error)); });
    return () => { live = false; };
  }, [id, index, row]);
  if (!row.original || !row.proposed) return null;
  const original = `${resourceUrl('main', row.path, row.original.rev)}&original=1`;
  const proposed = row.proposed.rev === row.original.rev ? original : backupProposalUrl(id, index);
  if (row.proposed.kind === 'image') {
    return (
      <div className="bak-comparison batch-visual-diff">
        <figure>
          <figcaption>Original · {dimensions(row.original.width, row.original.height)} px</figcaption>
          <div className="batch-thumb checker"><img loading="lazy" src={original} alt="Original asset" /></div>
        </figure>
        <figure>
          <figcaption>Proposed · {dimensions(row.proposed.width, row.proposed.height)} px</figcaption>
          <div className="batch-thumb checker"><img loading="lazy" src={proposed} alt="Proposed asset" /></div>
        </figure>
      </div>
    );
  }
  if (textError) return <p role="alert" className="err">{textError}</p>;
  if (!textPair) return <p role="status" className="muted">Loading text comparison…</p>;
  return <TextDiffView compact before={textPair.before} after={textPair.after} originalLabel="Original" effectiveLabel="Proposed" />;
}

export function BakTools({ mode, project, initial, onClose }: { mode: Mode; project: ProjectSnapshot; initial?: FileInfo; onClose: () => void }) {
  const backup = project.bak!;
  const reference = useStore(s => s.reference);
  const [selected, setSelected] = useState<string[]>(initial && destination(initial, mode) ? [initial.path] : []);
  const [activeTarget, setActiveTarget] = useState(initial?.path ?? '');
  const [inputs, setInputs] = useState<Record<string, BackupPlanInput>>({});
  const [filter, setFilter] = useState('');
  const [offset, setOffset] = useState(0);
  const [sourceTheme, setSourceTheme] = useState(() => backup.themes.length > 1 ? (backup.activeTheme === 0 ? '1' : '0') : 'reference');
  const [sourceQuery, setSourceQuery] = useState('');
  const [sourceOffset, setSourceOffset] = useState(0);
  const [sourcePage, setSourcePage] = useState<{ files: FileInfo[]; total: number }>();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [review, setReview] = useState<BackupPlan>();
  const [openRow, setOpenRow] = useState<number>();
  const [file, setFile] = useState<string>();
  const [operation, setOperation] = useState<BackupTransform>({ kind: 'resize', width: initial?.width ?? 1, height: initial?.height ?? 1 });
  const options = project.files.filter(item => destination(item, mode) && item.path.toLowerCase().includes(filter.toLowerCase()));
  const title = mode === 'batch' ? 'Batch image replacement' : mode === 'mix' ? 'Mix theme resources' : 'Image tools';

  useEffect(() => {
    if (mode !== 'mix' || sourceTheme === 'reference' && !reference) return;
    let live = true;
    const timer = window.setTimeout(() => {
      void api.bakMixCatalog(sourceTheme === 'reference' ? undefined : Number(sourceTheme), sourceQuery, sourceOffset).then((page) => {
        if (live) { setSourcePage(page); setError(''); }
      }, (reason) => { if (live) setError(errorMessage(reason)); });
    }, 150);
    return () => { live = false; window.clearTimeout(timer); };
  }, [mode, sourceTheme, sourceQuery, sourceOffset, reference]);

  function select(path: string) {
    setActiveTarget(path);
    if (selected.includes(path)) {
      setSelected(selected.filter(item => item !== path));
      setInputs(({ [path]: _, ...rest }) => rest);
    } else if (selected.length < 32) setSelected([...selected, path]);
    else setError('Select at most 32 destinations per transaction.');
  }

  async function assignFiles() {
    const files = await open({ title: 'Choose matching replacement images', multiple: true, filters: IMAGES });
    if (!Array.isArray(files)) return;
    const name = (value: string) => fileName(value.replaceAll('\\', '/')).toLowerCase();
    const mapping = new Map<string, string>();
    const duplicates = new Set<string>();
    for (const path of files) { if (mapping.has(name(path))) duplicates.add(name(path)); mapping.set(name(path), path); }
    const names = selected.map(name);
    const unmatched = selected.filter((path) => !mapping.has(name(path)) || duplicates.has(name(path)) || names.filter(n => n === name(path)).length > 1);
    const extra = [...mapping.keys()].filter(n => !names.includes(n));
    if (unmatched.length || extra.length || selected.length !== files.length) {
      setError(`Filename matching was rejected. ${[...unmatched, ...extra].join(', ') || 'Duplicate or extra replacement files.'} Assign ambiguous rows individually.`);
      return;
    }
    setInputs(Object.fromEntries(selected.map(path => [path, { kind: 'file', file: mapping.get(name(path))! }])));
    setError('');
  }

  async function preflight() {
    setBusy(true); setError(''); setReview(undefined); setOpenRow(undefined);
    try {
      const requests: BackupPlanRequest[] = selected.map((path) => {
        const item = project.files.find(candidate => candidate.path === path);
        const input = mode === 'image' ? { kind: 'transform' as const, file, operation } : inputs[path];
        if (!item || !input) throw new Error(`Choose a replacement for ${path}.`);
        return { path, rev: item.rev, input };
      });
      setReview(await api.bakReviewPlan(backup.draft.session, requests));
    } catch (reason) { setError(errorMessage(reason)); }
    finally { setBusy(false); }
  }

  const close = () => {
    if (busy) return;
    if (review?.id) void api.bakCancelPlan(review.id).catch(() => undefined);
    onClose();
  };
  const background = mode === 'image' && operation.kind !== 'recolor' && operation.kind !== 'opacity';

  const activeThemeObj = backup.themes[backup.activeTheme];
  const activeThemeLabel = activeThemeObj ? (activeThemeObj.title.trim() || `Theme ${backup.activeTheme + 1}`) : 'Active theme';
  const moduleByAlias = useMemo(() => {
    const map = new Map<string, (typeof backup.modules)[number]>();
    for (const mod of backup.modules) {
      for (const path of mod.files) map.set(path, mod);
    }
    return map;
  }, [backup.modules]);
  const failedCount = review ? review.rows.filter((r) => !!r.error).length : 0;
  const validCount = review ? review.rows.filter((r) => !r.error && !!r.proposed).length : 0;

  return <Modal wide title={title} onClose={close} footer={<>
    <button className="btn" disabled={busy} onClick={close}>Cancel</button>
    {review?.id ? <button className="btn btn-primary" disabled={busy} onClick={async () => {
      setBusy(true); setError('');
      try { await applyBackupPlan(review.id!); onClose(); }
      catch (reason) { setReview(undefined); setError(errorMessage(reason)); }
      finally { setBusy(false); }
    }}>Apply {plural(validCount, 'change')}</button> : !review && <button className="btn btn-primary" disabled={busy || !selected.length} onClick={() => void preflight()}>{busy ? 'Validating…' : 'Review changes'}</button>}
  </>}>
    {error && <p role="alert" className="banner banner-err">{error}</p>}
    {review ? <>
      <div className={`banner ${review.id ? 'banner-warn' : 'banner-err'}`} role="status">
        {review.id
          ? `Preflight review only — no draft changes have been applied yet. ${plural(validCount, 'proposed change')} in ${activeThemeLabel} validated cleanly.`
          : `Preflight rejected (${plural(failedCount, 'error')}) — the draft is completely unchanged. No files were partially updated.`}
      </div>
      <div className="batch-review-summary">
        <span>Total proposed: <strong>{review.rows.length}</strong></span>
        <span>Validated: <strong className="ok">{validCount}</strong></span>
        {failedCount > 0 && <span>Rejected: <strong className="err">{failedCount}</strong></span>}
        <span className="muted">Target theme: {activeThemeLabel}</span>
      </div>
      <ul className="batch-review-list">{review.rows.map((row, i) => {
        const mod = moduleByAlias.get(row.path);
        const shared = mod && mod.owners > 1;
        const sourceText = describeSource(mode === 'image' ? { kind: 'transform', file, operation } : inputs[row.path], backup);
        return (
          <li key={row.path} className={`batch-review-row ${row.error ? 'is-failed' : 'is-valid'}`}>
            <div className="batch-review-top">
              <div className="batch-review-id">
                <strong>{fileName(row.path)}</strong>
                <ResourcePath path={row.path} />
              </div>
              <div className="batch-review-badges">
                {shared && <span className="badge badge-info">Shared · read-only</span>}
                <span className={`badge ${row.error ? 'badge-err' : 'badge-ok'}`}>{row.error ? 'Failed' : 'Validated'}</span>
              </div>
            </div>
            <dl className="kv batch-review-meta">
              <dt>Source</dt><dd>{sourceText}</dd>
              <dt>Destination</dt><dd>{activeThemeLabel}{row.identity ? ` · ${row.identity.code} (${row.identity.localId})` : mod ? ` · ${mod.resourceCode}` : ''}</dd>
              {row.original && row.proposed && <>
                <dt>Dimensions</dt>
                <dd>{row.original.width ? `${row.original.width} × ${row.original.height} → ${row.proposed.width} × ${row.proposed.height} px · Matching aspect/alpha verified` : 'XML / text resource'}</dd>
                <dt>Size</dt>
                <dd>{formatBytes(row.original.size)} → {formatBytes(row.proposed.size)}</dd>
              </>}
            </dl>
            {row.error && <div role="alert" className="err batch-review-error">{row.error.message}</div>}
            {review.id && row.original && row.proposed && (
              <div className="batch-review-compare">
                <button className="btn btn-sm" aria-expanded={openRow === i} onClick={() => setOpenRow(openRow === i ? undefined : i)}>
                  {openRow === i ? 'Hide comparison' : 'Compare original vs proposed'}
                </button>
                {openRow === i && <DraftDiff id={review.id} index={i} row={row} />}
              </div>
            )}
          </li>
        );
      })}</ul>
      <div className="row" style={{ marginTop: 8 }}>
        <button className="btn btn-sm" disabled={busy} onClick={() => { if (review.id) void api.bakCancelPlan(review.id); setReview(undefined); }}>Back to edit selection</button>
      </div>
    </> : mode === 'image' ? <div className="bak-tool-fields">
      <p>{initial?.path} · {initial?.width} × {initial?.height} px</p>
      <label>Operation <select value={operation.kind} onChange={event => {
        const width = initial?.width ?? 1, height = initial?.height ?? 1;
        switch (event.target.value) {
          case 'crop': setOperation({ kind: 'crop', x: 0, y: 0, width, height, targetWidth: width, targetHeight: height }); break;
          case 'recolor': setOperation({ kind: 'recolor', red: 255, green: 255, blue: 255 }); break;
          case 'opacity': setOperation({ kind: 'opacity', percent: 100 }); break;
          default: setOperation({ kind: 'resize', width, height });
        }
      }}><option value="resize">Resize</option><option value="crop">Crop</option><option value="recolor">Recolor</option><option value="opacity">Opacity</option></select></label>
      {background && <button className="btn btn-sm" onClick={async () => { const next = await open({ title: 'Choose source image', filters: IMAGES, multiple: false }); if (typeof next === 'string') setFile(next); }}>{file ? fileName(file) : 'Choose source image…'}</button>}
      {file && <button className="btn btn-sm" onClick={() => setFile(undefined)}>Use current asset</button>}
      {Object.entries(operation).filter(([name]) => name !== 'kind').map(([name, value]) => <label key={name}>
        {({ x: 'Left', y: 'Top', width: 'Width', height: 'Height', targetWidth: 'Output width', targetHeight: 'Output height', red: 'Red', green: 'Green', blue: 'Blue', percent: 'Opacity %' } as Record<string, string>)[name]}
        <input type="number" min={0} step={1} value={value as number} onChange={event => setOperation({ ...operation, [name]: event.target.valueAsNumber || 0 })} />
      </label>)}
      <p className="muted">Output dimensions and transparency must match the destination.</p>
    </div> : <div className="bak-tool-fields">
      <fieldset><legend>Destination resources</legend>
        <input type="search" aria-label="Filter destinations" value={filter} onChange={event => { setFilter(event.target.value); setOffset(0); }} />
        <ul className="bak-tree">{options.slice(offset, offset + PAGE).map(item => <li key={item.path}>
          <label><input type="checkbox" checked={selected.includes(item.path)} onChange={() => select(item.path)} /> {item.path}</label>
        </li>)}</ul>
        {pageButtons(offset, options.length, PAGE, setOffset)}
      </fieldset>
      {mode === 'batch' && <button className="btn" disabled={!selected.length} onClick={() => void assignFiles()}>Match files by filename…</button>}
      {selected.map(path => <div className="bak-pages" key={path}>
        <strong>{path}</strong>
        {mode === 'mix' ? <button className="btn btn-sm" aria-pressed={activeTarget === path} onClick={() => setActiveTarget(path)}>{inputs[path] && 'path' in inputs[path] ? (inputs[path] as { path: string }).path : 'Choose source for this asset'}</button>
          : <button className="btn btn-sm" onClick={async () => { const file = await open({ title: 'Choose replacement image', filters: IMAGES, multiple: false }); if (typeof file === 'string') setInputs({ ...inputs, [path]: { kind: 'file', file } }); }}>{inputs[path]?.kind === 'file' ? fileName((inputs[path] as { file: string }).file) : 'Assign file…'}</button>}
      </div>)}
      {mode === 'mix' && <fieldset><legend>Source resources</legend>
        <label>Source theme <select value={sourceTheme} onChange={(event) => { setSourcePage(undefined); setSourceOffset(0); setSourceTheme(event.target.value); }}>
          {backup.themes.map((theme, index) => index !== backup.activeTheme && <option key={theme.localId} value={index}>{theme.title}</option>)}
          <option value="reference">{reference?.title ?? 'Local reference package'}</option>
        </select></label>
        {sourceTheme === 'reference' && <button className="btn btn-sm" onClick={() => void openReference(false)}>Open MTZ or ZIP reference…</button>}
        <input type="search" aria-label="Filter source resources" value={sourceQuery} onChange={event => { setSourcePage(undefined); setSourceOffset(0); setSourceQuery(event.target.value); }} />
        <ul className="bak-tree">{sourcePage?.files.map(item => <li key={item.path}><button className="btn btn-ghost btn-sm" disabled={!selected.includes(activeTarget)} onClick={() => setInputs({ ...inputs, [activeTarget]: sourceTheme === 'reference' ? { kind: 'reference', path: item.path, rev: item.rev } : { kind: 'theme', theme: Number(sourceTheme), path: item.path, rev: item.rev } })}>{item.path} · {formatBytes(item.size)}</button></li>)}</ul>
        {pageButtons(sourceOffset, sourcePage?.total ?? 0, 100, (offset) => { setSourcePage(undefined); setSourceOffset(offset); })}
      </fieldset>}
    </div>}
  </Modal>;
}
