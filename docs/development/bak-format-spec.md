# Xiaomi Theme Manager backup subset

This specification describes the uncompressed, unencrypted Xiaomi Theme Manager backup observed in the original single-theme capture and a large multi-theme capture. It also defines the limits of the distributed reader. See the [Phase 2.2 inventory](bak-scalability.md) for the sample differences.

## Envelope and TAR

The sample starts with these UTF-8, LF-terminated fields. The application label is localized and variable length.

```text
MIUI BACKUP
2
com.android.thememanager <application label>
-1
0
ANDROID BACKUP
5
0
none
```

The TAR starts immediately after the final LF. A starts its payload at byte 76 and D at byte 75. The reader calculates the offset by consuming the fields. The meanings of the two MIUI fields following the application line remain unresolved. The Android fields specify version 5, no compression, and no encryption.

Both captures contain USTAR regular files and directories, per-entry PAX records using the supported `size` and `path` fields, and a two-block zero terminator. A local PAX record applies to the next entry and stays outside the logical theme inventory. The reader supports a zero-only terminator of at least two 512-byte blocks. It verifies header checksums, rejects unsupported TAR types, and keeps the envelope, physical headers, and payload and padding ranges in the index.

## Theme resource graph

The theme records are under `apps/com.android.thememanager/ef/MIUI/theme/.data/`. Root MRM records live at `meta/theme/{localId}.mrm`. Root metadata contains a localized `titles` object and component references under `subResources`. The reader uses `resourceCode` and `localId` to find `meta/{resourceCode}/{localId}.mrm` and `content/{resourceCode}/{localId}.mrc`. It ignores absolute metadata path hints. Images under `preview/theme/{localId}/` belong to the matching root theme.

Both captures have ZIP-based components, raw JPEG components and empty root MRCs. D also has raw PNGs, font payloads and payloads with a JSON signature. The reader classifies ZIP, JPEG, PNG and empty content explicitly. Other kinds retain their original bytes under the component's opaque content view. Some ZIP directory records use a trailing slash without the DOS directory attribute. The reader indexes one ZIP level and checks CRCs when decoding requested entries. The inspector checks MRM `size` against the indexed MRC length and runs the component `hash` comparison on demand. All 382 component pairs across the two captures matched both fields in local verification. Root metadata uses different semantics. [Integrity evidence](bak-integrity-research.md#phase-22-multi-theme-evidence)

Multiple roots may reference the same component identity even when the component MRM back-links to only one root. D also contains a standalone pair outside the graph and images under preview IDs without matching roots. Preserve these records for reconstruction. The current inspector lists components and previews reached from the active root. Alias collisions such as `lockstyle` and `lockscreen` receive distinct virtual names without changing their original TAR and ZIP paths.

The matching external `descript.xml` declares a package size that differs from the actual BAK size. The reader does not use that field as a size or integrity check. Unmodified export can include an adjacent local `descript.xml` with its original bytes and filename. Missing or unavailable companions are reported in the inspector.

## Unmodified reconstruction

The original-byte mode writes the retained source bytes. The reconstruction mode emits the validated envelope, then each original TAR header, payload and padding span, in physical order, followed by the original zero terminator and tail. It includes directory records and local PAX records even though the latter are absent from the logical file inventory. Raw headers preserve checksums, ownership, mode, time and path spelling. The writer treats payloads as opaque during reconstruction, including original module archives, MRM metadata, previews and private application entries.

The writer verifies the staged backup length and independently streams the SHA-256 of the source and output. It checks companion bytes independently. Matching output preserves source ordering, field values and all entry hashes. Unresolved integrity fields are copied verbatim.

## Reader boundaries

- The original file is opened read-only. Only selected theme metadata, modules, nested assets and previews enter the project view. Other TAR entries stay opaque and are outside resource extraction.
- TAR and nested ZIP paths must be relative and canonical. Only admitted theme paths must also be valid Windows output paths. The observed archive contains opaque Android filenames with colons, which stay outside the resource view and extraction. Duplicate paths, collisions and unsupported entry types fail explicitly. Fixed entry, header, metadata and byte limits bound parsing and expansion.
- The reader rejects unknown envelope versions, encryption and compression. The writer supports preservation exports of the accepted variant. Modified export, restore, rights changes and Java import interpretation are outside this phase.
- Phase 2.3 file-backed opening accepts source files up to 2 GiB. Physical TAR records remain capped at 25,000 and individual TAR and resource payloads at 64 MiB. The total MRM inventory is capped at 32 MiB, with a 1 MiB per-record bound. The active theme has a separate 25,000-entry and 256 MiB declared expansion budget. The in-memory synthetic reader retains its 256 MiB input and decode bounds.
- File-backed MRCs use bounded ZIP central-directory reads with duplicate, overlap, encryption, path and entry-type checks. Individual asset reads have independent size and CRC checks. ZIPs inside MRC entries stay opaque. Raw PNG and JPEG modules keep their source bytes and can be previewed through the same resource protocol. A file-backed export streams SHA-256 and preserves the original descriptor and rights records.
- Device identifiers, original archive paths, hashes, theme names and assets belong in the local sample record. Use synthetic fixtures in hosted CI.

## Synthetic modified reconstruction

The Phase 2.1 test build exercises a ZIP-based MRC containing a single ordinary PNG selected by its original archive path. The replacement must have the same dimensions and alpha class (opaque, binary transparency or partial transparency). Shared components, ambiguous paths, APNG and nine-patch assets, entries with unsupported target ZIP metadata, and modified TAR records with a local PAX extension are rejected.

For the two selected TAR payloads, the writer emits the rebuilt MRC and the component MRM with new top-level `hash` and `size` values. It encodes the resulting payload sizes in the original TAR headers, recalculates those headers' checksums, and writes the required zero padding. All other headers, payloads and padding and the original envelope and terminator retain their exact bytes.

The prototype verifies order, readability and CRCs by reopening the nested ZIP. It also checks the unchanged compressed bytes and the decoded file inventory. ZIP offsets and directory framing are regenerated. For the selected PNG, compressed bytes, CRC and size fields are regenerated. Entry methods, names, timestamps and attributes are checked, together with unchanged entry comments and readable local extra fields. The prototype rejects a target with entry comments or extra fields instead of guessing how to rewrite them.

Backup-wide integrity remains unresolved, so modified reconstruction is available only to synthetic tests. See the [integrity research](bak-integrity-research.md) for the evidence and outstanding questions.
