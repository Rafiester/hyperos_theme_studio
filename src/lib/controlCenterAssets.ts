import type { FileInfo } from './types';
import type { StatusAppearance } from './statusBarAssets';

export const controlToggles = {
  wifi: 'Wi-Fi', mobile: 'Mobile data', bluetooth: 'Bluetooth', airplane: 'Airplane mode',
  flashlight: 'Flashlight', silent: 'Silent mode', rotation: 'Rotation lock',
} as const;

export type ControlToggle = keyof typeof controlToggles;
const toggleAliases: Record<ControlToggle, string[]> = {
  wifi: ['wifi', 'wlan'], mobile: ['cellular', 'cell', 'mobile_data', 'mobile', 'data'],
  bluetooth: ['bluetooth', 'bt'], airplane: ['airplane', 'airplane_mode', 'flight_mode', 'flightmode'],
  flashlight: ['flashlight', 'torch'], silent: ['mute', 'silent', 'quiet'], rotation: ['rotation_lock', 'rotation'],
};

const roots = ['miui.systemui.plugin', 'com.android.systemui', 'statusbar', 'com.miui.systemui'];
const densityOrder = ['xxxhdpi', 'xxhdpi', 'nxhdpi', 'xhdpi', 'hdpi', 'mdpi', 'ldpi'];
export const controlSlots = Object.keys(controlToggles) as ControlToggle[];
type Candidate = { file: FileInfo; root: string; night: boolean; day: boolean; density: number };

