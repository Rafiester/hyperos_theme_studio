import { describe, expect, it } from 'vitest';
import { evalNumber, evalString, evaluate, systemVars, unsupportedMamlFunctions } from './maml';
import { isPhonePreviewPath, mamlGlyphPath, packageIconIndex, phoneDock, phoneFolder, phoneIconMask, phoneMamlOverrides,
  phoneManifests, phoneThemeFont, phoneWallpapers, safeMamlPath } from './phonePreviewAssets';
import type { FileInfo } from './types';

function file(path: string, attrs: Partial<FileInfo> = {}): FileInfo {
  return { path, kind: /\.xml$/.test(path) ? 'xml' : 'image', component: 'other', size: 100,
    density: 'xxhdpi', ninePatch: /\.9\.png$/.test(path), format: null, width: null, height: null,
    status: 'original', rev: 1, compression: 'deflated', ...attrs };
}

describe('phone projection', () => {
  it('resolves exact lock archives without merging an alias collision or preferring auxiliary XML', () => {
    const base = file('lockscreen!/advance/manifest.xml');
    const alternate = file('lockscreen-2!/advance/manifest.xml', { rev: 2 });
    const night = file('lockscreen!/nightmode/advance/manifest.xml');
    const auxiliaries = [file('lockscreen!/advance/config.xml'), file('com.miui.home!/manifest.xml')];
    expect(phoneManifests([alternate, base, night, ...auxiliaries], 'lock', 'light')).toEqual([base, alternate]);
    expect(phoneManifests([alternate, base, night, ...auxiliaries], 'lock', 'dark')[0]).toBe(night);
    expect(phoneManifests([alternate], 'lock', 'dark')).toEqual([alternate]);
  });

  it('requires an AOD layout candidate and keeps widget and app XML separate', () => {
    const manifest = file('aod!/content/manifest.xml');
    const second = file('aod!/content/m1.xml');
    const widget = file('clock_2x4!/manifest.xml');
    const other = [file('aod!/aod_description.xml'), file('com.miui.aod!/theme_values.xml'), widget];
    expect(phoneManifests([second, ...other, manifest], 'aod', 'dark')).toEqual([manifest, second]);
    expect(phoneManifests(other, 'aod', 'dark')).toEqual([]);
    expect(phoneManifests(other, 'widgets', 'dark')).toEqual([widget]);
  });

  it('chooses lock and home wallpaper from the active resources and carries the draft revision', () => {
    const lock = file('wallpaper/lock_wallpaper.jpg');
    const wallpaper = file('wallpaper/content.png');
    const update = { ...wallpaper, rev: 9, status: 'modified' as const };
    expect(phoneWallpapers([lock, wallpaper], 'lock', 'light')[0]).toBe(lock);
    expect(phoneWallpapers([lock, wallpaper], 'launcher', 'light')[0]).toBe(wallpaper);
    expect(phoneWallpapers([lock, update], 'launcher', 'light')[0]?.rev).toBe(9);
    expect(phoneWallpapers([], 'launcher', 'light')).toEqual([]);
    expect(isPhonePreviewPath('wallpaper/content.png')).toBe(true);
    expect(isPhonePreviewPath('preview/lockscreen.jpg')).toBe(false);
  });

  it('maps package icons exactly, resolves overlay assets, and leaves missing apps for a marked fallback', () => {
    const plain = file('icons!/res/drawable-xxhdpi/com.android.contacts.png');
    const night = file('icons!/nightmode/res/drawable-xxhdpi/com.android.contacts.png');
    const shortcut = file('icons!/res/drawable-xxhdpi/com.android.contacts.shortcut.png');
    const wrongComponent = file('com.miui.home!/com.android.mms.png');
    const mask = file('icons!/res/drawable-xxhdpi/icon_mask.png');
    const dock = file('com.miui.home!/res/drawable-xxhdpi/hotseat_background.9.png');
    const folder = file('com.miui.home!/res/drawable-xxhdpi/folder_background.9.png');
    const files = [plain, night, shortcut, wrongComponent, mask, dock, folder];
    const picked = packageIconIndex(files, 'light');
    expect(picked.get('com.android.contacts')).toBe(plain);
    expect(picked.get('com.android.mms')).toBeUndefined();
    expect(packageIconIndex(files, 'dark').get('com.android.contacts')).toBe(night);
    expect(phoneIconMask(files, 'dark')).toBe(mask);
    expect(phoneDock(files, 'light')).toBe(dock);
    expect(phoneFolder(files, 'light')).toBe(folder);
  });

  it('treats fonts as active projection resources with their own size limit', () => {
    const oversized = file('fonts/Regular.ttf', { size: 9 * 1024 * 1024, kind: 'font' });
    const font = file('fonts-2/Theme.ttf', { kind: 'font' });
    const unrelated = file('icons!/Regular.ttf', { kind: 'font' });
    expect(phoneThemeFont([oversized, font, unrelated])).toBe(font);
    expect(phoneThemeFont([unrelated])).toBeUndefined();
  });
});

describe('bounded MAML phone state', () => {
  it('propagates date, time, charging, battery and notification inputs to existing expressions', () => {
    const vars = systemVars(1080, 2400, new Date(2026, 5, 9, 18, 42));
    for (const [key, value] of Object.entries(phoneMamlOverrides(36, true, 4, 'dark'))) vars.set(key, value);
    expect(evalNumber('#hour24*100+#minute', vars)).toBe(1842);
    expect(evalNumber('#month1*100+#date', vars)).toBe(609);
    expect(evalString("ifelse(#battery_state, #battery_level+'%', 'idle')", vars)).toBe('36%');
    expect(evalNumber('#sms_unread_count+#dark_mode', vars)).toBe(5);
  });

  it('keeps glyph references within the manifest and reports unsupported expressions', () => {
    const map = new Map([[':', 'dot'], ['/', 'xg']]);
    expect(mamlGlyphPath('clock/gpq.png', ':', map)).toBe('clock/gpq_dot.png');
    expect(mamlGlyphPath('clock/gpq.png', '9', map)).toBe('clock/gpq_9.png');
    expect(mamlGlyphPath('clock/gpq.png', '/', map)).toBe('clock/gpq_xg.png');
    expect(safeMamlPath('clock/gpq_9.png')).toBe(true);
    for (const path of ['../clock.png', 'C:/clock.png', 'https://example.test/a.png', 'other!/img.png', 'images\\x.png']) expect(safeMamlPath(path)).toBe(false);
    expect(unsupportedMamlFunctions("ifelse(1, unsupported(2), 'literal()')")).toEqual(['unsupported']);
    expect(evaluate('1+'.repeat(1500), new Map(), -1)).toBe(-1);
  });
});
