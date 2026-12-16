import { useCallback, useEffect, useMemo, useState } from 'react';
import { Bell, Folder, Grid2X2, Zap } from 'lucide-react';
import { errorMessage } from '../../lib/api';
import { unsupportedMamlFunctions } from '../../lib/maml';
import {
  isPhonePreviewPath, packageIconIndex, phoneDock, phoneFolder, phoneIconMask, phoneMamlOverrides, phoneManifests, phoneThemeFont, phoneWallpapers,
  type PhoneAppearance, type PhonePreviewMode,
} from '../../lib/phonePreviewAssets';
import type { FileInfo, ProjectSnapshot } from '../../lib/types';
import { indexStatusBarAssets, resolveStatusAssets } from '../../lib/statusBarAssets';
import { useStore } from '../../state/store';
import { usePackageFont } from '../common/themeFont';
import { ControlCenterDrawable } from './ControlCenterDrawable';
import { buildScene, configDefaults, findPages, MamlCanvas, parseMamlLayout, type LockPages } from './MamlPreview';
import { Battery, HomeScreen, Signal, StatusBar, SystemLockClock, useHomeColors, usePageDots, Wifi } from './PhoneMock';
import { HOME_APPS } from './PreviewView';
import { backupPreviewScope, previewImageUrl, readPreviewText, useOriginalPreview } from './previewResources';
import { InspectorGroup, OriginalPreviewStatus, PreviewControls } from './PreviewControls';
import { PreviewDiagnostics, PreviewInspector, usePreviewPresentation } from './PreviewWorkspace';

const width = 236;
const height = 524;
const MAML_BYTES = 768 * 1024;
type Fit = 'cover' | 'contain';
type LayoutInput = {
  file?: FileInfo; files: FileInfo[]; original: boolean; wallpaper?: FileInfo; fit: Fit;
  now: Date; animation: number | null; vars: Record<string, number>; state: number;
};

function usePreviewXml(file: FileInfo | undefined, original: boolean, limit: number) {
  const key = file ? `${original}:${file.rev}:${file.path}` : '';
  const [read, setRead] = useState<{ key: string; text?: string; issue?: string }>();
  useEffect(() => {
    if (!file) return;
    if (file.size > limit) {
      setRead({ key, issue: 'XML exceeds the preview size limit.' });
      return;
    }
    let current = true;
    void readPreviewText(file, original).then(result => {
      if (current) setRead({ key, text: result.text });
    }).catch(error => { if (current) setRead({ key, issue: errorMessage(error) }); });
    return () => { current = false; };
  }, [key, limit]);
  return read?.key === key ? read : undefined;
}

function inspectLayout(text: string) {
  if (text.length > MAML_BYTES || /<!DOCTYPE/i.test(text)) return { issue: 'Unsupported or over-limit layout XML.' };
  const parsed = parseMamlLayout(text);
  if (!parsed.doc || !parsed.ord) return { issue: 'The layout could not be parsed as XML.' };
  if (parsed.elements.length > 6000 || parsed.elements.some(element => {
    let parent = element.parentElement;
    for (let depth = 1; parent; depth++, parent = parent.parentElement) if (depth > 48) return true;
    return false;
  })) return { issue: 'The layout exceeds the preview element limit.' };
  const ignored = new Set<string>();
  for (const element of parsed.elements) {
    if (/^(?:Button|Unlocker|Slider|VirtualScreen|Script|Function|Video)$|(?:Binder|Command)$/.test(element.tagName) &&
        !['VariableCommand', 'ContentProviderBinder'].includes(element.tagName)) ignored.add(element.tagName);
    for (const attr of element.attributes) {
      if (!attr.value.includes('(')) continue;
      for (const name of unsupportedMamlFunctions(attr.value)) if (ignored.size < 40) ignored.add(`Expression ${name}`);
    }
  }
  return { doc: parsed.doc, ord: parsed.ord, pages: findPages(parsed.doc), ignored: [...ignored] };
}

