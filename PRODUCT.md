# HyperOS Theme Studio

HyperOS Theme Studio is a professional Windows desktop editor for inspecting, extracting, editing, comparing, and previewing Xiaomi HyperOS theme resources. It serves theme creators, maintainers, and advanced users working with local backups and theme packages.

## Core workflows

1. Open a BAK or MTZ, or browse downloaded themes in the library. Choose a theme within a multi-theme backup and inspect its component resources.
2. Explore Status Bar, Control Center, Lock Screen, Launcher, and Always-on Display previews. Compare original resources with the effective draft where that view supports comparison.
3. Replace or transform compatible assets, edit supported XML and MAML, review and apply batch replacements, and mix compatible resources between themes.
4. Save and reopen a persistent BAK draft against its original backup. Extract individual resources or export a verified unmodified BAK and available companion. MTZ packages retain their existing edit and export workflow.

## Capability boundaries

| State | Meaning |
| --- | --- |
| Supported | File-backed multi-theme BAK inspection, supported asset and XML edits, draft history and persistence, compatible mixing, extraction, and byte-verifiable unmodified BAK export. |
| Preview approximation | Preview modes render supported theme assets and simulate device state. Missing assets, unsupported MAML, and approximated drawing remain visible as limitations. |
| Experimental | The synthetic modified BAK writer is an isolated engineering experiment. |
| Gated | Authentic modified BAK export remains disabled. Authentic device restore validation remains pending. |
| Unsupported | Full Android runtime emulation, rights or entitlement edits, and arbitrary BAK mutation outside the supported draft workflow. |

Design success means a user can tell which theme, resource, and version they are viewing, predict the effect of an action, and recover from a draft change without touching the source backup.
