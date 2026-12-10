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

`pen()`, `dot()`, `fullcircle()` and `fullarc()` accept any X11 color name, or
hex notation such as `#f00` / `#FF0000`. The full name table lives in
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
