# Phase 0 Source Audit

**Baseline**: Mi Theme Studio `v0.6.9` (`Copyright (c) 2026 JMJAJ`, PolyForm Noncommercial License 1.0.0)
**Target**: HyperOS Theme Studio — Phase 0 baseline preparation for future Xiaomi `.bak` theme backup support on Windows 11.

## 1. Confirmed Architecture Summary

Mi Theme Studio is a Tauri v2 desktop application with a Rust backend (`src-tauri/src/`) and a React + TypeScript + Vite + Zustand frontend (`src/`).

- **Backend ownership**: The Rust backend holds all package bytes in memory (`AppState::main` and `AppState::reference` in [`src-tauri/src/state.rs`](../../src-tauri/src/state.rs)), handles filesystem I/O, atomic writes, ZIP packaging, XML metadata manipulation, structural validation, ADB/scrcpy orchestration, Theme Store HTTP access, Design Station publishing, and OpenAI-compatible AI requests.
- **Project model ([`src-tauri/src/project/mod.rs`](../../src-tauri/src/project/mod.rs))**:
  - `Project` stores `files: BTreeMap<String, BlobRef>` (immutable `Arc<Blob>` values with monotonically increasing `rev` counters) and `containers: BTreeMap<String, Arc<Container>>` for 1-level nested component archives addressed as `outer!/inner`.
  - Every mutation executes inside `Project::transact`, recording `FileDelta` and `ContainerDelta` into `History` for undo/redo and clean/dirty tracking.
  - `baseline: HashMap<String, BlobRef>` tracks original/last-saved blob pointers for `original` / `modified` / `added` / `removed` status.
- **Snapshot & asset protocol**:
  - [`src-tauri/src/project/snapshot.rs`](../../src-tauri/src/project/snapshot.rs) sends lightweight `ProjectSnapshot` metadata (`FileInfo`, `ContainerInfo`, `HistoryItem`, `ImportReport`, `Attribution`, `ComponentDef[]`) to the UI without copying file payloads over IPC.
  - [`src-tauri/src/protocol.rs`](../../src-tauri/src/protocol.rs) serves in-memory bytes from `Project.files` over `themeres://localhost/{main|ref}/{percent-encoded path}?v={rev}` (accessed as `http://themeres.localhost/...` on Windows/Android webviews).
- **Frontend state & actions**:
  - [`src/lib/api.ts`](../../src/lib/api.ts) wraps Tauri `invoke()` commands; [`src/lib/types.ts`](../../src/lib/types.ts) mirrors Rust DTOs.
  - [`src/state/store.ts`](../../src/state/store.ts) holds Zustand workspace state (`project`, `fileIndex`, `reference`, `tabs`, `drafts`, `validation`, `adb`, `dialogs`, `builds`).
  - [`src/state/actions.ts`](../../src/state/actions.ts) coordinates user workflows, dialogs, drafts, validation scheduling, and error toasts.

---

## 2. Confirmed ZIP / MTZ Assumptions

The current codebase assumes that every openable, editable, recoverable, and exportable theme package is a ZIP archive (`.mtz` or `.zip`). Below are all confirmed assumptions grouped by subsystem.

### 2.1 Import & Package Detection

