// In-app updates are disabled in this baseline so unsigned development builds
// never query or apply packages from the upstream Mi Theme Studio endpoint.
import { create } from 'zustand';
import { toast } from './store';

export const AUTO_UPDATES_ENABLED = false;

type Status = 'disabled' | 'idle' | 'checking' | 'none' | 'available' | 'downloading' | 'installing' | 'error';

export const useUpdater = create<{ status: Status; version?: string; notes?: string; progress?: number; error?: string; checkedAt?: number }>(() => ({
  status: AUTO_UPDATES_ENABLED ? 'idle' : 'disabled',
}));

/** Disabled in Phase 0 baseline builds (no upstream endpoint or signing key). */
export async function checkForUpdate(manual = false) {
  useUpdater.setState({ status: 'disabled', error: undefined, checkedAt: Date.now() });
  if (manual) toast('info', 'In-app updates are disabled in this development build.');
}

/** Disabled in Phase 0 baseline builds. */
export async function installUpdate() {
  return;
}

/** No-op while in-app auto-updates are disabled. */
export function startUpdateChecks() {
  return;
}
