import type { FileInfo } from './types';

export const statusSlots = {
  wifi: 'Wi-Fi',
  mobile: 'Mobile signal',
  battery: 'Battery',
  charging: 'Charging',
  bluetooth: 'Bluetooth',
  airplane: 'Airplane mode',
  notification: 'Notification',
} as const;

export type StatusSlot = keyof typeof statusSlots;
export type StatusAppearance = 'light' | 'dark';

export interface StatusState {
  wifi: number;
  mobile: number;
  battery: number;
  charging: boolean;
  bluetooth: boolean;
  airplane: boolean;
  notification: boolean;
}

export interface StatusAsset {
  file: FileInfo;
  sprite: boolean;
  defaultVariant: boolean;
}

const families: Record<StatusSlot, RegExp> = {
  wifi: /^(?:stat_sys_(?:wifi_(?:signal_|level_)?|signal_wifi_)|status_?bar_wifi_)(\d+)$/,
  mobile: /^(?:stat_sys_(?:(?:mobile_)?signal_(?:level_)?|mobile_)|status_?bar_(?:mobile|signal)_)(\d+)$/,
  battery: /^(?:stat_sys_battery|status_?bar_battery)(?:(_charge)|_(\d{1,3}))?$/,
  charging: /^(?:battery_meter_charging|stat_sys_battery_charging|status_?bar_charging)$/,
  bluetooth: /^(?:stat_sys_(?:data_)?bluetooth(?:_connected)?|status_?bar_bluetooth)$/,
  airplane: /^(?:stat_sys_(?:signal_flightmode|airplane(?:_mode)?|flightmode)|status_?bar_airplane(?:_mode)?)$/,
  notification: /^(?:stat_(?:sys|notify)_notification(?:_dot)?|status_?bar_notification(?:_dot)?)$/,
};

const slots = Object.keys(statusSlots) as StatusSlot[];
const densities = ['xxxhdpi', 'xxhdpi', 'nxhdpi', 'xhdpi', 'hdpi', 'mdpi', 'ldpi'];

function describe(path: string) {
  const parts = path.toLowerCase().split(/!\/|\//);
  const root = parts[0].replace(/(?:\.zip|-\d+)$/, '');
  if (!['com.android.systemui', 'statusbar', 'com.miui.systemui', 'miui.systemui', 'framework-res', 'framework-miui-res', 'framework'].includes(root)) return;
  const name = parts.pop() ?? '';
  const stem = name.replace(/\.[^.]+$/, '').replace(/\.9$/, '');
  const darkInk = /_dark(?:_?mode)?$/.test(stem);
  const lightInk = /_light(?:_?mode)?$/.test(stem);
  const night = parts.some(part => /^(?:night(?:mode)?|dark(?:mode)?|res-night)$/.test(part) || /(?:^|-)night(?:-|$)/.test(part));
  const key = stem.replace(/_(?:dark|light)(?:_?mode)?$/, '');
  for (const slot of slots) {
    const match = key.match(families[slot]);
    if (!match) continue;
    const level = slot === 'battery' ? match[2] : match[1];
    return {
      slot, level: level === undefined ? undefined : Number(level), charged: slot === 'battery' && !!match[1],
      darkInk, lightInk, night,
      primary: !root.startsWith('framework'),
      sprite: slot === 'battery' && level === undefined &&
        (parts.some(part => /^raw(?:-|$)/.test(part)) || key.startsWith('stat_sys_battery')),
    };
  }
}

export function isStatusBarPath(path: string): boolean {
  return describe(path) !== undefined;
}

type Candidate = NonNullable<ReturnType<typeof describe>> & { file: FileInfo; densityRank: number };

export function indexStatusBarAssets(files: readonly FileInfo[]) {
  const bySlot = new Map<StatusSlot, Candidate[]>();
  for (const file of files) {
    const match = describe(file.path);
    if (!match || file.kind !== 'image' || file.ninePatch || !/\.(?:png|webp|jpe?g)$/i.test(file.path)
      || file.size > 256 * 1024 || (file.width ?? 0) > 512
      || (file.height ?? 0) > (match.sprite ? 6000 : 512)) continue;
    const density = densities.indexOf(file.density ?? '');
    const entry = { ...match, file, densityRank: density === -1 ? densities.length : density };
    const candidates = bySlot.get(entry.slot);
    if (candidates) candidates.push(entry);
    else bySlot.set(entry.slot, [entry]);
  }
  return bySlot;
}

export function visibleStatusSlots(state: StatusState): StatusSlot[] {
  return [
    ...(state.notification ? ['notification'] as const : []),
    ...(state.airplane ? ['airplane'] as const : state.mobile >= 0 ? ['mobile'] as const : []),
    ...(state.wifi >= 0 ? ['wifi'] as const : []),
    ...(state.bluetooth ? ['bluetooth'] as const : []),
    'battery',
    ...(state.charging ? ['charging'] as const : []),
  ];
}

export function resolveStatusAssets(index: ReturnType<typeof indexStatusBarAssets>, slot: StatusSlot,
  state: StatusState, appearance: StatusAppearance): StatusAsset[] {
  const level = slot === 'wifi' || slot === 'mobile' || slot === 'battery' ? state[slot] : undefined;
  const ranked: { candidate: Candidate; rank: number }[] = [];
  for (const candidate of index.get(slot) ?? []) {
    if ((appearance === 'light' && (candidate.night || candidate.lightInk)) || (appearance === 'dark' && candidate.darkInk)) continue;
    if (slot !== 'battery' && level !== candidate.level) continue;
    if (slot === 'battery' && candidate.charged && !state.charging) continue;
    const variant = appearance === 'light' ? (candidate.darkInk ? 0 : 2)
      : candidate.night ? 0 : candidate.lightInk ? 1 : 2;
    // Prefer exact levels, then a battery strip, then the nearest discrete battery level.
    const battery = slot === 'battery' && candidate.level !== level
      ? candidate.level === undefined ? 1 : 2 + Math.abs(state.battery - candidate.level) : 0;
    const charging = slot === 'battery' && state.charging && !candidate.charged ? 1 : 0;
    const rank = variant * 10000 + battery * 40 + charging * 20 + (candidate.primary ? 0 : 10) + candidate.densityRank;
    ranked.push({ candidate, rank });
  }
  ranked.sort((a, b) => a.rank - b.rank || a.candidate.file.path.localeCompare(b.candidate.file.path));
  return ranked.slice(0, 4).map(({ candidate }) => ({
    file: candidate.file, sprite: candidate.sprite, defaultVariant: appearance === 'light' && !candidate.darkInk,
  }));
}

/** The observed vertical HyperOS strips use 60 physical pixels per frame. */
export function batteryStripFrame(height: number, percent: number) {
  if (height !== 3000 && height !== 6000) return;
  const last = height / 60 - 1;
  return { height: 60, offset: 60 * Math.round(last * percent / 100) };
}
