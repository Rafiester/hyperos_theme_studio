<div align="center">

<img src="assets/icon.svg" alt="HyperOS Theme Studio Logo" width="96" height="96" />

# HyperOS Theme Studio

**An independent Windows desktop application for inspecting, extracting, previewing, and editing Xiaomi HyperOS `.bak` theme backups and `.mtz` theme packages.**

![Platform](https://img.shields.io/badge/platform-Windows%20x64-0078d4)
![Stack](https://img.shields.io/badge/stack-Tauri%20v2%20%7C%20Rust%20%7C%20React%20%7C%20TypeScript-f59e0b)
![Version](https://img.shields.io/badge/version-0.6.9-27272a)
![Status](https://img.shields.io/badge/status-feature--complete%20desktop%20scope-22c55e)
[![License](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-2563eb)](LICENSE)

Derived from [Mi Theme Studio](https://github.com/JMJAJ/mi-theme-studio) by **JMJAJ** · Forked and maintained by **Rafiester**

[Overview](#overview) · [Screenshots](#screenshots) · [Features](#features) · [Supported Formats](#supported-formats) · [Important Limitations](#important-limitations) · [Getting Started](#getting-started) · [Architecture](#architecture) · [Building from Source](#building-from-source)

</div>

---

## Overview

**HyperOS Theme Studio** is an independent desktop theme inspection, extraction, preview, and visual asset editing toolkit built on top of [Mi Theme Studio](https://github.com/JMJAJ/mi-theme-studio) (`v0.6.9`).

While Mi Theme Studio focuses on creating and editing `.mtz` theme packages, HyperOS devices store installed Theme Manager libraries inside uncompressed MIUI/Android backup containers (`.bak`) containing nested `.mrm` metadata records, `.mrc` component archives, embedded previews, and `.mra` rights records. HyperOS Theme Studio adds native, file-backed `.bak` inspection, multi-theme browsing, resource extraction, non-destructive visual draft editing, and interactive simulated phone previews while preserving Mi Theme Studio's complete `.mtz` authoring workflow.

**BAK vs. MTZ workflows:**
- **`.mtz` packages** are standard editable theme archives: resources can be edited, validated, saved, and exported directly as new `.mtz` files.
- **`.bak` backups** are read-only sources on disk: edits are stored in non-destructive draft sessions and `.mtsdraft` project files, individual modified assets can be exported, and unmodified backups can be byte-identically reconstructed. Production modified `.bak` export is intentionally **disabled** because physical HyperOS 3 device testing confirmed that Xiaomi Theme Manager enforces cryptographic `.mra` rights validation on modified components during Apply.

Desktop editing and archive reconstruction are therefore distinct from device-side theme authorization, which remains controlled by the Xiaomi Theme Manager on the phone.

---

## Screenshots

All screenshots below were captured from the packaged Windows application using synthetic test fixtures with no private backup assets or personal file paths.

| Welcome Screen | Theme Library |
| --- | --- |
| ![Welcome Screen](docs/screenshots/welcome.png) | ![Theme Library](docs/screenshots/theme-library.png) |

| Resource Explorer & Inspector | Image Editor & Draft Comparison |
| --- | --- |
| ![Resource Explorer](docs/screenshots/resource-explorer.png) | ![Image Editor](docs/screenshots/image-editor.png) |

| Status Bar Preview | Control Center Comparison |
| --- | --- |
| ![Status Bar Preview](docs/screenshots/preview-statusbar.png) | ![Control Center Comparison](docs/screenshots/preview-control-center.png) |

| Lock Screen Preview | Launcher Preview |
| --- | --- |
| ![Lock Screen Preview](docs/screenshots/preview-lockscreen.png) | ![Launcher Preview](docs/screenshots/preview-launcher.png) |

| Changes Workspace |
| --- |
| ![Changes Workspace](docs/screenshots/changes-workspace.png) |

---

## Features

### Xiaomi `.bak` Backup Inspection & Extraction
- **Magic-first archive detection** for uncompressed, unencrypted `MIUI BACKUP` v2 + `ANDROID BACKUP` v5 Theme Manager `.bak` archives.
- **File-backed large backup support** with lazy nested ZIP indexing and bounded memory caches, verified on multi-theme backups approaching 900 MB.
- **Theme Library** with multi-theme browsing, live search and filtering, component counts, active theme size, shared-component detection, and lazy-loaded embedded previews.
- **Selective extraction** of individual resources, raw `.mrc` component archives, and complete theme resource trees.
- **Lossless unmodified `.bak` export** via original-byte copy or full structural TAR reconstruction, with streaming SHA-256 verification and adjacent `descript.xml` preservation.
- **Archive & component integrity verification** validating component `.mrm` byte sizes and SHA-1 hashes against `.mrc` payloads, plus read-only `.mra` ODRL rights-binding inspection.

### Non-Destructive Asset Editing & Changes Workspace
- **PNG and JPEG editing** with replacement, resize, crop (including visual wallpaper crop), recolor, and opacity adjustments.
- **XML and supported MAML editing** with CodeMirror syntax highlighting, well-formedness validation, and original-vs-effective text diffing.
- **Batch replacement & cross-theme resource mixing** with two-stage preflight review, dimension/transparency checks, and atomic commit/rollback.
- **Persistent `.mtsdraft` project files** bound by source `.bak` SHA-256 fingerprint, full undo/redo history, individual/component/theme reset, and individual modified asset export.
- **Three-pane Changes workspace** (`Changes Explorer`, `Comparison Canvas`, `Change Inspector`) featuring checkerboard image comparisons and line-numbered side-by-side or unified XML/MAML diffs.

### Asset-Driven Simulated Preview Engine
- **Five interactive preview surfaces** shared across `.bak` and `.mtz` projects: **Status Bar**, **Control Center**, **Lock Screen**, **Launcher**, and **Always-on Display (AOD)**, plus embedded **Package Images**.
- **Synchronized Original / Effective / Compare views** sharing simulation state (appearance, signal levels, battery/charging, quick-setting toggles, sliders, time/date, notifications) without redundant resource requests.
- **Shared viewport controls** with Fit, 100%, 5%–800% zoom (`Ctrl+wheel`), drag-to-pan, Focus mode, and a contextual Simulation inspector.
- **Nine-patch and supported MAML rendering** with explicit fallback, approximation, and unsupported-resource diagnostics.

### Desktop Application & Inherited `.mtz` Suite
- **Graphite & Amber design system** (Dark, Light, System) with unified BAK/MTZ navigation rail, resizable Explorer and Inspector panels, and keyboard shortcuts.
- **Complete `.mtz` authoring workflow** inherited from Mi Theme Studio: Design workspace, component grids, `description.xml` editor, nine-patch editor, sound trimming, validation, byte-preserving `.mtz` export, Theme Store catalog browsing, and ADB/`scrcpy` device tools.
- **Unsigned Windows packaging** (portable ZIP and NSIS installer) with upstream auto-updater endpoints and signing keys safely disabled.

---

## Supported Formats

| Format | Inspection | Extraction | Editing | Draft Persistence | Direct Export | Notes |
| --- | :---: | :---: | :---: | :---: | :---: | --- |
| **`.bak`** (MIUI v2 / Android v5) | Yes | Yes | Draft only | `.mtsdraft` | Unmodified only | Uncompressed, unencrypted Theme Manager backups only. Modified `.bak` export is disabled in production. |
| **`.mtz`** (Theme ZIP) | Yes | Yes | Yes | Native save / recovery | Yes (`.mtz`) | Full upstream Mi Theme Studio editing, validation, and byte-preserving save/export. |
| **`.mtsdraft`** | Yes | N/A | Yes | Yes | Yes (`.mtsdraft`) | Local draft project storing BAK edits bound to the source `.bak` SHA-256 fingerprint. |
| **`.mrc`** (Component Archive) | Inside `.bak` | Raw & contents | Via BAK draft | Via `.mtsdraft` | Extracted asset / raw original | No standalone `.mrc` file open/export outside a `.bak` or `.mtz`. |
| **`.mrm`** (Component Metadata) | Inside `.bak` | Read-only | No | No | Original only | Parsed read-only for theme graph, titles, component size, and SHA-1 integrity checks. |
| **PNG** | Yes | Yes | Yes | Yes | Modified asset / `.mtz` | Replacement, resize, crop, recolor, opacity. |
| **JPEG** | Yes | Yes | Yes | Yes | Modified asset / `.mtz` | Replacement, resize, crop, recolor, opacity. |
| **XML** | Yes | Yes | Yes | Yes | Modified asset / `.mtz` | Well-formed UTF-8 XML validated before commit. |
| **MAML (`manifest.xml`)** | Yes | Yes | Yes | Yes | Modified asset / `.mtz` | Supported lock screen, clock, and AOD constructs previewed in desktop simulator. |
| **Nine-patch (`.9.png`)** | Yes | Yes | `.mtz` only | `.mtz` only | `.mtz` only | Read-only inspection in `.bak` drafts; full border/compiled `npTc` editing in `.mtz` projects. |

---

## Compatibility

### Verified Environments
- **Operating System**: Windows 11 x64 (Windows 10 x64 expected via WebView2; not separately verified).
- **Backup Format**: Uncompressed (`compression=0`), unencrypted (`encryption=none`) `MIUI BACKUP` v2 + `ANDROID BACKUP` v5 archives for `com.android.thememanager`, USTAR and supported local PAX TAR records.
- **Tested Device & Firmware**: Xiaomi 15T running HyperOS 3 Global ROM (`OS3.0.301.0` and `OS3.0.303.0` captures).
  - Unmodified byte-identical structural reconstruction (`Control A`) restored and applied cleanly on this device.
  - Modified `icons` component experimental archives (`Candidate B` and surgical-ZIP `Candidate C`) restored and listed in Theme Manager, but Apply failed during Theme Manager rights validation (`DRM_ERROR_ASSET_NOT_MATCH` / `error: check|exceed times`).
- **Large Backup Handling**: Verified locally on authentic `~891 MB` (42 themes) and `~939 MB` (44 themes) multi-theme backups.

### Known Unsupported or Unverified Cases
- Encrypted (`encryption != none`) or compressed (`compression != 0`) `.bak` backups are rejected cleanly.
- Non-Theme Manager MIUI backups and unknown archive variants are rejected.
- Universal compatibility across all HyperOS versions, Xiaomi models, regional ROMs, or third-party ROMs is **not** claimed.
- macOS and Linux desktop builds are **unverified** (Windows x64 is the only CI-built and verified target).

---

## Performance

The measurements below were collected on a Windows x64 workstation against authentic local multi-theme backups (`Sample D`: `891,241,035 B`, 42 root themes, 367 component pairs, 55,302 nested ZIP resources; `Sample A`: `18,352,204 B`, 1 theme, 15 components).

| Metric | Verified Measurement | Scope / Notes |
| --- | --- | --- |
| Large backup size & inventory | `891,241,035 B` · 42 roots · 367 components · 55,302 nested files | File-backed TAR index; nested ZIPs decoded lazily on demand |
| Full CLI diagnostic (all 42 themes + SHA-1) | `4.30 s` wall time · `45 MiB` peak native working set | Bounded LRU caches (`16 MiB` ZIP directory + `16 MiB` decoded) |
| Desktop native host peak working set (`Sample D`) | `36–83 MiB` (browsing / editing / lossless export) | Native Rust host process only; WebView2 multi-process working set measured separately (`~675–741 MiB`) |
| Single-file BAK draft edit response (`Sample D`) | `3.23 MB` (`116.2 ms`) → `884 B` (`2.8 ms`) | Incremental draft metadata delta update (undo: `469 B`) |
| Unchanged Original vs. Effective Compare | `0` extra image requests | Shared resource URL reuse and baseline retention |
| Lossless structural reconstruction (`Sample D`) | `5.49 s` write + `0.60 s` streaming SHA-256 verify (`~50 MiB` WS) | Byte-identical against source `.bak` and companion `descript.xml` |

*Benchmarks reflect single-workstation warm-filesystem runs; results vary with disk speed, theme complexity, and WebView2 runtime version.*

---

## Installation

Builds are produced via the repository's Windows GitHub Actions workflow (`.github/workflows/build-windows.yml`) as two unsigned Windows x64 artifacts:

1. **Windows Portable ZIP (`HyperOS Theme Studio_0.6.9_x64-portable.zip`)**
   - Extract the archive to a writable folder.
   - Launch `HyperOS Theme Studio.exe`.
   - The bundled `scrcpy/` directory (containing `scrcpy` and `adb`) must remain next to the executable for device mirroring and ADB features.
2. **Windows NSIS Installer (`HyperOS Theme Studio_0.6.9_x64-setup.exe`)**
   - Run the installer (installs per-user under `%LOCALAPPDATA%` without requiring administrator elevation).
   - Preserves upgrade compatibility with existing `dev.mitheme.studio` user data and settings.

**Requirements & Unsigned Build Notice:**
- Requires **Windows 10/11 (64-bit)** and the **Microsoft Edge WebView2 Runtime** (preinstalled on Windows 11).
- Builds are **unsigned** (`Authenticode: NotSigned`) and ship with auto-updating disabled. Windows SmartScreen may prompt before first launch; verify artifact SHA-256 checksums before running.

---

## Getting Started

1. **Open a Xiaomi Theme Manager backup**: Click **Open package…** (`Ctrl+O`) on the Welcome screen or drop a `.bak` file onto the window. Original backups are opened read-only and never modified.
2. **Browse multiple themes**: Use the **Theme Library** view to search themes by title or ID, view component counts and embedded previews, and switch the active theme.
3. **Extract resources**: In **Resources**, right-click any file, component, or theme to extract individual assets, raw `.mrc` component archives, or complete theme folders.
4. **Edit supported assets**: Toggle **Edit draft** in the top bar to replace PNG/JPEG assets, run resize/crop/recolor/opacity transforms, edit supported XML/MAML files, or open **Batch replacement** / **Mix theme resources**.
5. **Save and reopen a draft**: Click **Save Draft…** to write a `.mtsdraft` project file bound to your backup's SHA-256 fingerprint. Reopen later via **Open Draft…**.
6. **Compare original and effective assets**: Open the **Changes** workspace to filter edits by theme/component/kind, inspect checkerboard image comparisons, review side-by-side or unified XML diffs, undo/redo, reset items, or export individual modified assets.
7. **Use simulated phone previews**: Switch to **Preview** to inspect **Status Bar**, **Control Center**, **Lock Screen**, **Launcher**, **Always-on Display**, or **Package Images**. Toggle **Original / Effective / Compare**, zoom/pan/Fit/Focus, and adjust controls in the **Simulation** inspector.
8. **Export unmodified backups**: Choose **Export Unmodified BAK…** (or **Export Options & Readiness…**) to write a byte-verified copy or full structural reconstruction alongside an unchanged `descript.xml` companion.
9. **Edit and export `.mtz` projects**: Open an existing `.mtz` or create a new theme (`Ctrl+N`) to edit components, metadata, nine-patches, and MAML, validate (`Ctrl+Shift+B`), and save or export a copy (`Ctrl+S` / `Ctrl+E`).

---

## Important Limitations

- **Production modified `.bak` export is disabled**: Writing edited resources back into an authentic `.bak` archive is unconditionally rejected in production builds (`bak_modified_export_disabled`).
- **Confirmed HyperOS 3 rights validation boundary**: On a physical Xiaomi 15T running HyperOS 3 Global ROM, unmodified `Control A` restored and applied cleanly, whereas modifying the `icons` component (`Candidate B` and surgical-ZIP `Candidate C`) caused Theme Manager Apply to fail with `DRM_ERROR_ASSET_NOT_MATCH`, `right object has no definition for asset`, `Fail to get theme auth because of exceeding max count of checking`, and `error: check|exceed times` for the modified `icons` SHA-1. HyperOS Theme Studio preserves `.mra` rights records and does not bypass or fabricate DRM signatures.
- **No generalization claim**: The confirmed rights-validation failure applies to the tested `icons` component on Xiaomi 15T HyperOS 3 Global ROM; behavior across other component categories (such as license-free categories), devices, firmware builds, regions, or HyperOS versions has not been universally verified.
- **Original backups are never modified**: All `.bak` edits live exclusively in memory or `.mtsdraft` files.
- **Unmodified `.bak` export excludes draft edits**: Exporting an unmodified `.bak` writes the original bytes only and prompts for confirmation if pending draft changes exist.
- **Reconstruction does not guarantee device application**: Byte-verified archive structure does not guarantee that a phone's Theme Manager will accept or apply a theme.
- **MTZ import and apply depend on firmware and region**: Local `.mtz` import and desktop apply entry points vary across Global and China Theme Manager builds.
- **Unsupported backup variants**: Encrypted, compressed, truncated, malformed, or non-Theme Manager backups are rejected.
- **Shared component & nine-patch restrictions**: Components referenced by multiple themes in a `.bak` are read-only to prevent unintended cross-theme mutation. Nine-patch (`.9.png`) resources are read-only in `.bak` drafts (editable in `.mtz` projects).
- **Simulated preview approximations**: Desktop previews approximate HyperOS surfaces from theme assets and XML values. Unsupported MAML expressions, scripts, vendor shaders, and Android runtime actions are flagged rather than emulated.
- **Hard safety limits**: `.bak` file size `<= 2 GiB`, individual resource `<= 64 MiB`, `.bak` draft asset `<= 8 MiB` (`1 MiB` XML), total draft budget `<= 32 MiB` / `256` resources, undo history `<= 64 MiB` / `64` transactions.
- **Platform support**: Only Windows x64 has been built and verified; macOS and Linux builds are unverified.

---

## Privacy and Data Handling

- **Local archive processing**: Opening, indexing, previewing, extracting, diffing, saving `.mtsdraft` files, and exporting `.mtz` or unmodified `.bak` archives run locally on your machine without uploading theme files or backup contents.
- **Optional network-dependent features** (inherited from Mi Theme Studio, triggered only when explicitly used):
  - **Theme Store**: Queries Xiaomi's catalog endpoints and downloads free store items on user request.
  - **AI Assistant**: Connects to a user-configured OpenAI-compatible API endpoint only if configured by the user.
  - **Live preview data**: Optional weather/location helpers in MAML previews may query `api.open-meteo.com`, `ipwho.is`, or `ipapi.co` when live data is requested.
  - **Settings → About changelog**: Fetches recent commit titles from `api.github.com/repos/JMJAJ/mi-theme-studio/commits` when opened.
  - **ADB / `scrcpy`**: Communicates locally over USB with connected devices only when invoked.
- **Auto-updater disabled**: Upstream update endpoints and signing checks are disabled; the app makes no background update checks.
- **Private development samples**: All authentic backups, extracted assets, device logs, and local test packages are gitignored (`samples/private/`, `.cache/`) and excluded from repository history and CI artifacts.

---

## Architecture

HyperOS Theme Studio uses a **Tauri v2** desktop architecture pairing a bounded **Rust** backend with a **React + TypeScript + Vite + Zustand** frontend.

```mermaid
flowchart LR
    UI["React + TypeScript UI<br/>(Library, Explorer, Editors, Changes, Previews)"]
    Store["Zustand State & Actions"]
    IPC["Tauri v2 IPC Commands"]
    Proto["themeres:// Protocol<br/>(Lazy Resource Streaming)"]
    Core["Rust Core"]
    Bak["File-Backed BAK Engine<br/>(TAR Index, Lazy ZIP, Drafts, Rights Inspector)"]
    Mtz["MTZ Project Engine<br/>(ZIP Editor, Validation, Save/Export)"]
    Disk[("Local Disk<br/>(.bak read-only, .mtz, .mtsdraft)")]

    UI <--> Store
    Store --> IPC
    UI --> Proto
    IPC --> Core
    Proto --> Core
    Core --> Bak
    Core --> Mtz
    Bak <--> Disk
    Mtz <--> Disk
```

- **`src/`**: React 19 UI components (`shell/`, `views/`, `explorer/`, `inspector/`, `dialogs/`, `dock/`), Zustand store (`state/`), typed IPC wrappers (`lib/api.ts`, `lib/types.ts`), preview asset resolvers, text diffing, and MAML evaluator.
- **`src-tauri/src/package/bak/`**: File-backed TAR indexer (`tar.rs`, `source.rs`), bounded LRU lazy ZIP decoder (`lazy.rs`), lossless streaming exporter (`writer.rs`), read-only `descript.xml` inspector (`descriptor.rs`), read-only `.mra` rights inspector (`rights.rs`), and isolated surgical modified writer (`modified/`).
- **`src-tauri/src/project/bak_draft.rs`**: Non-destructive draft transaction engine, stable resource identities, preflighted batch/mix plans, and `.mtsdraft` persistence.
- **`src-tauri/src/bin/bak-experiment.rs`**: Feature-gated (`experimental-bak-harness`) standalone development CLI harness excluded from production builds.

---

## Building from Source

### Prerequisites
- **Frontend-only checks & UI preview**: Node.js `>= 22.12.0`
- **Full native Windows build & Rust tests**: Node.js `>= 22.12.0`, Rust stable (`>= 1.88`, MSVC toolchain), Visual Studio C++ Build Tools, and WebView2 Runtime (or use `.github/workflows/build-windows.yml` on `windows-latest`)

### Commands

```sh
# Install frontend dependencies
npm install

# Frontend typecheck, unit tests, and production bundle
npm run typecheck
npm test
npm run build

# Fetch pinned, SHA-256 verified scrcpy bundle (required before Rust compilation)
npm run fetch:scrcpy

# Run locked Rust backend unit tests
cargo test --locked --manifest-path src-tauri/Cargo.toml

# Launch desktop development app (Vite + Tauri)
npm start

# Build unsigned Windows x64 NSIS installer and portable ZIP into release/
npm run build:win:ci
```

The isolated experimental BAK CLI harness is **not** built by default and is excluded from production bundles. For development research only:

```sh
cargo build --release --locked --manifest-path src-tauri/Cargo.toml --bin bak-experiment --features experimental-bak-harness
```

---

## Testing

- **Frontend unit tests (`npm test`)**: 183 Vitest tests across 21 test files covering MAML evaluation/editing, Status Bar/Control Center/Phone preview resolvers, XML diffing, BAK draft incremental updates, modified export preflight/gate rules, command registry, and helpers.
- **Native Rust tests (`cargo test --locked`)**: 142 unit tests passing (0 failed, 22 ignored opt-in live device/store/sample tests) covering MTZ round-trips, BAK envelope/TAR/PAX bounds, lazy ZIP limits, lossless reconstruction, BAK draft transactions and `.mtsdraft` persistence, surgical ZIP Data Descriptor preservation, no-op diagnostics, `.mra` rights-binding inspection, `descript.xml` schema guards, cancellation cleanup, and production modified-export gate enforcement.
- **Browser UI preview harness**: `scripts/ui-preview/` runs the frontend against mocked IPC and synthetic fixtures without compiling Rust (see [docs/development/build-guide.md](docs/development/build-guide.md)).
- **Windows CI**: `.github/workflows/build-windows.yml` runs `tsc --noEmit`, `npm test`, `cargo test --locked`, verifies absence of updater payloads, and packages the unsigned Windows x64 installer and portable ZIP using synthetic fixtures only.

---

## Documentation

- [Development Record & Capability Status](docs/development/roadmap.md)
- [Research Index](docs/research/README.md)
- [BAK Format Specification](docs/development/bak-format-spec.md)
- [BAK Integrity Research & Physical Device Findings](docs/development/bak-integrity-research.md)
- [Large Backup Scalability & Benchmarks](docs/development/bak-scalability.md)
- [BAK Draft Editing Architecture](docs/development/bak-draft-editing.md)
- [BAK Integration Design & Preview Lifecycle](docs/development/bak-integration-design.md)
- [Build & Development Guide](docs/development/build-guide.md)
- [Design System (`DESIGN.md`)](DESIGN.md) · [Product Boundaries (`PRODUCT.md`)](PRODUCT.md) · [Changelog](CHANGELOG.md)
- [Upstream Architecture](docs/architecture.md) · [Device Integration](docs/device-integration.md) · [MAML Guide](docs/maml/README.md)

---

## Credits and Licensing

- **Upstream Project**: Derived from [**Mi Theme Studio**](https://github.com/JMJAJ/mi-theme-studio) (`v0.6.9`) by **JMJAJ**. All `.mtz` editing, validation, MAML tooling, Theme Store client, and ADB/`scrcpy` foundations are inherited from upstream.
- **Fork Contributions**: Native `.bak` inspection, file-backed large-backup support, non-destructive draft editing and `.mtsdraft` persistence, batch replacement and cross-theme mixing, Changes workspace, simulated HyperOS previews, Graphite & Amber shell redesign, HyperOS Theme Studio branding, and controlled `.bak` integrity/rights research were developed by **Rafiester**.
- **License**: Distributed under the [**PolyForm Noncommercial License 1.0.0**](LICENSE).
- **Required Notice**: `Copyright (c) 2026 JMJAJ (https://github.com/JMJAJ/mi-theme-studio)`
- **Third-Party Notices**: See [`THIRD_PARTY_NOTICES.md`](THIRD_PARTY_NOTICES.md).

HyperOS Theme Studio is an independent noncommercial project and is not affiliated with, endorsed by, or sponsored by Xiaomi.

---

## Project Status

Active development for HyperOS Theme Studio is **concluded**. The application is **feature-complete** for its verified desktop scope: Xiaomi `.bak` backup inspection, multi-theme browsing, resource extraction, non-destructive visual draft editing, original/effective comparison, interactive simulated previews, lossless unmodified `.bak` reconstruction, and full `.mtz` authoring on Windows x64. Production modified `.bak` export remains permanently disabled due to the confirmed HyperOS 3 Theme Manager rights-validation constraint (`DRM_ERROR_ASSET_NOT_MATCH`).
