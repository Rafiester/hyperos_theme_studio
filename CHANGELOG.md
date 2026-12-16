# Changelog

All notable changes in **HyperOS Theme Studio** (forked from **Mi Theme Studio** `v0.6.9` by **JMJAJ**) are summarized below. The application retains version `0.6.9` for installer upgrade and identifier compatibility (`dev.mitheme.studio`).

## Consolidated Fork Summary (v0.6.9 — HyperOS Theme Studio)

### Added

- **Xiaomi `.bak` Backup Inspection & Extraction**
  - Magic-first detection and bounded parser for uncompressed, unencrypted `MIUI BACKUP` v2 + `ANDROID BACKUP` v5 Theme Manager `.bak` archives.
  - File-backed streaming reader with lazy nested ZIP indexing and bounded LRU caches, verified on authentic `~891 MB` multi-theme backups (42 root themes, 367 components, 55,302 nested resources).
  - Theme Library browser with search, component counts, active theme resource sizes, shared-component detection, and lazy-loaded embedded previews.
  - Selective extraction of individual resources, raw `.mrc` component archives, and theme resource folders.
  - Lossless unmodified `.bak` export (both original-byte copy and full structural TAR reconstruction) with streaming SHA-256 verification and adjacent `descript.xml` preservation.
  - Streaming component integrity verification checking component `.mrm` `size` and SHA-1 against `.mrc` payloads.

- **Non-Destructive Visual Draft Editing & Changes Workspace**
  - Session-local draft transactions for supported PNG, JPEG, XML, and MAML resources inside unique, unshared `.bak` components, with stable source identities and strict protection of original backups and shared components.
  - Persistent `.mtsdraft` project files bound by source backup SHA-256 fingerprint for saving and reopening edits.
  - Preflighted **Batch replacement** (filename matching, resize, crop, recolor, opacity transforms) and **Mix theme resources** (across backup themes or a local `.mtz` reference) with atomic commit/rollback.
  - Dedicated three-pane **Changes** workspace (`Changes Explorer`, `Comparison Canvas`, `Change Inspector`) with synchronized checkerboard image comparison, line-numbered side-by-side/unified XML & MAML diffing, undo/redo, individual/component/theme reset, and individual modified asset export.

- **Asset-Driven Simulated Phone Previews**
  - Unified preview workspace shared by `.bak` and `.mtz` projects covering **Status Bar**, **Control Center**, **Lock Screen**, **Launcher**, **Always-on Display (AOD)**, and **Package Images**.
  - Centered responsive viewport (`Fit`, `100%`, `5%–800%` zoom, `Ctrl+wheel`, drag-to-pan, `Focus` mode) with synchronized **Original / Effective / Compare** views and a contextual simulation inspector.
  - Resource URL reuse across unchanged comparisons, incremental draft metadata updates, scoped font cleanup, and inactive animation suspension.

- **Desktop Application, Branding & Packaging**
  - **Graphite & Amber** design system (Dark, Light, System appearances) with Segoe UI typography, unified BAK/MTZ navigation rail, resizable Explorer/Inspector panels, and **HyperOS Theme Studio** branding ("Stepped Layer Aperture" geometric mark) while preserving upstream credits, `PolyForm Noncommercial 1.0.0`, and `dev.mitheme.studio` compatibility.
  - Unsigned Windows x64 NSIS installer and portable ZIP CI workflow with upstream auto-updater and signing keys safely disabled.

- **Controlled Integrity Research & Isolated Experimental Harness**
  - File-backed single-PNG modified `.bak` writer (`src-tauri/src/package/bak/modified/`) with surgical ZIP layout patching preserving Android `0x0808` Data Descriptor/UTF-8 flags and 100% of unrelated ZIP entries, plus read-only `descript.xml` schema classification and read-only `.mra` ODRL rights-binding inspection.
  - Isolated development-only CLI harness (`bak-experiment`, compiled only with `--features experimental-bak-harness`, excluded from production bundles) and a production-gated **Export Options & Readiness** dialog explaining confirmed HyperOS 3 Theme Manager rights-validation limitations.

### Confirmed Physical Device Findings & Limitations

- Verified on **Xiaomi 15T (HyperOS 3 Global ROM)**: byte-identical unmodified `.bak` reconstruction (`Control A`) restored and applied cleanly; modified `icons` component candidates (`Candidate B` and surgical-ZIP `Candidate C`) restored and listed in Theme Manager, but failed on **Apply** with `DRM_ERROR_ASSET_NOT_MATCH`, `right object has no definition for asset`, `Fail to get theme auth because of exceeding max count of checking`, and `error: check|exceed times` matching Candidate C's modified `icons` SHA-1 prefix (`0bc46766`).
- Production modified `.bak` export remains **disabled**. Original backups are never modified in place, and unmodified `.bak` export excludes draft changes.

### Preserved Upstream Capabilities

- Full `.mtz` / `.zip` theme editing, metadata editor, CodeMirror XML/MAML editor, nine-patch editor, wallpaper crop, sound trim, package validation, byte-preserving `.mtz` export, Theme Store browsing, and ADB/`scrcpy` device workflows inherited from Mi Theme Studio (`v0.6.9`).
