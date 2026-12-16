# Phase 2.2 large backup validation

Two distinct captures were available locally. Sample A is the original Xiaomi 15T capture on HyperOS `OS3.0.301.0.WOEIDXM` with Theme Manager `3000506`. Sample D is the larger multi-theme capture. The repeat and controlled component-change captures were absent. The ignored `.cache/phase22-analysis-final.json` records the local SHA-256 digests and detailed counts.

| Inventory | Sample A | Sample D |
| --- | ---: | ---: |
| BAK bytes | 18,352,204 | 891,241,035 |
| Companion XML bytes | 1,190 | 1,220 |
| TAR payload offset | 76 | 75 |
| Physical TAR records | 251 | 3,704 |
| Regular files / directories / local PAX records | 165 / 85 / 1 | 3,086 / 605 / 13 |
| Root MRMs / empty root MRCs | 1 / 1 | 42 / 42 |
| Component MRMs / MRCs | 15 / 15 | 367 / 367 |
| ZIP components | 13 | 320 |
| Raw image components | 2 JPEG | 37 JPEG, 3 PNG |
| Other nonempty components | 0 | 5 fonts, 2 with a JSON signature |
| Nested ZIP files, counting each component once | 1,066 | 55,302 |
| Nested ZIP files in referenced components | 1,066 | 55,242 |
| Original images associated with root themes | 13 | 359 |
| Additional images in the theme preview subtree | 0 | 19 |
| Root-to-component references / distinct targets | 15 / 15 | 381 / 366 |
| Component identities shared across roots | 0 | 1 |
| Missing reference targets / duplicate compound identities | 0 / 0 | 0 / 0 |
| Component pairs matching both SHA-1 and size | 15 / 15 | 367 / 367 |

Both use the MIUI v2 and Android v5 envelope, without compression or encryption. TAR headers checked out as USTAR with local PAX records and a two-block zero terminator. The largest TAR payload in D was 66,511,673 bytes, within the existing 64 MiB per-entry cap. The counts above cover MRM and MRC files keyed by the supported storage paths. A had one additional off-pattern record with an MRM or MRC suffix inside the theme data subtree.

## Resource relationships and inspector compatibility

