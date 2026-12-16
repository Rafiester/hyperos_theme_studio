# Development & Build Guide

This repository extends **Mi Theme Studio v0.6.9** (`PolyForm Noncommercial License 1.0.0`) on Windows 11 without requiring local Visual Studio C++ Build Tools.

---

## 1. Development Split: Local Frontend + GitHub Actions Native Builds

| Task | Where It Runs | Toolchain Needed |
|---|---|---|
| TypeScript check (`tsc --noEmit`) | Local Windows or CI | Node.js >= 22.12 |
| Frontend unit tests (`vitest run`) | Local Windows or CI | Node.js >= 22.12 |
| Vite production frontend bundle (`vite build`) | Local Windows or CI | Node.js >= 22.12 |
| Browser UI preview harness (`scripts/ui-preview`) | Local Windows | Node.js >= 22.12, npm dependencies, and a fixture directory |
| Rust unit/integration tests (`cargo test`) | GitHub Actions (`windows-latest`) | Rust + MSVC + `fetch:scrcpy` |
| Windows x64 NSIS installer + portable ZIP | GitHub Actions (`windows-latest`) | Rust + MSVC + NSIS + `fetch:scrcpy` |

> **PowerShell note**: If PowerShell blocks `npm.ps1` due to execution policy (`PSSecurityException`), invoke `npm.cmd` and `npx.cmd` instead.

---

## 2. Local Frontend Commands (No Rust / Visual Studio Needed)

```powershell
# Install locked npm dependencies
npm.cmd ci --prefer-offline --no-audit --no-fund

# Run TypeScript type check
npm.cmd run typecheck

# Run Vitest unit tests (15 test files, 155 tests in baseline)
npm.cmd test

# Build production frontend bundle to dist/
npm.cmd run build
```

No Python, Java, Android Studio, Android emulator, or Visual Studio C++ Build Tools are required for these workflows.

---

## 3. Browser Preview Harness (`scripts/ui-preview/`)

[`scripts/ui-preview/`](../../scripts/ui-preview/) runs the real React application in a normal desktop browser by mocking Tauri's IPC layer (`@tauri-apps/api/mocks`) and serving package assets over HTTP.

### Starting the Preview Server

From the repository root, with npm dependencies installed, run:

```powershell
node scripts/ui-preview/generate-fixture.mjs
$env:MTS_FIXTURE = (Resolve-Path 'src-tauri/target/ui-fixture-synthetic').Path
npx.cmd vite --config scripts/ui-preview/vite.config.ts --host 127.0.0.1
```

Open `http://127.0.0.1:5199/scripts/ui-preview/index.html`. The generator writes a synthetic project's metadata XML and PNG wallpaper to the gitignored `src-tauri/target/ui-fixture-synthetic/` directory. The generator and preview server run without Rust or a device. To open the XML editor, select **Files** and double-click `description.xml`. The Design view displays the synthetic wallpaper.

To download the fixture instead, run **Actions → Generate synthetic UI preview fixture → Run workflow**. Extract `mi-theme-studio-ui-preview-fixture` and set `$env:MTS_FIXTURE` to the extracted directory containing `snapshot.json` before starting Vite. This workflow generates its own fixture from embedded data on the runner and takes no sample inputs.

Supported query parameters in [`scripts/ui-preview/mock.ts`](../../scripts/ui-preview/mock.ts):
- `?project=0` — start on the Welcome screen with no project open
- `?phone=0` — simulate no connected ADB device
- `?ref=1` — open a mocked read-only reference copy
- `?section=<id>&part=<id>` — jump directly to a section/part (e.g. `?section=design&part=icons`)
- `?dialog=<section>` — open Settings at a specific section (`general`, `phone`, `ai`, `about`, etc.)
- `?select=<path>&zoom=1` — select a file in Explorer/Inspector
- `?logs=1` — populate sample log lines in the bottom dock
- `decode.html` — standalone WebCodecs `VideoDecoder` test page reading `/__fixture/stream.bin`

### Fixture Requirements

