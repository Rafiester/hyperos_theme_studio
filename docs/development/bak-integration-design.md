# BAK Integration Design

Phase 1 implements read-only native inspection of the observed Xiaomi Theme Manager backup subset. Phase 2.0 adds two unmodified export modes to the same inspector. The binary observations and unsupported variants are in the [format specification](bak-format-spec.md).

## Native boundaries

- `package/format.rs` detects BAK and ZIP magic independently of the filename. MTZ and ZIP continue through the existing archive reader.
- `package/bak/` owns the source backing and the TAR inventory. The reader resolves local MRM references by `(resourceCode, localId)` and shares indexed components across themes. Missing references remain visible and duplicate references to the same pair are coalesced. The snapshot exposes the selected theme's modules and the number of roots that reference each component.
- `Project` projects the selected theme into a `Blob` map for the existing `themeres:` protocol. The inspected resource tree uses virtual aliases, while the inspector retains original MRM/MRC paths and identifiers. Aliases are made unique within each theme. The ADB cache mapping shares the existing aliases for `statusbar`, `launcher` and `lockstyle`.
- `ProjectSnapshot.bak` supplies the backup, theme and component information used by the read-only inspector. The inspector reuses the tree model, image and XML viewers, nine-patch viewer and compatible MAML renderer. The editable workspace, publishing, AI, device and recovery controls are unavailable in this view.
- Native mutation and package serialization take the editable-project guard. Selective resource extraction reads the projected theme files. Original component extraction reads the underlying MRC bytes. Both create new files, and folder extraction is scoped to the chosen theme.

## Unmodified export

- `package/bak/tar.rs` keeps the logical inspection inventory and a separate physical record sequence. The physical sequence includes the raw 512-byte headers, payload and padding ranges, and original terminator range.
- `package/bak/writer.rs` streams either the source file ranges in order or the reconstructed record sequence. Structural reconstruction uses the physical TAR index, original nested ZIPs and original JSON and XML bytes.
- Export stages a new directory on the selected volume, writes and synchronizes each file, then reads the files back and verifies exact byte equality before publishing the directory. It rejects existing destinations. A failed write or check removes its temporary files and folder.
- The inspector shows whether adjacent `descript.xml` is available. It includes it by default when available and lets the user omit it. The companion stays opaque, and its original spelling and bytes are preserved. Both exports preserve the original BAK basename within the new directory.

## Windows verification

Hosted CI runs only synthetic Rust fixtures. Existing ignored tests require a real device, a live store endpoint, or opt-in local fixtures and fixture-capture workflows. For local verification without Rust, extract the portable build and run its diagnostic or export command with fresh output paths:

