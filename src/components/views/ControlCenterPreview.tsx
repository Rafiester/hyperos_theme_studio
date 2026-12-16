import { useEffect, useMemo, useState, type CSSProperties } from 'react';
import { Bluetooth, Flashlight, Music, Pause, Plane, Play, RotateCcw, Signal, SkipBack, SkipForward, Sun, Volume2, VolumeX, Wifi } from 'lucide-react';
import { backgroundNames, controlSlots, controlToggles, indexControlCenterAssets, isControlCenterPath, mediaBackgroundNames, mediaIconNames,
  parseControlValues, resolveControlAssets, resolveControlValues, sliderNames, toggleNames, type ControlIndex, type ControlToggle } from '../../lib/controlCenterAssets';
import type { ProjectSnapshot } from '../../lib/types';
import type { StatusAppearance } from '../../lib/statusBarAssets';
import { ControlCenterDrawable } from './ControlCenterDrawable';
import { readPreviewText, useOriginalPreview } from './previewResources';
import { InspectorGroup, OriginalPreviewStatus, PreviewControls } from './PreviewControls';
import { PreviewDiagnostics, PreviewInspector, usePreviewPresentation } from './PreviewWorkspace';

const glyphs = { wifi: Wifi, mobile: Signal, bluetooth: Bluetooth, airplane: Plane, flashlight: Flashlight, silent: VolumeX, rotation: RotateCcw };
const initial = { toggles: { wifi: true, mobile: true, bluetooth: false, airplane: false, flashlight: false, silent: false, rotation: false },
  brightness: 65, volume: 35, playing: false, track: 1 };
type ControlState = typeof initial;

function useControlValues(index: ControlIndex, appearance: StatusAppearance, original: boolean) {
  const files = useMemo(() => resolveControlValues(index, appearance), [index, appearance]);
  const [result, setResult] = useState<{ files: typeof files; values: Record<string, string>; errors: number }>();
  useEffect(() => {
    let active = true;
    void Promise.all(files.map(async file => {
      const text = await readPreviewText(file, original).catch(() => undefined);
      if (!text || text.lossy) return;
      return parseControlValues(text.text);
    })).then(rows => {
      if (active) setResult({ files, values: Object.assign({}, ...rows), errors: rows.filter(row => !row).length });
    });
    return () => { active = false; };
  }, [files, original]);
  return result?.files === files ? result : undefined;
}

function ControlPanel({ label, index, original, appearance, state, update }: {
  label: string; index: ControlIndex; original: boolean; appearance: StatusAppearance; state: ControlState;
  update: (fn: (previous: ControlState) => ControlState) => void;
}) {
  const xml = useControlValues(index, appearance, original);
  const values = xml?.values ?? {};
  const style: CSSProperties = { backgroundColor: values.control_center_background_color, borderRadius: values.control_center_universal_corner_radius };
  const colors = (enabled: boolean, card: boolean) => {
    const state = enabled ? 'enabled' : 'disabled';
    return {
      borderRadius: values.control_center_universal_corner_radius,
      backgroundColor: (card && values[`qs_card_${state}_color`]) || values[`qs_${state}_color`],
      color: (card && values[`qs_card_primary_text_${state}_color`]) || values[`qs_icon_${state}_color`],
    };
  };

  function toggle(slot: ControlToggle) {
    const enabled = state.toggles[slot];
    const card = slot === 'wifi' || slot === 'mobile';
    const Icon = glyphs[slot];
    const name = controlToggles[slot];
    return (
      <button type="button" key={slot} className={`cc-toggle ${card ? 'cc-card' : ''}`} aria-pressed={enabled}
        style={colors(enabled, card)} onClick={() => update(previous => ({
          ...previous, toggles: { ...previous.toggles, [slot]: !previous.toggles[slot] },
        }))}>
        <ControlCenterDrawable original={original} assets={resolveControlAssets(index, backgroundNames(card ? slot : 'tile', enabled), appearance, true)}
          background label={`${name} background`}>
          <ControlCenterDrawable original={original} assets={resolveControlAssets(index, toggleNames(slot, enabled), appearance, false)} label={`${name} icon`}><Icon size={21} /></ControlCenterDrawable>
          <span>{name}</span>
        </ControlCenterDrawable>
      </button>
    );
  }

  function slider(kind: 'brightness' | 'volume') {
    const Icon = kind === 'brightness' ? Sun : Volume2;
    const name = kind === 'brightness' ? 'Brightness' : 'Volume';
    const amount = state[kind];
    const corner = values.toggle_slider_clip_round_corner_radius ?? values.control_center_universal_corner_radius;
    return (
      <label className="cc-slide" style={{ borderRadius: corner, backgroundColor: values.toggle_slider_background_color }}>
        <ControlCenterDrawable original={original} assets={resolveControlAssets(index, sliderNames(kind, false), appearance, true)} background label={`${name} track`}>
          <span className="cc-slide-fill" style={{
            width: `${amount}%`, borderRadius: corner, backgroundColor: values.toggle_slider_progress_color ?? values.toggle_slider_detail_progress_background_color,
          }}>
            <ControlCenterDrawable original={original} assets={resolveControlAssets(index, sliderNames(kind, true), appearance, true)} background label={`${name} fill`} />
          </span>
          <span className="cc-slider-label"><Icon size={16} />{name} {amount}%</span>
          <input type="range" min={0} max={100} value={amount} aria-label={`${label} ${name}`}
            onChange={event => { const value = Number(event.target.value); update(previous => ({ ...previous, [kind]: value })); }} />
        </ControlCenterDrawable>
      </label>
    );
  }

  function mediaButton(action: 'play' | 'pause' | 'previous' | 'next') {
    const Icon = { play: Play, pause: Pause, previous: SkipBack, next: SkipForward }[action];
    return (
      <button type="button" className="btn btn-ghost btn-sm" aria-label={`${label} ${action}`}
        onClick={() => update(previous => action === 'play' || action === 'pause' ? { ...previous, playing: !previous.playing }
          : { ...previous, track: Math.max(1, previous.track + (action === 'next' ? 1 : -1)) })}>
        <ControlCenterDrawable original={original} assets={resolveControlAssets(index, mediaIconNames(action), appearance, false)} label={`Media ${action}`}><Icon size={18} /></ControlCenterDrawable>
      </button>
    );
  }

  return (
    <section className="cc-example" aria-label={`${label} Control Center`}>
      <strong>{label}</strong>
      <div className="cc-screen" data-appearance={appearance} style={style}>
        <div className="cc-grid">{controlSlots.map(toggle)}</div>
        <div className="cc-sliders">{slider('brightness')}{slider('volume')}</div>
        <div className="cc-media" style={{ color: values.media_player_empty_state_text_color, borderRadius: values.control_center_universal_corner_radius }}>
          <ControlCenterDrawable original={original} assets={resolveControlAssets(index, mediaBackgroundNames, appearance, true)} background label="Media player background">
            <span className="cc-media-line"><Music size={16} /> <span>Track {state.track}</span>
              {mediaButton('previous')}{mediaButton(state.playing ? 'pause' : 'play')}{mediaButton('next')}</span>
          </ControlCenterDrawable>
        </div>
      </div>
    </section>
  );
}

