import { describe, expect, it } from 'vitest';
import type { FileInfo } from './types';
import { batteryStripFrame, indexStatusBarAssets, resolveStatusAssets, visibleStatusSlots, type StatusState } from './statusBarAssets';

const state: StatusState = { wifi: 4, mobile: 3, battery: 82, charging: false, bluetooth: false, airplane: false, notification: false };

function asset(name: string, extras: Partial<FileInfo> = {}): FileInfo {
  return {
    path: `com.android.systemui!/res/drawable-xxhdpi/${name}.png`,
    size: 2000, kind: 'image', component: 'systemui', format: 'PNG', width: 60, height: 60,
    ninePatch: false, density: 'xxhdpi', status: 'original', rev: 1, compression: 'deflated',
    ...extras,
  };
}

describe('status bar asset selection', () => {
  it('selects exact levels and uses dark ink on light surfaces and night overlays on dark surfaces', () => {
    const base = asset('stat_sys_wifi_signal_4');
    const dark = asset('stat_sys_wifi_signal_4_darkmode');
    const night = asset('', { path: base.path.replace('!/res/', '!/nightmode/res/') });
    const index = indexStatusBarAssets([base, dark, night, asset('stat_sys_wifi_signal_3')]);
    expect(resolveStatusAssets(index, 'wifi', state, 'light')[0]?.file).toBe(dark);
    expect(resolveStatusAssets(index, 'wifi', state, 'dark')[0]?.file).toBe(night);
    expect(resolveStatusAssets(index, 'wifi', { ...state, wifi: 3 }, 'light')[0]?.defaultVariant).toBe(true);
    expect(resolveStatusAssets(index, 'wifi', { ...state, wifi: 0 }, 'dark')).toEqual([]);
  });

  it('returns current file identities, scopes resolution to input files and rejects misleading or unbounded images', () => {
    const source = asset('stat_sys_signal_3');
    const draft = { ...source, rev: 2, status: 'modified' } as const;
    const unsupported = [
      asset('', { path: 'lockscreen!/res/stat_sys_signal_3_dark.png' }),
      asset('stat_sys_signal_3_half'),
      asset('stat_sys_signal_3_dark', { size: 256 * 1024 + 1 }),
      asset('stat_sys_signal_3_darkmode', { kind: 'xml' }),
      asset('stat_sys_signal_3_darkmode', { ninePatch: true }),
    ];
    expect(resolveStatusAssets(indexStatusBarAssets([draft, ...unsupported]), 'mobile', state, 'light').map(entry => entry.file)).toEqual([draft]);
    expect(resolveStatusAssets(indexStatusBarAssets([source]), 'mobile', state, 'light')[0]?.file).toBe(source);
    expect(resolveStatusAssets(indexStatusBarAssets(unsupported), 'mobile', state, 'light')).toEqual([]);
  });

  it('selects battery levels, charging assets and supported vertical strip frames', () => {
    const strip = asset('stat_sys_battery', { height: 3000 });
    const charge = asset('stat_sys_battery_charge', { height: 6000 });
    const discrete = asset('stat_sys_battery_82');
    const index = indexStatusBarAssets([strip, charge]);
    expect(resolveStatusAssets(index, 'battery', state, 'dark')[0]).toMatchObject({ file: strip, sprite: true });
    expect(resolveStatusAssets(index, 'battery', { ...state, charging: true }, 'dark')[0]?.file).toBe(charge);
    expect(resolveStatusAssets(indexStatusBarAssets([strip, discrete]), 'battery', state, 'dark')[0]?.file).toBe(discrete);
    expect(batteryStripFrame(3000, 100)).toEqual({ height: 60, offset: 2940 });
    expect(batteryStripFrame(6000, 0)).toEqual({ height: 60, offset: 0 });
    expect(batteryStripFrame(1200, 50)).toBeUndefined();
  });

  it('uses only status notifications and replaces mobile signal with airplane mode', () => {
    const toggled = { ...state, airplane: true, bluetooth: true, charging: true, notification: true };
    const entries = [
      asset('stat_sys_signal_flightmode'), asset('stat_sys_data_bluetooth'), asset('battery_meter_charging'),
      asset('status_bar_notification'), asset('notification_panel_manage_icon'),
    ];
    const index = indexStatusBarAssets(entries);
    expect(visibleStatusSlots(toggled)).toEqual(['notification', 'airplane', 'wifi', 'bluetooth', 'battery', 'charging']);
    for (const [i, slot] of (['airplane', 'bluetooth', 'charging', 'notification'] as const).entries()) {
      expect(resolveStatusAssets(index, slot, toggled, 'dark').map(entry => entry.file)).toEqual([entries[i]]);
    }
  });
});
