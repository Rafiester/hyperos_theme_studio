# HyperOS Theme Studio design direction

**Graphite & Amber approved for Phase 5.0.2. Future component and branding proposals remain provisional.**

A compact Windows creative editor. The resource or phone preview gets the largest usable area. Selection, source identity, edit scope, and recovery remain legible while the user moves between tasks. Measure success by how easily a user can find a resource, compare it, validate a change, and save or recover the draft.

## Phase 5.0.2 implementation

Graphite & Amber is approved for the shell. The palette table below records the Phase 5.0.1 explorations. The active values live in [tokens.css](src/styles/tokens.css).

| Purpose | Dark | Light |
| --- | --- | --- |
| Main canvas | #18191C | #EEF0F3 |
| Panel surface | #22242A | #FAFBFD |
| Standard separator | #36383E | #C7CBD4 |
| Primary text | #E8E9EC | #23252C |
| Secondary text | #A0A2AC | #505665 |
| Accent with foreground | #DDA06C / #241A13 | #8A431C / #FFFFFF |
| Selection | #3D3128 | #F3E3D5 |
| Keyboard focus | #F0B785 | #80380F |

Raised surfaces, hover, pressed and disabled states have semantic variables. Success and protected originals share a green family. Warnings, errors and shared resources use separate amber-yellow, red and blue families with readable text labels. Modified resources use the selected amber family. Shared buttons, inputs, status badges, tabs and the title bar consume these variables. Keep shell copy in Segoe UI Variable or the platform fallback at 13 px, with 12 px metadata and 15?16 px section headings. Use the 4 px spacing grid and 4?6 px control radii. Title-bar controls use a 36 px minimum height. Existing feature controls can use compact sizing.

Settings ? Appearance offers Dark, Light and System, persisted locally. Dark is the default for existing installations. System follows the OS preference. The simulated phone appearance uses the existing independent preview controls.

BAK and MTZ use the same title bar, menu, status bar and project panel frame. MTZ retains the activity rail for its existing workspaces. BAK title actions enter draft mode and save the draft. The BAK menu contains package and draft opening, backup close, settings and unmodified export. Pending changes in the status bar brings the existing changes list into view. The contextual inspector presents resource metadata. Explorer and Inspector start at 264 px and 296 px for new preferences. The panels reuse saved settings, shrink relative to available width, and retain their independent collapse settings. The center gets the remaining width. When Files has both side panels open in a constrained window, the optional phone dock yields space automatically.

Keyboard focus is visible on panel controls and resize handles. Arrow keys resize, Shift increases the step, and Home and End move to the current limits. Collapsing keeps the control reachable. Near the narrow end, comparison can stack, and collapsing both panels leaves room for paired phones. Window decorations are supplied by the existing native host.

Local verification loads the production frontend in the existing Windows WebView2 executable with synthetic BAK and MTZ assets. The harness uses 1280 ? 720, 1366 ? 768 and 1920 ? 1080 content viewports, plus reduced CSS viewports with simulated 125% and 150% device scaling. Measured secondary text on panels is 6.10:1 in dark and 7.09:1 in light. Primary-button text is 7.56:1 and 7.24:1, and focus on panels is 8.73:1 and 8.14:1, respectively. OS display scaling, screen readers, and a newly packaged executable are pending. The resource tree, asset grid, preview controls, change and batch tools, and branding remain follow-on design work. Owner shell review is the gate for Phase 5.0.3.

## Phase 5.0.3 implementation

Theme Library, Resources, Preview, Changes and Settings use the same activity navigation in BAK and MTZ. MTZ Design retains the component grid. Reference stays inside Resources, and More leads to Store, Phone, Export, Guide, Assistant and shortcuts. The account control remains on the rail.

The BAK library lists themes by name and identifies the active theme and pending changes. Its detail pane loads one embedded preview from the active projection when available. Remaining themes use compact rows. Resources keeps a theme selector, search and filter chips above expandable component groups. Groups use the current projection's ownership and alias data. File trees are built on expansion, with bounded pages and distinct labels for conflicting aliases and filenames. Extraction and component reset sit in contextual menus. Problems shows known component integrity findings in BAK and existing validation results in MTZ.