function member(path: string) {
  const parts = path.toLowerCase().split(/!\/|\//);
  const root = parts.shift()?.replace(/\.zip$/, '').replace(/-\d+$/, '');
  if (!root || !roots.includes(root)) return;
  const file = parts.pop() ?? '';
  const stem = file.replace(/\.(?:9\.)?(?:png|webp|jpe?g)$/i, '');
  const night = /_(?:night|dark(?:_?mode)?)$/.test(stem)
    || parts.some(part => /^(?:nightmode|darkmode)$|(?:^|-)night(?:-|$)/.test(part));
  const day = /_(?:day|light(?:_?mode)?)$/.test(stem);
  return { root, night, day, stem: stem.replace(/_(?:day|night|(?:dark|light)(?:_?mode)?)$/, '') };
}

export function toggleNames(toggle: ControlToggle, enabled: boolean): string[] {
  const states = enabled ? ['on', 'enabled', 'active'] : ['off', 'disabled', 'inactive'];
  return toggleAliases[toggle].flatMap(alias => ['ic_cc_qs', 'ic_qs', 'qs', 'control_center'].flatMap(prefix =>
    [...states.map(state => `${prefix}_${alias}_${state}`), `${prefix}_${alias}`]));
}

export function backgroundNames(kind: ControlToggle | 'tile', enabled: boolean): string[] {
  const state = enabled ? 'enabled' : 'disabled';
  if (kind === 'tile') {
    const miui = enabled ? 'active_normal' : 'inactive';
    return [`qs_background_${state}`, `ic_cc_qs_bg_${miui}_plugin`, `ic_cc_qs_bg_${miui}`, `qs_tile_background_${state}`];
  }
  return [...toggleAliases[kind].map(alias => `qs_card_${alias}_background_${state}`), `qs_card_background_${state}`];
}

export function sliderNames(kind: 'brightness' | 'volume', fill: boolean): string[] {
  const pieces = fill ? ['progress_background', 'progress', 'fill'] : ['background', 'track'];
  return [kind, 'toggle'].flatMap(prefix => pieces.map(piece => `${prefix}_slider_${piece}`));
}

export const mediaBackgroundNames = ['media_player_background', 'qs_media_player_background', 'control_center_media_background'];
export function mediaIconNames(action: 'play' | 'pause' | 'previous' | 'next') {
  return [`ic_cc_media_${action}`, `ic_media_${action}`, `media_player_${action}`];
}

const knownNames = new Set([
  ...controlSlots.flatMap(slot => [true, false].flatMap(state => [...toggleNames(slot, state), ...backgroundNames(slot, state)])),
  ...[true, false].flatMap(state => [
    ...backgroundNames('tile', state), ...sliderNames('brightness', state), ...sliderNames('volume', state),
  ]),
  ...mediaBackgroundNames, ...(['play', 'pause', 'next', 'previous'] as const).flatMap(mediaIconNames),
]);

export function isControlCenterPath(path: string): boolean {
  const location = member(path);
  return !!location && (location.stem === 'theme_values.xml' || knownNames.has(location.stem));
}

export function indexControlCenterAssets(files: readonly FileInfo[]) {
  const images = new Map<string, Candidate[]>();
  const values: Candidate[] = [];
  for (const file of files) {
    const location = member(file.path);
    if (!location) continue;
    const density = densityOrder.indexOf(file.density ?? '');
    const entry = { ...location, file, density: density < 0 ? densityOrder.length : density };
    if (location.stem === 'theme_values.xml' && file.kind === 'xml' && file.size <= 96 * 1024) {
      values.push(entry);
    } else if (knownNames.has(location.stem) && file.kind === 'image' && file.size <= 256 * 1024 &&
      (file.width ?? 0) <= 512 && (file.height ?? 0) <= 512) {
      const collection = images.get(location.stem);
      if (collection) collection.push(entry);
      else images.set(location.stem, [entry]);
    }
  }
  return { images, values };
}

export type ControlIndex = ReturnType<typeof indexControlCenterAssets>;

function variantRank(asset: Candidate, appearance: StatusAppearance) {
  if (appearance === 'light') return asset.night ? Infinity : asset.day ? 0 : 1;
  return asset.day ? Infinity : asset.night ? 0 : 1;
}

export function resolveControlAssets(index: ControlIndex, names: readonly string[], appearance: StatusAppearance, plugin: boolean) {
  const candidates = names.flatMap((name, preference) => (index.images.get(name) ?? []).map(asset => {
    const component = (asset.root === 'miui.systemui.plugin') === plugin ? 0 : 1;
    return { asset, rank: variantRank(asset, appearance) * 10_000 + preference * 100 + component * 20 + asset.density };
  }));
  return candidates.filter(entry => Number.isFinite(entry.rank))
    .sort((a, b) => a.rank - b.rank || a.asset.file.path.localeCompare(b.asset.file.path))
    .slice(0, 4).map(({ asset }) => asset.file);
}

export function resolveControlValues(index: ControlIndex, appearance: StatusAppearance) {
  const selected: FileInfo[] = [];
  for (const plugin of [false, true]) {
    const candidates = index.values.filter(asset => (asset.root === 'miui.systemui.plugin') === plugin);
    for (const tier of [1, 0]) {
      const next = candidates.filter(asset => variantRank(asset, appearance) === tier)
        .sort((a, b) => a.file.path.localeCompare(b.file.path))[0];
      if (next) selected.push(next.file);
    }
  }
  return selected;
}

const colorKeys = new Set([
  'control_center_background_color', 'qs_enabled_color', 'qs_disabled_color',
  'qs_card_enabled_color', 'qs_card_disabled_color', 'qs_icon_enabled_color', 'qs_icon_disabled_color',
  'qs_card_primary_text_enabled_color', 'qs_card_primary_text_disabled_color',
  'toggle_slider_detail_progress_background_color', 'toggle_slider_background_color',
  'toggle_slider_progress_color', 'media_player_empty_state_text_color',
]);
const dimensionKeys = new Set(['control_center_universal_corner_radius', 'toggle_slider_clip_round_corner_radius']);

/** Extract supported scalar Android theme values. References and style inheritance require Android. */
export function parseControlValues(xml: string): Record<string, string> {
  const result: Record<string, string> = {};
  if (/<!DOCTYPE/i.test(xml)) return result;
  const content = xml.replace(/<!--[\s\S]*?-->/g, '');
  for (const match of content.matchAll(/<(color|dimen)\b[^>]*\bname\s*=\s*(['"])([\w]+)\2[^>]*>\s*([^<]+?)\s*<\/\1>/g)) {
    const [, type, , key, value] = match;
    if (type === 'color' && colorKeys.has(key) && /^#(?:[0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(value)) {
      const color = value.slice(1);
      result[key] = color.length === 4 ? `#${color.slice(1)}${color[0]}`
        : color.length === 8 ? `#${color.slice(2)}${color.slice(0, 2)}` : value;
    }
    if (type === 'dimen' && dimensionKeys.has(key)) {
      const dimension = value.match(/^(\d+(?:\.\d+)?)(?:dp|dip|px)$/);
      if (dimension && Number(dimension[1]) <= 64) result[key] = `${dimension[1]}px`;
    }
  }
  return result;
}