[`scripts/ui-preview/vite.config.ts`](../../scripts/ui-preview/vite.config.ts) serves files from `MTS_FIXTURE` and falls back to `src-tauri/target/ui-fixture` if the variable is unset.

- **Required files** (fetched eagerly or on asset load):
  - `snapshot.json` — serialized `ProjectSnapshot` JSON
  - `metadata.json` — serialized `MetadataView` JSON
  - `index.json` — JSON object mapping virtual package paths (e.g. `"description.xml"`, `"icons!/res/drawable-xxhdpi/com.android.camera.png"`) to relative filenames under `files/` (e.g. `"0.bin"`)
  - `files/<name>` — raw resource bytes referenced by `index.json`
- **Optional files** (gracefully fall back if absent):
  - `store-home.json`, `store-categories.json`, `store-detail.json` — mocked store responses
  - `stream.bin` — length-prefixed scrcpy message stream for `decode.html`

**Exporting a custom MTZ fixture for local use**

- The existing ignored Rust test reads an `.mtz` with the real importer, then exports the preview JSON and resources. Fetch scrcpy before invoking Cargo on a clean checkout. The example uses a shell that supports inline environment variables.
  ```sh
  MTS_FIXTURE_IN=path/to/theme.mtz MTS_FIXTURE_OUT=src-tauri/target/ui-fixture \
    cargo test --manifest-path src-tauri/Cargo.toml --lib export_ui_fixture -- --ignored
  ```
- Point `MTS_FIXTURE` to the exported directory to reuse it without Cargo. Keep private packages and any exports derived from them local. A missing `snapshot.json` or `metadata.json` produces an HTTP 500.

### Mocked Browser Functionality vs. Actual Native Functionality

The preview exercises the React UI with mocked IPC. Use the installed or portable Windows app to verify disk import and export, persistent editing, undo/redo, and device integration.

| Feature Area | Browser Preview (`mock.ts`) | Native Tauri App (Rust Backend) |
|---|---|---|
| **Project open / new / close** | Static `snapshot.json` loaded at startup (`?project=0` to hide). `project_open` / `project_new` / `project_close` return `null` (no-op). | Reads `.mtz`/`.zip` bytes from disk with `Limits`, builds `Project` + `History` + `ImportReport`. |
| **Resource serving (`resourceUrl`)** | Served from `MTS_FIXTURE/files/*` via Vite middleware `/__res/{main\|ref}/...`. | Served straight from in-memory `Project.files` via `themeres:` custom URI scheme (`protocol.rs`). |
| **Text read / write (`file_text`, `file_write_text`)** | `file_text` reads from `/__res/main/...`; `file_write_text` records `globalThis.__lastWrite` and returns the unmodified `snapshot.json` (edits do not persist in `files`). | Decodes UTF-8/BOM in Rust, checks XML well-formedness, updates `Blob` inside `Project::transact` with undo/redo. |
| **File operations (import, delete, rename, move, duplicate, extract, pack, nine-patch, search/replace)** | `files_delete` / `metadata_update` return unchanged `fixture`; all other mutating/disk commands hit `default: return null` (no-op). | Executes atomic in-memory transactions with rollback, path sanitization, nine-patch chunk rewriting, and disk writes. |
| **Save, backup, autosave, recovery** | Not implemented (`default: return null`). | Builds & verifies ZIP, writes atomically, rotates up to 10 backups, writes `recovery/autosave.mtz`. |
| **Validation (`project_validate`)** | Returns hardcoded zero-issue summary (note: mock omits `infos`, `checkedXml`, `checkedReferences`, `limitations` fields). | Full XML, image header, nine-patch, component layout, and MAML `src` reference checks. |
| **ADB, device cache, mirroring (`adb_*`, `mirror_*`, `stream_*`)** | Static mocked `POCO F8 Pro` (`HyperOS OS3.0.302.0`, `3.0.5.19-global`) app list & cached theme names; actions/apply/screenshots return `null` or `[]`. | Spawns bundled `adb.exe` / `scrcpy` via `adb/runner.rs`, captures screenshots, streams H.264 frames, pushes/applies themes. |
| **Theme Store (`store_*`)** | Reads optional local `store-*.json` fixtures; downloads/apply return `null`. | Live HTTPS client to `api.zhuti.intl.xiaomi.com` & `thm.market.intl.xiaomi.com`, SHA-1 verified downloads. |
| **AI Assistant (`ai_*`)** | Proxies `ai_chat` via Vite `/__ai` to Pollinations (`text.pollinations.ai`, non-streaming). | Multi-provider OpenAI-compatible client in `ai.rs` with streaming `ai-stream` events and config-dir key storage. |
| **Local Inventory (`inventory_*`)** | In-memory JavaScript `Map` (lost on page reload). | Persisted under `<appDataDir>/inventory/` on disk. |
| **Design Station publishing & Live weather** | Returns `null` (unmocked). | Authenticated WebView/cookie session & multipart uploads (`designer.rs`); HTTPS weather JSON fetch (`live_get_json`). |

