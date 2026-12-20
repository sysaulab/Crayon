# Localization

Crayon has two independent language choices:

- the **app UI language** for menus, Settings, dialogs, editor chrome, and
  startup messages;
- the **script language** for a `.crapp` project, declared in its manifest.

Loose `.crayon` scripts are permanently API version 1 and English-only.
`.lua` scripts are always English-only for code words. Localized `.crayon`
scripts are transpiled to the canonical English API, so Lua itself never sees
localized globals.

## Project vocabulary

Script vocabulary comes only from the project manifest.

```toml
api_version = 2

[localization]
locale = "fr"

[localization.language]
if = "si"
fullcircle = "cercleplein"
```

- `api_version` selects the frozen API surface. Version 2 adds the
  `language()` and `cursor()` calls, the `ellipse`/`fullellipse` commands (with
  `oval`/`fulloval` English aliases), the `attack`/`release` note envelopes, the
  image API, `time()` and `wait()`, and the Lua-only `timers.*` namespace; in
  version 1 those names are not reserved and can be ordinary variables.
- `[localization.language]` maps canonical words to aliases. Aliases are NFC,
  valid Crayon identifiers, and free of whitespace and punctuation; they are
  reserved and cannot be variable names. Once a concept is translated, its
  English canonical name is rejected with an error that names the alias;
  untranslated concepts stay English.
- `locale` is free-form metadata. The built-in locale files are the app UI
  translations and the source the editor uses to suggest aliases.
- `.lua` scripts keep the real globals, wrapped in a version-aware proxy that
  reports removed API names and withholds version-gated calls (such as
  `language()` or `image` before version 2). They use the manifest API version
  but remain English-only for code words.

New projects are created with API version 2 and a localized starter plus the
complete matching alias table. Manual and API snippets remain compact and
include only the words they use.

## Native identifiers

`.crayon` identifiers may use any Unicode XID start/continue character (plus
`_`). Cyrillic names such as `счёт` are therefore valid variables; strings and
comments pass through unchanged. Lua 5.4 itself only accepts ASCII identifiers,
so the transpiler replaces each non-ASCII name with a stable
`_cz_<16 lowercase hex>` name: FNV-1a-64 over a domain separator plus the
NFC-normalized name. ASCII identifiers are left exactly as written.

Generated names never shadow an ASCII identifier that appears anywhere in the
source, canonical keywords/commands, sandbox tables, safe libraries, base
functions, `_ENV`, or `_VERSION`; collisions append `_1`, `_2`, … in source
order. The transpile result carries a generated → original map, so runtime and
compile errors show the author's spelling again (paths and dotted names are not
rewritten). `--crayon-to-lua` output necessarily contains the generated names,
because it is the Lua that actually runs; the exported file is prefixed with a
comment map from each original name to its generated name for whole-word
search-and-replace. The map is export-only: runtime chunks stay bare so their
error lines match the `.crayon` source. `.lua` scripts are unaffected.

## Built-in manual and reference

The **Help > Crayon Manual** and **Help > Lua API Reference** windows follow the
app UI language. Manuals use `assets/manual.<code>.md`; references use
`docs/API.<code>.md`; missing files fall back to English. The localized files
follow the same `<code>` pattern for every embedded locale. Changing the app
language refreshes
both windows if they are open.

## App language

Resolution order:

1. `--locale <code>` for this launch;
2. the Settings **Language** choice (`system`, `en`, `fr`, ...);
3. the macOS preferred language (`NSLocale.preferredLanguages`);
4. English.

The Settings language popup lists System Default, English, and every discovered
locale. Changing it applies to all open windows immediately (menus, Settings,
editor chrome, dialogs, new starters). A launch `--locale` is cleared for the
session when the user explicitly picks a language in Settings. A system
language change while "System Default" is selected takes effect at the next
launch.

## Locale files

