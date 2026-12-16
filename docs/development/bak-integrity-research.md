# BAK integrity research

## Evidence and sample limits

The local Xiaomi 15T capture was the only distinct authentic backup available for Phase 2.1. The original, downloaded copy and Phase 2.0 exports had identical SHA-256 digests. Copies of one capture provide preservation evidence. The inventory did not contain a device-generated repeat, a capture after a controlled component change, or an authentic multi-theme backup.

| Field or relationship | Observed evidence | Conclusion for Phase 2.1 |
| --- | --- | --- |
| Component MRM `hash` and `size` | All 15 referenced component records matched the SHA-1 and byte length of their original MRC payloads, including the two raw JPEGs. | Update these two fields only in synthetic mutations that first verify both values against the original ZIP-based MRC. |
| Root MRM `hash` | The field contains 40 hexadecimal characters. It matched none of the SHA-1 candidates tested on this capture. | Its input, algorithm and canonicalization remain unresolved. |
| Root MRM `size` | It differs from the empty root MRC's length, every individual component length, and the sum of referenced MRC lengths. | There is insufficient evidence to derive the field from current MRC byte counts. |
| Root references and component parent references | Root `subResources` identifies components by `resourceCode` and `localId`. All 15 components link back to the root through `parentResources`. The observed reference objects include path hints and `extraMeta`. They contain no explicit hash, size, digest or checksum key. | Preserve identities, references and path hints exactly. Other aggregate or cross-resource checks remain possible. |
| External `descript.xml` `pkgSize` | It differs from the actual BAK length, the declared root size and the sum of MRC lengths. | Preserve its bytes in unmodified exports. Its measurement and update rules remain unknown. |

The root hash comparisons covered the empty root MRC, concatenated component MRCs in reference order, concatenated component MRMs, combined component MRMs and MRCs, the original root MRM, a JSON re-encoding of `subResources`, the full TAR payload, and the full backup. A digest over a different ordering or canonical representation remains a hypothesis. These counterexamples establish no replacement algorithm.

## Phase 2.2 multi-theme evidence

The second authentic capture contains 42 root MRMs and 367 component MRM/MRC pairs. All 367 component size fields match their MRC byte lengths, and all 367 SHA-1 fields match their respective MRC payloads. This includes ZIP, JPEG, PNG, fonts, and two payloads identified by a JSON signature. The integrity check also passed for the standalone pair outside the root graph. See the [large backup inventory and measurements](bak-scalability.md).

| Field or relationship | Observed in Sample D |
| --- | --- |
| Root MRM `hash` | All 42 contain 40 hexadecimal characters. None matches the corresponding empty root MRC or any individual referenced MRC. Sixteen roots have the same hash, declared size, `onlineId`, `version` and set of component references. The shared reference in that group is one font component. Its MRC SHA-1 differs from the root hash. |
| Root MRM `size` | All 42 differ from their own MRC length, every individual referenced MRC length, and the sum of referenced MRC lengths. Thirty-seven exceed their reference sum and five are smaller. |
| Root `subResources` and component backlinks | All 381 references resolve to metadata and content. The reference objects use the same top-level fields as A and have no explicit hash, size, digest or checksum key. One component serves 16 roots and back-links to one of them. Use forward references when checking whether a component is shared. |
| External `descript.xml` `pkgSize` | In both captures the field differs from the BAK length, the sum of root `size` fields and the sum of MRC byte lengths. The descriptors have the same observed element-name set except for an additional device-related element in D. Preserve the entire companion in byte-identical exports. |

No root matched the original theme by root ID or English title. Seven nonempty MRCs from A had matches in D, giving 12 equal-content pairs. Each pair shared its recorded SHA-1 and size. Local IDs, `assemblyId`, `productId`, titles and parent references differed in all 12 pairs. `version` and `updatedTime` were equal in those comparisons. That distinction supports treating component integrity values, local identities and catalog or package metadata as independent data. It gives no calibration of how the root changes when a resolved component is replaced.