| Location | Symbol / Mechanism | Confirmed Assumption |
|---|---|---|
| [`src-tauri/src/lib.rs`](../../src-tauri/src/lib.rs) | `package_arg` | Only accepts CLI file arguments with `.mtz` or `.zip` extensions (`is_file()`). |
| [`src-tauri/tauri.conf.json`](../../src-tauri/tauri.conf.json) | `bundle.fileAssociations` | Registers OS file association only for `["mtz"]`. |
| [`src/state/actions.ts`](../../src/state/actions.ts) | `PACKAGE_FILTERS` | Open file dialog filters strictly to `['mtz', 'zip']`. |
| [`src/App.tsx`](../../src/App.tsx) | `PACKAGE_RE` | Drag-and-drop recognizes only `/\.(mtz\|zip)$/i` as theme packages (`useFileDrop`); other dropped files are treated as asset imports when a project is open or logged as unsupported when none is open. |
| [`src-tauri/src/package/archive.rs`](../../src-tauri/src/package/archive.rs) | `read_package`, `is_component_candidate` | Rejects any byte stream without ZIP magic (`PK\x03\x04` or `PK\x05\x06`) with error code `"archive"`. Assumes 1 outer ZIP and at most 1 level of nested extensionless/ZIP component archives (`icons`, `lockscreen`, `com.android.systemui`, etc.). |
| [`src-tauri/src/project/mod.rs`](../../src-tauri/src/project/mod.rs) | `Project`, `Project::from_bytes`, `Project::new_empty`, `Project::title` | `Project::from_bytes` calls `archive::read_package` unconditionally. `Project` has no package format discriminant (`Mtz` vs `Bak`), no wrapper/envelope storage, and no path mapping metadata. `new_empty` appends `.mtz`; `title()` strips only `.mtz` and `.zip`. |
| [`src-tauri/src/package/blob.rs`](../../src-tauri/src/package/blob.rs) | `Blob`, `Compression` | Every `Blob` stores ZIP-specific `Compression::Stored` or `Compression::Deflated`. |
| [`src-tauri/src/adb/theme_cache.rs`](../../src-tauri/src/adb/theme_cache.rs) | `reference_package`, `write_reference_archive` | Converts phone cache `.mrc` modules into an in-memory ZIP buffer (`... (Theme Manager cache).mtz`) before calling `Project::from_bytes`. |
| [`src-tauri/src/store/mod.rs`](../../src-tauri/src/store/mod.rs) | `ProductKind::allowed_extensions` | Limits Theme/Font/Icon downloads to `["mtz", "zip"]`. |
| [`src-tauri/src/provenance.rs`](../../src-tauri/src/provenance.rs) | `scan_downloads`, `archive_files` | Uses `is_zip_magic` and `zip::ZipArchive` to index downloaded packages by SHA-1. |

### 2.2 Export, Save & Device Staging

| Location | Symbol / Mechanism | Confirmed Assumption |
|---|---|---|
| [`src-tauri/src/project/mod.rs`](../../src-tauri/src/project/mod.rs) | `Project::export_entries` | Iterates `outer_order`, emits `Container.original` bytes when children are pointer-equal (`Arc::ptr_eq`), and rebuilds modified containers via `archive::zip_to_vec`. |
| [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs) | `build_package_with_ui_version`, `build_package` | Unconditionally packs `ExportEntry` values with `archive::write_zip` and verifies with `archive::verify_zip`. |
| [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs) | `project_save`, `file_name_of` | Re-reads saved disk output and verifies via `archive::list_names` (ZIP central directory). `file_name_of` defaults to `"package.mtz"`. |
| [`src/state/actions.ts`](../../src/state/actions.ts) | `suggestedName`, `saveAs`, `exportCopy`, `saveReport` | Strips `.(mtz\|zip)` and forces `.mtz` output extension and `['mtz']` save dialog filters. |
| [`src-tauri/src/storage/mod.rs`](../../src-tauri/src/storage/mod.rs) | `backup_existing`, `prune_backups` | `backup_existing` preserves `target.extension()` (defaulting to `"mtz"`), but `prune_backups` matches only `{stem}-*` regardless of extension, so `.mtz` and `.bak` files with the same stem share the 10-backup retention pool. |
| [`src-tauri/src/designer.rs`](../../src-tauri/src/designer.rs) | `designer_upload_package` | Requires `.mtz` files for Xiaomi Theme Design Station upload (`add-mtz` / `update-mtz`). |
| [`src-tauri/src/adb/mod.rs`](../../src-tauri/src/adb/mod.rs) | `remote_file_name` | Strips `.mtz` and always formats staged push names as `<clean>.mtz`. |
| [`src-tauri/src/adb/theme_install.rs`](../../src-tauri/src/adb/theme_install.rs), [`theme_apply.rs`](../../src-tauri/src/adb/theme_apply.rs), [`root_apply.rs`](../../src-tauri/src/adb/root_apply.rs) | `package_parts`, `stage_library`, `extract_aod_theme`, `root_apply` | All read the built buffer using `zip::ZipArchive` and map MTZ top-level entry names to Theme Manager resource codes or `/data/system/theme` slots. |

### 2.3 Autosave & Recovery

