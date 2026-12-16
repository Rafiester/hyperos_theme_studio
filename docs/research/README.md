# Research Documentation Index

This index links the technical format research, scalability benchmarks, integrity experiments, and physical device validation findings recorded during the development of HyperOS Theme Studio.

## Xiaomi `.bak` Backup Research

- **[BAK Format Specification](../development/bak-format-spec.md)** — Verified `MIUI BACKUP` v2 + `ANDROID BACKUP` v5 envelope, USTAR/PAX TAR structure, `.mrm`/`.mrc`/preview layout, and parser bounds.
- **[BAK Integrity Research & Physical Device Findings](../development/bak-integrity-research.md)** — Controlled multi-sample comparisons (Samples A, D, E, F, G), companion `descript.xml` byte arithmetic, `.mra` ODRL rights binding, surgical ZIP reconstruction, no-op diagnostics, and confirmed Xiaomi 15T HyperOS 3 device validation results (`DRM_ERROR_ASSET_NOT_MATCH`).
- **[Large Backup Scalability & Benchmarks](../development/bak-scalability.md)** — Measurements on the `891 MB` / 42-theme / 367-component / 55,302-resource authentic backup, file-backed streaming architecture, and memory profiles.
- **[BAK Integration Design & Preview Lifecycle](../development/bak-integration-design.md)** — File-backed archive integration, preview resolver coverage, resource URL reuse, and manual restore checks.
- **[BAK Draft Editing Architecture](../development/bak-draft-editing.md)** — Non-destructive draft transactions, stable resource identities, `.mtsdraft` persistence, batch replacement, and cross-theme resource mixing.

## Upstream & Platform Notes

- **[Architecture](../architecture.md)** — Overall Tauri v2, Rust, and React/Zustand design.
- **[Device Integration](../device-integration.md)** — ADB operations, Theme Manager cache layout, `DrmManager.isLegal` / `.mra` rights checks, and bundled `scrcpy` notes.
- **[Reverse Engineering Notes](../reverse-engineering.md)** — Xiaomi theme package format notes.
- **[Online Catalog](../online-catalog.md)** — Theme Store client endpoints and free-download verification.
- **[MAML Documentation](../maml/README.md)** — Supported lock screen and widget MAML syntax, formulas, and limitations.