function useLayout(input: LayoutInput, aspect?: number) {
  const { file, files, original, wallpaper, fit, now, animation, vars, state } = input;
  const read = usePreviewXml(file, original, MAML_BYTES);
  const pending = useStore(store => !original && !store.project?.bak && file ? store.drafts[file.path]?.text : undefined);
  const text = pending ?? read?.text;
  const parsed = useMemo(() => text === undefined ? undefined : inspectLayout(text), [text]);
  const directory = file?.path.slice(0, file.path.lastIndexOf('/') + 1);
  const configFile = useMemo(() => directory ? files.find(entry => entry.path === `${directory}config.xml`) : undefined, [files, directory]);
  const config = usePreviewXml(configFile, original, 96 * 1024);
  const defaults = useMemo(() => configDefaults(config?.text ?? null), [config?.text]);
  const members = useMemo(() => new Map(files.filter(entry => directory && entry.path.startsWith(directory)).map(entry => [entry.path, entry])), [files, directory]);
  const scene = useMemo(() => {
    if (!parsed?.doc || !parsed.ord || !directory) return;
    const options = parsed.pages && parsed.pages.values.length <= 24 ? parsed.pages : null;
    const overrides = options ? { ...vars, [options.name]: options.values[state] ?? options.values[0] } : vars;
    return buildScene(parsed.doc, parsed.ord, {
      phone: height / width, aspect, dir: directory, files: members, wallpaper, wallpaperFit: fit, now,
      t: animation, slot: 'main', config: defaults, overrides, bounded: true,
      url: asset => previewImageUrl(asset, asset === wallpaper ? 'wallpaper' : 'screenasset'),
    });
  }, [parsed, directory, members, wallpaper, fit, now, animation, vars, state, defaults, aspect]);
  return { scene, root: parsed?.doc?.documentElement.tagName, pages: parsed?.pages, issue: parsed?.issue ?? read?.issue,
    loading: !!file && text === undefined && !read?.issue,
    issues: [...new Set([...(parsed?.ignored ?? []), ...(scene?.unknown ?? [])])] };
}

function useAnimationClock(playing: boolean) {
  const [elapsed, setElapsed] = useState(0);
  useEffect(() => {
    if (!playing) return;
    let timer: number | undefined;
    let last = performance.now();
    setElapsed(0);
    const visibility = () => {
      window.clearInterval(timer);
      if (document.hidden) return;
      last = performance.now();
      timer = window.setInterval(() => {
        const now = performance.now();
        const step = now - last;
        last = now;
        setElapsed(previous => previous + step);
      }, 83);
    };
    visibility();
    document.addEventListener('visibilitychange', visibility);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener('visibilitychange', visibility);
    };
  }, [playing]);
  return playing ? elapsed : null;
}

function Wallpaper({ file, fit }: { file?: FileInfo; fit: Fit }) {
  const [failed, setFailed] = useState('');
  const src = file && previewImageUrl(file, 'wallpaper');
  return src && src !== failed ? (
    <img className="phone-preview-wallpaper" data-source="theme" src={src} style={{ objectFit: fit }} alt="" title={file.path}
      onError={() => setFailed(src)} />
  ) : <span className="phone-preview-missing-wallpaper" data-source="fallback">{file ? 'Wallpaper unavailable' : 'No theme wallpaper'}</span>;
}

function PhoneIndicators({ files, original, dark, now, font, battery }: {
  files: FileInfo[]; original: boolean; dark: boolean; now: Date; font?: string; battery: number;
}) {
  const index = useMemo(() => indexStatusBarAssets(files), [files]);
  const state = useMemo(() => ({ wifi: 4, mobile: 4, battery, charging: false, bluetooth: false, airplane: false, notification: false }), [battery]);
  const time = now.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false });
  const slots = ['mobile', 'wifi'] as const;
  return <StatusBar w={width} left={time} font={font} dark={dark} indicators={<>
    {slots.map(slot => {
      const asset = resolveStatusAssets(index, slot, state, dark ? 'light' : 'dark')[0];
      const Icon = slot === 'mobile' ? Signal : Wifi;
      return <ControlCenterDrawable key={slot} assets={asset ? [asset.file] : []} original={original} label={slot === 'wifi' ? 'Wi-Fi' : 'Mobile signal'}><Icon h={9} color="currentColor" /></ControlCenterDrawable>;
    })}
    <span title="Simulated battery indicator"><Battery w={16} level={battery / 100} color="currentColor" /> {battery}%</span>
  </>} />;
}

type ColumnDiag = {
  summary: string;
  issue?: string;
  failed?: boolean;
  unsupported?: string[];
  missing?: string[];
  font: string;
};

