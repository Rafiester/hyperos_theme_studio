# Third-Party Notices and Upstream Attribution

## Upstream Project

HyperOS Theme Studio is an independent noncommercial fork derived from **Mi Theme Studio** (`v0.6.9`) by **JMJAJ**.

- **Upstream Repository**: <https://github.com/JMJAJ/mi-theme-studio>
- **License**: PolyForm Noncommercial License 1.0.0 (see [`LICENSE`](LICENSE))
- **Required Notice**: `Copyright (c) 2026 JMJAJ (https://github.com/JMJAJ/mi-theme-studio)`
- **Fork Developer & Maintainer**: Rafiester

HyperOS Theme Studio is an independent project and is not affiliated with, endorsed by, or sponsored by Xiaomi. No Xiaomi proprietary code, keys, or theme assets are distributed in this repository.

---

## Bundled Runtime Utilities

Windows distributions bundle the pinned upstream `scrcpy` release fetched and SHA-256 verified by `scripts/fetch-scrcpy.mjs`:

| Component | Version / Source | License |
| --- | --- | --- |
| **scrcpy** (Genymobile) | `3.3.1` (<https://github.com/Genymobile/scrcpy>) | Apache-2.0 |
| **Android Debug Bridge (`adb`)** | Bundled with `scrcpy` | Apache-2.0 |
| **FFmpeg** | Bundled with `scrcpy` | LGPL-2.1+ |
| **libusb** | Bundled with `scrcpy` | LGPL-2.1+ |
| **SDL2** | Bundled with `scrcpy` | zlib |

Full notices for bundled runtime utilities are included inside the `scrcpy/` directory alongside the distributed Windows executable.

---

## Core Open-Source Libraries

### Rust Backend (`src-tauri/Cargo.toml`)

- **Tauri v2** (`tauri`, `tauri-plugin-dialog`, `tauri-plugin-opener`, `tauri-plugin-process`, `tauri-plugin-single-instance`) — Apache-2.0 / MIT
- **serde** / **serde_json** — Apache-2.0 / MIT
- **zip** (`deflate-flate2-zlib-rs`, `deflate64`) — MIT
- **quick-xml** — MIT
- **image** / **png** / **imagesize** — Apache-2.0 / MIT
- **sha1_smol** / **sha2** — BSD-3-Clause / Apache-2.0 / MIT
- **ureq** / **regex** / **thiserror** / **percent-encoding** — Apache-2.0 / MIT
- **windows-sys** / **libc** — Apache-2.0 / MIT

### Frontend (`package.json`)

- **React** / **React DOM** — MIT
- **TypeScript** — Apache-2.0
- **Vite** — MIT
- **Zustand** — MIT
- **CodeMirror 6** (`@codemirror/*`, `@uiw/react-codemirror`) — MIT
- **Lucide React** (`lucide-react`) — ISC
- **DM Sans** (`@fontsource-variable/dm-sans`) — SIL Open Font License 1.1
- **html-to-image** — MIT
- **Vitest** — MIT
