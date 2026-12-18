# Assets

## SC-55 SoundFont

The Roland SC-55 SoundFont, made with the help of Kitrinx's and NewRisingSun's
SC-55 to SoundFont converter.

File: `SC-55 SoundFont v1.2b.sf2`.

It can also be used with other soft synths, such as VirtualMIDISynth or
FluidSynth.

**THIS IS IN ACTIVE DEVELOPMENT. IF YOU HAVE ANY SUGGESTIONS OR CRITICISM, LET ME KNOW**

This is a third-party asset and retains its original terms.

## X11 named colors (`x11-colors.txt`)

Every drawing command that takes a color (`pen`, `line`, `blot`, `circle`,
`ellipse`, `arc`, `rectangle`, `polygon`, `fullrectangle`, `fullcircle`,
`fullellipse`, `fullarc`, `fullpolygon`, `dot`, `floodfill`, `clear`, and
`drawtext`) accepts any X11 color name, or hex notation such as `#f00` /
`#FF0000`. The full name table lives in
`x11-colors.txt` and is the single source of truth; values are `R G B name`
(0–255). Edit it to add or change names, or point
`CRAYON_COLORS=/path/to/your-colors.txt` at an alternate table.

The table is derived from the X.org X11 `rgb.txt`.

## Noto Sans Mono (text font)

`NotoSansMono-VariableFont_wdth,wght.ttf` is the embedded text font. It is a
variable font with `wght` (100–900) and `wdth` (62.5–100) axes used by the
`drawtext` / `text.*` API. The file is included in the binary at compile time
with `include_bytes!`, so no runtime font lookup is required.

The font comes from the Noto project (Google Fonts) and is distributed under
the SIL Open Font License 1.1. See the font's own metadata for the full
license and attribution.

## Noto Sans SC / JP / KR (CJK fallback)

`NotoSansSC-VariableFont_wght.ttf`, `NotoSansJP-VariableFont_wght.ttf`, and
`NotoSansKR-VariableFont_wght.ttf` are embedded with `include_bytes!` and used
as horizontal fallback faces by `src/text.rs`. Noto Sans Mono remains primary
for Latin/Greek/Cyrillic; Han ideographs use SC, kana uses JP, and Hangul uses
KR. SC covers all Big5/GB2312/JIS X 0208 codepoints (Traditional Chinese
codepoints render with SC-style glyph forms), JP supplies Japanese Han glyph
forms, and KR supplies Hangul and Hanja.

All three are variable fonts with only a `wght` axis (100–900, default Thin);
Crayon always supplies the requested weight and ignores the `width` style
option for them. The fonts come from the Noto project (Google Fonts), are
derived from Source Han Sans (copyright Adobe 2014–2021, Reserved Font Name
"Source"), and are distributed under the SIL Open Font License 1.1; see
`Noto_Family-licence-OFL.txt`. They add about 36 MB to the binary.

## Noto Color Emoji (`NotoColorEmoji-Regular.ttf`)

`NotoColorEmoji-Regular.ttf` is embedded with `include_bytes!` and rendered by
`src/emoji.rs`. It is a COLRv1 font (with an SVG table that Crayon does not
read); swash cannot render its color glyphs, so the paint graph is traversed
with skrifa and rasterized with tiny-skia. Color glyphs are used for emoji in
the drawing API and the editor, while Noto Sans Mono remains the primary font.

The font comes from the Noto project (Google Fonts), copyright Google, and is
distributed under the SIL Open Font License 1.1; see
`Noto_Emojis-licence-OFL.txt`. Removing the unused SVG table would shrink the
asset substantially if binary size becomes a concern.


## Locales (`locales/*.toml`)

`en.toml`, `fr.toml`, `es.toml`, `it.toml`, `de.toml`, `ru.toml`, `nl.toml`, `pt.toml`, `nb.toml`, `sv.toml`, `da.toml`, and `fi.toml` are embedded in the binary with `include_str!`.
They define the `.crayon` keywords/commands/values, app strings, flat help,
error templates, and starters. `en` is the fallback. Users can override or add
locales in `~/Library/Application Support/Crayon/locales/`; see `docs/LOCALIZATION.md`.


## Manual (`manual.md`)

The built-in **Help > Crayon Manual** guide. It uses a small Markdown subset
(headings, bold/italic, tables, rules, lists, and fenced code blocks) rendered
in a native scrollable window. **Help > Lua API Reference** renders the
repository's `docs/API.md` through the same viewer. The UI-language versions
are `assets/manual.<code>.md` and `docs/API.<code>.md` (English fallback), with
one localized pair per embedded locale (for example `manual.ru.md`, `manual.nl.md`,
`docs/API.pt.md`).
