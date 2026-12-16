import { useEffect, useRef, useState, type ReactNode } from 'react';
import { drawPatch, patchPadding, patchSupported } from '../../lib/ninePatchPreview';
import type { FileInfo, NinePatch } from '../../lib/types';
import { previewImageUrl, readPreviewNinePatch } from './previewResources';

const densityScale: Record<string, number> = { ldpi: 0.75, mdpi: 1, hdpi: 1.5, xhdpi: 2, nxhdpi: 2.75, xxhdpi: 3, xxxhdpi: 4 };

function PatchCanvas({ image, patch, density }: { image: HTMLImageElement; patch: NinePatch; density: number }) {
  const canvas = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const target = canvas.current;
    if (!target) return;
    let lastSize = '';
    const paint = () => {
      const { width, height } = target.getBoundingClientRect();
      const ratio = Math.min(window.devicePixelRatio || 1, 2);
      const size = `${width}:${height}:${ratio}`;
      if (size === lastSize) return;
      lastSize = size;
      target.width = Math.round(width * ratio);
      target.height = Math.round(height * ratio);
      const context = target.getContext('2d');
      if (!context || !width || !height) return;
      context.scale(ratio, ratio);
      drawPatch(context, image, patch, width, height, patch.kind === 'source' ? 1 : 0, density, ratio);
    };
    const observer = new ResizeObserver(paint);
    observer.observe(target);
    paint();
    return () => observer.disconnect();
  }, [image, patch, density]);
  return <canvas ref={canvas} className="cc-raster" aria-hidden />;
}

type DrawableProps = { assets: FileInfo[]; original: boolean; background?: boolean; children?: ReactNode; label: string };

function Drawable({ assets, original, background, children, label }: DrawableProps) {
  const [attempt, setAttempt] = useState(0);
  const [raster, setRaster] = useState<{ src: string; image: HTMLImageElement }>();
  const [layout, setLayout] = useState<{ src: string; patch?: NinePatch }>();
  const asset = assets[attempt];
  const src = asset && previewImageUrl(asset, 'controlcenter');
  const image = src === raster?.src ? raster?.image : undefined;
  const resolved = src === layout?.src ? layout : undefined;
  const patch = resolved?.patch;
  const needsPatch = !!asset && (asset.ninePatch || /\.9\.png$/i.test(asset.path));
  useEffect(() => {
    if (!asset || !src || !image || !needsPatch) return;
    let active = true;
    void readPreviewNinePatch(asset, original).catch(() => undefined).then(info => {
      const { naturalWidth: w, naturalHeight: h } = image;
      if (active) setLayout({ src, patch: info && patchSupported(info, w, h) ? info : undefined });
    });
    return () => { active = false; };
  }, [src, image, needsPatch]);
  const density = densityScale[asset?.density ?? ''] ?? 1;
  const source = !asset ? 'fallback' : !image || needsPatch && !resolved ? 'loading' : patch ? 'nine-patch' : needsPatch ? 'approximate' : 'theme';
  const title = !asset ? `${label} · simulation fallback` :
    `${label}${source === 'approximate' ? ' · unsupported nine-patch layout' : ''}\n${asset.path}`;
  return (
    <span className={`cc-drawable ${background ? 'cc-background' : 'cc-icon'}`} data-source={source} data-layer={label} title={title}>
      {src &&
        <img key={src} className="cc-raster" src={src} alt="" style={{ visibility: patch || needsPatch && !resolved ? 'hidden' : undefined }}
          onLoad={({ currentTarget: loaded }) => {
          if (!loaded.naturalWidth || !loaded.naturalHeight || loaded.naturalWidth > 512 || loaded.naturalHeight > 512) setAttempt(i => i + 1);
          else setRaster({ image: loaded, src });
        }} onError={() => setAttempt(i => i + 1)} />}
      {image && patch && <PatchCanvas image={image} patch={patch} density={density} />}
      {children && (background
        ? <span className="cc-drawable-content" style={{ padding: patch ? patchPadding(patch, density) : undefined }}>{children}</span>
        : (!image && <span className="cc-icon-fallback">{children}</span>))}
    </span>
  );
}

export function ControlCenterDrawable(props: DrawableProps) {
  const key = JSON.stringify(props.assets.map(file => [file.path, file.rev]));
  return <Drawable key={key} {...props} />;
}
