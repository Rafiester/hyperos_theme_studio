import { describe, expect, it } from 'vitest';
import {
  describeDescriptorSchema,
  describeRightsBinding,
  formatManifestSummary,
  isModifiedExportActionAllowed,
  summarizeModifiedPreflight,
} from './bakExport';
import type { BackupDescriptorInfo, BackupModifiedExportManifest, BackupModifiedExportPreflight, BackupRightsBindingInfo } from './types';

function makePreflight(overrides: Partial<BackupModifiedExportPreflight> = {}): BackupModifiedExportPreflight {
  return {
    featureEnabled: false,
    canExecute: false,
    gateReason: 'Modified BAK export is disabled in production builds. Physical HyperOS 3 testing confirmed Theme Manager rights validation rejected a modified icons component (DRM_ERROR_ASSET_NOT_MATCH / error: check|exceed times).',
    scope: 'single-png-experimental',
    totalDraftChanges: 1,
    eligible: true,
    blockers: [],
    changes: [
      {
        themeLocalId: 'theme-a',
        resourceCode: 'statusbar',
        localId: 'comp-1',
        archivePath: 'apps/com.android.thememanager/ef/MIUI/theme/.data/content/statusbar/comp-1.mrc',
        entryPath: 'res/drawable-xxhdpi/stat_sys_wifi.png',
        displayPath: 'statusbar!/res/drawable-xxhdpi/stat_sys_wifi.png',
        bytes: 2048,
        compatible: true,
        issues: [],
        rightsBinding: null,
      },
    ],
    companion: null,
    companionStatus: 'missing',
    ...overrides,
  };
}

describe('bakExport integration preparation helpers', () => {
  it('keeps production modified export strictly disabled when featureEnabled is false', () => {
    const preflight = makePreflight({ featureEnabled: false, canExecute: false, eligible: true });
    expect(isModifiedExportActionAllowed(preflight)).toBe(false);
    expect(isModifiedExportActionAllowed(undefined)).toBe(false);

    expect(isModifiedExportActionAllowed(makePreflight({ featureEnabled: false, canExecute: true, eligible: true }))).toBe(false);

    const summary = summarizeModifiedPreflight(preflight);
    expect(summary.actionAllowed).toBe(false);
    expect(summary.statusTone).toBe('gated');
    expect(summary.compatibleCount).toBe(1);
    expect(summary.incompatibleCount).toBe(0);
  });

  it('reports structural blockers for multi-change or incompatible drafts', () => {
    const preflight = makePreflight({
      totalDraftChanges: 2,
      eligible: false,
      blockers: ['Prepared modified export scope supports exactly 1 ordinary PNG change (currently 2 pending changes).'],
      changes: [
        {
          themeLocalId: 'theme-a',
          resourceCode: 'statusbar',
          localId: 'comp-1',
          archivePath: 'apps/com.android.thememanager/ef/MIUI/theme/.data/content/statusbar/comp-1.mrc',
          entryPath: 'res/drawable-xxhdpi/icon.9.png',
          displayPath: 'statusbar!/res/drawable-xxhdpi/icon.9.png',
          bytes: 512,
          compatible: false,
          issues: ['Nine-patch (.9.png) resources are outside the single-PNG scope.'],
          rightsBinding: null,
        },
      ],
    });
    const summary = summarizeModifiedPreflight(preflight);
    expect(summary.actionAllowed).toBe(false);
    expect(summary.compatibleCount).toBe(0);
    expect(summary.incompatibleCount).toBe(1);
  });

  it('distinguishes OS3.0.303.0 exact descriptor schema from legacy OS3.0.301.0 zero-bakFileSize', () => {
    const os303: BackupDescriptorInfo = {
      bytes: 1220,
      miuiVersion: 'OS3.0.303.0.WOEIDXM',
      packageName: 'com.android.thememanager',
      bakFile: 'Themes(com.android.thememanager).bak',
      pkgSize: 1211503616,
      bakFileSize: 891239936,
      completedSize: 891239936,
      transingTotalSize: 891239936,
      expectedArchivePayloadBytes: 891239936,
      hasArchiveChecksum: false,
      schema: 'os303030Exact',
      sizeAdjustmentSupported: true,
    };
    const os301: BackupDescriptorInfo = {
      ...os303,
      bytes: 1190,
      miuiVersion: 'OS3.0.301.0.WOEIDXM',
      bakFileSize: 0,
      completedSize: 875980288,
      transingTotalSize: 875980288,
      expectedArchivePayloadBytes: 18351104,
      schema: 'legacyZeroBakFileSize',
      sizeAdjustmentSupported: false,
    };
    expect(describeDescriptorSchema('available', os303)).toContain('optional adjusted-size variant supported');
    expect(describeDescriptorSchema('available', os301)).toContain('preserved unchanged only');
    expect(describeDescriptorSchema('missing', null)).toContain('No adjacent descript.xml');
  });

  it('formats verified export manifest summaries cleanly', () => {
    const manifest: BackupModifiedExportManifest = {
      scope: 'single ordinary PNG in unique unshared ZIP component',
      themeLocalId: 'theme-a',
      resourceCode: 'statusbar',
      localId: 'comp-1',
      archivePath: 'apps/com.android.thememanager/ef/MIUI/theme/.data/content/statusbar/comp-1.mrc',
      metadataPath: 'apps/com.android.thememanager/ef/MIUI/theme/.data/meta/statusbar/comp-1.mrm',
      resourcePath: 'res/drawable-xxhdpi/stat_sys_wifi.png',
      sourceSha256: 'a'.repeat(64),
      outputSha256: 'b'.repeat(64),
      sourceBytes: 18352204,
      outputBytes: 18352716,
      changedTarEntries: ['content/statusbar/comp-1.mrc', 'meta/statusbar/comp-1.mrm'],
      totalTarRecords: 251,
      unchangedTarRecords: 249,
      unchangedEntriesVerified: true,
      rootMetadataPreserved: true,
      rightsRecordsVerified: 1,
      rightsRecordsPreserved: true,
      sourceIntegrityVerified: true,
      companion: null,
      adjustedCompanionWritten: false,
      warnings: ['Device restore unverified'],
      validation: 'reopened and verified',
    };
    const text = formatManifestSummary(manifest);
    expect(text).toContain('2 modified TAR records');
    expect(text).toContain('249 unchanged records verified');
    expect(text).toContain('root metadata preserved');
    expect(text).toContain('1 rights records preserved');
  });

  it('describes .mra rights binding states accurately without bypassing checks', () => {
    const bound: BackupRightsBindingInfo = {
      kind: 'signedRightsBound',
      licenseFreeCode: false,
      scannedRightsFiles: 1,
      matchingRightsFiles: 1,
      hasEncryptedKey: true,
      blocksModifiedApplyOnStockRom: true,
      summary: 'Component icons original SHA-1 is bound in 1 signed ODRL .mra rights file(s).',
    };
    const free: BackupRightsBindingInfo = {
      kind: 'licenseFree',
      licenseFreeCode: true,
      scannedRightsFiles: 1,
      matchingRightsFiles: 1,
      hasEncryptedKey: true,
      blocksModifiedApplyOnStockRom: false,
      summary: 'Component wallpaper is license-free.',
    };
    expect(describeRightsBinding(bound)).toContain('signed .mra file(s)');
    expect(describeRightsBinding(free)).toContain('License-free');
    expect(describeRightsBinding(null)).toContain('unavailable');
  });
});
