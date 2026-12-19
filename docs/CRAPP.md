# The `.crapp` application container

`.crapp` (CRayon APPlcation) is a self-contained Crayon application: a TOML
manifest, a terminator byte, and a ZIP payload. The manifest is not a file
inside the archive. It lives in a prelude before the ZIP, so a host can read
the metadata with one forward scan and without opening the ZIP at all.

```
offset 0                     manifest (UTF-8 TOML, no BOM)
offset M                     one 0x00 byte
offset M + 1                 first ZIP local file header
...                          ZIP data, central directory, EOCD
```

## Reading

1. Read until the first `0x00`. Bytes before it are the manifest.
2. Decode the manifest as UTF-8 TOML and validate it.
3. Require `PK\x03\x04` immediately after the terminator.
4. Open the ZIP and check that every central-directory offset and local-header
   offset is an absolute file offset that includes the prelude. This is the
   important difference from a ZIP with a self-extracting stub: a reader must
   not silently subtract a prefix.

The manifest may be any size; only its own byte content is restricted (it may
not contain `0x00`).

## Manifest

```toml
api_version = 1

[app]
id = "com.example.game"
name = "Game"
version = "0.1.0"
description = "A small game."

[app.meta]
license = "MIT"
tags = ["game", "drawing"]
authors = ["A. Person"]
created = "2026-01-01T00:00:00Z"
modified = "2026-01-01T00:00:00Z"
entry = "main.crayon"
icon = "assets/icon.png"
```

- `api_version` selects the script API version and must be `1` or `2`
  (`1` is the default for older manifests). It is the only place the API
  version is declared for project scripts; the `-- version` directive in
  `.crayon`/`.lua` files is deprecated and ignored inside a project.
- `[app]` and `[app.meta]` are required. `id`, `name`, `version`,
  `description`, `created`, `modified`, and `entry` are required.
- `version` is semver.
- `created` and `modified` are RFC 3339 UTC timestamps maintained by the
  editor. Saving a clean document does not advance `modified`.
- `entry` must name an existing file. `icon` is optional and must name an
  existing image file (`png`, `jpg`/`jpeg`, `gif`, `webp`, `svg`, `bmp`,
  `tif`/`tiff`, `heic`).
- Unknown manifest fields are kept and re-emitted with a warning.
- There are no per-file sections, per-file comments, per-file metadata
  tables, capability declarations, platform tables, or signing tables.

Canonical output uses stable key order, one trailing newline, no NUL bytes,
and no trailing whitespace. Entries are written in path order with a fixed
1980 timestamp, empty comments, no extra fields, and a fixed DEFLATE level,
so saving the same state twice produces byte-identical output.

## Localization

Localization is optional and only describes language-surface aliases:

```toml
[localization]
locale = "fr"

[localization.language]
say = "dis"
```

- `locale` is a single BCP 47 language tag. The translation table is then
  created from that language's defaults, so there is no need to list several.
- Canonical identifiers come from the host's Crayon vocabulary. Unknown
  identifiers are retained with a warning.
- Aliases must be valid NFC Crayon identifiers and may not collide with a
  canonical identifier or another alias in the same locale.
- The editor presents this as a single field; TOML is never shown or typed.

This table does not translate app strings or metadata, and it does not define
a runtime translation function.

## Entry rules

- UTF-8 paths with `/`, relative, no `..`, no leading `/`, no backslashes.
- No empty or `.` components, no duplicate paths (case-sensitive), and no
  file/directory prefix conflicts.
- Directory entries end in `/`; file entries do not.
- Timestamps are fixed at 1980-01-01 00:00:00, comments are empty, only STORE
  and DEFLATE are accepted, and encryption and symbolic links are rejected.
- `rawzip` is used for all ZIP reading and writing. The writer is given the
  manifest prelude length as its starting offset, so emitted offsets are
  prelude-correct by construction.

### One documented ZIP deviation

`rawzip` always writes a standard ZIP data descriptor for file entries. The
original brief asked for no data descriptors. This host uses `rawzip` as
required (no custom writer and no offset patching) and accepts that data
descriptor. Standard readers list and extract the entries normally; the only
visible effect is the usual “extra bytes at beginning” notice when a tool
expects the ZIP to start at byte 0.

## Editor

The editor is cross-platform and lives on the back of the document window. It
has two surfaces sharing one model:

- **Project** (left panel) lists entries by directory with a file/folder
  marker, file sizes, and a marker for the `entry` and `icon` references. It
  creates files and folders, imports files, renames, moves, deletes, and sets
  the icon. Selecting a file loads it in the right-hand editor; each open file
  keeps its own caret, scroll, and undo history. It does not show any other
  per-file metadata.
- **Details** is the only place manifest fields are edited. Select
  it from the panel's Details tab: text fields for identity, tags/authors,
  entry/icon pickers, read-only API version and timestamps, and the
  localization default/supported language fields. TOML is never shown or typed.

New Project creates `~/Documents/Crayon/untitled.crapp` (then
`untitled-2.crapp`, …) with a `main.crayon` starter and opens the editor.
Renaming or moving an entry updates manifest references; deleting a referenced
entry is blocked until the reference is cleared.

ESC runs the manifest `entry` on the drawing front. Entries are materialized
into a private run cache (`app_data_dir()/run/<hash>/`), so relative assets,
`dofile`, and `require` work. `setting()` is keyed by the `.crapp` path.

## Bundled project source directories

Read-only bundled projects live under `examples/crapp/<stem>/`:

```
examples/crapp/hello/manifest.toml
examples/crapp/hello/main.crayon
examples/crapp/hello/assets/…
```

`manifest.toml` is the manifest prelude and is never an archive entry; every
other file becomes an entry. The welcome screen lists these directories. Play
runs one read-only; Edit copies it into `Documents/Crayon` as a real `.crapp`.

Build a container from a source directory with:

```sh
crayon --pack-crapp examples/crapp/hello hello.crapp
```

## Legacy import

`.cram` is import-only; see [CRAM.md](CRAM.md). Importing converts the archive
to a `.crapp`, writes it into `Documents/Crayon`, and runs it.


## Inspecting a file

```sh
unzip -l app.crapp
```

The entries are listed normally. A benign “extra bytes at beginning” warning
is expected because the manifest prelude precedes the ZIP. The manifest can
also be printed without unzip:

```sh
python3 - <<'PY'
from pathlib import Path
b = Path("app.crapp").read_bytes()
print(b[:b.index(0)].decode())
PY
```
