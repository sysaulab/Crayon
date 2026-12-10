# Localization

Crayon has two independent language choices:

- the **app UI language** for menus, Settings, dialogs, editor chrome, and
  startup messages;
- the **script language** for a `.crayon` file, selected by a header comment.

`.lua` scripts are always English-only. Localized `.crayon` scripts are
transpiled to the canonical English API, so Lua itself never sees localized
globals.

## Script directive

The first non-empty line of a `.crayon` file may be:

```crayon
-- locale fr_CA
```

Codes are matched case-insensitively and accept `-` or `_` (`fr-CA`,
`fr_CA`). An unknown or malformed directive is a compile error. A file without
a directive uses English. The directive is a comment, so source and Lua line
numbers stay aligned.

The locale is strict: in `fr_CA`, `pen`/`line`/`if`/`end` are rejected and
`crayon`/`ligne`/`si`/`fin` are required. Localized words are reserved and
cannot be variable names. New Crayon documents created from a French app get
the directive and a localized starter automatically.

No directive means English, even when the app UI is French. This keeps existing
scripts working.

## Built-in manual and reference

The **Help > Crayon Manual** and **Help > Lua API Reference** windows follow the
app UI language. Manuals use `assets/manual.<code>.md`; references use
`docs/API.<code>.md`; missing files fall back to English. Changing the app
language refreshes both windows if they are open.

## App language

Resolution order:

1. `--locale <code>` for this launch;
2. the Settings **Language** choice (`system`, `en`, `fr_CA`, ...);
3. the macOS preferred language (`NSLocale.preferredLanguages`);
4. English.

The Settings language popup lists System Default, English, and every discovered
locale. Changing it applies to all open windows immediately (menus, Settings,
editor chrome, dialogs, new starters). A launch `--locale` is cleared for the
session when the user explicitly picks a language in Settings. A system
language change while "System Default" is selected takes effect at the next
launch.

## Locale files

Embedded files: `assets/locales/en.toml` (English fallback), `fr_CA.toml`,
`es.toml`, `it.toml`, and `de.toml`. Users can override an embedded locale or
add a new one in:

```
~/.crayon/locales/<code>.toml
```

Files are scanned at startup. An override is deep-merged over the embedded
locale with the same `code`; a new `code` becomes a new language. Restart
Crayon after adding or editing a locale file.

Schema (abridged):

```toml
code = "fr_CA"
name = "Français (Canada)"
aliases = ["fr", "fr-CA"]

[keywords]              # canonical -> localized; all 23 required
if = "si"
then = "alors"
end = "fin"
# ...

[commands]              # primary flat commands; all required
pen = "crayon"
line = "ligne"
circle = "cercle"
# ... `plot` is a legacy English alias and is not localized

[values.keys]           # localized -> canonical
espace = "space"
entree = "enter"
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
new_crayon = "Nouveau crayon"
[app.settings]
title = "Réglages"
[app.editor]
header = "Ligne {line}, Col {col}      ÉCHAP  retourner et exécuter"
[app.dialogs]
unsaved_title = "Modifications non enregistrées"

[errors]
"api.arg.number" = "l'argument {pos} ({name}) doit être un nombre (reçu : {got})"

[help]
flat = """...flat .crayon reference..."""
[help.topics.circle]
name = "cercle"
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
- A non-English locale without a starter gets a directive-only starter rather
  than English code.
- Colors, note names, table API member names, and option keys are not
  localized and remain canonical English.