> **Mock schema drift note**: Observed during Phase 0 audit — `scripts/ui-preview/mock.ts` returns slightly older shapes for `app_info` (`version: '0.3.0'`, missing `backupsDir`/`screenshotsDir`), `adb_theme_support` (missing `rooted`), `adb_status` (missing `checkedAtMs`), and `project_validate` (missing `infos`, `checkedXml`, `checkedReferences`, `limitations`). Treat TypeScript interfaces in [`src/lib/types.ts`](../../src/lib/types.ts) and Rust structs as authoritative.

---

## 4. Windows CI Build Baseline (GitHub Actions)

Workflow: [`.github/workflows/build-windows.yml`](../../.github/workflows/build-windows.yml)

### Pipeline Structure

1. **Triggers**: `push` to `main` (ignoring `**.md`, `docs/**`, `.gitignore`), `pull_request` to `main` (same ignore filter), and manual `workflow_dispatch`.
2. **Permissions**: `contents: read` (never writes tags or publishes public GitHub Releases).
3. **`test` job (`windows-latest`)**:
   - Checks out code, sets up Node 22 + npm cache + `Swatinem/rust-cache@v2`.
   - Runs `npm ci --prefer-offline --no-audit --no-fund`.
   - Runs `npm run fetch:scrcpy` (downloads & SHA-256 verifies scrcpy 3.3.1 into `src-tauri/resources/scrcpy/`, required by Tauri build macros).
   - Runs `npm run typecheck` and `npm test`.
   - Reports the preinstalled Rust toolchain and runs `cargo test --locked --manifest-path src-tauri/Cargo.toml`.
4. **`windows-installer` job (`windows-latest`)**:
   - Runs `npm run build:win:ci` (`node scripts/build-windows.mjs`), which:
     1. Fetches `scrcpy` (`scripts/fetch-scrcpy.mjs`).
     2. Builds the unsigned NSIS bundle (`npx tauri build --bundles nsis`), which triggers `npm run build` (`tsc --noEmit && vite build`).
     3. Stages `release/<productName>_<version>_x64-setup.exe` and `release/<productName>_<version>_x64-portable.zip` via [`scripts/stage-windows-installer.mjs`](../../scripts/stage-windows-installer.mjs) and removes any stale `latest.json` / `.sig` files.
   - Verifies one nonempty `*_x64-setup.exe` and `*_x64-portable.zip` and scans the native bundle and staging directories for updater manifests, signatures, and legacy update archives.
   - Uploads `mi-theme-studio-windows` workflow artifacts (`if-no-files-found: error`).

### Upstream Auto-Updater & Signing Disabled Safely

