# Phase 5.0.1 product design audit

**Design proposals. Owner approval pending.**

Baseline: `phase-4-3-preview-optimization` at `d9eeffe`. Observations come from the existing Windows portable build for source `29eda80`, run with the synthetic phone-layout MTZ and Control Center BAK. Eighteen local PNGs are under `.cache/phase501/`. The welcome capture includes local recent-file metadata. Keep all captures local and sanitize that list before sharing a startup image. The [product definition](../../PRODUCT.md) describes the supported operations and export gates, and the [design direction](../../DESIGN.md) contains the palette candidates, sizing and interaction conventions.

## Native observations

| Captures | What works | Where the workflow gets harder |
| --- | --- | --- |
| `01-welcome`, `02-settings`, `10-settings` | Startup offers Open a theme and Ctrl+O. Settings has a dedicated surface. | The open-card description names MTZ and ZIP while the recent list also shows BAK. State BAK support at the point of entry. The disconnected-phone panel competes with local opening on startup. |
| `03-mtz-shell` | The component grid gives a visual overview of wallpapers, icons, Lock and Home. Component cards expose file counts and swap actions. | The large header and cards push lower component groups below the fold even in the wide capture. The phone dock consumes working width while the user browses the grid. |
| `04-resource-explorer`, `05-mtz-image`, `06-mtz-xml` | MTZ already has a filterable file tree, command search, contextual editing, an inspector and resizable regions. Folder counts and type icons aid scanning. | Opening Files creates a narrow editor between an explorer, inspector and phone dock. The project inspector wraps the full local path across multiple lines. Keep full paths retrievable and let the editor take focus. |
| `11-bak-library`, `17-bak-resource`, `18-image-tools` | Theme and component scope are visible, selected resources are inspectable, and draft and original export actions have distinct labels. | The sidebar gives the same vertical priority to pending changes, backup information, theme search, component scope and the file tree. The overview can show an empty package-screenshot canvas while five generated-preview buttons are available above it. |
| `07-launcher`, `08-lock`, `09-aod`, `12-status`, `13-control` | Generated previews already cover five modes. Mode and state controls can support inspection of synthetic theme assets. | The captured BAK and MTZ entry points use different navigation. The MTZ dock uses Lock and Home labels alongside a separate dedicated preview workspace. Give mode and comparison a predictable home and surface fallback diagnostics near the viewport. |
| `14-change-manager`, `15-batch`, `16-mixer` | Pending Changes gives a draft count and scope. Batch has a visible initial focus ring, paging and a gated preview action. Changes to selected resources can be reviewed before applying. | Undo, reset, batch and mixing share the sidebar with browsing. Batch rows repeat long paths, with distinguishing filenames and variant suffixes at the end. The disabled matching and preview controls need prerequisites readable without inference. |

The dark theme uses a consistent orange accent and refreshes users on package load through a toast. MTZ rail icons have visible labels and icon sizes are generally consistent within a surface. Contrast varies visually between primary labels, muted labels and disabled controls. The wide BAK header gives global actions similar visual weight. Files, Preview and Changes need stronger task-specific hierarchy before changing ornament or branding.

The fixtures exercised empty screenshot and empty selection states, disabled actions, and opened dialogs. The captures cover the MTZ component asset grid and resource file tree/list. Sustained loading, invalid-input recovery, full keyboard traversal, screen-reader output, high DPI, small windows and large-inventory navigation were not measured in this pass. Use the Phase 4.3 evidence for existing performance and behavior. Phase 5.2 should test focus visibility and return, text clipping, tab order, and selection and scroll retention at representative Windows scales and constrained widths.

## Feature preservation matrix