The repeated root hash group is consistent with metadata carried from a downloaded package or catalog record, including a package that contains more than the installed component bytes. A separately generated manifest remains possible. Neither capture identifies the hash input or what the root size measures. TAR chronology and the descriptor envelope provide capture context. `subResources` provides selection and relationship evidence. The MRC comparisons establish component binary integrity. The descriptor also carries device fields that are outside the resource graph. Preserve those fields and all opaque application data.

## Smallest controlled follow-up

Use the existing A only if it still represents the current Theme Manager state on the original Xiaomi 15T. Otherwise, make a fresh baseline. Make one repeat capture without changing themes and one capture after Xiaomi Themes changes an actual component payload. Keep the backup options and device software constant. Record the observations locally and compare identity and MRC SHA-1 first. A selection change that points to already-present bytes can test how references change. A same-identity payload change is needed to distinguish a root update from installing a different catalog item. If the Xiaomi UI cannot produce that change, the original downloaded package for the same root, if lawfully available locally, can test the package-hash and size hypothesis.

## Phase 3.2.1 — Controlled Authentic BAK Integrity Research

### 1. Verified sample inventory

All five authentic local datasets under the ignored `samples/private/hyperos/` directory were verified read-only via streaming file-backed analysis (`.cache/phase321/analyze.cjs` and `.cache/phase321/micro-check.cjs`). All five share the same `MIUI BACKUP` v2 (`field1=-1`, `field2=0`) + `ANDROID BACKUP` v5 (`compression=0`, `encryption=none`) envelope, `0` TAR header checksum errors, and a `1,024`-byte trailing TAR EOF zero block.

| Sample | Role | `.bak` bytes | TAR offset | Root MRMs | Comp MRMs | MRCs | Rights (`.mra`) | Logical TAR (PAX) | Component size & SHA-1 | Companion `descript.xml` |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- | --- |
| A | Existing single theme (`Alone-7`) | 18,352,204 | 76 | 1 | 15 | 16 | 1 | 250 (1) | 15/15 match | Present (`1,190 B`, `OS3.0.301.0`) |
| D | Existing multi-theme baseline | 891,241,035 | 75 | 42 | 367 | 409 | 404 | 3,691 (13) | 367/367 match | Present (`1,220 B`, `OS3.0.303.0`) |
| E | Controlled repeat backup (pre-import) | 891,242,571 | 75 | 42 | 367 | 409 | 404 | 3,691 (13) | 367/367 match | Present (`1,220 B`, `OS3.0.303.0`) |
| F | Controlled post-restore backup | 938,626,635 | 75 | **44** | 382 | 426 | 419 | 3,764 (13) | 382/382 match | Present (`1,220 B`, `OS3.0.303.0`) |
| G | External `超级玻璃组件.bak` (Superglass) | 69,617,739 | 75 | **2** | 16 | 18 | 17 | 272 (0) | 16/16 match | None supplied |

> [!NOTE]
> **Inventory correction**: Sample F contains **44** root themes (not 43) because external Sample G actually contains **2** root themes: `超级玻璃组件` (`679f30bc-a917-41e2-b661-67bbccdccf6a`, 15 components) and `Mi Lanting Pro` (`a72c1ce0-876e-42a9-9320-4d4784a020ca`, 1 font component `fonts/b004d74e-5c49-430c-bb6a-18ed5d2d33e4`). Restoring G added both roots to E's 42 roots (`42 + 2 = 44`).

### 2. Controlled comparison results

#### D vs E — Repeat backup (unchanged themes)

- **Theme data is 100% byte-identical**: `0` added/removed/changed root MRMs, `0` changed component MRMs, `0` changed MRCs, `0` changed `.mra` rights files, `0` TAR ordering differences among common paths, and `0` byte delta across the entire `ef/` tree (`784,622,199 B` in both).
- **Natural backup churn (`+1,536 B` total file delta)**: Confined exclusively to non-theme application runtime state — 6 added and 6 removed paths (WebView `blob_storage` UUID directory and Crashlytics `open-sessions/` session rotation), plus 10 size-changed files (WebView LevelDB/proto logs, `variations_seed*`, `last-exit-info`, and GMS `appid.xml`) and mtime updates on Firebase/SQLite/SharedPreferences files.
- **Companion `descript.xml`**: Only 6 tags changed (`date`, `storageLeft`, `pkgSize`, `bakFileSize`, `completedSize`, `transingTotalSize`).