export function ControlCenterPreview({ project }: { project: ProjectSnapshot }) {
  const [appearance, setAppearance] = useState<StatusAppearance>('dark');
  const { original: showOriginal, effective: showEffective } = usePreviewPresentation();
  const [state, update] = useState(initial);
  const effective = useMemo(() => indexControlCenterAssets(project.files), [project.files]);
  const baseline = useOriginalPreview(project, showOriginal, isControlCenterPath);
  const original = useMemo(() => baseline.files === project.files ? effective : baseline.files && indexControlCenterAssets(baseline.files),
    [baseline.files, project.files, effective]);
  const origSummary = original ? `${original.images.size} recognized drawables` : undefined;
  const effSummary = `${effective.images.size} recognized drawables`;
  const sameCoverage = showOriginal && showEffective && origSummary === effSummary;

  return (
    <section className="cc-preview view-pad" aria-label="Control Center preview">
      <PreviewInspector><div className="statusbar-controls">
        <InspectorGroup title="Quick settings">
          {controlSlots.map(slot => <label className="check" key={slot}><input type="checkbox" checked={state.toggles[slot]}
            onChange={event => { const enabled = event.target.checked; update(previous => ({ ...previous, toggles: { ...previous.toggles, [slot]: enabled } })); }} />{controlToggles[slot]}</label>)}
        </InspectorGroup>
        <InspectorGroup title="Sliders & media">
          {(['brightness', 'volume'] as const).map(kind => <label className="row" key={kind}>{kind === 'brightness' ? 'Brightness' : 'Volume'}
            <input type="range" value={state[kind]} onChange={event => { const value = Number(event.target.value); update(previous => ({ ...previous, [kind]: value })); }} />{state[kind]}%</label>)}
          <button type="button" className="btn btn-sm" aria-pressed={state.playing} onClick={() => update(previous => ({ ...previous, playing: !previous.playing }))}>{state.playing ? 'Pause media' : 'Play media'}</button>
        </InspectorGroup>
        <PreviewControls appearance={appearance} setAppearance={setAppearance}
          reset={() => { update(initial); setAppearance('dark'); }} />
      </div></PreviewInspector>
      <PreviewDiagnostics>
        <span>
          {sameCoverage
            ? `Coverage: ${effSummary} (same in Original and Effective)`
            : [origSummary ? `Original: ${origSummary}` : null, showEffective ? `Effective: ${effSummary}` : null].filter(Boolean).join(' · ')}
        </span>
        <span className="muted">Dotted marks indicate fallback. Dashed marks indicate approximate nine-patch rendering.</span>
      </PreviewDiagnostics>
      <div className="cc-examples">
        {showOriginal && (original
          ? <ControlPanel label="Original" index={original} state={state} appearance={appearance} original update={update} />
          : <OriginalPreviewStatus failed={baseline.failed} />)}
        {showEffective && <ControlPanel label={project.bak ? 'Effective draft' : 'Effective theme'} index={effective} state={state} appearance={appearance} original={false} update={update} />}
      </div>
    </section>
  );
}
