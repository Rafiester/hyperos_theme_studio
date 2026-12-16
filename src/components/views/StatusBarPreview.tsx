import { useMemo, useState, type ReactNode } from 'react';
import { Bell, Bluetooth, Plane, Zap } from 'lucide-react';
import { batteryStripFrame, indexStatusBarAssets, isStatusBarPath, resolveStatusAssets, statusSlots, visibleStatusSlots,
  type StatusAppearance, type StatusAsset, type StatusSlot, type StatusState } from '../../lib/statusBarAssets';
import type { ProjectSnapshot } from '../../lib/types';
import { Battery, Signal, StatusBar, Wifi } from './PhoneMock';
import { useClock } from './PreviewView';
import { previewImageUrl, useOriginalPreview } from './previewResources';
import { InspectorGroup, OriginalPreviewStatus, PreviewControls } from './PreviewControls';
import { PreviewDiagnostics, PreviewInspector, usePreviewPresentation } from './PreviewWorkspace';

const width = 360;
const initialState: StatusState = { wifi: 4, mobile: 4, battery: 82, charging: false, bluetooth: false, airplane: false, notification: false };

function Fallback({ slot, state }: { slot: StatusSlot; state: StatusState }) {
  const glyphs = { charging: Zap, bluetooth: Bluetooth, airplane: Plane, notification: Bell };
  let icon: ReactNode;
  if (slot === 'mobile') icon = <Signal h={13} color="currentColor" level={state.mobile} />;
  else if (slot === 'wifi') icon = <Wifi h={13} color="currentColor" level={state.wifi} />;
  else if (slot === 'battery') icon = <Battery w={22} color="currentColor" level={state.battery / 100} />;
  else {
    const Glyph = glyphs[slot];
    icon = <Glyph size={15} aria-hidden />;
  }
  return <span className="statusbar-indicator" data-source="fallback" title={`${statusSlots[slot]} · fallback icon`} role="img" aria-label={`${statusSlots[slot]} fallback icon`}>{icon}</span>;
}

function StatusImage({ assets, slot, state }: {
  assets: StatusAsset[]; slot: StatusSlot; state: StatusState;
}) {
  const [attempt, setAttempt] = useState(0);
  const [dimensions, setDimensions] = useState<{ w: number; h: number }>();
  const asset = assets[attempt];
  if (!asset) return <Fallback slot={slot} state={state} />;

  const frame = dimensions && asset.sprite ? batteryStripFrame(dimensions.h, state.battery) : undefined;
  const displayH = 20;
  const displayW = dimensions ? Math.min(34, displayH * dimensions.w / (frame?.height ?? dimensions.h)) : displayH;
  const zoom = frame && dimensions ? Math.min(displayH / frame.height, displayW / dimensions.w) : 1;
  const source = asset.defaultVariant ? 'default' : 'theme';
  const label = `${statusSlots[slot]} · ${asset.defaultVariant ? 'default theme variant' : 'theme image'}`;
  const next = () => { setDimensions(undefined); setAttempt(attempt + 1); };
  const { path, rev } = asset.file;
  return (
    <span className="statusbar-indicator" data-source={dimensions ? source : 'loading'} title={`${label}\n${path}`} role="img" aria-label={label}>
      <span className="statusbar-crop" style={{ width: displayW, height: frame ? frame.height * zoom : displayH }}>
        <img key={`${path}:${rev}`} alt="" src={previewImageUrl(asset.file)}
          onError={next} onLoad={({ currentTarget: image }) => {
            const { naturalWidth: w, naturalHeight: h } = image;
            if (!w || !h || (h > 512 && (!asset.sprite || !batteryStripFrame(h, state.battery)))) next();
            else setDimensions({ w, h });
          }}
          style={frame && dimensions
            ? { width: dimensions.w * zoom, height: dimensions.h * zoom, top: -frame.offset * zoom }
            : { width: displayW, height: displayH, visibility: dimensions ? 'visible' : 'hidden' }} />
      </span>
    </span>
  );
}