function MamlPhone({ mode, input, font, onPages, onDiag }: {
  mode: 'lock' | 'aod'; input: LayoutInput; font?: string;
  onPages?: (pages: LockPages | null) => void;
  onDiag?: (diag: Omit<ColumnDiag, 'font'>) => void;
}) {
  const { scene, root, pages, issue, issues, loading } = useLayout(input);
  const [failed, setFailed] = useState<number>();
  useEffect(() => { onPages?.(pages ?? null); }, [onPages, pages]);
  const valid = scene && (mode === 'aod' ? /^aod$/i.test(root ?? '') : root === 'Lockscreen');
  const scale = scene ? Math.min(width / scene.w, height / scene.h) : 1;
  const label = input.file?.path.split('!/').at(-1);
  useEffect(() => {
    if (!onDiag) return;
    const summary = valid
      ? `${label ?? 'layout'} · theme MAML`
      : loading
        ? 'Loading layout…'
        : mode === 'lock'
          ? 'Simulated clock and indicators'
          : input.file
            ? 'Unsupported AOD layout'
            : 'No supported AOD layout in this theme';
    onDiag({
      summary,
      issue,
      failed: !!valid && failed === input.file?.rev,
      unsupported: valid ? issues : undefined,
      missing: valid && scene ? scene.missing : undefined,
    });
  }, [onDiag, valid, label, loading, mode, input.file, issue, failed, issues, scene]);
  return (
    <div className="phone-screen phone-layout-screen" data-mode={mode} onErrorCapture={event => {
      if (event.target instanceof HTMLImageElement) setFailed(input.file?.rev);
    }}>
      {loading ? <p className="phone-layout-message" role="status" data-loading>Loading layout…</p> : valid ? (
        <div className="phone-maml-content" data-layout={mode} style={{ left: (width - scene.w * scale) / 2, top: (height - scene.h * scale) / 2 }}>
          <MamlCanvas scene={scene} scale={scale} font={font} />
        </div>
      ) : mode === 'lock' ? <>
        <Wallpaper file={input.wallpaper} fit={input.fit} />
        <SystemLockClock w={width} now={input.now} font={font} dark={false} />
        {input.vars.battery_state === 1 && <span className="phone-preview-battery"><Zap size={12} /> {input.vars.battery_level}%</span>}
      </> : (
        <div className="phone-layout-message aod-empty-state">
          <p>{input.file ? 'The AOD layout could not be rendered.' : 'This theme has no supported AOD layout.'}</p>
          <p className="muted">Simulation overrides require a renderable AOD MAML layout.</p>
        </div>
      )}
      {mode === 'lock' && input.vars.notification_count > 0 && (
        <span className="phone-preview-notifications" title="Simulated notification count"><Bell size={12} /> {input.vars.notification_count}</span>
      )}
    </div>
  );
}

function LauncherWidget({ input, font }: { input: LayoutInput; font?: string }) {
  const { scene, issues, issue } = useLayout(input, 0.51);
  if (!scene) return issue ? <span className="muted">{issue}</span> : null;
  return <div title={issues.length ? `Widget limitations · ${issues.join(', ')}` : 'Themed clock widget'} data-layout="widget">
    <MamlCanvas scene={scene} scale={width / scene.w} font={font} />
  </div>;
}

function LauncherPhone({ input, font, appearance, columns, rows, onDiag }: {
  input: LayoutInput; font?: string; appearance: PhoneAppearance; columns: number; rows: number;
  onDiag?: (diag: Omit<ColumnDiag, 'font'>) => void;
}) {
  const { files, original, wallpaper, fit, now } = input;
  const darkInk = appearance === 'light';
  const colors = useHomeColors(files, original, appearance === 'dark');
  const dots = usePageDots(files, darkInk);
  const icons = useMemo(() => packageIconIndex(files, appearance), [files, appearance]);
  const url = useCallback((file: FileInfo) => previewImageUrl(file, 'screenasset'), []);
  const { mask, dock, folder, widget } = useMemo(() => ({
    mask: phoneIconMask(files, appearance), dock: phoneDock(files, appearance), folder: phoneFolder(files, appearance),
    widget: phoneManifests(files, 'widgets', appearance)[0],
  }), [files, appearance]);
  const apps = HOME_APPS.slice(0, columns * rows + 4).map(([pkg, label]) => ({ label, file: icons.get(pkg) }));
  // The folder is a preview tile, separate from the deterministic sample app identities.
  const grid = apps.slice(4);
  if (grid.length) grid[grid.length - 1] = { label: 'Folder', file: undefined };
  const launcherTone = { top: darkInk, body: darkInk };
  const matchedIcons = apps.slice(0, -1).filter(app => app.file).length;
  useEffect(() => {
    onDiag?.({
      summary: `${matchedIcons} matched theme icons${mask ? ' · theme icon mask' : ''} · letter tiles mark simulated fallbacks`,
    });
  }, [onDiag, matchedIcons, mask]);
  return (
    <div className="phone-screen phone-layout-screen" data-mode="launcher">
      <Wallpaper file={wallpaper} fit={fit} />
      <div className="phone-preview-status"><PhoneIndicators files={files} original={original} dark={darkInk} now={now} font={font} battery={input.vars.battery_level} /></div>
      <HomeScreen w={width} h={height} font={font} icons={[]} grid={grid} dock={apps.slice(0, 4)} dots={dots} colors={colors} tone={launcherTone}
        preview={{
          columns, rows, url,
          fallback: label => label === 'Folder'
            ? <ControlCenterDrawable original={original} assets={folder ? [folder] : []} background label="Folder background"><Folder size={14} /></ControlCenterDrawable>
            : <span className="phone-preview-icon-fallback" title={`${label} · simulated icon`}
              style={mask ? { maskImage: `url("${url(mask)}")` } : undefined}>{label[0] || <Grid2X2 size={12} />}</span>,
          dockBackground: dock ? <ControlCenterDrawable assets={[dock]} original={original} background label="Dock background" /> : undefined,
          widget: widget ? <LauncherWidget font={font} input={{ ...input, file: widget, wallpaper: undefined }} /> : undefined,
        }} />
    </div>
  );
}