| Feature | Current route and friction | Proposed route | Disposition |
| --- | --- | --- | --- |
| Open BAK or MTZ and switch BAK themes | Welcome or Open package; BAK theme search and selector share space with editing state | File menu and Library, with current format and theme persistent | Reorganize |
| Browse downloaded themes and component resources | MTZ Library and Design parts; BAK selectors, component tree and path filter | Library and scoped Explorer with counts, filters, path copy and existing grid/list routes | Reorganize |
| Package screenshots and five generated modes | BAK overview and toolbar; MTZ dock and Preview workspace | Overview for embedded screenshots and a dedicated Preview tab for generated modes | Reorganize |
| Original/effective comparison and simulated state | Preview controls, with varying entry paths | One mode toolbar and synchronized comparison, retaining mode-specific controls and diagnostics | Reorganize |
| Inspect, extract and replace resources | BAK selected-resource view and MTZ Files; action placement varies with format | Inspector and tree context menu, with existing format and draft constraints | Retain |
| Image transforms and supported XML/MAML edits | Selected-resource editor or image tools; working area competes with nearby panels | Resource tabs with contextual tools and a collapsible inspector | Reorganize |
| Batch replace and compatible theme mixing | BAK Pending Changes opens distinct dialogs; repeated paths obscure differences | Changes workspace with distinct Batch and Mix flows, scoped source/target and validation | Reorganize |
| Undo, redo, reset, discard, save and reopen persistent BAK drafts | Header and Pending Changes; operations of differing scope sit together | File menu and status for persistence, Changes for history, contextual reset for resource scope | Retain |
| Lossless unmodified BAK export and MTZ workflows | BAK header and MTZ export, with different labels and actions | Format-specific File or Export commands with the original distinctions | Retain |
| Preferences, reference/help, store/account and phone tools | Settings, activity rail and project actions; multiple destinations compete with editing | Keep existing routes available. Review top-level visibility and wording with owner | Owner review |
| Authentic modified BAK export and restore | Existing validation gates | Existing gates and explanations | Retain |

Archive behavior, resource identity, draft persistence and security constraints carry forward. For example, a human-readable basename may help scan a row while full identity still resolves duplicates and drives commands.

## References

