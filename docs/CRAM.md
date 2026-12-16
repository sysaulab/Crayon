# The `.cram` project format

`.cram` (CRayon ProgrAM) is Crayon's interchange format for a whole project: one
script plus the files it loads. It is a ZIP archive with **flat** entries only,
so it can be copied, mailed, or unzipped with any standard tool.

## Contents

A project is one primary script plus its assets:

```
trail.lua
trail.mid
trail.gui.lua
```

Every asset shares the script's stem and starts with `<stem>.` — the same rule
`storage::sibling_assets` uses in the app. The script itself is the **entry**.

### Choosing the entry

There is no manifest file. The importer resolves the entry in this order:

1. the entry whose stem equals the `.cram` file name's stem (`trail.cram` →
   `trail.lua`, `trail.crayon`);
2. the entry named exactly by the ZIP archive comment (below), if it exists;
3. the only primary script (a `.crayon` file, or a `.lua` file whose stem has no
   dot; dotted `.lua` files such as `trail.gui.lua` are assets).

If none of these is unique, the import fails as ambiguous or empty.

### Archive comment

The ZIP archive comment holds a NUL-terminated UTF-8 description of the
package. Crayon writes the entry script's name, e.g. `trail.lua\0`. The comment
is what lets an archive renamed to something unrelated still find its script.
It is informational and is never extracted as a file.

## Flat-name rules

Import rejects the whole archive before writing anything if any entry is not a
plain, safe file name:

- no `/` or `\` (this also rejects directory entries and nested paths);
- no `..` anywhere, and no `.`/empty names;
- no leading dot, control characters, `: < > " | ? *`;
- no trailing dot or space;
- no Windows device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`,
  `LPT1`–`LPT9`);
- at most 255 bytes per name;
- no duplicates after NFC normalization and lowercase folding (so `Café.mid`
  and `cafe\u{301}.mid`, or `Game.mid` and `game.mid`, collide);
- no directory entries, symlinks, or encrypted entries;
- only Stored or Deflated compression;
- at most 1024 entries and 256 MiB of declared uncompressed data.

Export follows the same rules. It writes the script and its `<stem>.*` assets
with Deflate and `0644` permissions, excluding the destination and any other
`.cram` files, and sets the archive comment to the entry name.

## Importing

Crayon unpacks into a hidden staging directory inside `Documents/Crayon`, then
commits the files together. If anything fails, the staged files and any
partially installed targets are removed and replaced files are restored from a
hidden backup directory.

When a destination name already exists, the user chooses:

- **Replace** — existing files are moved into the backup directory, the staged
  files take their place, and the backups are deleted only after success. A
  target that is a folder is refused. A file open in another Crayon window is
  never replaced.
- **Keep Both** — the project becomes `<stem>-2` (or `-3`, …), and every asset
  keeps its suffix under the new stem (`trail-2.mid`, `trail-2.gui.lua`). The
  user is then asked whether to rewrite `old_stem.` references in the imported
  scripts; replacement is literal and token-bounded, so `mygame.mid` is not
  touched by a `game` → `game-2` rewrite.
- **Cancel** — nothing is written.

On success the entry script is opened the same way as a `.crayon` file: it runs
and shows the drawing front, or shows the editor on a compile error.

## Sharing

Export is enabled for writable user scripts in `Documents/Crayon`. If the buffer
is modified, Crayon asks to save before writing the archive. Import accepts any
valid `.cram` and always installs into `Documents/Crayon`.

The macOS bundle declares `.cram` and `.crayon` document types with the app
icon; the Windows MSI registers both extensions with `crayon.ico`; the Linux
tree installs a desktop entry, shared-mime-info definition, and PNG icon.
