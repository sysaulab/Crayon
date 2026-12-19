# Legacy `.cram` import

`.cram` (CRayon ProgrAM) is Crayon's older interchange format: a flat ZIP with
one script and its `<stem>.*` siblings. It is **import-only**. Importing a
`.cram` converts it into a `.crapp` project in `Documents/Crayon` and runs it;
there is no export or share-as-`.cram` path.

## Contents

A project is one primary script plus its assets:

```
trail.lua
trail.mid
trail.gui.lua
```

Every asset shares the script's stem and starts with `<stem>.`. The entry
script is resolved by the archive stem, then the ZIP archive comment (a
NUL-terminated script name), then the sole primary script.

## Import

**File > Import Cram…**, opening a `.cram` from Finder/Explorer, or passing it
on the command line all run the same conversion:

1. `cram::inspect` validates the archive before anything is written.
2. The archive's files are read into memory and validated.
3. A manifest is derived: `api_version = 1`, an `id` from the archive stem, the
   stem as the application name, version `0.1.0`, the resolved script as
   `entry`, fresh timestamps, and the first raster image as the icon when one
   exists.
4. The project is written as `<stem>.crapp` in `Documents/Crayon` and opened on
   the drawing front (it runs immediately).

If `<stem>.crapp` already exists, the dialog offers **Replace**, **Keep Both**
(`<stem>-2.crapp`, …), or **Cancel**. A project open in another window is never
replaced; choose Keep Both or Cancel.

## Validation

The whole archive is rejected before conversion if any entry is not a plain,
safe file name:

- no `/` or `\` (this also rejects directory entries and nested paths);
- no `..` anywhere, and no `.`/empty names;
- no leading dot, control characters, `: < > " | ? *`;
- no trailing dot or space;
- no Windows device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`–`COM9`,
  `LPT1`–`LPT9`);
- at most 255 bytes per name;
- no duplicates after NFC normalization and lowercase folding;
- no directory entries, symlinks, or encrypted entries;
- only Stored or Deflated compression;
- at most 1024 entries and 256 MiB of declared uncompressed data.

## Sharing a project now

Share the `.crapp` itself. On macOS **Share…** opens the system share sheet for
the project file (saving first when needed); on Windows and Linux the welcome
screen's Share action reveals the project in the file manager.
z