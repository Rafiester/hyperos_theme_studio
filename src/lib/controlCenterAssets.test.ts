import { describe, expect, it, vi } from 'vitest';
import { backgroundNames, indexControlCenterAssets, mediaBackgroundNames, parseControlValues, resolveControlAssets, resolveControlValues, sliderNames, toggleNames } from './controlCenterAssets';
import { drawPatch, patchPadding, patchSupported, stretchSegments } from './ninePatchPreview';
import type { FileInfo, NinePatch } from './types';

function file(path: string, more: Partial<FileInfo> = {}): FileInfo {
  return {
    path, size: 20, kind: path.endsWith('.xml') ? 'xml' : 'image', component: 'systemui',
    format: null, width: null, height: null, ninePatch: path.endsWith('.9.png'),
    density: 'xxhdpi', status: 'original', rev: 1, compression: 'deflated', ...more,
  };
}

describe('Control Center resources', () => {
  it('resolves state, appearance, density and original module paths', () => {
    const on = file('com.android.systemui-2!/res/drawable-xxhdpi/ic_cc_qs_bluetooth_on.png');
    const off = file('com.android.systemui-2!/res/drawable-xxhdpi/ic_cc_qs_bluetooth_off.png');
    const night = file('com.android.systemui-2!/nightmode/res/drawable-xxhdpi/ic_qs_bluetooth_enabled.png');
    const low = file('com.android.systemui-2!/res/drawable-hdpi/ic_cc_qs_bluetooth_on.png', { density: 'hdpi' });
    const index = indexControlCenterAssets([on, off, night, low]);
    expect(resolveControlAssets(index, toggleNames('bluetooth', true), 'light', false)).toEqual([on, low]);
    expect(resolveControlAssets(index, toggleNames('bluetooth', true), 'dark', false)[0]).toBe(night);
    expect(resolveControlAssets(index, toggleNames('bluetooth', false), 'dark', false)).toEqual([off]);
    expect(resolveControlAssets(index, toggleNames('wifi', true), 'dark', false)).toEqual([]);
  });

  it('isolates projections and preserves revisions through replacement, undo and redo', () => {
    const path = 'miui.systemui.plugin!/res/drawable/qs_card_wifi_background_enabled.9.png';
    const original = file(path);
    const changed = { ...original, status: 'modified' as const, rev: 5 };
    const alternate = { ...original, rev: 9 };
    const resolve = (files: FileInfo[]) => resolveControlAssets(indexControlCenterAssets(files), backgroundNames('wifi', true), 'dark', true)[0];
    expect([resolve([original]), resolve([changed]), resolve([original]), resolve([changed]), resolve([alternate])]
      .map(entry => entry.rev)).toEqual([1, 5, 1, 5, 9]);
    expect(resolve([file(path.replace('miui.systemui.plugin', 'icons'))])).toBeUndefined();
  });

  it('resolves plugin backgrounds and sliders through alternate names and skips oversized assets', () => {
    const track = file('miui.systemui.plugin!/res/drawable/toggle_slider_background.9.png');
    const media = file('miui.systemui.plugin!/res/drawable/media_player_background.jpg');
    const large = file('miui.systemui.plugin!/res/drawable/volume_slider_background.png', { size: 257 * 1024 });
    const index = indexControlCenterAssets([track, media, large]);
    expect(resolveControlAssets(index, sliderNames('volume', false), 'dark', true)).toEqual([track]);
    expect(resolveControlAssets(index, mediaBackgroundNames, 'dark', true)).toEqual([media]);
  });

  it('layers base and night XML and reads only supported literal values', () => {
    const day = file('miui.systemui.plugin!/theme_values.xml');
    const night = file('miui.systemui.plugin!/nightmode/theme_values.xml');
    const index = indexControlCenterAssets([night, day]);
    expect(resolveControlValues(index, 'light')).toEqual([day]);
    expect(resolveControlValues(index, 'dark')).toEqual([day, night]);
    expect(parseControlValues(`<resources>
      <color name="qs_icon_enabled_color">#8080ff01</color>
      <dimen name="control_center_universal_corner_radius">18dp</dimen>
      <color name="qs_icon_disabled_color">@color/ref</color>
      <!-- <color name="qs_disabled_color">#fff</color> -->
      <color name="unrelated">#fff</color>
    </resources>`)).toEqual({ qs_icon_enabled_color: '#80ff0180', control_center_universal_corner_radius: '18px' });
  });
});

describe('Control Center nine-patch layout', () => {
  const patch: NinePatch = { kind: 'source', width: 20, height: 10, xDivs: [[4, 16]], yDivs: [[2, 8]], padding: [4, 2, 4, 2], layoutBounds: false };
  it('keeps fixed edges, stretches only the declared region and scales padding for density', () => {
    expect(stretchSegments(patch.xDivs, patch.width, 48).map(part => part.destLen)).toEqual([4, 40, 4]);
    expect(patchPadding(patch, 2)).toBe('1px 2px 1px 2px');
    expect(patchSupported(patch, 22, 12)).toBe(true);
    expect(patchSupported({ ...patch, xDivs: [[8, 2]] }, 22, 12)).toBe(false);
    const drawImage = vi.fn();
    const image = {} as CanvasImageSource;
    drawPatch({ drawImage } as unknown as CanvasRenderingContext2D, image, patch, 48, 25, 1);
    expect(drawImage).toHaveBeenCalledTimes(9);
    expect(drawImage).toHaveBeenNthCalledWith(5, image, 5, 3, 12, 6, 4, 2, 40, 21);
  });

  it('aligns translucent slices at shared backing pixels without overlap', () => {
    const drawImage = vi.fn();
    drawPatch({ drawImage } as unknown as CanvasRenderingContext2D, {} as CanvasImageSource, patch, 47, 25, 1, 3, 2);
    const [left, middle, right] = drawImage.mock.calls;
    expect(left[5] + left[7]).toBe(middle[5]);
    expect(middle[5] + middle[7]).toBe(right[5]);
    expect(right[5] + right[7]).toBe(47);
  });
});