function ScreenColumn({ sideKey, mode, title, input, appearance, columns, rows, onPages, onReport }: {
  sideKey: 'original' | 'effective'; mode: PhonePreviewMode; title: string; input: LayoutInput; appearance: PhoneAppearance; columns: number; rows: number;
  onPages?: (pages: LockPages | null) => void;
  onReport: (side: 'original' | 'effective', diag: ColumnDiag) => void;
}) {
  const fontFile = useMemo(() => phoneThemeFont(input.files), [input.files]);
  const font = usePackageFont(fontFile, 'main', fontFile && previewImageUrl(fontFile, 'screenfont'));
  const fontLabel = font.family ? 'Theme font' : font.failed ? 'Theme font unavailable · system font' : 'System font';
  const handleDiag = useCallback((diag: Omit<ColumnDiag, 'font'>) => {
    onReport(sideKey, { ...diag, font: fontLabel });
  }, [onReport, sideKey, fontLabel]);
  return <section className="phone-preview-column" aria-label={title}>
    <strong>{title}</strong>
    {mode === 'launcher' ? <LauncherPhone input={input} font={font.family ?? undefined} appearance={appearance} columns={columns} rows={rows} onDiag={handleDiag} />
      : <MamlPhone mode={mode} input={input} font={font.family ?? undefined} onPages={onPages} onDiag={handleDiag} />}
  </section>;
}

function localDay() {
  const now = new Date();
  return [now.getFullYear(), now.getMonth() + 1, now.getDate()].map(part => String(part).padStart(2, '0')).join('-');
}