#### E vs F — Theme addition after restoring G

- **Added theme records**: Exactly 2 new root MRMs (`超级玻璃组件` + `Mi Lanting Pro`), `+15` new component MRMs (Superglass's 15 components), `+17` new MRCs (15 component MRCs + 2 empty 0-byte root MRCs), and `+15` new `.mra` rights files.
- **Existing 42 themes remain intact**: `0` removed roots, `0` changed existing root MRMs, `0` changed MRCs.
- **Shared-component overwrite evidence**: Only `1` pre-existing component MRM changed (`fonts/b004d74e-5c49-430c-bb6a-18ed5d2d33e4.mrm`, `19,402,616 B` font MRC already present in E). Its sole JSON diff was `parentResources`, which switched from E's root `baf74630-1349-4f42-9f30-badf9d149bac` to G's `Mi Lanting Pro` root `a72c1ce0-876e-42a9-9320-4d4784a020ca`, while its MRC bytes stayed identical. Two pre-existing `.mra` rights files (`eed0a6e1-...mra`, `5e182325-...mra`) were likewise overwritten with G's versions. This explains why `F - E` is `+47.38 MB` even though G is `69.62 MB` (the `19.40 MB` font MRC and `~3 MB` of overlapping app files already existed in E).
- **Application metadata (`db/` and `sp/`)**: `theme_database.db` (plus `-wal`/`-shm`) stores only the Room `largeicon_info` table (`packageName`, `packageTitle`, `support`, `updateTime`, `onlineOrder`, `relativePackage`, `originalPackage`) — it contains **no** theme IDs, component inventories, or theme hashes. During restore of G, `theme_database.db-wal` was replaced with G's `193,672 B` copy.

#### G vs F — Superglass round-trip analysis

Both roots from G were located in F by exact `localId` and verified against every paired component:

- **Superglass (`679f30bc-a917-41e2-b661-67bbccdccf6a`)**: Root MRM **100% byte-identical** (`rootFieldDiffs: {}`, same `hash` and `size`), all `15/15` component MRMs **100% byte-identical**, all `15/15` component MRCs **100% byte-identical**, all nested ZIP entries and CRCs **100% identical** (`onlyG: 0, onlyF: 0, diffCrc: 0`), and all `17/17` preview images **100% SHA-1 identical**.
- **Mi Lanting Pro (`a72c1ce0-876e-42a9-9320-4d4784a020ca`)**: Root MRM **100% byte-identical**, `1/1` font component MRM and MRC **100% byte-identical**, and `4/4` preview images **100% SHA-1 identical**.
- **Rights preservation**: All `17/17` `.mra` files in G appeared **100% byte-identical** in F (`15` added + `2` overwritten).
- **Restore mechanism**: MIUI Backup extracts TAR entries directly over the existing `com.android.thememanager` app data and `ef/MIUI/theme/.data/` directories without deleting unrelated themes or recomputing theme `.mrm` metadata.

#### External Sample G vs authentic local backups (A, D, E, F)

Sample G matches the exact archive container, header structure, and ownership conventions of locally generated HyperOS backups (`MIUI BACKUP` v2, `ANDROID BACKUP` v5, `tarOffset=75`, `1,024 B` trailing EOF, `uids=[1000, 6101]`, `gids=[1000, 1078, 6101]`, empty `uname`/`gname`, standard `r/`/`f/`/`db/`/`sp/`/`ef/` layout, `theme_database.db`, `selected_theme_components.xml`). It has `0` PAX headers simply because all 272 paths fit within standard USTAR bounds. Sample A differs only in localized header label (`Temalar` vs `Themes`, hence `tarOffset=76` vs `75`) and absence of `theme_database.db`.

### 3. Root MRM `hash` and `size` findings

- Across all 44 roots in Sample F, `39` have `root.size > sum(comp.size)`, `5` have `root.size < sum(comp.size)`, and `0` equal `sum(comp.size)`.
- For the single-component root `Mi Lanting Pro` (`a72c1ce0-...`): `root.size = 20,541,318 B`, font MRC = `19,402,616 B`, 4 preview images = `1,125,425 B` (difference `13,277 B`, consistent with `.mtz` `description.xml` + ZIP headers/central directory), while `root.hash` (`d2539baa...`) differs from the sole component's SHA-1 (`87eb71dc...`).
- HyperOS preserved both roots' `hash` and `size` verbatim across G → F without recomputation.
- **Conclusion**: Strong evidence indicates root `hash` and `size` originate from the imported source package (`.mtz`/store download record) rather than a live aggregate of installed `.mrc` files, **but** because G → F restored intact themes without modifying any component payload, whether Theme Manager validates root `hash`/`size` when loading a modified component remains **unresolved**.

### 4. Companion `descript.xml` findings

Comparing A (`OS3.0.301.0`) and D/E/F (`OS3.0.303.0`) resolves the exact byte arithmetic of the archive-size fields while confirming the absence of any cryptographic digest:

- **No archive checksum**: `descript.xml` contains 33–34 tags (`deviceId` is empty in D/E/F and absent in A) and **zero** hash, SHA-1, SHA-256, or CRC fields for the `.bak` file.
- **Exact `OS3.0.303.0` size formula (D, E, F)**:
  - `bakFileSize == completedSize == transingTotalSize == bak_file_bytes - tar_offset (75) - tar_eof_zeros (1024)` (exact to the byte on all three captures: `file_bytes - bakFileSize = 1,099` in D, E, and F).
- **OS-version discrepancy in A (`OS3.0.301.0`)**: `bakFileSize = 0`, while `completedSize = transingTotalSize = pkgSize = 875,980,288` even though `A.bak` is `18,352,204 B`.
- **`pkgSize` semantics**: Tracks application-level package storage size (`D: 1,211,503,616`, `E: 1,211,499,520`, `F: 1,258,848,768`; `F - E = +47,349,248 B`, tracking the `~47.38 MB` added theme files on top of a `~320.2 MB` constant app/APK/cache/OAT offset).
- **Owner-reported workflow consistency**: The empirical finding that external `.bak` files restore successfully when paired with an earlier local `descript.xml` aligns with `descript.xml` carrying application/transfer metadata with no payload digest. However, strict validation behavior across HyperOS builds when `bakFileSize` mismatches a modified archive remains **unverified** under a controlled test.

### 5. Evidence classification

| Classification | Finding |
| --- | --- |
| **Verified** | Component MRM `size` and `hash` (SHA-1) match their paired `.mrc` payloads `100%` across all 5 authentic captures (`A: 15/15`, `D: 367/367`, `E: 367/367`, `F: 382/382`, `G: 16/16`). |
| **Verified** | Repeat backup (`D vs E`) leaves `100%` of theme root MRMs, component MRMs, MRCs, `.mra` rights, previews, and TAR order of `ef/` byte-identical; natural churn (`+1,536 B`) is strictly WebView/Crashlytics/Firebase/SQLite/prefs runtime state. |
| **Verified** | Restoring external Sample G (`E vs F`, `G vs F`) merges TAR entries onto the device without wiping existing 42 themes, preserves `100%` of G's root MRMs, component MRMs, component MRCs, nested ZIP entries/CRCs, previews, and `.mra` rights verbatim, and overwrites shared component `parentResources` in place. |
| **Verified** | `theme_database.db` stores only `largeicon_info` (no theme/component hashes or inventory). |
| **Verified** | `descript.xml` contains no `.bak` hash/checksum; on `OS3.0.303.0` (D, E, F), `bakFileSize == completedSize == transingTotalSize == file_bytes - tar_offset - 1024` (`diff = 1,099 B`). |
| **Strongly supported** | Root MRM `hash` and `size` record the original imported `.mtz`/store package digest and byte length rather than a live sum of installed `.mrc` payloads. |
| **Strongly supported** | `descript.xml` `pkgSize` reflects Android/MIUI app-level storage usage (`.bak` data plus ~320 MB app/cache/OAT overhead), not the `.bak` file length. |
| **Hypothesis** | HyperOS Theme Manager accepts a rebuilt component `.mrc` with updated component MRM `size`/`hash` while leaving root MRM `hash`/`size` and `.mra` rights untouched. |
| **Hypothesis** | MIUI Backup accepts a modified `.bak` with either a reused `descript.xml` or one whose `bakFileSize`/`completedSize`/`transingTotalSize` are updated to `file_bytes - tar_offset - 1024`. |
| **Unresolved** | Whether Theme Manager enforces runtime verification of root MRM `hash`/`size` against modified components when applying a theme. |
| **Unresolved** | Whether `.mra` rights records bind cryptographically to component `.mrc` contents or hashes during theme application or store entitlement checks. |

### 6. Modified-writer readiness assessment (`src-tauri/src/package/bak/experiment/`)

The existing synthetic single-PNG writer (`experiment/mod.rs` and `experiment/metadata.rs`) already implements the exact minimal surgical patch surface needed for a controlled single-PNG experiment:

- **Fields to update**: Only the target component `.mrc` ZIP payload (repacked single ordinary non-9-patch PNG with matching dimensions and alpha class), the target component `.mrm` JSON `size` and `hash` via span-preserving replacement (`metadata::replace_integrity`), and the two corresponding USTAR TAR header size/checksum fields (plus 512-byte zero padding). Optionally, if testing companion synchronization on `OS3.0.303.0`, update `bakFileSize`, `completedSize`, and `transingTotalSize` in a copy of `descript.xml` to `new_file_bytes - tar_offset - 1024`.
- **Fields to keep unchanged**: MIUI/Android envelope, TAR entry ordering, all unrelated TAR headers/payloads/padding, 1,024-byte EOF block, root MRM (`hash`, `size`, `subResources`, all other fields), `.mra` rights files, previews, and all app `r/`/`f/`/`db/`/`sp/` records.
- **Current code gaps before any authentic experiment**:
  1. `experiment/mod.rs` is test-only, gated behind `IntegrityEvidence::SyntheticFixture`, and operates on in-memory `source.bytes` under `MAX_BACKUP_BYTES` (`~64 MiB`). Testing on a small single-theme backup (like Sample A at `18.35 MB` or a small isolated backup) fits in memory, whereas multi-theme `891+ MB` backups require porting the 2-record patcher onto Phase 2.3's streaming `BakSession` writer.
  2. No production command or UI action exists (and must remain disabled until device validation passes).
- **Evidence gap**: Adding intact themes (`G → F`) is **not** equivalent to modifying a resource inside an existing theme. Authentic modified export must remain disabled until the controlled device experiment below resolves the two runtime unknowns (root MRM enforcement and `.mra` rights binding).

### 7. Next controlled device restore experiment (exact requirements)

No additional large multi-theme backup is needed. Run the smallest possible isolated experiment on the owner's device **only after taking and verifying an independent full Theme Manager backup off-device**:

1. **Control 1 — Unmodified structural reconstruction restore**:
   - Export Sample A (or a small single-theme backup containing one free/unrestricted theme) via HyperOS Theme Studio's existing **Structural Reconstruction** mode (`reconstruct`, verified byte-identical).
   - Restore it through MIUI Local Backup using its companion `descript.xml` (and verify the theme opens and applies normally). This isolates the restore pipeline from any content modification.
2. **Candidate 1 — Single-PNG edit in a unique, unshared component**:
   - Pick **one** ordinary (non-`.9.png`), dimension- and alpha-matched PNG inside a **unique, unshared** ZIP-based component (e.g., one recognizable icon or status-bar drawable in `icons` or `statusbar`) of a small single-theme backup.
   - Produce a gated local test candidate updating **only**: (a) the rebuilt component `.mrc`, (b) its paired component `.mrm` `size` + `hash`, and (c) the two USTAR headers/padding — leaving root MRM `hash`/`size`, `.mra` rights, and all other TAR entries byte-identical.
   - Test restore with **Variant 1A** (original unchanged `descript.xml`, matching the owner's external-BAK workflow) and, if MIUI Backup rejects the size mismatch, **Variant 1B** (`descript.xml` with `bakFileSize`, `completedSize`, `transingTotalSize` set to `new_file_bytes - tar_offset - 1024`).
3. **Separate pass/fail observations to record**:
   - (i) MIUI Backup accepts archive and completes restore without error.
   - (ii) Theme Manager lists the theme without corruption, entitlement warning, or automatic removal.
   - (iii) Applying the theme renders the visibly edited PNG on-device.
   - (iv) Capturing a fresh post-restore backup confirms whether HyperOS preserved the modified `.mrc`/`.mrm` and kept root MRM `hash`/`size` untouched.

## Phase 3.2.2 — File-Backed Modified BAK Writer & Integration Preparation

- **File-backed modified writer (`src-tauri/src/package/bak/modified/`)**: Adapted the Phase 2.1 synthetic single-PNG patcher onto the Phase 2.3 file-backed streaming `Backup` architecture (`Backup::open` + bounded `128 KiB` chunk streaming, explicit before/after source SHA-256 verification, atomic `Stage` directory publication with full rollback/cleanup on error or cancellation, surgical ZIP rebuild + CRC/raw-SHA-1 verification, surgical component MRM `size`/`hash` span patching, and independent file-backed reopening + record-by-record verification of envelope, terminator, root metadata, `.mra` rights, and all unrelated TAR records).
- **Companion descriptor inspector (`src-tauri/src/package/bak/descriptor.rs`)**: Added read-only `descript.xml` schema classification (`os303030Exact` vs `legacyZeroBakFileSize` vs `unsupported`) and strict `os303030Exact`-only archive-size variant generation (`descript.adjusted-size.xml`), explicitly refusing size-formula application to `OS3.0.301.0` (`Sample A`) and unrecognized descriptors.
- **Strict production isolation**: Kept modified BAK export strictly disabled in the production application (`ExportAuthorization::DisabledInProduction` -> `bak_modified_export_disabled`). Added read-only `bak_modified_export_preflight` and gated `bak_export_modified` Tauri commands plus the unified `BakExportDialog` separating Unmodified BAK Export, Draft/Modified Asset Export, and the locked Modified BAK Export readiness panel.
- **Isolated development-only harness (`src-tauri/src/bin/bak-experiment.rs`)**: Gated behind Cargo feature `experimental-bak-harness` (`required-features`), compiled and uploaded by Windows CI as a separate development artifact (`hyperos-theme-studio-experimental-harness`, never bundled into the portable ZIP or NSIS installer).
- **CI & offline verification (`c3fa1ee`, [Windows CI run 49633915487](https://github.com/Rafiester/hyperos_theme_studio/actions/runs/49633915487))**:
  - Frontend: `tsc --noEmit`, 182 Vitest tests across 21 files, and production Vite build passed.
  - Rust: 141 passed, 0 failed, 22 ignored (`cargo test --locked`), plus `cargo check --bin bak-experiment --features experimental-bak-harness`.
  - Offline authentic local execution (`bak-experiment.exe` on local Sample A):
    - **Control A** (`.cache/phase322/device-test/control-a/`): Byte-identical structural reconstruction in `42 ms` (`18,352,204 B`, `251` TAR records, matching SHA-256, unchanged `descript.xml`).
    - **Candidate B** (`.cache/phase322/device-test/candidate-b/`): Single-PNG replacement of `res/drawable-xxhdpi/com.miui.calculator.png` (`168 × 168`, `partial` alpha) in unique `icons` component `a924ab54-fd12-48b2-bc87-e5b55cf11e8a` in `142 ms`; independent offline verification confirmed `2` changed TAR records (`content/icons/...mrc`, `meta/icons/...mrm`), `249/249` unchanged TAR records byte-identical, `rootMetadataPreserved: true`, `rightsRecordsPreserved: true`, `adjustedCompanionWritten: false` (Sample A `OS3.0.301.0` guard respected), and zero source SHA-256 mutation.

## Phase 3.2.3 — Modified BAK Compatibility Investigation & Fix

### 1. Confirmed physical device observations (Xiaomi 15T, HyperOS 3)

- **Control A** (unmodified structural reconstruction of Sample A `Alone-7`, original `descript.xml`): Restored cleanly, listed in Theme Manager, applied cleanly, and rendered the original Calculator icon.
- **Candidate B** (Phase 3.2.2 single-PNG edit of `icons` `res/drawable-xxhdpi/com.miui.calculator.png`, same original `descript.xml`): Restored cleanly and appeared in Theme Manager, but **failed during Apply** with:
  > `"Couldn't connect to the network. Wait a minute or two and try again. error: check|exceed times"`
- **`STOP-3`** (unmodified store theme on the same device): Applied cleanly on the same device during the same session.

### 2. Independent binary & `.mra` investigation findings

Comparing Control A vs Candidate B across envelope, TAR, MRM, `.mra` rights, ZIP, and PNG layers revealed **two distinct findings**:

1. **Primary Apply-Failure Cause — Signed ODRL `.mra` Rights Binding (`Verified` locally, corroborated by [device-integration.md](../device-integration.md))**:
   - Sample A's `rights/theme/02eb8c48-dbad-4577-b029-579a00ece6e5.mra` (`2,065 B`) is an **OMA/ODRL 1.1 XML rights license** (`<o-ex:rights>`, `<o-ex:digest>`, `<ds:KeyInfo><xenc:EncryptedKey>`) whose `<o-dd:uid>` explicitly lists **17 SHA-1 hashes**: the root theme hash (`ea9d9684...`) plus **all 15 original component MRC SHA-1 hashes** (including `icons`: `9be956af759acf82a873f7c9afab38416f95a48c`).
   - Sample G (`超级玻璃组件`, `746257ba-...mra`, non-device-bound `d-1` store license) and Sample F (`STOP-3`, `023fe879-...mra`) follow the exact same ODRL `.mra` structure with `15/15` component SHA-1 hashes listed.
   - As documented in `docs/device-integration.md` and `src-tauri/src/adb/theme_install.rs`, HyperOS 3 Global Theme Manager runs `miui.drm.DrmManager.isLegal` on every component **except** `LICENSE_FREE_PARTS` (`audioeffect`, `wallpaper`, `lockscreen`, `ringtone`, `alarm`, `notification`, `bootaudio`). When `icons` `.mrc` bytes change, its new SHA-1 no longer matches any local Xiaomi-signed `.mra`, causing Theme Manager to contact Xiaomi's online DRM endpoint during Apply and fail with `error: check|exceed times`.
   - **Policy**: Rights files, signatures, and entitlement enforcement must be **preserved and respected, never bypassed or fabricated**.
2. **Real ZIP Serialization Defect Fixed (`src-tauri/src/package/bak/modified/mrc.rs`)**:
   - Sample A's original `icons` `.mrc` ZIP (written by Android `ZipOutputStream`) uses general-purpose flags `0x0808` (`2056`: bit 3 Data Descriptor + bit 11 UTF-8) with zeroed LFH CRC/sizes and a 16-byte `PK\x07\x08` Data Descriptor after every one of its 185 entries.
   - Phase 3.2.2's `zip::ZipWriter` (`raw_copy_file` + `start_file`) stripped Data Descriptors from **all 184 unrelated entries** (`flags: 2056 → 2048`, `-2,944 B`) and stripped both bit 3 and bit 11 from the target entry (`flags: 2056 → 0`).
   - Replaced `mrc.rs` with a **surgical ZIP layout patcher** that copies every unrelated entry's local record (`LFH + compressed stream + Data Descriptor`) and Central Directory flags/attributes **100% byte-for-byte** (`0` unrelated diffs), and preserves exact target entry flags (`0x0808`), 16-byte `PK\x07\x08` Data Descriptors, timestamps, and attributes.

### 3. Implemented fixes, read-only rights inspection, and no-op diagnostic

- **Surgical ZIP patcher (`src-tauri/src/package/bak/modified/mrc.rs`)**: Preserves `0x0808` / `0x0800` / `0` flags and 16-byte/12-byte Data Descriptors; verifies byte-exact unrelated local records & CD metadata alongside full CRC decompression.
- **Read-only `.mra` rights inspector (`src-tauri/src/package/bak/rights.rs`)**: Classifies components as `licenseFree`, `signedRightsBound`, or `unboundLocally` without modifying `.mra` files or exposing private tokens; integrated into `ChangeManifest`, `bak_modified_export_preflight`, and `BakExportDialog`.
- **No-op internal ZIP diagnostic (`diagnostic_noop_zip` / `bak-experiment diagnostic-noop-zip`)**: Runs the surgical ZIP writer using the exact original PNG bytes without weakening production validation (`validate_png_pair` still rejects identical PNGs). On Sample A `icons`, confirmed **`0 / 184`** unrelated entry diffs, exact `flags = 2056` + `16 B` Data Descriptor preservation, and only a `+5 B` zlib-rs vs Android libz deflate bitstream delta (`3,357,932 → 3,357,937 B`, changing SHA-1 `9be956af... → e21bd6f2...`).
- **Candidate C (`.cache/phase323/device-test/candidate-c/`)**: Generated with the corrected surgical ZIP writer (`152 ms`, `18,348,620 B`, `0` unrelated ZIP entry diffs, `flags = 2056`, `16 B` Data Descriptor preserved, `2` changed TAR records, `249` unchanged verified, root & rights preserved, zero source SHA-256 mutation). Testing Candidate C on-device cleanly isolates `.mra` DRM enforcement from ZIP serialization.
- **CI verification (`71cb2e5`, [Windows CI run 49797373165](https://github.com/Rafiester/hyperos_theme_studio/actions/runs/49797373165))**: Frontend `tsc --noEmit`, 183 Vitest tests (21 files), Vite production build, and Rust `cargo test --locked` (142 passed, 0 failed, 22 ignored) + isolated `bak-experiment.exe` passed.

### 4. Confirmed physical device validation results (Xiaomi 15T, HyperOS 3 Global ROM)

Following generation of **Candidate C** with the surgical ZIP layout patcher (`0 / 184` unrelated ZIP entry diffs, `0x0808` flags and 16-byte `PK\x07\x08` Data Descriptors preserved on all 185 entries), the owner tested Candidate C on the same Xiaomi 15T running HyperOS 3 Global ROM and captured live Android Theme Manager logs:

| Test | Result |
| --- | --- |
| Original `Alone-7` backup restoration | Passed |
| Byte-identical Control A restoration | Passed |
| Control A theme application | Passed |
| Candidate B modified backup (`ZipWriter`) | Theme visible, Apply failed |
| Candidate C surgical ZIP reconstruction | Theme visible, Apply failed |
| Unmodified `STOP-3` theme application | Passed |
| Modified Calculator icon application | Failed |

Live Android Theme Manager diagnostic logs captured during Candidate C Apply confirmed the exact failure mechanism:

- `DRM_ERROR_ASSET_NOT_MATCH`
- `right object has no definition for asset`
- `Fail to get theme auth because of exceeding max count of checking`
- `error: check|exceed times`

The rejected asset hash reported by Theme Manager matched **Candidate C's modified `icons` component SHA-1 prefix (`0bc46766`)**.

**Evidence-scoped conclusion**: On the tested Xiaomi 15T running HyperOS 3 Global ROM, modifying the `icons` component invalidates Theme Manager's local ODRL `.mra` rights validation (`DRM_ERROR_ASSET_NOT_MATCH`) during Apply even when TAR and internal ZIP serialization preserve every unrelated record and Android Data Descriptor byte-for-byte. This result documents the observed rights-validation failure for the modified `icons` component on the tested device and firmware; it does **not** claim that every component category (such as license-free categories), device model, firmware build, region, or HyperOS version behaves identically.

## Export gate

The production application (`HyperOS Theme Studio.exe`) retains unmodified BAK export only and unconditionally rejects `bak_export_modified` (`bak_modified_export_disabled`), communicating the confirmed `DRM_ERROR_ASSET_NOT_MATCH` / `error: check|exceed times` rights-validation limitation directly in the Export Options & Readiness dialog. Rights records and entitlement enforcement are preserved and are never bypassed.