- Figma puts selected object properties in a right sidebar and gives canvas the main area. Use selection-driven inspection and a way to reclaim the canvas. [Figma right sidebar](https://help.figma.com/hc/en-us/articles/360039832014-Design-prototype-and-explore-layer-properties-in-the-right-sidebar)
- VS Code uses a compact explorer, tabs, search, a command palette and toggleable regions. Apply those navigation patterns to theme scope and file identity. [VS Code user interface](https://code.visualstudio.com/docs/editing/getting-started/userinterface)
- Affinity Photo varies the context toolbar with the selected tool. Apply that to image and XML operations. [Affinity Photo context toolbar](https://s3-eu-west-1.amazonaws.com/affinity-docs/help/photo/en-US.lproj/pages/Workspace/contextBar.html)
- Android Studio offers interactive previews with device and configuration variants. Adopt explicit simulation controls and a visible place for preview diagnostics. [Compose previews](https://developer.android.com/develop/ui/compose/tooling/previews)
- Windows guidance provides desktop focus and keyboard interaction conventions. Apply predictable focus order, grouped navigation and clear visible focus. [Windows keyboard accessibility](https://learn.microsoft.com/en-us/windows/apps/design/accessibility/keyboard-accessibility)

## Workspace proposals

The amber reference is a candidate for direction. It clearly pairs Original and Effective draft and gives the active resource a dedicated inspector. Use a resizable explorer, collapsible inspector and focus layout for phone comparison. Keep menu and title available in every layout. A persistent activity rail should earn its width through cross-workspace actions. Put local resource and mode navigation in the explorer and canvas toolbar respectively. These text wireframes show proposals.

**1. Main BAK editing workspace**

```text
Menu    Package / selected theme                   Save Draft
Explorer          | Overview / Resource tabs       | Inspector
Theme picker      | Component summary or editor    | Source identity
Component tree    | Selected resource content       | Applicable actions
Original protected       Pending changes       BAK draft
```

**2. Phone preview workspace**

```text
Menu    Package / selected theme                     Exit focus
Preview mode       Simulated state       Appearance       Zoom
            Original                   Effective draft
            [viewport]                 [viewport]
Coverage and fallback diagnostics       Toggle Inspector
```

**3. Resource explorer and image editing**

```text
Explorer                     | Image tab / XML tab    | Inspector
Search   List / Grid         | Replace  Transform    | Format, dimensions
Component / variant / path  | Original / Effective   | Component, variant
Selected resource            | Image or XML editor    | Validation, reset
```

**4. Batch replacement and change management**

```text
Changes    History / Batch Replace / Mix Resources       Save Draft
Scope, search and selection        Source / target summary
Resource            Component / variant         Validation / action
Review changes                 Undo / Redo       Apply transaction
```

## Tooling and hook review

| Integration inspected | Findings |
| --- | --- |
| `.codex/hooks.json` | Automatic post-tool hook for Edit, Write or apply_patch with a 5-second timeout, plus a Stop hook with 30 seconds. Both use the local Impeccable launcher. |
| `.github/hooks/impeccable.json` | An automatic post-tool hook for edit, create or apply_patch with 5 seconds, using the GitHub skill copy and Bash. It overlaps the Codex edit hook when both client integrations are active. |
| Both Impeccable copies and relevant local scripts | Version, launchers and checksum manifests match. Skill instructions differ. The Windows launcher can download a checksum-verified engine from the external `pbakaus/impeccable` GitHub repository on cache miss and write to the user `.impeccable` cache. It also contains explicit user-hook install/uninstall paths. Live browser helpers refer to local browser injection. The downloaded engine and its potential outbound data flows were outside the static review. |
| `.github/agents/` | Five definitions cover edit application, documentation, assets, finish and motion reviews. They are role prompts rather than automatic hook registrations. If invoked, their available tools can act on supplied paths or assets. |
| UI/UX Pro Max local scripts | Targeted static inspection of search, core and design-system modules found local search/data processing and no outbound transport or telemetry in those inspected code paths. |

Both Impeccable hooks can run in the developer environment with workspace access. Ignore rules keep samples out of version control and do not fence process reads. Static inspection found an engine download path and did not establish either telemetry or private uploads. Keep sample, draft, and authentic screenshot paths out of external reviewer inputs. Ask the owner to choose a single hook registration where feasible and approve any engine or browser helper execution separately. This audit used the design guidance as text and ran the existing application harness on synthetic data. No hook, reviewer or skill launcher was invoked directly and no integration configuration was changed.

## Proposed implementation sequence

| Phase | Scope and dependency | Risk | Acceptance criteria |
| --- | --- | --- | --- |
| 5.0.2 · Tokens and shell | Approved palette and typography, window chrome, menu, rail, panel layout, status | Losing keyboard access or working width | Both formats open from the shell, current theme/format and edit status are visible, and panels can yield space to the canvas. Focus and contrast pass initial checks. |
| 5.0.3 · Library and explorer | 5.0.2 shell; theme switcher, component tree, filters, list/grid and resource actions | Identity ambiguity and expensive inventory renders | Duplicate names remain distinguishable. Selection and scroll behave predictably through filters and theme switches. Existing lazy loads and extraction routes pass regression checks. |
| 5.0.4 · Preview and editing | 5.0.2 layout and 5.0.3 selection; five modes, comparison, image/XML tabs | Canvas squeeze, stale preview state or resource lifecycle regression | Five modes compare synchronized state and retain fallbacks. Draft edits and undo/redo refresh the effective view. Preview focus and narrow layout are usable and maintain Phase 4.3 resource bounds. |
| 5.0.5 · Inspector and changes | Stable selection and editor contexts; inspector, dialogs, batch, mixer and polish | Scope ambiguity and hard-to-recover actions | Full identity and validation are retrievable. Transaction review, cancel, apply, undo and redo preserve integrity. Empty, loading, error and disabled states have accessible feedback. |
| 5.1 · Branding and packaging | Approved branding and stable layouts; entry screens, application identity and portable packaging | Inconsistent identity or broken upgrade behavior | Approved title and icon appear consistently, portable artifact opens on supported Windows, existing projects reopen, and sample/credential exclusions hold. |
| 5.2 · Regression and compatibility | Stable packaged candidate; Windows scaling, accessibility, inventory and archive workflow checks | Format drift, data loss or Phase 4.3 performance regressions | Compare against Phase 4.3 on the same fixtures and locally approved authentic coverage. Verify protected sources, byte-identical reconstruction, MTZ workflows, persistent drafts and all five preview modes. Record scaling, keyboard and memory findings. |

## Owner decisions

1. Approve a palette direction for 5.0.2. Graphite and restrained amber is recommended, with slate/blue and monochrome available for review.
2. Approve the top-level navigation, including whether Library, Workspace and Changes warrant a persistent rail and where secondary MTZ destinations sit. Existing commands remain available.
3. Confirm comparison defaults and narrow-window behavior, including the size for switching from side-by-side to a labeled toggle or stack.
4. Confirm when to introduce the light application theme and whether to keep the current name and icon through 5.0 or include branding changes in 5.1.
5. Decide whether to consolidate the duplicate hook registrations and which external tool execution, if any, is approved.

Planning is ready for 5.0.2 once the owner approves the visual direction and shell scope.
