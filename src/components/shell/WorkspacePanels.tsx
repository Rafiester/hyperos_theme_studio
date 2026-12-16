import { useEffect, useRef, useState, type ReactNode } from 'react';
import { PanelLeft, PanelRight } from 'lucide-react';
import { updateLayout, useStore } from '../../state/store';
import { Splitter } from '../common/Splitter';

export function PanelToggles({ inspectorContext = true }: { inspectorContext?: boolean }) {
  const { sidebar, inspector, inspectorEmpty } = useStore((state) => state.layout);
  const inspectorOpen = inspector && (inspectorContext || inspectorEmpty);
  return (
    <div className="tb-group" role="group" aria-label="Workspace panels">
      <button className="tb-icon" aria-label="Explorer" title={sidebar ? 'Hide explorer' : 'Show explorer'} aria-pressed={sidebar} aria-controls="project-explorer" onClick={() => updateLayout({ sidebar: !sidebar })}>
        <PanelLeft />
      </button>
      <button className="tb-icon" aria-label="Inspector" title={inspectorOpen ? 'Hide inspector' : 'Show inspector'} aria-pressed={inspectorOpen} aria-controls="project-inspector" onClick={() => updateLayout({ inspector: !inspectorOpen, inspectorEmpty: !inspectorOpen && (!inspectorContext || inspectorEmpty) })}>
        <PanelRight />
      </button>
    </div>
  );
}

export function WorkspacePanels({ explorer, inspector, children, inspectorContext = true }: { explorer: ReactNode; inspector: ReactNode; children: ReactNode; inspectorContext?: boolean }) {
  const layout = useStore((state) => state.layout);
  const inspectorOpen = layout.inspector && (inspectorContext || layout.inspectorEmpty);
  const frame = useRef<HTMLDivElement>(null);
  const [available, setAvailable] = useState(window.innerWidth);
  useEffect(() => {
    const element = frame.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => setAvailable(entry.contentRect.width));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);

  const share = layout.sidebar && inspectorOpen ? 0.25 : 0.32;
  const limit = Math.floor(available * share);
  const explorerMax = Math.max(96, Math.min(480, limit));
  const inspectorMax = Math.max(112, Math.min(480, limit));
  const explorerMin = Math.min(200, explorerMax);
  const inspectorMin = Math.min(224, inspectorMax);
  const explorerWidth = Math.max(explorerMin, Math.min(layout.sidebarWidth, explorerMax));
  const inspectorWidth = Math.max(inspectorMin, Math.min(layout.inspectorWidth, inspectorMax));

  return (
    <div ref={frame} className="workspace-panels">
      <aside id="project-explorer" className="workspace-panel" aria-label="Explorer" hidden={!layout.sidebar} style={{ width: explorerWidth }}>
        {explorer}
      </aside>
      {layout.sidebar && <Splitter orientation="vertical" label="Resize explorer" controls="project-explorer" value={explorerWidth} min={explorerMin} max={explorerMax} onChange={(sidebarWidth) => updateLayout({ sidebarWidth })} />}
      <div className="workspace-canvas">{children}</div>
      {inspectorOpen && <Splitter orientation="vertical" label="Resize inspector" controls="project-inspector" value={inspectorWidth} min={inspectorMin} max={inspectorMax} direction={-1} onChange={(inspectorWidth) => updateLayout({ inspectorWidth })} />}
      <aside id="project-inspector" className="workspace-panel" aria-label="Inspector" hidden={!inspectorOpen} style={{ width: inspectorWidth }}>
        {inspector}
      </aside>
    </div>
  );
}