```powershell
$bakPath = (Resolve-Path -LiteralPath 'samples/private/hyperos/Themes(com.android.thememanager).bak').Path
$reportPath = Join-Path (Split-Path -Parent $bakPath) 'inspection.json'
$app = 'C:\path\to\portable\Mi Theme Studio\Mi Theme Studio.exe'
$process = Start-Process -FilePath $app -ArgumentList "--inspect-bak `"$bakPath`" `"$reportPath`"" -Wait -PassThru -WindowStyle Hidden
Get-Content -LiteralPath $reportPath
$process.ExitCode
```

Run `--export-bak reconstruct <input.bak> <new-output-folder> <new-report.json>` to verify structural reconstruction. Use `original` in place of `reconstruct` to test copying independently. Use `Get-FileHash -Algorithm SHA256` on the original and exported BAK and companion XML, and reopen the reconstructed backup with the inspector or `--inspect-bak`. The reports contain aggregate counts, verification results and error codes. They omit names, paths, metadata text and resource bytes.

In the inspector, select **Export Unmodified BAK**, choose a mode and local parent folder, then name a new subfolder. Keep originals, exported backups and reports local. Both modes include private application data from the source.

### Verified Phase 2.0 result

Both portable export modes matched the authentic local backup's length and SHA-256, envelope, every TAR header and payload in physical order, entry padding, and terminator. The adjacent descriptor also matched byte-for-byte. The output was 18,352,204 bytes plus a 1,190-byte companion. On the verification workstation, original-byte copy plus read-back took 36 ms and structural reconstruction plus read-back took 31 ms. The reconstruction CLI took 1.02 seconds including process launch and parsing.

The reconstructed file reopened in the native inspector with all component integrity checks passing. Original previews, ZIP PNG, raw JPEG and read-only XML rendering were verified. Existing folder protection, unmodified export, and the synthetic MTZ editing and export regression passed. Hosted CI used synthetic fixtures. Windows Authenticode reported `NotSigned` for the installer and portable executable. [Windows CI](https://github.com/Rafiester/hyperos_theme_studio/actions/runs/49148739764)

## Manual restore check

1. On the original Xiaomi 15T, create an independent current local backup that includes Theme Manager. Copy that backup off the phone and retain the untouched original sample separately. Restoring Theme Manager app data may replace its current settings or downloaded themes. [Xiaomi local backup guidance](https://www.mi.com/global/support/article/KA-11580/)
2. Use the byte-identical reconstruction of Sample A for the first check. Verify the reconstructed BAK and companion XML SHA-256 against the originals before transferring them. Copy the reconstructed folder, with both original filenames intact, into a separate folder under the phone's local `MIUI/backup/AllBackup` location. Keep the independent current backup separate and accessible. [Xiaomi local restore guidance](https://www.mi.com/global/support/article/KA-11581/)
3. In the phone's local backup and restore settings, select the reconstructed backup and confirm that the intended Theme Manager data is selected before starting restore. Record whether restore completes, whether Theme Manager opens normally, and whether the expected theme and original previews appear. Confirm the independent current backup is available for recovery. If recovery is needed, restore it and check that the previous themes and settings return.

Byte equivalence is a desktop verification result. Device restore requires a separate manual test.

## Phase 2.1 synthetic experiment

The test-only `package/bak/experiment/` module selects a component by original identity and a PNG by original ZIP path. It validates the asset, copies unchanged ZIP entries in compressed form, and patches only the two verified component JSON value spans. It uses the Phase 2.0 physical record writer for the outer archive, reopens the result, and compares all untouched records byte-for-byte. Synthetic exports include a local change manifest with the component identity, asset path, dimensions, MRC sizes and hashes, changed TAR entries and verification status.

The production inspector, CLI and generic MTZ commands have no entry point for modified BAK output. The distributed build keeps the existing read-only inspection and both unmodified export modes. See [integrity research](bak-integrity-research.md) for the gate and sample limits.

Windows CI passed all four experiment tests. The native portable build reopened an unchanged reconstruction of the authentic local sample. The BAK and companion matched their source SHA-256 digests, the read-only guard held, and the native synthetic MTZ replacement, undo/redo, export and reopen regression passed. Authentic modified reconstruction was excluded. [Windows CI](https://github.com/Rafiester/hyperos_theme_studio/actions/runs/49286929439)

## Phase 2.2 compatibility and restore gate

The original sample reconstructed and reopened with the verified Windows build. Sample D passed local offset-based inspection and byte-identical reconstruction, including the companion XML. The distributed engine rejects D at its 256 MiB cap. Supporting it natively also requires separating archive I/O from expansion budgets and limiting decode work to the requested theme or asset. See [scalability verification](bak-scalability.md).

The original Xiaomi 15T still needs the [manual unmodified restore check](#manual-restore-check). Authentic modified export stays gated pending repeat and controlled capture evidence for the root and companion fields. A future single-PNG candidate must also pass selected-asset and ZIP CRC checks, MRM and TAR verification, and independent comparison of all untouched records. Record a device restore and visible application separately after desktop checks and a successful unmodified restore. [Integrity research](bak-integrity-research.md#smallest-controlled-follow-up)

## Phase 2.3 file-backed inspector

Desktop opening and the offline diagnostics use the same file-backed reader. The reader holds a read-only source handle, indexes TAR with checked 64-bit arithmetic, and retains the envelope and physical headers. Indexed payload, padding and terminator ranges are read from that handle. Windows sharing rules prevent writes and replacement while the reader is in use. Source checks reject changes to the path or file state. The in-memory reader continues to serve the synthetic mutation tests.

Root metadata establishes the theme list, forward component references and owner counts. Selecting a theme opens only its component ZIP directories. Unvisited themes keep their TAR and MRM indexes without ZIP entries. Each projected ZIP path keeps its original entry index and name as well as the theme's virtual alias. A bounded index cache lets themes reuse parsed ZIPs, and a separate bounded decoded-byte cache serves repeated previews. The `themeres:` handler uses a worker thread and checks the active backup and resource revision before returning bytes. The BAK inspector probes selected assets on demand and keeps collapsed resource branches unmounted. It pages large sibling lists and provides theme and resource filtering.

The **Verify component integrity** action checks MRC lengths and streams SHA-1 separately from opening the backup. A selected ZIP asset also passes its own length and CRC checks when read. The native diagnostic reports component integrity and per-theme inventory. It indexes ZIP directories and does not claim a full nested CRC sweep. A normal desktop open does not perform the full component SHA-1 scan.

Both unmodified export modes stream into a fresh staged folder on the destination volume. The writer checks available space and reads the original and staged BAK independently for SHA-256 verification. The companion is copied and checked byte-for-byte. Export and full component verification report progress. Cancel stops at a chunk boundary and a failed or cancelled export removes staged output. Source bytes and unresolved integrity metadata stay preserved.

## Phase 3.0 draft transactions

The editor projects validated replacements onto the active theme's asset map. The BAK draft uses stable archive identities and bounded before-and-after transactions. Source ranges, root metadata, catalog previews and writer inputs remain immutable. Backed asset previews accept revision-checked effective and original resource URLs. Draft writes and individual draft exports have dedicated commands. Generic archive mutation and save still require an editable MTZ or ZIP project. [Draft editing behavior and limits](bak-draft-editing.md)

## Phase 3.1 persistent and batch drafts

The draft container stores replacement payloads and a versioned manifest bound to the original file SHA-256. Loading builds and validates a new project before swapping it into the workspace. Batch files, image transforms and cross-theme copies all build bounded, revision-checked native plans. The protocol serves planned previews only while their plan is active. Applying them runs one transaction against the destination identities. [File format and preflight rules](bak-draft-editing.md#persistent-draft-projects-and-advanced-tools)

## Phase 4.1 Control Center preview

The preview resolves ordered drawable names for each current control state in the active projection. System UI supplies indicators, and the system UI plugin takes priority for card, tile, slider and media backgrounds. It checks the preferred appearance and density, then tries other supported files for that state. The original comparison resolves the same controls from baseline file revisions, including replaced or removed MTZ assets.

The preview reads a bounded set of selected raster images and base or night `theme_values.xml` files. It applies supported literal Android colors and dimensions. Theme references, Android vector drawables and unsupported values can use the simulation styling. Media playback is a preview state. Package screenshots stay in the separate Package previews mode.

The renderer shares the nine-patch stretch calculation with the existing editor. It preserves fixed edges and stretches the declared segments, scales for source density, and uses valid content padding. Invalid or unsupported stretch metadata uses an image approximation with a dashed marker. The preview leaves nine-patch data and the original archive untouched.

Local inventory found recognized Control Center drawables in Sample A and 18 of Sample D's 42 roots. In D, 11 roots supplied both states for Wi-Fi and mobile data, 13–14 supplied each of the other tested toggle pairs, 13 supplied a recognized brightness fill and 11 supplied a media background. These are resource-name matches across all roots. The native render check exercised one populated root in each backup and a theme switch in D.

Both tested roots rendered themed icons for all seven toggles. Sample A rendered nine-patch cards, slider tracks and media background. Its tested slider fills used the approximation. The tested D root rendered nine-patch slider tracks, fills and media background. Its disabled Wi-Fi and mobile cards used fallbacks. Both used simulated media buttons. A synthetic MTZ exercised source-border nine-patches and dedicated media button images.

The portable app showed updated PNG and XML content alongside original resources, and BAK undo, redo, reset and persistent draft reopening passed across the local cases. A two-root synthetic BAK exercised JPEG replacement and compatible theme mixing. No compatible source was found for the tested D Wi-Fi asset. The D draft stayed isolated after switching roots and reopening it. The synthetic MTZ passed JPEG replacement, baseline image retrieval, undo and redo, and verified export and reopening.

First settled preview measured 146 ms on A, 144 ms on the tested D root, 122 ms on the synthetic MTZ and 88 ms on the synthetic BAK. Switching D roots and settling the preview took 176 ms. Native host peak working sets were 49, 60, 36 and 36 MiB respectively, excluding WebView2 processes. These are single local runs. A and D reconstructed the BAK and companion byte-for-byte. The four source SHA-256 digests matched their pre-test values.

## Phase 4.2 phone layout previews

The Lock Screen preview selects manifest XML in the active theme's lockscreen or lockstyle archives. The preview preserves the exact virtual archive and resolves image references relative to the manifest directory. It combines resolved wallpaper with supported MAML images, text, date and clock elements, digit images, groups, shapes, variable expressions, and keyframe animation. Time, date, battery, charging, notification count, and detected layout states drive the scene. Theme-specific shortcuts can display their artwork. Device actions and touch gestures stay outside the simulation.

Launcher uses package-name icon matching on a deterministic sample layout, a configurable grid, active-theme wallpaper, scoped theme fonts, status indicators, optional dock and folder art, and available clock widget manifests. The preview marks simulated app icons and can apply the theme mask to their placeholder tile shape. Original image aspect ratio is preserved through crop-to-fill and fit modes.

AOD recognizes `Aod` layout roots in the active theme's AOD archives and uses a black canvas. The renderer supports observed digit glyph mappings such as `gpq_dot.png` and `gpqrq_xg.png`. Themes without a compatible layout show an unavailable state. Resources from a different theme never supply that state.

The same versioned resolver feeds original and effective views. The previews load only selected layouts, bound scoped fonts to 8 MiB, and enforce image byte and dimension limits. Large blend groups use a bounded compositing canvas. Playback runs at up to about 12 frames per second and pauses while hidden. Android APIs, scripts, video, external references, and unsupported expressions have no execution path in these modes. Content-provider values are simulated.

Sample A had one recognizable lock layout and launcher projection, with no AOD layout. Sample D had 20 lock layouts, 20 launcher icon and wallpaper projections, and seven AOD layouts across 42 themes. An eighth D theme had an AOD app component with resources but no compatible layout. Three D roots had fonts within the preview limit.

The Windows portable app rendered 66 lock drawables and 17 matched sample icons on A. The tested D theme rendered 52 lock drawables, 13 matched sample icons, and 13 AOD drawables. Both rendered theme masks and launcher clock widgets. A passed live wallpaper and lock MAML draft updates. D passed icon replacement, compatible reference mixing, persistent draft reopening, root isolation, scoped font loading and cleanup, and AOD XML comparison with undo and redo. Status Bar and Control Center passed on both. Both BAK and companion reconstructions matched byte-for-byte. All four original file digests matched after verification.

The synthetic MTZ verified lock date and time, battery, charging, notification inputs, light and dark resources, AOD glyphs, wallpaper replacement, undo and redo, export and reopen. A supported position animation produced 12 DOM updates in one second.

| Local run | Launcher | Lock Screen | AOD | Native host peak | WebView2 combined working sets |
| --- | ---: | ---: | ---: | ---: | ---: |
| Sample A | 40 ms | 52 ms | Unavailable | 36 MiB | 616 MiB |
| Sample D | 47 ms | 64 ms | 135 ms | 46 MiB | 708 MiB |
| Synthetic MTZ | 5 ms | 53 ms | 27 ms | 36 MiB | 640 MiB |

These are single desktop measurements from mode activation to visible render, except the synthetic Launcher was already open. The sampled D root switch and AOD redraw took 166 ms. WebView2 figures sum the working sets of six related processes, which include shared pages.

## Phase 4.3 preview lifecycle

Bounded preview URLs address the exact file revision in the active theme. Original and effective panels share a URL when both reference the same revision. Native requests still check the active source and projection. Preview metadata caches retain up to eight XML results and 64 nine-patch descriptions. The renderer shares scoped preview fonts while they are in use and releases the face after the last panel unmounts.

The BAK draft response can send changed file metadata, total size adjustment, and draft state. A session, projection and generation match is required before the frontend applies it. A full snapshot remains available for initial loads, theme switches, and callers without a matching anchor. MTZ edit and save commands keep their existing response format.

Nine-patch slices meet at shared backing-pixel boundaries. This avoids double-compositing translucent seams. The preview reuses its loaded image for both the canvas and the unsupported-layout approximation.

The paired Windows measurements used the same 10,189-file Sample D projection and the same sequence of five mode opens and comparisons. A one-image plan went from a 3,230,969-byte response and 116.2 ms to an 884-byte response and 2.8 ms. Undo went from 3,230,555 bytes to 469 bytes. Those are serialized JSON response sizes. A full projection request still returns about 3.23 MB.

| Mode | Open before → after | Compare before → after | Additional image requests before → after |
| --- | ---: | ---: | ---: |
| Status Bar | 65.5 → 59.6 ms | 46.6 → 30.8 ms | 3 → 0 |
| Control Center | 143.8 → 150.3 ms | 43.3 → 36.7 ms | 13 → 0 |
| Lock Screen | 79.3 → 62.3 ms | 75.6 → 22.6 ms | 7 → 0 |
| Launcher | 106.9 → 84.3 ms | 122.0 → 93.4 ms | 15 → 0 |
| AOD | 31.2 → 30.6 ms | 30.6 → 5.3 ms | 1 → 0 |

The initial Control Center open was 6.5 ms slower in this run. The bounded stress sequence made ten theme switches and opened the three phone layout modes five times each. It took 4.11 s before and 3.70 s after. The before and after timings are single runs.

| Checkpoint | Native working set | Native private bytes | WebView2 working sets | WebView2 private bytes |
| --- | ---: | ---: | ---: | ---: |
| Before opening previews | 48.1 → 48.6 MiB | 31.2 → 30.7 MiB | 596.2 → 611.8 MiB | 508.7 → 493.4 MiB |
| After opening comparisons | 49.7 → 48.3 MiB | 33.4 → 30.1 MiB | 821.8 → 801.0 MiB | 713.6 → 647.1 MiB |
| After switch stress | 50.2 → 49.9 MiB | 33.0 → 32.1 MiB | 1222.8 → 1209.7 MiB | 1121.1 → 1032.9 MiB |

WebView2 working sets sum six related processes and include shared pages. Private bytes measure private committed memory. WebView2 memory grew during stress on both builds. The native verifier observed one font face shared by two comparison panels and zero after closing them. The synthetic MTZ released its animation clock on pause and mode change.

The portable build passed local Sample A, Sample D, and synthetic MTZ verification. The checks covered all five preview modes, single-file edits, two-file batch application, undo, redo, reset, saved draft reopening, compatible mixing, theme isolation, AOD comparison, MTZ editing and export reopening, and byte-identical BAK and companion reconstruction. All four authentic source digests matched after the runs.
