// Loads a font file from a package so text can be shown in the theme's real
// typeface (part cards, the swap dialog, the phone mock-ups).
import { useEffect, useState } from 'react';
import { resourceUrl } from '../../lib/api';
import type { FileInfo, Slot } from '../../lib/types';

let seq = 0;
const previewFaces = new Map<string, { face: FontFace; ready: Promise<FontFace>; users: number }>();

function acquirePreviewFont(url: string) {
  let entry = previewFaces.get(url);
  if (!entry) {
    const face = new FontFace(`mts-theme-font-${++seq}`, `url("${url}")`);
    const ready = face.load().then(loaded => {
      if (previewFaces.get(url)?.face === face) document.fonts.add(loaded);
      return loaded;
    });
    entry = { face, ready, users: 0 };
    previewFaces.set(url, entry);
  }
  const leased = entry;
  leased.users++;
  return {
    ready: leased.ready,
    release() {
      if (--leased.users > 0) return;
      previewFaces.delete(url);
      document.fonts.delete(leased.face);
    },
  };
}

/** The font a theme sets as the system font, if it ships one. */
export function themeFontFile(files: readonly FileInfo[]) {
  const fonts = files.filter((f) => f.kind === 'font' && f.component === 'fonts');
  return fonts.find((f) => /regular/i.test(f.path)) ?? fonts[0];
}

/**
 * `family` is a CSS font-family value once the font is ready, `failed` is true
 * when the webview could not render the file (it stays in the package).
 */
export function usePackageFont(file: FileInfo | undefined, slot: Slot = 'main', previewUrl?: string) {
  const key = file ? previewUrl ?? resourceUrl(slot, file.path, file.rev) : '';
  const [loaded, setLoaded] = useState<{ key: string; family: string | null; failed: boolean }>();
  useEffect(() => {
    if (!file) return;
    let cancelled = false;
    if (previewUrl) {
      const lease = acquirePreviewFont(previewUrl);
      void lease.ready.then(face => {
        if (!cancelled) setLoaded({ key, family: `"${face.family}"`, failed: false });
      }).catch(() => { if (!cancelled) setLoaded({ key, family: null, failed: true }); });
      return () => {
        cancelled = true;
        lease.release();
      };
    }
    const name = `mts-theme-font-${++seq}`;
    // "&font" keeps this request apart from any copy cached before fonts were allowed cross-origin.
    const face = new FontFace(name, `url("${resourceUrl(slot, file.path, file.rev)}&font")`);
    face
      .load()
      .then((loaded) => {
        if (cancelled) return;
        document.fonts.add(loaded);
        setLoaded({ key, family: `"${name}"`, failed: false });
      })
      .catch(() => !cancelled && setLoaded({ key, family: null, failed: true }));
    return () => {
      cancelled = true;
      document.fonts.delete(face);
    };
  }, [key]);
  return loaded?.key === key ? { family: loaded.family, failed: loaded.failed } : { family: null, failed: false };
}
