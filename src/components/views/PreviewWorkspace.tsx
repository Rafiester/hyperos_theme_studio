import { createContext, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { Focus, Hand, PanelRight, RotateCcw } from 'lucide-react';
import { useStore } from '../../state/store';
import { ViewportZoom } from '../common/ViewportZoom';

type Presentation = 'original' | 'effective' | 'comparison';
const PreviewContext = createContext<{ view: Presentation; inspector: HTMLElement | null; diagnostics: HTMLElement | null }>({
  view: 'effective',
  inspector: null,
  diagnostics: null,
});

export function usePreviewPresentation() {
  const { view } = useContext(PreviewContext);
  return { original: view !== 'effective', effective: view !== 'original' };
}

export function PreviewInspector({ children }: { children: ReactNode }) {
  const { inspector } = useContext(PreviewContext);
  return inspector ? createPortal(children, inspector) : null;
}

export function PreviewDiagnostics({ children }: { children: ReactNode }) {
  const { diagnostics } = useContext(PreviewContext);
  return diagnostics ? createPortal(children, diagnostics) : null;
}

export function PreviewWorkspace({ children, comparison = true, maxFit = 2 }: {
  children: ReactNode; comparison?: boolean; maxFit?: number;
}) {
  const [view, setView] = useState<Presentation>('effective');
  const [zoom, setZoom] = useState<number | 'fit'>('fit');
  const [inspector, setInspector] = useState<HTMLDivElement | null>(null);
  const [diagnostics, setDiagnostics] = useState<HTMLDivElement | null>(null);
  const [showInspector, setShowInspector] = useState(true);
  const [focused, setFocused] = useState(false);
  const [panEnabled, setPanEnabled] = useState(false);
  const [dragging, setDragging] = useState(false);
  const [size, setSize] = useState({ spaceW: 0, spaceH: 0, contentW: 0, contentH: 0 });
  const inspectorWidth = useStore((state) => state.layout.inspectorWidth);
  const stage = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const drag = useRef<{ x: number; y: number; left: number; top: number } | null>(null);
  const center = useRef<{ x: number; y: number } | null>(null);
  const scale = zoom === 'fit' && size.contentW && size.contentH
    ? Math.max(0.05, Math.min(maxFit, (size.spaceW - 32) / size.contentW, (size.spaceH - 32) / size.contentH))
    : zoom === 'fit' ? 1 : zoom;

  useLayoutEffect(() => {
    const viewport = stage.current;
    const inner = content.current;
    if (!viewport || !inner) return;
    const measure = () => setSize((last) => {
      const next = { spaceW: viewport.clientWidth, spaceH: viewport.clientHeight, contentW: inner.offsetWidth, contentH: inner.offsetHeight };
      return last.spaceW === next.spaceW && last.spaceH === next.spaceH && last.contentW === next.contentW && last.contentH === next.contentH ? last : next;
    });
    const observer = new ResizeObserver(measure);
    observer.observe(viewport);
    observer.observe(inner);
    measure();
    return () => observer.disconnect();
  }, [children, view, showInspector, focused]);

  useLayoutEffect(() => {
    const viewport = stage.current;
    if (!viewport) return;
    if (center.current) {
      const point = center.current;
      viewport.scrollTo(viewport.scrollWidth * point.x - viewport.clientWidth / 2, viewport.scrollHeight * point.y - viewport.clientHeight / 2);
      center.current = null;
    } else if (zoom === 'fit') viewport.scrollTo(0, 0);
  }, [scale, zoom]);

  const rememberCenter = () => {
    const viewport = stage.current;
    if (viewport && viewport.scrollWidth && viewport.scrollHeight) {
      center.current = {
        x: (viewport.scrollLeft + viewport.clientWidth / 2) / viewport.scrollWidth,
        y: (viewport.scrollTop + viewport.clientHeight / 2) / viewport.scrollHeight,
      };
    }
  };

  const changeZoom = (next: 1 | 'fit') => {
    if (next === 'fit') {
      center.current = null;
      stage.current?.scrollTo(0, 0);
    } else rememberCenter();
    setZoom(next);
  };

  const stepZoom = (factor: number) => {
    rememberCenter();
    setZoom(previous => Math.min(8, Math.max(0.05, (previous === 'fit' ? scale : previous) * factor)));
  };

  useEffect(() => {
    const viewport = stage.current;
    if (!viewport) return;
    const wheel = (event: WheelEvent) => {
      if (!event.ctrlKey || event.deltaY === 0) return;
      event.preventDefault();
      const factor = event.deltaY < 0 ? 1.15 : 1 / 1.15;
      stepZoom(factor);
    };
    viewport.addEventListener('wheel', wheel, { passive: false });
    return () => viewport.removeEventListener('wheel', wheel);
  }, [scale]);

  useEffect(() => {
    if (!focused) return;
    const exit = (event: KeyboardEvent) => {
      const { dialog, palette } = useStore.getState();
      if (event.key !== "Escape" || event.defaultPrevented || dialog || palette) return;
      if (event.target instanceof Element && event.target.closest("input,select,textarea,[contenteditable]")) return;
      setFocused(false);
    };
    window.addEventListener("keydown", exit);
    return () => window.removeEventListener("keydown", exit);
  }, [focused]);

  const context = useMemo(() => ({ view, inspector, diagnostics }), [view, inspector, diagnostics]);
  const inspectorOpen = comparison && showInspector && !focused;
  return (
    <section className={'preview-workspace' + (focused ? ' is-focused' : '')} aria-label="Preview workspace">
      <div className="preview-viewport-toolbar toolbar">
        {comparison && <div className="segmented" role="group" aria-label="Preview version">
          <button aria-pressed={view === 'original'} onClick={() => setView('original')}>Original</button>
          <button aria-pressed={view === 'effective'} onClick={() => setView('effective')}>Effective</button>
          <button aria-pressed={view === 'comparison'} onClick={() => setView('comparison')}>Compare</button>
        </div>}
        <ViewportZoom zoom={zoom} scale={scale} fit={() => changeZoom('fit')} actual={() => changeZoom(1)}
          step={stepZoom} />
        <button className="btn btn-sm" aria-label="Reset viewport" title="Reset viewport" onClick={() => { changeZoom('fit'); setPanEnabled(false); }}><RotateCcw /></button>
        <button className="btn btn-sm" aria-pressed={panEnabled} title="Drag the canvas background to pan. Middle drag also pans." onClick={() => setPanEnabled(!panEnabled)}><Hand /> Pan</button>
        <span className="grow" />
        {comparison && <button className="btn btn-sm" aria-pressed={inspectorOpen} disabled={focused} onClick={() => setShowInspector(!showInspector)}><PanelRight /> Inspector</button>}
        <button className="btn btn-sm" aria-pressed={focused} onClick={() => setFocused(!focused)}><Focus /> {focused ? 'Exit focus' : 'Focus'}</button>
      </div>
      <div className="preview-viewport-body">
        <div ref={stage} className={'preview-viewport' + (panEnabled ? ' can-pan' : '') + (dragging ? ' is-dragging' : '')}
          aria-label="Preview canvas" tabIndex={0} data-own-zoom
          onPointerDown={(event) => {
            if (event.button !== 1 && !(event.button === 0 && panEnabled)) return;
            if ((event.target as Element).closest('button,input,select,textarea,label,a,[contenteditable],.selectable')) return;
            const viewport = event.currentTarget;
            drag.current = { x: event.clientX, y: event.clientY, left: viewport.scrollLeft, top: viewport.scrollTop };
            viewport.setPointerCapture(event.pointerId);
            setDragging(true);
            event.preventDefault();
          }}
          onPointerMove={(event) => {
            const pan = drag.current;
            if (pan) event.currentTarget.scrollTo(pan.left - event.clientX + pan.x, pan.top - event.clientY + pan.y);
          }}
          onLostPointerCapture={() => { drag.current = null; setDragging(false); }}>
          <div className="preview-positioner" style={zoom === 'fit' ? undefined : {
            width: Math.max(size.spaceW, Math.ceil(size.contentW * scale) + 32),
            height: Math.max(size.spaceH, Math.ceil(size.contentH * scale) + 32),
          }}>
            <div className="preview-scaled-box" style={size.contentW ? { width: size.contentW * scale, height: size.contentH * scale } : undefined}>
              <div className="preview-logical-content" ref={content} style={{ transform: `scale(${scale})`, ['--preview-scale' as string]: scale }}>
                <PreviewContext.Provider value={context}>{children}</PreviewContext.Provider>
              </div>
            </div>
          </div>
        </div>
        {comparison && <aside className="preview-inspector" hidden={!inspectorOpen} style={{ width: inspectorWidth }} aria-label="Preview inspector">
          <h2 className="panel-heading">Simulation</h2>
          <div className="preview-inspector-content" ref={setInspector} />
        </aside>}
      </div>
      {comparison && <div className="preview-diagnostics" ref={setDiagnostics} role="region" aria-label="Preview diagnostics" />}
    </section>
  );
}
