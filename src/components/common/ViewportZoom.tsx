import { Maximize, Minus, Plus, Scan } from 'lucide-react';

export function ViewportZoom({ zoom, scale, fit, actual, step }: {
  zoom: number | 'fit'; scale: number; fit: () => void; actual: () => void; step: (factor: number) => void;
}) {
  return (
    <>
      <div className="segmented" role="group" aria-label="Zoom">
        <button onClick={() => step(1 / 1.25)} title="Zoom out" aria-label="Zoom out"><Minus /></button>
        <button aria-pressed={zoom === 'fit'} onClick={fit} title="Fit to canvas"><Maximize /> Fit</button>
        <button aria-pressed={zoom === 1} onClick={actual} title="Actual size"><Scan /> 100%</button>
        <button onClick={() => step(1.25)} title="Zoom in" aria-label="Zoom in"><Plus /></button>
      </div>
      <output className="label nowrap viewport-scale" aria-label="Current zoom">{Math.round(scale * 100)}%</output>
    </>
  );
}
