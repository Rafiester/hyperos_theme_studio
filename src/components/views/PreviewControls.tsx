import type { ReactNode } from 'react';
import type { StatusAppearance } from '../../lib/statusBarAssets';

export const SHARED_PREVIEW_MODES = [
  ['statusbar', 'Status Bar'],
  ['controlcenter', 'Control Center'],
  ['lock', 'Lock Screen'],
  ['launcher', 'Launcher'],
  ['aod', 'Always-on Display'],
] as const;

export function InspectorGroup({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="sim-group">
      <h3>{title}</h3>
      <div className="sim-group-body">{children}</div>
    </section>
  );
}

export function PreviewControls({ appearance, setAppearance, reset }: {
  appearance: StatusAppearance;
  setAppearance: (appearance: StatusAppearance) => void;
  reset: () => void;
}) {
  return (
    <>
      <InspectorGroup title="Appearance">
        <div className="segmented" role="group" aria-label="Preview appearance">
          <button type="button" aria-pressed={appearance === 'light'} onClick={() => setAppearance('light')}>Light</button>
          <button type="button" aria-pressed={appearance === 'dark'} onClick={() => setAppearance('dark')}>Dark</button>
        </div>
      </InspectorGroup>
      <div className="sim-reset-row">
        <button type="button" className="btn btn-sm btn-ghost sim-reset" onClick={reset}>Reset preview controls</button>
      </div>
    </>
  );
}

export function OriginalPreviewStatus({ failed }: { failed: boolean }) {
  return <p role="status">{failed ? 'Original assets are unavailable.' : 'Loading original assets…'}</p>;
}