The Changes workspace reuses transaction controls, storage totals and per-theme changes. A change opens the existing resource comparison, including XML differences. MTZ Changes presents the existing edit history. Preview uses a compact mode selector and scrolls independently of the resource editor. The earlier lower-canvas gap came from a viewport cap on the embedded preview and space still assigned to the adjacent resource editor. Preview now takes the workspace. The resource inspector opens for a selection if enabled and yields space when empty unless the user opens it explicitly.

Welcome prioritizes opening BAK, MTZ and saved drafts, followed by recent projects. Starting a theme, opening Store and reaching phone tools remain available as secondary actions. The disconnected phone panel appears on Welcome only when the user enables it there or in Appearance settings.

The local native host verified synthetic BAK and MTZ navigation, all BAK preview destinations, shared-component read-only treatment, duplicate-code alias isolation, exact extracted bytes, image and XML comparisons, undo/redo and draft save/reopen. Sample D verified the 42-theme library, four distinct selections, and a 10,189-file projection. The measured filter and initial matching rows took 14 ms on that run with zero image requests. All review captures use synthetic or sanitized content. Themes without embedded previews show a fallback. Full preview redesign and new packaging remain outside this phase.

## Phase 5.0.4 implementation

BAK and MTZ share a centered Preview viewport. Fit measures the canvas and the complete rendered group, with one scale and scroll position for both comparison columns. 100% maps to the renderer's existing logical CSS pixels. Zoom uses the toolbar or Ctrl+wheel. Pan uses background drag in Pan mode, middle-button drag, or keyboard scrolling with the canvas focused. Focus temporarily hides the activity rail and simulation inspector.

Original, Effective, and Compare reuse the existing asset resolver and simulation state. The contextual inspector holds appearance and simulation controls, and Control Center remains interactive on the canvas. Package images retain their presentation and the separate MTZ device screenshot workflow retains its controls. The image editor shares the zoom toolbar. Resource inspection shows elided paths with full-path tooltips and copy actions.

Device presets and further Theme Library refinements are deferred. Changes workspace design belongs to Phase 5.0.5 after owner review.

## Phase 5.0.5 implementation

Changes uses a dedicated three-pane comparison workspace across both BAK and MTZ. BAK Changes filters modified assets by theme, component, path, and resource type, renders side-by-side checkerboard image comparisons with shared zoom controls alongside synchronized line-numbered XML and MAML text diffs (`TextDiffView`), and organizes draft metadata and reset/export/undo/redo actions in a dedicated Change Inspector. MTZ Changes presents snapshot transaction steps, undo/redo actions, and modified entries without fabricating pre-open original baselines.

Batch replacement and compatible theme mixing present explicit two-stage preflight review cards summarizing total proposed edits, destination themes/components, dimensions/transparency checks, atomic rejection banners on errors, shared-component restrictions, and expandable visual or text diffs before commit. Theme Library lazily reads the active theme's `metadata/theme.mrm` for author attribution alongside component count, active resource size, pending changes, lazy cover preview, and direct Resources/Preview links. Preview separates diagnostic notices and limitations outside scaled canvases, compensates Original/Effective heading legibility across zoom scales, groups contextual simulation controls with a restrained secondary reset control, standardizes BAK/MTZ preview tab order and capitalization, and disables non-effective controls cleanly when an AOD layout is unsupported.

## Phase 5.1 implementation (Provisional Branding & Final Cleanup)

