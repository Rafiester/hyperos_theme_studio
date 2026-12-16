import type { NinePatch } from './types';

type Range = [number, number];

/** Destination sizes of each source segment when stretched to `target`. */
export function stretchSegments(ranges: Range[], size: number, target: number) {
  const bounds = [...new Set([0, ...ranges.flat(), size])].sort((a, b) => a - b);
  const segments = bounds.slice(1).map((to, i) => {
    const from = bounds[i];
    return { from, to, stretch: ranges.some(([start, end]) => from >= start && to <= end) };
  });
  const fixed = segments.filter(s => !s.stretch).reduce((sum, s) => sum + s.to - s.from, 0);
  const flexible = size - fixed;
  const scale = fixed > target ? target / fixed : 1;
  const free = Math.max(0, target - fixed * scale);
  let dest = 0;
  return segments.map(segment => {
    const len = segment.to - segment.from;
    const destLen = segment.stretch ? free * len / flexible : len * scale;
    const result = { ...segment, dest, destLen };
    dest += destLen;
    return result;
  });
}

export function patchSupported(info: NinePatch, imageWidth: number, imageHeight: number): boolean {
  if (info.kind === 'none') return false;
  const border = info.kind === 'source' ? 2 : 0;
  const axis = (ranges: Range[], size: number) => ranges.length > 0 && ranges.length <= 16 &&
    ranges.every(([start, end], i) => start >= (ranges[i - 1]?.[1] ?? 0) && end > start && end <= size);
  const padding = info.padding;
  return info.width + border === imageWidth && info.height + border === imageHeight
    && axis(info.xDivs, info.width) && axis(info.yDivs, info.height)
    && (!padding || padding.every(n => n >= 0) && padding[0] + padding[2] <= info.width && padding[1] + padding[3] <= info.height);
}

export function patchPadding(info: NinePatch, scale: number) {
  const [left, top, right, bottom] = info.padding ?? [
    info.xDivs[0]?.[0] ?? 0, info.yDivs[0]?.[0] ?? 0,
    info.width - (info.xDivs.at(-1)?.[1] ?? info.width), info.height - (info.yDivs.at(-1)?.[1] ?? info.height),
  ];
  return [top, right, bottom, left].map(n => `${Math.min(28, n / scale)}px`).join(' ');
}

export function drawPatch(ctx: CanvasRenderingContext2D, image: CanvasImageSource,
  source: { width: number; height: number; xDivs: Range[]; yDivs: Range[] },
  width: number, height: number, border: number, density = 1, pixelRatio = 1) {
  const xs = stretchSegments(source.xDivs, source.width, width * density);
  const ys = stretchSegments(source.yDivs, source.height, height * density);
  // Adjacent patches must meet at the same backing pixel. Overlapping slices
  // darken translucent edges as the source alpha is composited twice.
  const edge = (value: number) => Math.round(value * pixelRatio / density) / pixelRatio;
  for (const y of ys) {
    for (const x of xs) {
      const left = edge(x.dest);
      const top = edge(y.dest);
      const w = edge(x.dest + x.destLen) - left;
      const h = edge(y.dest + y.destLen) - top;
      if (w <= 0 || h <= 0) continue;
      ctx.drawImage(image, x.from + border, y.from + border, x.to - x.from, y.to - y.from,
        left, top, w, h);
    }
  }
}