| Location | Symbol / Mechanism | Confirmed Assumption |
|---|---|---|
| [`src-tauri/src/storage/mod.rs`](../../src-tauri/src/storage/mod.rs) | `write_recovery`, `read_recovery`, `clear_recovery`, `RecoveryInfo` | Hardcodes `recovery/autosave.mtz` and `recovery/autosave.json`. `RecoveryInfo` contains `{ name, source_path, saved_at_ms, bytes }` with no format field or envelope reference. |
| [`src-tauri/src/commands.rs`](../../src-tauri/src/commands.rs) | `autosave`, `recovery_restore` | `autosave` serializes via `build_package` (ZIP). `recovery_restore` re-imports via `Project::from_bytes` (requiring ZIP) and resets `History::new(false)`, discarding non-ZIP envelope state and original pre-crash `baseline` pointers. |

### 2.4 Validation

| Location | Symbol / Mechanism | Confirmed Assumption |
|---|---|---|
| [`src-tauri/src/validation.rs`](../../src-tauri/src/validation.rs) | `validate`, `ARCHIVE_COMPONENTS`, `report_markdown` | Assumes an MTZ layout: missing `description.xml` is `Severity::Error` (`missing-description`); checks `<theme>`/`<MIUI-Theme>` root; flags unpacked component folders (`icons/`, `lockscreen/`, etc.) as `component-folder` warnings expecting nested ZIPs; checks `manifest.xml` literal `src` references; checks `wallpapers` and `previews` component presence. |

### 2.5 Preview, Classification & UI Views

| Location | Symbol / Mechanism | Confirmed Assumption |
|---|---|---|
| [`src-tauri/src/protocol.rs`](../../src-tauri/src/protocol.rs) | `handle` | **Format-agnostic once loaded into `Project.files`**: serves any path present in `Project.files` using MIME from `probe()` + `kind_of()`. |
| [`src-tauri/src/project/classify.rs`](../../src-tauri/src/project/classify.rs) | `COMPONENTS`, `component_of`, `kind_of` | Maps paths into 15 fixed UI components based on MTZ top-level folder/archive names (`description.xml`, `preview`, `wallpaper`, `lockscreen`, `icons`, `com.android.systemui`, `framework-res`, `com.miui.home`, `fonts`, `ringtones`, `boots`, `clock_*`, `com.*`). |
| [`src-tauri/src/project/snapshot.rs`](../../src-tauri/src/project/snapshot.rs) | `ProjectSnapshot`, `FileInfo`, `ContainerInfo` | `FileInfo` exposes ZIP `compression` (`stored` / `deflated`). `ProjectSnapshot` carries no `format` field. |
| [`src/components/views/BuildView.tsx`](../../src/components/views/BuildView.tsx), [`DesignView.tsx`](../../src/components/views/DesignView.tsx), [`Welcome.tsx`](../../src/components/views/Welcome.tsx), [`SwapPart.tsx`](../../src/components/views/SwapPart.tsx), [`DeviceView.tsx`](../../src/components/views/DeviceView.tsx), [`Explorer.tsx`](../../src/components/explorer/Explorer.tsx), [`Inspector.tsx`](../../src/components/inspector/Inspector.tsx), [`ThemeInfo.tsx`](../../src/components/views/ThemeInfo.tsx) | UI copy & lookups | Hardcode `.mtz`/`.zip` labels (`Export .mtz`, `Component archive (ZIP stored inside the package)`) and resolve previews/metadata via MTZ component conventions (`description.xml`, `wallpaper/default_wallpaper.*`, `icons`, `lockscreen`). |

---

## 3. Additional Baseline Observations

1. **Compile-time resource dependency (`scrcpy`)**: [`src-tauri/tauri.conf.json`](../../src-tauri/tauri.conf.json) declares `"resources": { "resources/scrcpy/": "scrcpy/" }`. `tauri_build::build()` / `tauri::generate_context!()` requires `src-tauri/resources/scrcpy/` to exist when compiling Rust (even for `cargo test`). In CI and clean checkouts, `npm run fetch:scrcpy` must run before `cargo test` or `tauri build`.
2. **Source and local data**: [`.gitignore`](../../.gitignore) tracks root documentation (`README.md`, `CHANGELOG.md`, `THIRD_PARTY_NOTICES.md`) and `docs/` Markdown while excluding private samples, local fixtures, credentials, dependencies, and generated output.
3. **Upstream network endpoints**:
   - Auto-updater endpoint in `tauri.conf.json` (`https://github.com/JMJAJ/mi-theme-studio/releases/latest/download/latest.json`) and its Rust/TS wiring were safely disabled in Phase 0.
   - `SettingsPanel.tsx` (`Changelog`) still fetches commit history from `https://api.github.com/repos/JMJAJ/mi-theme-studio/commits?per_page=10` when the user opens Settings → About (left untouched in Phase 0 per minimal-UI-change constraint).
   - Store (`src-tauri/src/store/mod.rs`) and Design Station (`src-tauri/src/designer.rs`) target official Xiaomi URLs on explicit user action.
