---
name: hyperos-theme-studio-dev
description: Develop and verify HyperOS Theme Studio changes involving BAK or MTZ resources, draft transactions, editor workflows, local sample checks, or Windows packaging.
---

# HyperOS Theme Studio development

Start with the [roadmap](../../../docs/development/roadmap.md) and read the phase brief. Use the current verified source and artifacts as the baseline.

- Tauri v2 uses Rust for archive I/O, validation and project state. Start in `src-tauri/src/package/`, `project/`, `commands.rs` or `protocol.rs`. React, TypeScript, Zustand state and the BAK inspector are under `src/`. See the [integration design](../../../docs/development/bak-integration-design.md).
- MTZ uses the existing ZIP editor. In BAK files, root and component MRM files describe the resource relationships and component MRC files hold the content. Keep the TAR file-backed, index nested ZIPs lazily and resolve edits through root ID, component code and local ID, and original archive and member paths. Read the [format specification](../../../docs/development/bak-format-spec.md) and [scalability report](../../../docs/development/bak-scalability.md) for parser limits and measured behavior.
- Keep transactions non-destructive and memory-bounded. Validate destination compatibility before creating replacements. Reject edits to shared components and keep ambiguous paths, archive traversal, unsafe extraction paths, malformed archives and excessive expansion covered by focused tests. See the [draft guide](../../../docs/development/bak-draft-editing.md).
- Keep authentic inputs, extracted assets, drafts and diagnostic data in ignored directories. Verify exclusions and staged paths before any push. Use compact synthetic cases in CI. Native tests with authentic samples run locally with the verified portable executable.
- Run `npm.cmd run typecheck` followed by `npm.cmd test`. Use `.github/workflows/build-windows.yml` for locked Rust tests and unsigned x64 packaging when native source changes. Reuse caches, group changes and keep the updater-output checks. Reuse verified builds for documentation changes. The [build guide](../../../docs/development/build-guide.md) covers local workflows without installing Rust or Visual Studio Build Tools.
- Keep original BAK export, MTZ workflows and the synthetic modified BAK writer covered. Authentic modified export remains gated by [integrity research](../../../docs/development/bak-integrity-research.md) and [manual restore verification](../../../docs/development/bak-integration-design.md#manual-restore-check).
- Record the verified source commit, CI and artifact links, coverage, local measurements and any remaining gates in the appropriate development docs. Stop at the requested phase.
