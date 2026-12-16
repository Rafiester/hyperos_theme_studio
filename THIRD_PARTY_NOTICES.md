# Third-Party Notices and Upstream Attribution

## Upstream Project

HyperOS Theme Studio is an independent, noncommercial, source-available desktop project derived from **Mi Theme Studio** (`v0.6.9`) by **JMJAJ**.

- **Upstream Repository**: <https://github.com/JMJAJ/mi-theme-studio>
- **License**: PolyForm Noncommercial License 1.0.0 (<https://polyformproject.org/licenses/noncommercial/1.0.0>, full text in [`LICENSE`](LICENSE))
- **Required Notice**: `Required Notice: Copyright (c) 2026 JMJAJ (https://github.com/JMJAJ/mi-theme-studio)`
- **Fork Developer & Maintainer**: Rafiester (<https://github.com/Rafiester/hyperos_theme_studio>)

This project is not affiliated with, endorsed by, or sponsored by Xiaomi Corporation. Xiaomi, MIUI, HyperOS, and related trademarks belong to their respective owners. No Xiaomi proprietary code, keys, or theme assets are distributed in this repository or its releases.

---

## Bundled Runtime Utilities (Windows Distributions)

Windows installer and portable distributions bundle selected binaries unmodified from the pinned upstream **scrcpy** `v3.3.1` Windows release (`scrcpy-win64-v3.3.1.zip`, SHA-256 `4fcad494772a3ae5de9a133149f8856d2fc429b41795f7cf7c754e0c1bb6fbc0`), fetched and checksum-verified by `scripts/fetch-scrcpy.mjs`.

Every bundled binary retains its own upstream license and copyright:

| Component | Bundled Files | Exact Version | License | Upstream Source & Verification SHA-256 |
| --- | --- | --- | --- | --- |
| **scrcpy** (Genymobile / Romain Vimont) | `scrcpy.exe`, `scrcpy-server`, `icon.png` | `3.3.1` | Apache-2.0 ([`licenses/Apache-2.0.txt`](licenses/Apache-2.0.txt)) | <https://github.com/Genymobile/scrcpy/tree/v3.3.1> (`scrcpy-win64-v3.3.1.zip`: `4fcad494772a3ae5de9a133149f8856d2fc429b41795f7cf7c754e0c1bb6fbc0`) |
| **Android SDK Platform-Tools** (`adb`, Android Open Source Project) | `adb.exe`, `AdbWinApi.dll`, `AdbWinUsbApi.dll` | `r36.0.0` | Apache-2.0 ([`licenses/Apache-2.0.txt`](licenses/Apache-2.0.txt)) | <https://dl.google.com/android/repository/platform-tools_r36.0.0-win.zip> (`24bd8bebbbb58b9870db202b5c6775c4a49992632021c60750d9d8ec8179d5f0`) |
| **FFmpeg** (built by `scrcpy` with LGPL configuration — no `--enable-gpl` / `--enable-nonfree`) | `avcodec-61.dll`, `avformat-61.dll`, `avutil-59.dll`, `swresample-5.dll` | `7.1.1` | LGPL-2.1-or-later ([`licenses/LGPL-2.1.txt`](licenses/LGPL-2.1.txt)) | <https://ffmpeg.org/releases/ffmpeg-7.1.1.tar.xz> (`733984395e0dbbe5c046abda2dc49a5544e7e0e1e2366bba849222ae9e3a03b1`) |
| **dav1d** (statically linked inside `avcodec-61.dll` by `scrcpy`'s FFmpeg build) | inside `avcodec-61.dll` | `1.5.0` | BSD-2-Clause ([`licenses/BSD-2-Clause.txt`](licenses/BSD-2-Clause.txt)) | <https://code.videolan.org/videolan/dav1d/-/archive/1.5.0/dav1d-1.5.0.tar.gz> (`78b15d9954b513ea92d27f39362535ded2243e1b0924fde39f37a31ebed5f76b`) |
| **libusb** | `libusb-1.0.dll` | `1.0.29` | LGPL-2.1-or-later ([`licenses/LGPL-2.1.txt`](licenses/LGPL-2.1.txt)) | <https://github.com/libusb/libusb/archive/refs/tags/v1.0.29.tar.gz> (`7c2dd39c0b2589236e48c93247c986ae272e27570942b4163cb00a060fcf1b74`) |
| **SDL2** | `SDL2.dll` | `2.32.8` | zlib ([`licenses/ZLIB.txt`](licenses/ZLIB.txt)) | <https://github.com/libsdl-org/SDL/archive/refs/tags/release-2.32.8.tar.gz> (`dd35e05644ae527848d02433bec24dd0ea65db59faecf1a0e5d1880c533dac2c`) |

### LGPL-2.1+ Compliance, Dynamic Relinking & Corresponding Source

- **Process & Dynamic-Linking Boundary**: `HyperOS Theme Studio.exe` does **not** statically or dynamically link FFmpeg or libusb. It invokes `scrcpy/scrcpy.exe` and `scrcpy/adb.exe` as separate external processes. `scrcpy.exe` dynamically loads `avcodec-61.dll`, `avformat-61.dll`, `avutil-59.dll`, `swresample-5.dll`, and `libusb-1.0.dll` from the `scrcpy/` directory.
- **User Replacement / Relinking**: Recipients may replace any LGPL-2.1+ DLL inside the `scrcpy/` directory with a compatible custom-built version.
- **License Text**: The full text of the GNU Lesser General Public License v2.1 is bundled alongside the application at [`licenses/LGPL-2.1.txt`](licenses/LGPL-2.1.txt).
- **Corresponding Source Availability**: The complete corresponding source code for the bundled LGPL-2.1+ components (`ffmpeg-7.1.1.tar.xz`, `libusb-1.0.29.tar.gz`, statically linked `dav1d-1.5.0.tar.gz`, and the `scrcpy` `v3.3.1` Windows build scripts) is published directly alongside the Windows release binaries as `HyperOS-Theme-Studio-0.6.9-LGPL-Corresponding-Source.zip` at:
  - <https://github.com/Rafiester/hyperos_theme_studio/releases/tag/v0.6.9>
  - Upstream source tarballs are also independently verifiable via the URLs and SHA-256 digests listed above.

---

## Third-Party Libraries (Rust & Frontend)

### Rust Backend (`src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`)

Direct dependencies (full transitive graph of 542 crates audited against `src-tauri/Cargo.lock`; zero GPL/AGPL crates):

- **Tauri v2** (`tauri`, `tauri-plugin-dialog`, `tauri-plugin-opener`, `tauri-plugin-process`, `tauri-plugin-single-instance`, `tauri-plugin-updater`) — Apache-2.0 OR MIT
- **serde** / **serde_json** — Apache-2.0 OR MIT
- **zip** (`deflate-flate2-zlib-rs`, `deflate64`) — MIT
- **quick-xml** — MIT
- **image** / **png** / **imagesize** — Apache-2.0 OR MIT
- **sha1_smol** — BSD-3-Clause · **sha2** — Apache-2.0 OR MIT
- **ureq** / **regex** / **thiserror** / **percent-encoding** — Apache-2.0 OR MIT
- **windows-sys** / **libc** — Apache-2.0 OR MIT

#### MPL-2.0 Transitive Rust Crates (Unmodified)

The compiled Windows executable includes the following unmodified transitive crates from `crates.io` (pulled by Tauri/system utilities) under the **Mozilla Public License 2.0** ([`licenses/MPL-2.0.txt`](licenses/MPL-2.0.txt)):

- `cssparser` (`0.37.0`, `0.38.0`), `cssparser-macros` (`0.7.1`), `dtoa-short` (`0.3.5`), `option-ext` (`0.2.0`), `selectors` (`0.38.0`, `0.41.0`)

Original unmodified source for each crate is publicly available on <https://crates.io> at the exact versions pinned in `src-tauri/Cargo.lock`.

### Frontend (`package.json`, `package-lock.json`)

All 36 runtime npm dependencies are permissively licensed (29 MIT, 5 Apache-2.0 OR MIT, 1 ISC, 1 SIL OFL-1.1):

- **React** / **React DOM** — MIT ([`licenses/MIT.txt`](licenses/MIT.txt))
- **Zustand** — MIT
- **CodeMirror 6** (`@codemirror/*`, `@lezer/highlight`, `@uiw/react-codemirror`) — MIT
- **Tauri JS Bindings** (`@tauri-apps/api`, `@tauri-apps/plugin-*`) — Apache-2.0 OR MIT
- **Lucide React** (`lucide-react`) — ISC ([`licenses/ISC.txt`](licenses/ISC.txt))
- **DM Sans** (`@fontsource-variable/dm-sans`) — SIL Open Font License 1.1 ([`licenses/OFL-1.1.txt`](licenses/OFL-1.1.txt))
- **html-to-image** — MIT

---

## Bundled Graphics, Fonts & Demonstration Assets

- **Application Icon & Brand Mark** (`assets/icon.svg`, `assets/icon.png`, `assets/icon.ico`, `src-tauri/icons/*`): Original Concept A ("Stepped Layer Aperture") geometric artwork created for HyperOS Theme Studio by Rafiester.
- **Bundled Font**: Variable **DM Sans** (`@fontsource-variable/dm-sans`), licensed under SIL OFL 1.1 (`licenses/OFL-1.1.txt`), alongside system Windows Segoe UI.
- **MTZ Preview Templates** (`preview/en_US_*.jpg`): Inherited unchanged from upstream Mi Theme Studio (`JMJAJ`) under `LICENSE`.
- **Documentation Screenshots** (`docs/screenshots/*.png`): Generated locally from synthetic test fixtures containing no authentic Xiaomi backup files or third-party theme artwork.

---

## License Texts Included in `licenses/`

- [`LICENSE`](LICENSE) — PolyForm Noncommercial License 1.0.0 + upstream `Required Notice:`
- [`licenses/Apache-2.0.txt`](licenses/Apache-2.0.txt) — Apache License 2.0
- [`licenses/LGPL-2.1.txt`](licenses/LGPL-2.1.txt) — GNU Lesser General Public License 2.1
- [`licenses/MPL-2.0.txt`](licenses/MPL-2.0.txt) — Mozilla Public License 2.0
- [`licenses/ZLIB.txt`](licenses/ZLIB.txt) — zlib License
- [`licenses/BSD-2-Clause.txt`](licenses/BSD-2-Clause.txt) — BSD 2-Clause License
- [`licenses/BSD-3-Clause.txt`](licenses/BSD-3-Clause.txt) — BSD 3-Clause License
- [`licenses/MIT.txt`](licenses/MIT.txt) — MIT License
- [`licenses/ISC.txt`](licenses/ISC.txt) — ISC License
- [`licenses/OFL-1.1.txt`](licenses/OFL-1.1.txt) — SIL Open Font License 1.1
