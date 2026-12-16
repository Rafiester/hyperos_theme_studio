# HyperOS Theme Studio — Completed Development Record

**Baseline**: Derived from [Mi Theme Studio](https://github.com/JMJAJ/mi-theme-studio) (`v0.6.9`, PolyForm Noncommercial License 1.0.0) by **JMJAJ**.  
**Fork Maintainer**: Rafiester  
**Project Status**: Active development concluded; feature-complete for verified Windows x64 desktop inspection, extraction, preview, and draft-editing workflows.

---

## Capability Status Summary

### Completed (Production Application)

- **Unsigned Windows CI & Baseline Packaging**
  - Disabled upstream auto-updater endpoints, plugin registration, and signing-key dependencies safely.
  - Established locked Rust + frontend Windows CI producing unsigned `HyperOS Theme Studio_0.6.9_x64-setup.exe` and `HyperOS Theme Studio_0.6.9_x64-portable.zip` artifacts with zero updater payloads.
- **File-Backed Xiaomi `.bak` Inspection & Extraction**
  - Magic-first detection and bounded parser for uncompressed, unencrypted `MIUI BACKUP` v2 + `ANDROID BACKUP` v5 Theme Manager backups (`docs/development/bak-format-spec.md`).
  - Retained read-only file handle with lazy nested ZIP indexing and bounded LRU caches (`16 MiB` ZIP directory + `16 MiB` decoded), verified on authentic `891 MB` (42 themes, 367 components, 55,302 nested files) and `939 MB` (44 themes) backups (`docs/development/bak-scalability.md`).
  - Theme Library with search, component counts, active theme sizes, shared-component detection, lazy embedded previews, selective resource/component/theme extraction, and streaming component SHA-1 verification.
  - Lossless unmodified `.bak` export (original-byte copy and full structural TAR reconstruction) with streaming SHA-256 verification and adjacent `descript.xml` preservation.
- **Non-Destructive Visual Draft Editing & Changes Workspace**
  - Session-local draft transactions for supported PNG, JPEG, XML, and MAML resources inside unique, unshared `.bak` components with stable source identities (`docs/development/bak-draft-editing.md`).
  - Persistent `.mtsdraft` project files bound by source `.bak` SHA-256 fingerprint, undo/redo history, individual/component/theme reset, and individual modified asset export.
  - Preflighted Batch Replacement (filename matching, resize, crop, recolor, opacity) and Cross-Theme Resource Mixing with atomic commit/rollback.
  - Three-pane Changes workspace (`Changes Explorer`, `Comparison Canvas`, `Change Inspector`) with checkerboard image comparisons and line-numbered side-by-side/unified XML & MAML diffs.
- **Asset-Driven Simulated Previews & Desktop UX**
  - Unified preview workspace shared by `.bak` and `.mtz` projects: Status Bar, Control Center, Lock Screen, Launcher, Always-on Display (AOD), and Package Images (`docs/development/bak-integration-design.md`).
  - Centered responsive viewport (`Fit`, `100%`, `5%–800%` zoom, pan, Focus mode), synchronized Original/Effective/Compare views, contextual Simulation inspector, resource URL reuse (`0` extra requests on unchanged compare), incremental draft metadata deltas (`3.23 MB → 884 B`), scoped font cleanup, and inactive animation suspension.
  - Graphite & Amber design system (Dark, Light, System), Segoe UI typography, unified navigation, resizable Explorer/Inspector panels, and HyperOS Theme Studio branding ("Stepped Layer Aperture" mark) preserving `dev.mitheme.studio` compatibility and upstream notices (`DESIGN.md`, `PRODUCT.md`).
- **Inherited `.mtz` Authoring & Device Workflows**
  - Preserved full upstream `.mtz` editing, validation, nine-patch editor, CodeMirror XML/MAML editor, byte-preserving export, Theme Store client, and ADB/`scrcpy` tools.

### Experimental (Isolated From Production Builds)

- **File-Backed Surgical Single-PNG Modified `.bak` Writer (`src-tauri/src/package/bak/modified/`)**
  - Streaming file-backed single-PNG replacement with explicit source SHA-256 checks, surgical ZIP layout patching preserving Android `0x0808` Data Descriptor/UTF-8 flags and `100%` of unrelated ZIP entries, surgical component `.mrm` `size`/`hash` span updates, atomic staging/cancellation cleanup, and independent record-by-record verification.
  - Read-only `descript.xml` schema classification (`src-tauri/src/package/bak/descriptor.rs`) and read-only `.mra` ODRL rights-binding inspector (`src-tauri/src/package/bak/rights.rs`).
  - Isolated development-only CLI harness (`src-tauri/src/bin/bak-experiment.rs`, compiled only under `--features experimental-bak-harness`, excluded from production installer and portable ZIP) including `diagnostic-noop-zip` and `inspect-rights`.

### Limited by Device Authorization

- **Production Modified `.bak` Export (Permanently Disabled)**
  - Controlled physical device testing on **Xiaomi 15T (HyperOS 3 Global ROM)** confirmed that while unmodified byte-identical reconstruction (`Control A`) restored and applied cleanly, modifying the `icons` component (`Candidate B` and surgical-ZIP `Candidate C`) restored into Theme Manager but failed on **Apply** with:
    - `DRM_ERROR_ASSET_NOT_MATCH`
    - `right object has no definition for asset`
    - `Fail to get theme auth because of exceeding max count of checking`
    - `error: check|exceed times` (matching Candidate C's modified `icons` SHA-1 prefix `0bc46766`).
  - Production `bak_export_modified` unconditionally rejects with `bak_modified_export_disabled`, and **Export Options & Readiness** communicates this limitation accurately. Rights records (`.mra`) and entitlement checks are preserved and never bypassed (`docs/development/bak-integrity-research.md`).

### Deferred

- Cross-format `.bak` → `.mtz` export workflow.
- Optional device geometry presets for simulated previews.
- Expanded `.mrc` regional component mapping beyond observed HyperOS 3 codes.
- Self-hosted signed auto-updater infrastructure and `.bak` Windows file associations.
- Device-side testing of modified license-free component categories (`wallpaper`, `lockscreen`, `audioeffect`, `ringtone`, `alarm`, `notification`, `bootaudio`).

### Unverified

- Physical device behavior on firmware builds, regions, or HyperOS versions other than the tested Xiaomi 15T HyperOS 3 Global ROM (`OS3.0.301.0` / `OS3.0.303.0`).
- macOS and Linux builds (Windows x64 is the only built and tested target).
- Manual OS-level Windows DPI scaling (`125%` / `150%` / `200%`), screen-reader traversal, and NSIS legacy-upgrade installation on an end-user machine.

---

## Development History Summary

| Milestone | Scope | Key Documentation |
| --- | --- | --- |
| **Phase 0 – 0.3** | Architecture audit, unsigned Windows CI, upstream updater removal, browser preview harness | [source-audit.md](source-audit.md) · [build-guide.md](build-guide.md) |
| **Phase 1** | Authentic `.bak` format verification, magic-first detection, read-only inspector & extraction | [bak-format-spec.md](bak-format-spec.md) |
| **Phase 2.0 – 2.3** | Lossless unmodified `.bak` reconstruction, integrity research, 891 MB / 42-theme file-backed engine | [bak-scalability.md](bak-scalability.md) |
| **Phase 3.0 – 3.1** | Non-destructive BAK visual drafts, `.mtsdraft` persistence, batch replacement, resource mixing | [bak-draft-editing.md](bak-draft-editing.md) |
| **Phase 4.0 – 4.3** | Asset-driven Status Bar, Control Center, Lock Screen, Launcher, AOD previews & lifecycle optimization | [bak-integration-design.md](bak-integration-design.md) |
| **Phase 5.0 – 5.2** | Graphite & Amber design system, Theme Library, Changes workspace, HyperOS Theme Studio branding, packaged validation | [../../DESIGN.md](../../DESIGN.md) · [../../PRODUCT.md](../../PRODUCT.md) |
| **Phase 3.2.1 – 3.2.3** | Multi-sample controlled integrity research (A/D/E/F/G), file-backed surgical ZIP writer, `.mra` rights inspection, physical Xiaomi 15T device validation | [bak-integrity-research.md](bak-integrity-research.md) |

---

## Preserved Project Constraints

- **No DRM/licensing circumvention**: `.mra` rights records and Xiaomi entitlement checks remain intact and respected.
- **No private data in repository**: Authentic backups, extracted theme resources, device logs, and test outputs remain local and gitignored.
- **No unsupported compatibility claims**: Verified observations are explicitly separated from unverified platforms or firmware builds.
- **Upstream preservation**: Original Mi Theme Studio `.mtz` functionality, `PolyForm Noncommercial License 1.0.0`, and `Required Notice: Copyright (c) 2026 JMJAJ` remain intact.