4. **License notice discrepancy**: [`LICENSE`](../../LICENSE), [`package.json`](../../package.json), and [`src-tauri/tauri.conf.json`](../../src-tauri/tauri.conf.json) specify **PolyForm Noncommercial License 1.0.0** (`Copyright (c) 2026 JMJAJ`), whereas `SettingsPanel.tsx` (`About`) displays `"MIT License."` (existing upstream discrepancy; left untouched in Phase 0).

---

## 4. Phase 1 integration

Magic-first detection dispatches BAK to `package/bak/` and retains the MTZ/ZIP archive reader. The BAK parser owns the immutable original bytes and exposes the selected theme through `Project`. Guarded commands reject mutation and package serialization. File and folder extraction read admitted theme resources. The dedicated inspector consumes `ProjectSnapshot.bak` and uses the shared resource protocol and viewers. See the [integration design](bak-integration-design.md) for local verification and the [format specification](bak-format-spec.md) for the observed binary subset.

---

## 5. Verification Status & Limitations

Phase 0.1 checks on 2026-12-13 used Node.js `v26.13.1` and the existing npm dependencies. Results below follow the order of execution.

| Check | Result |
|---|---|
| `npm.cmd run typecheck` | Passed |
| `npm.cmd test` | Passed, 155 tests in 15 files |
| `npm.cmd run build` | Passed with a Vite warning for the main JavaScript chunk exceeding 1,500 kB minified |
| Synthetic preview | Node generated the fixture with no Rust compiler. Headless Chrome rendered the project, decoded its PNG, and opened `description.xml` from the Files explorer in the XML editor. |
| Windows GitHub Actions | Both jobs passed on `f844009c05a0b537bfa476d3c4719f44b9d107b6`. CI also passed TypeScript and all 155 frontend tests. [Run 49141646353](https://github.com/Rafiester/hyperos_theme_studio/actions/runs/49141646353) |
| `cargo test --locked --manifest-path src-tauri/Cargo.toml` | 116 passed, 0 failed, 21 ignored across all test targets. |
| Windows x64 installer and portable ZIP | NSIS installer 10,102,398 bytes. Portable ZIP 13,189,837 bytes. Authenticode reported `NotSigned` on both executables. [Artifact bundle](https://github.com/Rafiester/hyperos_theme_studio/actions/runs/49141646353/artifacts/16687803735) |

The source audit found the upstream updater endpoint absent from Tauri configuration, no updater registration or capability, and a disabled frontend updater. The base bundle explicitly disables updater artifacts. The Windows CI check passed against both the native bundle and staged output. The workflow uploads Actions artifacts and has no release-publishing job.

The user verified native startup, MTZ import, resource browsing and image preview on the baseline. In Phase 1, a separate automated smoke test through the portable app verified MTZ replacement, undo/redo, export, and reopen with a synthetic package. The replacement bytes were identical after reopening and extraction. A manual MTZ editing pass remains pending.

Phase 1 uses the existing dependency locks. At `ae9cf9492d8d`, Windows CI passed Rust tests (123 passed, 22 ignored, 0 failed), TypeScript, all 155 frontend tests, and x64 packaging. The updater-output check passed. [Windows CI](https://github.com/Rafiester/hyperos_theme_studio/actions/runs/49147071842)

The authentic backup and descriptor were inspected locally and remain outside version control and CI. The offline diagnostic and native portable smoke test passed. The app rendered original previews, nested PNG and raw JPEG resources, and read-only XML. It rejected mutation, undo, save and recovery commands and extracted selected resources without changing the backup digest.