- **Identity**: Public product naming updated to **HyperOS Theme Studio** (independent fork developed and maintained by **Rafiester**, derived from **Mi Theme Studio** by **JMJAJ**). Preserves Graphite & Amber tokens and Segoe UI typography.
- **Provisional logo & icons**: Selected **Concept A ("Stepped Layer Aperture")** — three flat rectilinear geometric layers using Graphite frame strokes and an Amber corner keystone, zero gradients/glow, readable down to 16×16 px in Dark and Light (`assets/icon.svg`, `src/components/common/BrandMark.tsx`, `assets/icon.{png,ico}`, `src-tauri/icons/{32x32,128x128,128x128@2x,icon}.png`, `src-tauri/icons/icon.ico`).
- **About & license**: `Settings → About` uses `<BrandMark />`, states independent fork attribution + clickable `JMJAJ/mi-theme-studio` link + **PolyForm Noncommercial License 1.0.0** (`Required Notice: Copyright (c) 2026 JMJAJ`) + bundled third-party notices (correcting upstream's stale `MIT License.` string).
- **Compatibility-sensitive identifiers**: Preserved `identifier: "dev.mitheme.studio"`, `Cargo.toml` package name `mi-theme-studio`, `.mtsdraft` association, NSIS upgrade registry lookup (`installer-hooks.nsh`), and `localStorage` keys so existing settings, recents, downloads, recovery, and drafts stay intact. Updated `productName` and `windows[0].title` to `HyperOS Theme Studio` for Phase 5.2 packaging.
- **Visual cleanup**: Fixed Change Inspector grid action button overflow/overlap using single-column adaptive buttons (`Open in editor`, `Export asset`, `Reset resource`, `Reset component`) and improved compact `1100×680` inspector wrapping. Packaged branded Windows installer/portable testing and `icon.icns` macOS regeneration remain deferred to Phase 5.2 (no CI dispatched in Phase 5.1).

## Phase 5.2 final validation

- **Final branded build**: Consolidated Windows CI run [49623743949](https://github.com/Rafiester/hyperos_theme_studio/actions/runs/49623743949) on `phase-5-2-final-validation` (`6c29636`) passed `tsc --noEmit`, 178 frontend tests (20 files), 139 Rust tests (0 failed, 22 ignored), and produced unsigned `HyperOS Theme Studio_0.6.9_x64-portable.zip` (13,579,229 B) and `HyperOS Theme Studio_0.6.9_x64-setup.exe` (10,370,465 B) with PE metadata (`ProductName: HyperOS Theme Studio`, `CompanyName: Rafiester`, `ProductVersion: 0.6.9`), embedded Concept A icon, and zero updater payloads.
- **Packaged executable verification**: Verified bundled frontend launch, About/license attribution, settings persistence, BAK/MTZ editing, Changes Explorer duplicate-filename/nightmode disambiguation, Phase 5.0.5 `.mtsdraft` reopening, atomic batch rollback, shared-component rejection, theme mixing, lossless Sample A original & reconstructed exports, and Sample D 42-theme library/search/draft/preview performance (Host `36.2 MiB` WS / `17.4 MiB` private; WebView2 `741.1 MiB` WS / `581.5 MiB` private across 6 child processes; `0` distinct extra URLs on unchanged Compare and zoom/pan). Authentic Sample A, Sample D, and companion `descript.xml` SHA-256 hashes remained byte-identical.
- **Pending owner manual checks**: Physical Windows OS DPI (`125%`/`150%`/`200%`), screen-reader traversal, NSIS installer/shortcut/legacy-upgrade behavior, and manual owner acceptance on the packaged portable app. Authentic modified BAK export and device restore remain gated for Phase 3.2.

## Reference image

The supplied amber reference makes the selected Launcher mode, paired phones and active replacement easy to identify. The fixed rail, explorer and inspector take a substantial share of the shown width. Group project navigation and resource navigation deliberately, and make the inspector dismissible. Retain the explicit Original and Effective draft labels. Use the footer for source protection, pending changes and format, with text alongside status color. Treat the logo and pictured layout as provisional.

## Workspace

Use a compact title/menu row for document identity and global commands. Use a collapsible explorer for theme roots and a resource tree scoped to the selected root. Keep a small activity rail only if Library, Workspace and Changes need persistent cross-workspace navigation. Keep package screenshots distinct from generated previews.

Use central tabs for open assets and editing contexts. Give Preview its own focus layout with synchronized time, state, appearance and zoom. Use side-by-side comparison when each phone retains its minimum usable width. Offer a labeled Original / Effective switch and optional stacking at narrower widths. An inspector follows a selected resource and can collapse or open as a contextual pane. Changes and Batch tools become a dedicated workspace for reviewing multiple targets. Keep single resource operations close to the resource.

## Phase 5.0.1 palette exploration

Each tuple lists chrome / panel / canvas / separator / primary ink / secondary ink / selection fill / accent.

| Direction | Dark | Light | Use and tradeoff |
| --- | --- | --- | --- |
| Graphite and amber | #202227 / #272A30 / #16181C / #3B4049 / #F0F1F4 / #B7BEC9 / #3C3229 / #E5A874 | #F0F1F3 / #FFFFFF / #E7E9ED / #C9CDD4 / #20242B / #545E6D / #F6E5D5 / #8B421A | Approved as the direction. The warm selection gives the editor a recognizable cue. Reserve it for focus and primary actions so it stays distinct from warnings. |
| Slate and blue | #202630 / #28313E / #181D26 / #414D60 / #EDF2F8 / #BAC7D7 / #2B405B / #9ABEF0 | #ECF0F5 / #FFFFFF / #E5EAF0 / #C2CBD7 / #202936 / #536278 / #DCE9FB / #245894 | Familiar and easy to distinguish from warnings. Its chrome can feel visually cooler beside saturated theme art. |
| Monochrome | #222224 / #2B2B2E / #181819 / #434347 / #F2F2F3 / #BBBBBF / #3B3B40 / #E0E0E3 | #F0F0F1 / #FFFFFF / #E7E7EB / #C8C8CD / #212125 / #55555E / #E5E5EA / #3B3B45 | Leaves the artwork in charge. Selected rows need a strong edge, text treatment, and clear focus styling to stay distinct from hover. |

Across candidates, keep toolbars flat with labeled primary commands and compact separators. Use an indent and a full-row tint plus leading edge for active tree rows. Keep metadata in aligned label/value pairs in the inspector. Use the canvas color as a neutral surround for art with optional transparency checkerboards. Separate app appearance from the simulated phone appearance. Use semantic success, warning, and danger colors with text and icons. Confirm palette contrast in implementation.

## Type, sizing and interaction

- Use Segoe UI Variable or Segoe UI for chrome, with Consolas for paths, code and hashes. Start at 13 px body, 12 px secondary labels and 14–16 px section headings. Theme fonts stay inside their preview.
- Use a 4 px sizing grid with 8, 12, 16 and 24 px spacing. Start with 28–32 px rows and controls. Use 1 px boundaries and 4–6 px corner radii on controls. Keep screen mockups and dialogs visually distinct from application chrome.
- Reuse Lucide with consistent 16–18 px icons and stroke weight. Provide accessible names and tooltips for icon-only commands. Keep disabled commands discoverable when their prerequisites can be explained.
- Distinguish hover, selected, focus and disabled states. Show loading near the affected region while preserving context. Use action-oriented empty and error states. Treat validation as a separate state from draft status, and report failures by row in batch review.
- Design for keyboard navigation through rail, tree, tabs, canvas controls and inspector. Support arrow keys in tree and tab groups, visible focus and return focus on dialog close. Plan keyboard-operable splitters and fallbacks for drag actions. Check 4.5:1 ordinary text contrast and 3:1 meaningful control/focus boundaries. Verify screen readers, reduced motion, forced colors, and Windows 100%, 125%, 150% and 200% scaling with the eventual implementation.
- Avoid gradients, glowing borders, glass, marketing heroes, generic metrics, decorative motion, emoji icons, and card stacks around simple lists. Use color and badges only when they communicate an actionable state.

See the [audit and implementation plan](docs/development/phase-5-design-audit.md) for evidence, wireframes, feature preservation, and owner decisions.