function StatusRow({ index, state, appearance, time, label }: {
  index: ReturnType<typeof indexStatusBarAssets>; state: StatusState; appearance: StatusAppearance; time: string; label: string;
}) {
  function image(slot: StatusSlot) {
    const assets = resolveStatusAssets(index, slot, state, appearance);
    const key = JSON.stringify(assets.map(({ file }) => [file.path, file.rev]));
    return <StatusImage key={key} assets={assets} slot={slot} state={state} />;
  }
  const slots = visibleStatusSlots(state);
  return (
    <div className="statusbar-example">
      <strong>{label}</strong>
      <div className="statusbar-sample" data-appearance={appearance} aria-label={`${label} status bar`}>
        <StatusBar w={width} left={time} dark={appearance === 'light'} notification={state.notification ? image('notification') : undefined}
          indicators={slots.filter(slot => slot !== 'notification').map(slot => (
            <span className="statusbar-slot" key={slot}>{image(slot)}{slot === 'battery' && <span>{state.battery}%</span>}</span>
          ))} />
      </div>
    </div>
  );
}

export function StatusBarPreview({ project }: { project: ProjectSnapshot }) {
  const [state, setState] = useState(initialState);
  const [appearance, setAppearance] = useState<StatusAppearance>('dark');
  const { original: showOriginal, effective: showEffective } = usePreviewPresentation();
  const effective = useMemo(() => indexStatusBarAssets(project.files), [project.files]);
  const time = useClock().toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', hour12: false });
  const baseline = useOriginalPreview(project, showOriginal, isStatusBarPath);
  const original = useMemo(() => baseline.files === project.files ? effective : baseline.files && indexStatusBarAssets(baseline.files),
    [baseline.files, project.files, effective]);
  return (
    <section className="statusbar-preview view-pad" aria-label="Status bar preview">
      <PreviewInspector><div className="statusbar-controls">
        <InspectorGroup title="Signals & Battery">
          {(['wifi', 'mobile'] as const).map(slot => (
            <label className="row" key={slot}>{statusSlots[slot]}
              <select className="select" value={state[slot]} disabled={slot === 'mobile' && state.airplane}
                onChange={event => setState(previous => ({ ...previous, [slot]: Number(event.target.value) }))}>
                <option value={-1}>Off</option>
                {Array.from({ length: slot === 'mobile' ? 6 : 5 }, (_, level) => <option key={level} value={level}>{level}</option>)}
              </select>
            </label>
          ))}
          <label className="row">Battery
            <input type="range" min={0} max={100} value={state.battery} onChange={event => setState(previous => ({ ...previous, battery: Number(event.target.value) }))} />
            <span>{state.battery}%</span>
          </label>
        </InspectorGroup>
        <InspectorGroup title="Indicators">
          {(['charging', 'bluetooth', 'airplane', 'notification'] as const).map(slot => (
            <label className="check" key={slot}>
              <input type="checkbox" checked={state[slot]} onChange={event => setState(previous => ({ ...previous, [slot]: event.target.checked }))} /> {statusSlots[slot]}
            </label>
          ))}
        </InspectorGroup>
        <PreviewControls appearance={appearance} setAppearance={setAppearance}
          reset={() => { setState(initialState); setAppearance('dark'); }} />
      </div></PreviewInspector>
      <PreviewDiagnostics>
        <span className="muted">Dotted underline marks a fallback icon. Dashed underline marks a default theme variant.</span>
      </PreviewDiagnostics>
      <div className="statusbar-examples">
        {showOriginal && (original
          ? <StatusRow index={original} state={state} appearance={appearance} time={time} label="Original" />
          : <OriginalPreviewStatus failed={baseline.failed} />)}
        {showEffective && <StatusRow index={effective} state={state} appearance={appearance} time={time} label={project.bak ? 'Effective draft' : 'Effective theme'} />}
      </div>
    </section>
  );
}
