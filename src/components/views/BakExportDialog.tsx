import { useEffect, useState } from 'react';
import { Archive, Download, Lock, ShieldAlert } from 'lucide-react';
import { api, errorMessage } from '../../lib/api';
import { describeRightsBinding, formatManifestSummary, isModifiedExportActionAllowed, summarizeModifiedPreflight } from '../../lib/bakExport';
import { formatBytes, plural } from '../../lib/format';
import { fileName } from '../../lib/paths';
import type {
  BackupExportResult,
  BackupModifiedExportPreflight,
  BackupModifiedExportResult,
  BackupProgress,
  BackupSnapshot,
} from '../../lib/types';
import { Modal } from '../common/Modal';

export function BakExportDialog({
  backup,
  sourcePath,
  includeCompanion,
  onIncludeCompanionChange,
  busy,
  operation,
  progress,
  lastUnmodifiedResult,
  onExportUnmodified,
  onOpenChanges,
  onSaveDraft,
  onCancelOperation,
  onClose,
}: {
  backup: BackupSnapshot;
  sourcePath: string | null;
  includeCompanion: boolean;
  onIncludeCompanionChange: (next: boolean) => void;
  busy: boolean;
  operation?: string;
  progress?: BackupProgress;
  lastUnmodifiedResult?: BackupExportResult;
  onExportUnmodified: () => void;
  onOpenChanges: () => void;
  onSaveDraft: () => void;
  onCancelOperation: () => void;
  onClose: () => void;
}) {
  const [preflight, setPreflight] = useState<BackupModifiedExportPreflight>();
  const [preflightError, setPreflightError] = useState('');
  const [includeAdjustedCompanion, setIncludeAdjustedCompanion] = useState(false);
  const [modifiedResult] = useState<BackupModifiedExportResult>();
  const [modifiedError, setModifiedError] = useState('');

  useEffect(() => {
    let live = true;
    setPreflightError('');
    void api.bakModifiedExportPreflight().then(
      (result) => {
        if (live) setPreflight(result);
      },
      (error) => {
        if (live) setPreflightError(errorMessage(error));
      },
    );
    return () => {
      live = false;
    };
  }, [backup.draft.projection, backup.draft.generation, backup.draft.total]);

  const summary = preflight ? summarizeModifiedPreflight(preflight) : undefined;
  const modifiedAllowed = isModifiedExportActionAllowed(preflight);

  return (
    <Modal
      wide
      title="Export Xiaomi Backup"
      icon={<Archive size={18} />}
      onClose={onClose}
      footer={
        <>
          {operation && busy && (
            <button type="button" className="btn" onClick={onCancelOperation}>
              Cancel running export
            </button>
          )}
          <button type="button" className="btn" onClick={onClose}>
            Close
          </button>
        </>
      }
    >
      <p className="muted">
        Choose how to export from this backup. Unmodified backup preservation, individual draft asset extraction, and
        gated modified BAK export are kept strictly separate.
      </p>

      {operation && busy && progress && (
        <div className="surface surface-pad bak-operation" role="status">
          <span>
            {({
              write: 'Writing backup',
              sourceHash: 'Hashing source',
              verify: 'Verifying output',
              components: 'Checking components',
            })[progress.phase]}
          </span>
          <progress value={progress.completed} max={Math.max(progress.total, 1)} aria-label="Backup export progress" />
        </div>
      )}

      <div className="bak-export-grid">
        <section className="surface surface-pad bak-export-section" aria-label="Unmodified BAK export">
          <div className="bak-export-head">
            <h3>1. Unmodified BAK Export</h3>
            <span className="badge badge-ok">Available</span>
          </div>
          <p className="muted">
            Writes a byte-identical copy or full structural reconstruction of the original backup, excluding pending
            draft edits.
          </p>
          {backup.companionStatus === 'available' && (
            <label className="bak-export-check">
              <input
                type="checkbox"
                checked={includeCompanion}
                onChange={(event) => onIncludeCompanionChange(event.target.checked)}
              />
              Include original <code>descript.xml</code> unchanged
            </label>
          )}
          <div className="bak-export-actions">
            <button
              type="button"
              className="btn btn-primary btn-sm"
              disabled={busy || !sourcePath}
              onClick={() => {
                onClose();
                onExportUnmodified();
              }}
            >
              <Archive size={14} /> Export Unmodified BAK…
            </button>
          </div>
          {lastUnmodifiedResult && (
            <p role="status" className="muted">
              Last export: {lastUnmodifiedResult.mode === 'reconstruct' ? 'Reconstructed' : 'Original copy'} ·{' '}
              {formatBytes(lastUnmodifiedResult.bytes)} · {lastUnmodifiedResult.durationMs} ms · byte-identical.
            </p>
          )}
        </section>

        <section className="surface surface-pad bak-export-section" aria-label="Modified draft asset export">
          <div className="bak-export-head">
            <h3>2. Draft File &amp; Modified Assets</h3>
            <span className="badge badge-ok">Available</span>
          </div>
          <p className="muted">
            Save pending edits as a local <code>.mtsdraft</code> file or export individual edited resources from the
            Changes workspace without altering the backup container.
          </p>
          <p className="muted">
            Pending draft: <strong>{plural(backup.draft.total, 'modified resource')}</strong> (
            {formatBytes(backup.draft.bytes)}).
          </p>
          <div className="bak-export-actions">
            <button
              type="button"
              className="btn btn-sm"
              disabled={busy}
              onClick={() => {
                onClose();
                onSaveDraft();
              }}
            >
              Save Draft (.mtsdraft)…
            </button>
            <button
              type="button"
              className="btn btn-sm"
              disabled={busy || backup.draft.total === 0}
              onClick={() => {
                onClose();
                onOpenChanges();
              }}
            >
              <Download size={14} /> Review &amp; Export Assets
            </button>
          </div>
        </section>
      </div>

      <section className="surface surface-pad bak-export-section bak-export-gated" aria-label="Modified BAK export preparation">
        <div className="bak-export-head">
          <h3>
            <Lock size={14} /> 3. Modified BAK Export (Single-PNG Scope)
          </h3>
          <span className="badge">Disabled in Production</span>
        </div>

        {preflightError && (
          <p role="alert" className="err">
            {preflightError}
          </p>
        )}

        {preflight && summary && (
          <>
            <p className="bak-export-gate-banner" role="note">
              <ShieldAlert size={15} />
              <span>{preflight.gateReason}</span>
            </p>

            <dl className="kv bak-export-kv">
              <dt>Status</dt>
              <dd>{summary.statusLabel}</dd>
              <dt>Prepared Scope</dt>
              <dd>1 ordinary non-9-patch PNG in a unique, unshared ZIP component</dd>
              <dt>Draft Changes</dt>
              <dd>
                {preflight.totalDraftChanges} total · {summary.compatibleCount} compatible · {summary.incompatibleCount}{' '}
                outside scope
              </dd>
              <dt>Companion XML</dt>
              <dd>{summary.descriptorLabel}</dd>
            </dl>

            {preflight.blockers.length > 0 && (
              <ul className="bak-export-blockers" aria-label="Modified export compatibility notes">
                {preflight.blockers.map((blocker) => (
                  <li key={blocker}>{blocker}</li>
                ))}
              </ul>
            )}

            {preflight.changes.length > 0 && (
              <div className="bak-export-changes">
                {preflight.changes.map((change) => (
                  <div key={`${change.themeLocalId}:${change.archivePath}:${change.entryPath ?? ''}`} className="bak-export-change-row">
                    <span className="mono ellipsis" title={change.displayPath}>
                      {fileName(change.displayPath)}
                    </span>
                    <span className="muted mono">{change.resourceCode}</span>
                    <span className="muted">{formatBytes(change.bytes)}</span>
                    <span className={`badge ${change.compatible ? 'badge-ok' : ''}`} title={describeRightsBinding(change.rightsBinding)}>
                      {change.compatible ? 'Compatible' : 'Outside scope'}
                    </span>
                  </div>
                ))}
              </div>
            )}

            <div className="bak-export-options">
              <label className="bak-export-check">
                <input
                  type="checkbox"
                  disabled={!modifiedAllowed || !preflight.companion?.sizeAdjustmentSupported}
                  checked={includeAdjustedCompanion}
                  onChange={(event) => setIncludeAdjustedCompanion(event.target.checked)}
                />
                Also write separate adjusted-size <code>descript.adjusted-size.xml</code> variant (OS3.0.303.0 schema
                only)
              </label>
            </div>

            {modifiedError && (
              <p role="alert" className="err">
                {modifiedError}
              </p>
            )}

            {modifiedResult && (
              <p role="status" className="muted">
                {modifiedResult.backupFilename} ({formatBytes(modifiedResult.bytes)}) ·{' '}
                {formatManifestSummary(modifiedResult.manifest)}
              </p>
            )}

            <div className="bak-export-actions">
              <button
                type="button"
                className="btn btn-sm"
                disabled={!modifiedAllowed || busy}
                title={preflight.gateReason}
                onClick={() => setModifiedError(preflight.gateReason)}
              >
                <Lock size={14} /> Export Modified BAK… (Disabled)
              </button>
            </div>
          </>
        )}
      </section>
    </Modal>
  );
}
