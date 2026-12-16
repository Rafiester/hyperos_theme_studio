import type {
  BackupCompanionStatus,
  BackupDescriptorInfo,
  BackupModifiedExportManifest,
  BackupModifiedExportPreflight,
  BackupRightsBindingInfo,
} from './types';

export function describeRightsBinding(info: BackupRightsBindingInfo | null): string {
  if (!info) return 'Rights status unavailable';
  if (info.kind === 'licenseFree') return 'License-free component category';
  if (info.kind === 'signedRightsBound') {
    return `Bound in ${info.matchingRightsFiles} signed .mra file(s) · stock HyperOS 3 blocks modified apply`;
  }
  return 'Not in license-free category · stock HyperOS 3 requires signed .mra matching SHA-1';
}

export interface ModifiedExportSummary {
  statusLabel: string;
  statusTone: 'gated' | 'blocked' | 'ready';
  actionAllowed: boolean;
  compatibleCount: number;
  incompatibleCount: number;
  descriptorLabel: string;
}

/**
 * Production modified BAK export is strictly disallowed unless the backend
 * explicitly reports both feature activation and preflight eligibility.
 */
export function isModifiedExportActionAllowed(preflight: BackupModifiedExportPreflight | undefined): boolean {
  return !!preflight && preflight.featureEnabled && preflight.canExecute && preflight.eligible;
}

export function describeDescriptorSchema(
  status: BackupCompanionStatus,
  info: BackupDescriptorInfo | null,
): string {
  if (status === 'missing') return 'No adjacent descript.xml found';
  if (status === 'unavailable') return 'Adjacent descript.xml is unreadable or exceeds limits';
  if (!info) return 'Adjacent descript.xml available (schema uninspected)';
  const version = info.miuiVersion ? ` (${info.miuiVersion})` : '';
  if (info.schema === 'os303030Exact') {
    return `Verified OS3.0.303.0 size schema${version} · optional adjusted-size variant supported`;
  }
  if (info.schema === 'legacyZeroBakFileSize') {
    return `Legacy zero-bakFileSize schema${version} · preserved unchanged only`;
  }
  return `Unrecognized descriptor schema${version} · preserved unchanged only`;
}

export function summarizeModifiedPreflight(preflight: BackupModifiedExportPreflight): ModifiedExportSummary {
  const compatibleCount = preflight.changes.filter((c) => c.compatible).length;
  const incompatibleCount = preflight.changes.length - compatibleCount;
  const actionAllowed = isModifiedExportActionAllowed(preflight);
  const descriptorLabel = describeDescriptorSchema(preflight.companionStatus, preflight.companion);

  if (!preflight.featureEnabled) {
    return {
      statusLabel: preflight.eligible
        ? 'Structurally eligible (single-PNG scope) · Disabled in production builds'
        : 'Disabled in production builds (Theme Manager rights validation)',
      statusTone: 'gated',
      actionAllowed: false,
      compatibleCount,
      incompatibleCount,
      descriptorLabel,
    };
  }
  if (!preflight.eligible || !preflight.canExecute) {
    return {
      statusLabel: 'Draft changes are outside the verified single-PNG export scope',
      statusTone: 'blocked',
      actionAllowed: false,
      compatibleCount,
      incompatibleCount,
      descriptorLabel,
    };
  }
  return {
    statusLabel: 'Eligible for single-PNG modified BAK export',
    statusTone: 'ready',
    actionAllowed,
    compatibleCount,
    incompatibleCount,
    descriptorLabel,
  };
}

export function formatManifestSummary(manifest: BackupModifiedExportManifest): string {
  const parts = [
    `${manifest.changedTarEntries.length} modified TAR records`,
    `${manifest.unchangedTarRecords} unchanged records verified`,
    manifest.rootMetadataPreserved ? 'root metadata preserved' : 'root metadata check failed',
    `${manifest.rightsRecordsVerified} rights records preserved`,
    manifest.adjustedCompanionWritten ? 'adjusted companion variant written' : 'original companion preserved',
  ];
  return parts.join(' · ');
}
