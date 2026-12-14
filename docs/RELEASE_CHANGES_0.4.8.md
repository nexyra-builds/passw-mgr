# Nexyra Passw v0.4.8 — Readable, proportional native GUI

Source baseline: v0.4.7. This is an interface-only change; password storage, encryption, hardware adapters, and isolation paths are unchanged.

## User-reported issue

At 1400px-wide screenshots, a fixed 650px left-aligned card occupied only half the window, 12px body text and 15px headings were uncomfortably small, and default weak-gray text was almost invisible.

## Remediation

- 26 logical-point uppercase Nexyra display headings; 18-point Montserrat body; 17-point buttons; 15-point helper text.
- High contrast: primary text RGB(21,32,57); secondary RGB(69,83,108), on white or pale-blue surfaces.
- Form fields 48 points tall and a full-width blue primary button 54 points tall.
- Responsive centered layout: wide windows (>=1150 available points) display setup and security guidance side by side; narrower windows use a single centered form.
- Larger actual brand wordmark and header, more consistent padding and 16-point subtitles.
- Vertical scroll on smaller windows; no fixed 680px minimum layout width.
- The authentic Nexyra font is still required as owner-supplied Nexyra-Display.ttf/otf for dynamic titles; without it, embedded Montserrat is used as a fallback. Original SVG-based wordmark remains authentic.
- UI-only changes; data isolation and hardware security claims are not upgraded.

## Testing and limitations

Performed: static source checks, shell syntax checks, zip integrity. Not performed: Rust compilation, GUI screenshot from running binary, native Windows/macOS or Linux UI tests. Do not use this source build for production secrets until previously documented security blockers are resolved.

## Build after extraction

Ubuntu: `bash build-linux.sh` (if you only need an AMD64 binary, do not run the fat-deb packager without an ARM64 slice).
Windows: build using the existing native CI workflow.
Apple Silicon: `bash scripts/build-macos-apple-silicon.sh`.
