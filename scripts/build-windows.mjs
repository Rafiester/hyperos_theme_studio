// Builds unsigned Windows installer and portable ZIP artifacts.
// Updater signing and manifest generation are intentionally disabled in the
// Phase 0 baseline so CI and local builds never depend on upstream signing keys.
import { spawnSync } from 'node:child_process';

const run = (cmd) => {
  const r = spawnSync(cmd, { stdio: 'inherit', shell: true, env: process.env });
  if (r.status !== 0) process.exit(r.status ?? 1);
};

run('node scripts/fetch-scrcpy.mjs');
run('npx tauri build --bundles nsis');
run('node scripts/stage-windows-installer.mjs');
console.log('\nBuilt unsigned Windows installer and portable ZIP (in-app updater signing disabled).');