Embedded files: `assets/locales/en.toml` (English fallback), `fr.toml`,
`es.toml`, `it.toml`, `de.toml`, `ru.toml`, `nl.toml`, `pt.toml`, `nb.toml`,
`sv.toml`, `da.toml`, `fi.toml`, `zh.toml` (Simplified Chinese), `ja.toml`,
and `ko.toml`. Users can override an embedded locale or add a new one in:

```
~/Library/Application Support/Crayon/locales/<code>.toml
```

Files are scanned at startup. An override is deep-merged over the embedded
locale with the same `code`; a new `code` becomes a new language. Restart
Crayon after adding or editing a locale file.

Schema (abridged):

```toml
code = "fr"
name = "Français"
aliases = ["fr-CA"]

[keywords]              # canonical -> localized; all 23 required
if = "si"
then = "alors"
end = "fin"
# ...

[commands]              # primary flat commands; all required
pen = "crayon"
line = "ligne"
circle = "cercle"
ellipse = "ellipse"
fullellipse = "ellipsepleine"
cursor = "curseur"
# ... `plot`, `rect`, `fullrect`, `oval` and `fulloval` are legacy English
# aliases and are not localized

[values.keys]           # localized -> canonical
espace = "space"
entrée = "enter"
[values.buttons]
gauche = "left"
[values.axes]
gauchex = "leftx"
[values.mouse]
gauche = "left"
[values.styles]
gras = "bold"
italique = "italic"

[app.menu]              # dotted app strings
file = "Fichier"
new_crayon = "Nouveau Crayon"
[app.settings]
title = "Réglages"
[app.editor]
header = "Ligne {line}, Col {col}      ÉCHAP  retourner et exécuter"
[app.dialogs]
unsaved_title = "Modifications non enregistrées"
[app.file]
not_user = "Seuls les scripts du dossier Crayon peuvent être renommés ou supprimés."
[app.share]
not_user = "Seuls les scripts modifiables du dossier Crayon peuvent être partagés."
failed = "Impossible de partager le script : {detail}"

[errors]
"api.arg.number" = "l'argument {pos} ({name}) doit être un nombre (reçu : {got})"

[help]
flat = """...flat .crayon reference..."""
[help.topics.circle]
name = "cercle"
aliases = []
text = """..."""
[help.topics.ellipse]
name = "ellipse"
aliases = []
text = """..."""
[help.topics.cursor]
name = "curseur"
aliases = []
text = """..."""

[starter]
crayon = """
-- Ma première image Crayon !
crayon #e63946 8
cercle 800 600 220
"""
```

Rules:

- Code words are lowercase single tokens. Concatenate multiword terms without
  separators: do not use `_`, spaces, or apostrophes. Use the language's proper
  accents/umlauts (`ё` where standard). German nouns are lowercase in code words
  but stay capitalized in prose. Catalog matching is exact and case-sensitive;
  store all code words and topic names in NFC so they match what users type.
- Script vocabulary must be complete for a new non-English locale: all 23
  keywords and all primary commands. An incomplete new locale is skipped with a
  warning. Overrides of an existing locale may be partial because they merge
  over the embedded base.
- Localized words must be single tokens and must not collide with other
  localized words, canonical names, Lua/library/table names, or argument-value
  aliases. A value word cannot equal a keyword or command, because bare
  arguments that are reserved would be parsed as code.
- App/error/help strings may be omitted; missing strings fall back to English.
- Translated templates use `{name}` placeholders; a translation's placeholders
  should match the English template.
- A non-English locale without a starter gets a comment-only starter (the
  localized empty hint) rather than English code.
- Colors, note names, cursor names, table API member names, and option keys are
  not localized and remain canonical English.
- The editor's Insert menu categories and color-window labels live in
  `[app.menu]` and `[app.picker]`. Its Language, Graphics, Sound, Animation,
  and Others item labels are code words from the document's script vocabulary,
  not UI catalog strings; selecting an item inserts the localized `.crayon`
  keyword/command (or the canonical Lua call).