- Each root lists component identities as `(resourceCode, localId)`. The MRM `localId` agreed with its filename in both samples. `resourceCode` came from the storage directory and root reference. D's roots had 1–62 references each, and 20 roots had no nested ZIP files. There were no repeated references within a root. A standalone global-launcher component had both files and valid integrity metadata. The current inspector only projects components reached from a root.
- Sixteen roots referenced one font MRC. Its MRM back-linked to one of those roots. All distinct referenced components had at least one matching parent backlink. Forward references therefore supply the ownership count. The native graph shares one component object per identity. The inspector currently has no shared-component indicator. See [integrity research](bak-integrity-research.md#phase-22-multi-theme-evidence).
- The aliases remain `statusbar` → `com.android.systemui`, `launcher` → `com.miui.home`, and `lockstyle` → `lockscreen`. The last mapping collides with the literal `lockscreen` code in 20 roots in D and in A. The parser assigns a numeric suffix to the later alias and keeps both source IDs and paths. D had 30 component codes with distinct payloads under different IDs and 35 nonempty content-hash groups shared by distinct identities. ZIP-relative names also recur across component archives. Keep projected paths scoped to the active theme and keep source identity for comparisons and original-component extraction.
- Of D's 378 images under `preview/theme/`, 359 matched a root by directory ID. The remaining 19 images were in five directory groups, four matching component IDs. The current inspector selects previews by root ID. Two roots had no matching previews. Forty-four preview-relative paths recurred across roots.
- Within the size limit, the existing native inspector provides theme selection, component filtering, original previews and extraction scoped to the active theme. In a small synthetic two-theme archive, the Phase 2.1 executable recognized two separate roots, three components and one preview for each root. Switching themes kept the shared component's source identity, selected the correct preview and status bar asset at reused virtual paths, and excluded first-theme files from second-theme extraction. The test exercised all three aliases and the `lockscreen` collision. Sample D cannot reach those UI paths in that executable.

## Measurements and limits

The Phase 2.1 Windows executable returned `limit` before allocating a complete input buffer for D. Two command-line attempts took about 0.10 and 2.03 seconds including process startup. The Phase 2.2 measurements below came from a local Node analysis using bounded TAR reads, streamed SHA-1 for each MRC, and ZIP central directories. It decompressed just one selected PNG and checked its CRC. Representative measurements are from the Windows workstation with filesystem cache effects and concurrent local work.

| Operation on D | Observed time |
| --- | ---: |
| Envelope detection | 0.1–0.3 ms |
| TAR indexing | 104–286 ms |
| Component and preview discovery and graph construction | 21–28 ms |
| Component SHA-1 scan | 0.51–1.13 s |
| Nested ZIP indexing | 0.25–0.30 s |
| Whole BAK SHA-256 | 0.58–1.86 s |
| Selected 10,204-byte PNG extraction and CRC check | 0.1–0.3 ms |

The Node process peaked at roughly 125–131 MiB working set while analyzing A and D sequentially and retaining their indexes for comparison. Analysis used no temporary archive or extracted asset files. ZIP central directories declared 502,621,294 expanded bytes across all 320 modules. The 319 referenced ZIPs alone exceeded the Phase 2.1 reader's combined 25,000-entry budget. That reader also counted the input bytes toward its 256 MiB decoded-byte budget, eagerly expanded every referenced ZIP, and copied the original input into its retained backup buffer after parsing. D's largest theme has 10,148 nested files. In the small synthetic fixture, the switched theme was visible by the first 200 ms polling interval and selective extraction including IPC took 6.7 ms.

Phase 2.2 used the bounded local analysis to validate D and left the distributed parser's limits in place. It established that offset-based inspection is feasible on this capture and gave Phase 2.3 a baseline for native validation.

## Lossless reconstruction

The Phase 2.1 portable executable reconstructed A and its adjacent XML. It reported exact byte equality in 48 ms after parsing. The full command took 207 ms in the measured run and peaked near 74 MiB working set. Independent streaming SHA-256 checks matched both sources. The native diagnostic reopened the reconstruction with 15 verified components and 13 previews.

With 82.4 GB free before testing, the local verifier reconstructed D into a fresh ignored directory. It emitted the envelope, all 3,704 original headers, payloads and padding ranges in physical order, and the original terminator. The complete BAK and companion matched their source SHA-256 digests and lengths. This verifies byte preservation for the theme and opaque application records. The run wrote and synchronized 891,242,255 bytes of temporary output in 5.49 seconds and independently read them back for verification in 0.60 seconds. Peak working set was approximately 50 MiB. The temporary D output was removed after verification. The Phase 2.1 portable executable could not enter native D reconstruction because of its input limit.

## Regression and repository checks

The portable app reopened A, rendered original previews, ZIP PNGs, raw JPEGs and read-only XML, and extracted selected assets and components. Write, save and recovery commands stayed gated. The synthetic native MTZ import, replacement, undo and redo, export and reopen check passed with the expected replacement bytes. Local TypeScript and all 155 frontend tests passed. The existing Windows Rust result for the unchanged source is 130 passed, 0 failed and 22 ignored. No additional dependencies or Windows builds were needed. [Verified Phase 2.1 Windows run](https://github.com/Rafiester/hyperos_theme_studio/actions/runs/49286929439)

The original backups and companions stayed read-only throughout analysis and reconstruction. The configured origin was verified as private. The sample directory and local analysis outputs are Git-ignored, and reachable Git history contains no authentic BAK, companion or files from the private sample directory. Every authentic input and output stayed local. Device restore remains pending. [Manual restore procedure](bak-integration-design.md#manual-restore-check)

## Phase 2.3 native verification

The Windows portable build from `2632004` opened D both in the desktop inspector and through `--inspect-bak`. The diagnostic found 42 roots, 381 references, 55,242 nested files reached from roots, 359 original previews and 3,704 physical TAR records. It verified SHA-1 and size for all 367 component pairs, including the standalone pair. Phase 2.2's count of 55,302 includes that standalone ZIP. The desktop test switched to the 10,148-resource theme, confirmed the `lockscreen` and `lockscreen-2` projections, opened a component, previewed a nested PNG, and extracted both that asset and its original MRC. It also showed the font shared by 16 themes, extracted only the selected theme's files, and rejected a stale resource URL. Sample A verified all 15 component pairs and reopened after reconstruction. The native UI exercised original previews, ZIP PNG, raw JPEG inspection, XML, nine-patch and MAML. The native synthetic MTZ replacement, undo, redo, export and reopen preserved the replacement bytes.

| Operation | Sample A | Sample D |
| --- | ---: | ---: |
| Diagnostic envelope, TAR, graph | <1 / 9 / 2 ms | 1 / 287 / 64 ms |
| Diagnostic component SHA-1 and size pass | 36 ms | 2,906 ms |
| Diagnostic ZIP projections for all roots | 12 ms | 651 ms |
| Full diagnostic wall time / peak native working set | 129 ms / 8.6 MiB | 4.30 s / 45 MiB |
| Desktop launch to visible theme list / first preview | 0.84 / 1.02 s | 1.14 / 1.15 s |
| Switch to 10,148-resource theme | — | 0.86–1.03 s |
| Component view / selected PNG preview / extraction | 8 / 130 / 3 ms | 6 / 124 / 4 ms |
| Desktop native peak / sampled total process tree | 35 / 625 MiB | 73 / 722 MiB |
| Structural export and verification / native peak | 50 ms / 7.4 MiB | 4.80 s / 11.4 MiB |
| Original-byte export and verification | 39 ms | 5.79 s |

These are workstation observations. Launch and UI timings include polling and WebView startup. Reported export times exclude opening the source. The D desktop sample included roughly 675 MiB sampled WebView working set, reported separately from Rust. The remaining UI cost is projection and transfer of one active theme's complete metadata list and rendering the expanded branches. Nested asset bytes load only when requested. The harness's temporary WebView profile and selected output used about 25–26 MB for D. Each D export staged about 891 MB on disk, verified it, then removed the test copy. A and D BAK and companion SHA-256 matched in both export modes, and the original hashes still matched the Phase 2.2 inventory.

The native reader bounds the source at 2 GiB and keeps payload offsets in the index. It uses a weighted 16 MiB ZIP index cache with at most 128 modules, a 16 MiB decoded-resource cache with at most 64 entries, and per-theme entry and size budgets. Local native checks also exercised malformed TAR lengths, PAX overflow, oversized MRM metadata, Windows device names, TAR and ZIP traversal, excessive ZIP path depth, and an embedded ZIP treated as an opaque asset. The Windows regressions cover bounded reading, source protection, lazy CRC verification, shared identities, and streamed export with cancellation and cleanup. The existing ignored private BAK test is covered locally through its production diagnostic path. Device, live store, real MTZ fixture and capture tests that require opt-in inputs stayed ignored in CI.

Windows tests passed with 136 Rust tests and 155 frontend tests. The run produced the unsigned 13,341,986-byte portable ZIP and 10,212,861-byte NSIS installer, and passed the updater-output check. `sha2`, `windows-sys` and `libc` became direct dependencies for SHA-256 and disk-space checks, using their existing locked versions. No new package version or runtime was added. [Windows CI](https://github.com/Rafiester/hyperos_theme_studio/actions/runs/49343375887) · [Windows installation and portable bundle](https://github.com/Rafiester/hyperos_theme_studio/actions/runs/49343375887/artifacts/16788835699)

## Phase 3.0 draft memory

The native overlay uses the Phase 2.3 ZIP index and decoded resource caches. Only replacements and transaction references are retained by the editor. The 32 MiB draft budget and 64 MiB history budget are independent of the archive's size. Individual image and XML reads have smaller editing limits. Theme switching retains draft state by source identity and applies it only to the matching theme projection. [Draft editing behavior](bak-draft-editing.md)

| Measured native desktop operation | Sample A | Sample D |
| --- | ---: | ---: |
| Launch to theme list | 726 ms | 954 ms |
| Switch to the 10,148-resource theme | — | 583 ms |
| Validate and apply a PNG draft | 33 ms | 208–251 ms |
| Apply XML from the editor and observe the resulting snapshot | 90 ms | 582 ms |
| Structural reconstruction and native verification with an active draft | 48 ms | 1.94 s |
| Peak native working set during the edit and export checks | 38 MiB | 77 MiB |

These workstation observations include warm filesystem cache effects. Edit timing includes updating the selected theme snapshot, and the XML timing includes browser automation polling. Working set covers the native process and excludes the WebView process tree. The active D projection still includes metadata for the full selected theme. Each reconstruction stages a single output on disk, approximately 891 MB for D. The verified temporary reconstructions and exported test assets were removed.

## Phase 3.1 workload

Saving and opening a draft stream the source fingerprint and store source references plus replacement bytes. Batch preflight visits only selected resources and shares the 32 MiB storage budget with applied edits. Apply uses one bounded history entry. Mixer catalog searches page source metadata without decoding unselected files. [Draft format and transaction limits](bak-draft-editing.md#persistent-draft-projects-and-advanced-tools)

| Measured Windows portable operation | Sample A | Sample D |
| --- | ---: | ---: |
| Open to theme list | 889 ms | 1.20 s |
| Switch to 10,148-resource theme | — | 573 ms |
| Two-image preflight | 6 ms | 5 ms |
| Apply the batch and return the updated snapshot | 30 ms | 242 ms |
| Save the draft and fingerprint the source | 47 ms | 1.20 s |
| Reopen and validate the draft | 62 ms | 944 ms |
| Draft file size | 1,261 bytes | 337,807 bytes |
| Unmodified reconstruction and native verification | 42 ms | 4.55 s |
| Native editing, persistence and export working set, peak | 37 MiB | 83 MiB |

The separate Sample A visual wallpaper crop run peaked at 98 MiB native working set. The native memory figures exclude WebView. Timings are observations on the verification workstation with warm filesystem reads. The largest theme still sends an active-theme snapshot after applying changes. All local verification drafts, exported assets and reconstructed files were removed after checking their results.
