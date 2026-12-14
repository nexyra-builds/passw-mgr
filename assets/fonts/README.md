# Nexyra Passw v0.5.1 type system (font binaries are NOT included in source ZIP)

- All body text, form fields and buttons: Montserrat SemiBold 600 (21/20 logical points).
- All dynamic uppercase titles and headings: authentic owner-licensed Nexyra Display if provided;
  otherwise Montserrat Bold 700 at 29 logical points.
- Small/supporting text: Montserrat SemiBold 600, minimum 18 logical points.
- Google Fonts distributes Montserrat as a VARIABLE TTF. `scripts/prepare-fonts.py`
  uses Python `fonttools` at BUILD TIME to instantiate real 600/700 static faces;
  it downloads the SIL Open Font License and does not distribute or fetch fonts
  at runtime. Install build tooling in a venv or run the release build scripts.
- Do not copy protected font binaries into the source ZIP.
- The exact supplied Nexyra logo artwork remains separate from any font.
- Native Windows/Linux/macOS window chrome may use OS-controlled fonts.
