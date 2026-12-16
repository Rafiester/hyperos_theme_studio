import type { FileInfo } from './types';

export type PhonePreviewMode = 'lock' | 'launcher' | 'aod';
export type PhoneAppearance = 'light' | 'dark';
type Files = readonly FileInfo[];

export function phoneResourceRoot(path: string) {
  return path.toLowerCase().split(/!\/|\//, 1)[0].replace(/\.zip$/, '').replace(/-\d+$/, '');
}

const lockRoot = /^(?:lockscreen|lockstyle|lock_screen)$/;
const launcherRoot = /^(?:com\.miui\.home|launcher)$/;
const wallpaperRoot = /^wallpapers?$/;
const aodRoot = /^(?:aod|com\.miui\.aod)$/;
const widgetRoot = /^clock_2x4$/;

export function isPhonePreviewPath(path: string) {
  const root = phoneResourceRoot(path);
  return [lockRoot, launcherRoot, wallpaperRoot, aodRoot, widgetRoot, /^(?:icons|fonts?)$/, /^(?:com\.android\.systemui|statusbar|com\.miui\.systemui|miui\.systemui|framework(?:-miui)?(?:-res)?)$/].some(re => re.test(root));
}

function night(path: string) {
  return /(?:^|!\/|\/)(?:nightmode|res-night)(?:\/|$)|\/drawable-[^/]*night(?:-|\/)/i.test(path);
}

function density(file: FileInfo) {
  const index = ['xxxhdpi', 'xxhdpi', 'nxhdpi', 'xhdpi', 'hdpi', 'mdpi'].indexOf(file.density ?? '');
  return index < 0 ? 7 : index;
}

function variantRank(file: FileInfo, appearance: PhoneAppearance) {
  return night(file.path) ? (appearance === 'dark' ? 0 : Infinity) : (appearance === 'dark' ? 1 : 0);
}

export function pickPhoneAsset(files: Files, root: RegExp, stem: string, appearance: PhoneAppearance) {
  const candidates = files.filter(file => file.kind === 'image' && file.size <= 2 * 1024 * 1024 &&
    root.test(phoneResourceRoot(file.path)) &&
    file.path.split('/').at(-1)?.replace(/\.(?:9\.)?(?:png|webp|jpe?g)$/i, '').toLowerCase() === stem &&
    Number.isFinite(variantRank(file, appearance)));
  return candidates.sort((a,b) => variantRank(a, appearance) - variantRank(b, appearance) ||
    density(a) - density(b) || a.path.localeCompare(b.path))[0];
}

export function phoneManifests(files: Files, mode: 'lock' | 'aod' | 'widgets', appearance: PhoneAppearance) {
  const root = mode === 'lock' ? lockRoot : mode === 'aod' ? aodRoot : widgetRoot;
  const names = mode === 'aod' ? /(?:^|!\/|\/)manifest\.xml$|\/content\/m\d+\.xml$/i : /(?:^|!\/|\/)manifest\.xml$/i;
  return files.filter(file => file.kind === 'xml' && root.test(phoneResourceRoot(file.path)) &&
    names.test(file.path) && Number.isFinite(variantRank(file, appearance)))
    .sort((a,b) => variantRank(a, appearance) - variantRank(b, appearance) ||
      Number(/-\d+!\//.test(a.path)) - Number(/-\d+!\//.test(b.path)) ||
      Number(!a.path.endsWith('/advance/manifest.xml')) - Number(!b.path.endsWith('/advance/manifest.xml')) ||
      Number(!/manifest\.xml$/i.test(a.path)) - Number(!/manifest\.xml$/i.test(b.path)) ||
      a.path.localeCompare(b.path));
}

export function phoneWallpapers(files: Files, mode: 'lock' | 'launcher', appearance: PhoneAppearance) {
  const isLock = (file: FileInfo) => /lock/i.test(file.path.split('/').at(-1) ?? '');
  const score = (file: FileInfo) => mode === 'lock'
    ? (isLock(file) ? 0 : 1)
    : (isLock(file) ? 2 : /default_wallpaper/i.test(file.path) ? 0 : 1);
  return files.filter(file => file.kind === 'image' && wallpaperRoot.test(phoneResourceRoot(file.path)) &&
    file.size <= 8 * 1024 * 1024 && Number.isFinite(variantRank(file, appearance)))
    .sort((a,b) => score(a) - score(b) || variantRank(a, appearance) - variantRank(b, appearance) || a.path.localeCompare(b.path));
}

export function phoneDock(files: Files, appearance: PhoneAppearance) {
  return pickPhoneAsset(files, launcherRoot, 'hotseat_background', appearance);
}

export function phoneFolder(files: Files, appearance: PhoneAppearance) {
  return pickPhoneAsset(files, launcherRoot, 'folder_background', appearance) ??
    pickPhoneAsset(files, /^icons$/, 'icon_stack_largefolder_background', appearance);
}

export function phoneIconMask(files: Files, appearance: PhoneAppearance) {
  return pickPhoneAsset(files, /^icons$/, 'icon_mask', appearance);
}

export function packageIconIndex(files: Files, appearance: PhoneAppearance) {
  const icons = new Map<string, FileInfo>();
  for (const file of files) {
    if (file.kind !== 'image' || file.ninePatch || file.size > 256 * 1024 || phoneResourceRoot(file.path) !== 'icons' ||
        !Number.isFinite(variantRank(file, appearance))) continue;
    const stem = (file.path.split('/').at(-1) ?? '').replace(/\.(?:png|webp|jpe?g)$/i, '').toLowerCase();
    if (!/^[a-z][\w]*(?:\.[\w]+){2,}$/.test(stem)) continue;
    const current = icons.get(stem);
    const rank = (entry: FileInfo) => variantRank(entry, appearance) * 10 + density(entry);
    if (!current || rank(file) < rank(current) || (rank(file) === rank(current) && file.path < current.path)) icons.set(stem, file);
  }
  return icons;
}

/** Only relative file names within the selected manifest's original container. */
export function safeMamlPath(path: string) {
  return path.length <= 512 && !/[:\\\x00-\x1f!]/.test(path) &&
    path.replace(/^\/+/, '').split('/').every(part => part !== '' && part !== '.' && part !== '..');
}

export function mamlGlyphPath(base: string, character: string, names: ReadonlyMap<string, string>) {
  const suffix = names.get(character) ?? (/^[0-9]$/.test(character) ? character : character === '-' ? 'minus' : 'dot');
  return base.replace(/(\.[a-z0-9]+)$/i, `_${suffix}$1`);
}

export function phoneThemeFont(files: Files) {
  const options = files.filter(file => file.kind === 'font' && /^fonts?$/.test(phoneResourceRoot(file.path)) && file.size <= 8 * 1024 * 1024);
  return options.find(file => /regular/i.test(file.path)) ?? options[0];
}

export function phoneMamlOverrides(battery: number, charging: boolean, notifications: number, appearance: PhoneAppearance) {
  return { battery_level: battery, battery_state: charging ? 1 : 0, sms_unread_count: notifications,
    notification_count: notifications, notification_enable: 1, battery_enable: 1, dark_mode: appearance === 'dark' ? 1 : 0 };
}