export function PhoneLayoutPreview({ mode, project }: { mode: PhonePreviewMode; project: ProjectSnapshot }) {
  const [appearance, setAppearance] = useState<PhoneAppearance>('dark');
  const { original: showOriginal, effective: showEffective } = usePreviewPresentation();
  const [wallPath, setWallPath] = useState('');
  const [layoutPath, setLayoutPath] = useState('');
  const [fit, setFit] = useState<Fit>('cover');
  const [date, setDate] = useState(localDay);
  const [time, setTime] = useState('09:41');
  const [battery, setBattery] = useState(82);
  const [charging, setCharging] = useState(false);
  const [notifications, setNotifications] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [columns, setColumns] = useState(4);
  const [rows, setRows] = useState(2);
  const [pages, setPages] = useState<LockPages | null>(null);
  const [state, setState] = useState(0);
  const [diags, setDiags] = useState<{ original?: ColumnDiag; effective?: ColumnDiag }>({});
  const scope = backupPreviewScope(project);
  const reportDiag = useCallback((side: 'original' | 'effective', next: ColumnDiag) => {
    setDiags((prev) => (JSON.stringify(prev[side]) === JSON.stringify(next) ? prev : { ...prev, [side]: next }));
  }, []);
  useEffect(() => {
    setWallPath('');
    setLayoutPath('');
    setPages(null);
    setState(0);
    setPlaying(false);
  }, [scope]);
  const animation = useAnimationClock(playing);
  const baseline = useOriginalPreview(project, showOriginal, isPhonePreviewPath);
  const now = useMemo(() => {
    const selected = new Date(`${date}T${time}:00`);
    return Number.isNaN(selected.getTime()) ? new Date() : selected;
  }, [date, time]);
  const vars = useMemo(() => phoneMamlOverrides(battery, charging, notifications, appearance), [battery, charging, notifications, appearance]);
  const choices = useMemo(() => mode === 'launcher' ? [] : phoneManifests(project.files, mode, appearance), [mode, project.files, appearance]);
  const walls = useMemo(() => mode === 'aod' ? [] : phoneWallpapers(project.files, mode, appearance), [mode, project.files, appearance]);
  const originalChoices = useMemo(() => !baseline.files || mode === 'launcher' ? [] : baseline.files === project.files ? choices
    : phoneManifests(baseline.files, mode, appearance), [baseline.files, project.files, mode, appearance, choices]);
  const originalWalls = useMemo(() => !baseline.files || mode === 'aod' ? [] : baseline.files === project.files ? walls
    : phoneWallpapers(baseline.files, mode, appearance), [baseline.files, project.files, mode, appearance, walls]);
  const selectFile = (files: FileInfo[], path: string) => files.find(file => file.path === path) ?? files[0];
  const file = selectFile(choices, layoutPath);
  const wallpaper = selectFile(walls, wallPath);
  const shared = { fit, now, animation, vars, state };
  const input = { ...shared, files: project.files, original: false, file, wallpaper };
  const previous = baseline.files && { ...shared, files: baseline.files, original: true,
    file: selectFile(originalChoices, file?.path ?? ''),
    wallpaper: selectFile(originalWalls, wallpaper?.path ?? ''),
  };
  const changeAppearance = (value: PhoneAppearance) => {
    setAppearance(value);
    setWallPath('');
    setLayoutPath('');
    setState(0);
  };
  const reset = () => {
    changeAppearance('dark');
    setFit('cover');
    setDate(localDay());
    setTime('09:41');
    setBattery(82);
    setCharging(false);
    setNotifications(0);
    setPlaying(false);
    setColumns(4);
    setRows(2);
  };
  const aodUnsupported = mode === 'aod' && !file;
  const origDiag = showOriginal ? diags.original : undefined;
  const effDiag = showEffective ? diags.effective : undefined;
  const sameDiag = !!origDiag && !!effDiag && JSON.stringify(origDiag) === JSON.stringify(effDiag);

  return <section className="phone-layout-preview view-pad" aria-label={`${{ lock: 'Lock screen', launcher: 'Launcher', aod: 'Always-on display' }[mode]} preview`}>
    <PreviewInspector><div className="statusbar-controls">
      {aodUnsupported && <p className="muted sim-note">No renderable AOD layout is present; time, battery, charging, notifications, and animation controls are inactive.</p>}
      <InspectorGroup title="Clock & Device">
        <label className="row">Time <input className="input" type="time" disabled={aodUnsupported} value={time} onChange={event => { if (event.target.value) setTime(event.target.value); }} /></label>
        {mode !== 'launcher' && <>
          <label className="row">Date <input className="input" type="date" disabled={aodUnsupported} value={date} onChange={event => { if (event.target.value) setDate(event.target.value); }} /></label>
          <label className="check"><input type="checkbox" disabled={aodUnsupported} checked={charging} onChange={event => setCharging(event.target.checked)} /> Charging</label>
          <label className="row">Notifications <input className="input" type="number" disabled={aodUnsupported} min={0} max={99} value={notifications}
            onChange={event => setNotifications(Math.min(99, Math.max(0, Number(event.target.value) || 0)))} /></label>
        </>}
        <label className="row">Battery <input type="range" disabled={aodUnsupported} min={0} max={100} value={battery} onChange={event => setBattery(Number(event.target.value))} /> {battery}%</label>
      </InspectorGroup>
      {(mode !== 'aod' || !!file || choices.length > 1 || walls.length > 1) && (
        <InspectorGroup title={mode === 'launcher' ? 'Home Grid & Wallpaper' : 'Layout & Animation'}>
          {mode !== 'launcher' && (
            <button type="button" className="btn btn-sm" disabled={!file || aodUnsupported} aria-pressed={playing} onClick={() => setPlaying(!playing)}>
              {playing ? 'Pause animations' : 'Play animations'}
            </button>
          )}
          {choices.length > 1 && <label className="row">Layout <select className="select" value={file?.path} onChange={event => { setLayoutPath(event.target.value); setState(0); }}>
            {choices.map(choice => <option key={choice.path} value={choice.path}>{choice.path}</option>)}
          </select></label>}
          {mode !== 'launcher' && pages && pages.values.length <= 24 && <label className="row">Layout state <select className="select" value={pages.values[state] === undefined ? 0 : state} onChange={event => setState(Number(event.target.value))}>
            {pages.values.map((value, i) => <option key={value} value={i}>{value}</option>)}
          </select></label>}
          {walls.length > 1 && <label className="row">Wallpaper <select className="select" value={wallpaper?.path} onChange={event => setWallPath(event.target.value)}>
            {walls.map(wall => <option key={wall.path} value={wall.path}>{wall.path}</option>)}
          </select></label>}
          {mode !== 'aod' && <label className="row">Wallpaper fit <select className="select" value={fit} onChange={event => setFit(event.target.value === 'contain' ? 'contain' : 'cover')}>
            <option value="cover">Crop to fill</option><option value="contain">Fit image</option>
          </select></label>}
          {mode === 'launcher' && <>
            <label className="row">Columns <select className="select" value={columns} onChange={event => setColumns(Number(event.target.value))}><option>4</option><option>5</option></select></label>
            <label className="row">Rows <select className="select" value={rows} onChange={event => setRows(Number(event.target.value))}><option>2</option><option>3</option></select></label>
          </>}
        </InspectorGroup>
      )}
      <PreviewControls appearance={appearance} setAppearance={changeAppearance} reset={reset} />
    </div></PreviewInspector>
    <PreviewDiagnostics>
      {sameDiag && effDiag ? (
        <div className="diag-row">
          <span>{effDiag.font} · {effDiag.summary}</span>
          {effDiag.issue && <span className="warn" role="status">{effDiag.issue}</span>}
          {(effDiag.unsupported?.length || effDiag.missing?.length) ? (
            <details><summary>Renderer limitations</summary>
              {!!effDiag.unsupported?.length && <p>Unsupported or approximated · {effDiag.unsupported.join(', ')}</p>}
              {!!effDiag.missing?.length && <p>Unresolved image references · {effDiag.missing.join(', ')}</p>}
            </details>
          ) : null}
        </div>
      ) : (
        <>
          {origDiag && <div className="diag-row">
            <strong>Original:</strong> <span>{origDiag.font} · {origDiag.summary}</span>
            {origDiag.issue && <span className="warn" role="status">{origDiag.issue}</span>}
            {(origDiag.unsupported?.length || origDiag.missing?.length) ? (
              <details><summary>Original limitations</summary>
                {!!origDiag.unsupported?.length && <p>Unsupported or approximated · {origDiag.unsupported.join(', ')}</p>}
                {!!origDiag.missing?.length && <p>Unresolved image references · {origDiag.missing.join(', ')}</p>}
              </details>
            ) : null}
          </div>}
          {effDiag && <div className="diag-row">
            <strong>{project.bak ? 'Effective draft:' : 'Effective:'}</strong> <span>{effDiag.font} · {effDiag.summary}</span>
            {effDiag.issue && <span className="warn" role="status">{effDiag.issue}</span>}
            {effDiag.failed && <span className="muted">Some scene graphics could not be loaded.</span>}
            {(effDiag.unsupported?.length || effDiag.missing?.length) ? (
              <details><summary>{project.bak ? 'Effective draft limitations' : 'Effective limitations'}</summary>
                {!!effDiag.unsupported?.length && <p>Unsupported or approximated · {effDiag.unsupported.join(', ')}</p>}
                {!!effDiag.missing?.length && <p>Unresolved image references · {effDiag.missing.join(', ')}</p>}
              </details>
            ) : null}
          </div>}
        </>
      )}
    </PreviewDiagnostics>
    <div className="phone-layout-columns">
      {showOriginal && (previous ? <ScreenColumn sideKey="original" mode={mode} title="Original" input={previous} appearance={appearance} columns={columns} rows={rows} onPages={showEffective ? undefined : setPages} onReport={reportDiag} />
        : <OriginalPreviewStatus failed={baseline.failed} />)}
      {showEffective && <ScreenColumn sideKey="effective" mode={mode} title={project.bak ? 'Effective draft' : 'Effective theme'} input={input} appearance={appearance} columns={columns} rows={rows} onPages={setPages} onReport={reportDiag} />}
    </div>
  </section>;
}
