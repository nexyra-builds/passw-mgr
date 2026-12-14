# Typography implementation and provenance

## Binding source of truth
The source of the exact NEXYRA logo is the original `nexyra-content-creator-pro-on-dark.svg` asset supplied by the user. `assets/nexyra-wordmark.svg` crops its N icon and NEXYRA outlined glyph paths and removes the A crossbar to match the explicit Λ brief. The GUI ships its rasterized variant as `nexyra-wordmark.rgba`, embedded inside the native Rust binary. The purple-gradient PASSW icon uses the original blue-to-cyan N path.

**Important:** Those original logo assets are outlines, *not a complete font file.* They do not define every glyph needed for dynamic titles. Until the owner supplies an actual authorized Nexyra TTF/OTF, the named title family falls back to Montserrat. This is not described as an exact reproduction of the unavailable font.

## Style map
- Main headers / section titles (UPPERCASE ONLY): `FontFamily::Name("NexyraDisplay")`, 15 logical pixels. When supplied, the actual Nexyra display face is embedded in the release binary and used by all these texts.
- Body, buttons, form fields and notices: Montserrat regular, 12 logical pixels.
- The exact vector NEXYRA wordmark: drawn as an embedded transparent RGBA texture (not dependent on font installation).
- OS-native title bars and native file dialogs are drawn by Windows/macOS/Linux and do not use egui fonts.

## Offline packaging
`python3 scripts/prepare-fonts.py` downloads official Montserrat and its SIL Open Font License during the **build**. The Rust build script embeds it into the application executable. No font file is distributed in this source archive and no runtime font download occurs. The license travels with the final release installer.

For the exact Nexyra title typeface, provide the original authorized `assets/fonts/Nexyra-Display.ttf` or `.otf` before building on each OS. The same bytes are embedded into all three platform executables. Do not supply a cropped screenshot and assume it defines missing letters.

## Verified vs pending
- Source-level font configuration, asset sizes, source SVG rendering, script syntax and packaging metadata: static checks available in this environment.
- Running Rust build, visual typography on monitors, native OS font rasterization and end-to-end installer testing: not performed here.

### Uppercase display contract (v0.4.8)
All titles shown using `NexyraDisplay` go through `typography::title_label` or `typography::heading`, which normalizes static UI titles to uppercase. Body copy and credentials are never uppercased. egui's OS titlebar cannot embed a custom titlebar font, but its window title string is uppercase.