To guarantee unsigned development builds do not depend on upstream signing secrets or contact upstream update servers:
- [`src-tauri/tauri.conf.json`](../../src-tauri/tauri.conf.json): Removed `"plugins.updater"` (`pubkey` and `https://github.com/JMJAJ/mi-theme-studio/releases/latest/download/latest.json`).
- `bundle.createUpdaterArtifacts` is explicitly `false` in [`src-tauri/tauri.conf.json`](../../src-tauri/tauri.conf.json). The legacy `src-tauri/tauri.updater.conf.json` overlay and `scripts/write-update-manifest.mjs` helper were removed during final repository consolidation.
- [`src-tauri/src/lib.rs`](../../src-tauri/src/lib.rs): Disabled `.plugin(tauri_plugin_updater::Builder::new().build())` registration so runtime initialization does not fail without updater config.
- [`src-tauri/capabilities/default.json`](../../src-tauri/capabilities/default.json): Removed `"updater:default"`.
- [`src/state/updater.ts`](../../src/state/updater.ts) & [`src/components/dialogs/SettingsPanel.tsx`](../../src/components/dialogs/SettingsPanel.tsx): Disabled startup/periodic update timers (`AUTO_UPDATES_ENABLED = false`) and surfaced `"disabled"` status in Settings → About.
- [`scripts/build-windows.mjs`](../../scripts/build-windows.mjs): Removed `~/.tauri/mi-theme-studio.key` lookup, `TAURI_SIGNING_PRIVATE_KEY` CI failure gate, and upstream updater manifest steps.

### Connect a private GitHub repository and run the workflows

Use an authorized, empty **private** GitHub repository with Actions enabled. When creating it in GitHub, leave README, license, and `.gitignore` initialization unchecked so the workspace's baseline commit can be pushed directly. Use your configured GitHub credentials and substitute the correct owner and repository.

```powershell
git remote add origin https://github.com/OWNER/PRIVATE-REPO.git
git push -u origin main
```

Set `main` as the default branch. The first push can trigger the Windows build. To dispatch it manually, open **Actions → Build Windows installer → Run workflow** and select `main`. Manual dispatch requires the workflow on the default branch and write access. Open the completed run, check both jobs, record the `cargo test` totals, and download `mi-theme-studio-windows` under **Artifacts**. [GitHub manual workflow instructions](https://docs.github.com/en/actions/how-tos/manage-workflow-runs/manually-run-a-workflow)

### Windows smoke-test checklist

Run this with both the installer and extracted portable build once CI provides them. Use a disposable copy of a known-good, non-sensitive `.mtz` with XML and an image, and keep the original `.mtz` available for comparison.

- [ ] **Startup** — Install the NSIS build and launch it. Extract the portable ZIP and launch its `.exe` with the `scrcpy` folder beside it. Confirm each reaches the Welcome screen.
- [ ] **MTZ import** — Open the sample `.mtz` and confirm its title, metadata, and expected components load.
- [ ] **Resource explorer** — Expand a resource folder and a nested archive, then select an expected file in each.
- [ ] **Image preview** — Open a known PNG or JPEG in the inspector and confirm the image and its dimensions.
- [ ] **Asset replacement** — Replace the image with another supported file and confirm the preview changes and the project is marked dirty.
- [ ] **XML editing** — Edit an XML resource and confirm the updated text is visible after switching files and returning.
- [ ] **Undo and redo** — Undo the XML edit and image replacement. Redo both and confirm the updated contents return.
- [ ] **MTZ export** — Save to a new `.mtz`, reopen it, and check both changes plus an untouched resource against the original.
- [ ] **Disabled auto-updater** — Verify Settings → About reports in-app updates as disabled. During startup and the About check, confirm there is no request for the upstream updater manifest. About can still fetch upstream commit history for the changelog.

## 5. Private HyperOS BAK samples

Keep each sample and its notes in a separate local subdirectory under `samples/private/hyperos/`. Recreate the ignored directory after a fresh checkout with `New-Item -ItemType Directory -Force samples/private/hyperos`. Keep sample files and derivatives out of GitHub, including private repositories and Actions artifacts.

For each sample, record:

- Original `.bak` produced by Xiaomi Theme Manager and its matching `descript.xml`, when available.
- Full HyperOS build version and Android version.
- Theme Manager application version.
- Global or China ROM and device model.
- Backup creation method, including the Theme Manager screens or steps used to create it.

Record the original's SHA-256 with `Get-FileHash -Algorithm SHA256 -LiteralPath <path>`. Make the original read-only, leave it byte-for-byte intact, and work from a copy. The BAK format remains unverified until authentic samples can be examined.
