# NEXYRA PASSW v0.5.0 — matte dark + accessibility + native app-icon fix

## Changes implemented

- Rebased on v0.4.8 `readable-ui-amd64-packaging-fixed` ZIP with no vault
  migration or core cryptography modifications.
- Uses the **exact user-supplied** `icon.webp` artwork; image file converted
  to standard PNG/icon sizes and Windows ICO. No generated/logo recreation.
- All panels and content areas are solid matte deep indigo/purple, no bottom
  shine/gloss/blur/gradient. Buttons use brand blue, secondary accent cyan.
- Dark-mode default style applied to all views and controls. Primary text is
  white; muted text is light enough to remain readable on dark surfaces.
- Real weight-600 Montserrat body/buttons, real weight-700 fallback headings
  instantiated from official variable TTF at build time using fontTools.
- Display title 29 logical points; body 21; buttons 20; small 18;
  explicit label sizes grew 3 logical points from v0.4.8.
- Headings automatically uppercase; URL/password data never changes case.
- Uses `with_app_id("nexyra-passw")` to make Wayland compositor match the
  `nexyra-passw.desktop` launcher for proper taskbar/dock icon identity.
- Linux `.deb` installers install icons to six hicolor sizes plus pixmaps and refresh installed desktop/icon caches when available.
- Windows executable gets a resource icon via `winresource` in build.rs,
  in addition to explicit NSIS Start Menu/Desktop shortcut icon paths.
- Apple Silicon bundle references a generated `AppIcon.icns`.
- All cross-platform build and package artifact names bumped to 0.5.0.
- No credential data, hardware factors, keys, or app namespaces shared with
  the separate Nexyra Authenticator application.

## Validation scope

Static source, TOML/YAML/Info.plist and packaging-script checks plus ZIP integrity
can be run here. Native Rust compilation and interactive screenshot/hardware tests
on Windows/Linux/macOS are NOT claimed unless recorded separately. An independent
security audit is also outstanding. The project is not certified production-ready.

## Local rebuild and menu icon refresh

```bash
bash build-linux.sh
bash scripts/package-amd64-linux.sh
sudo apt install ./dist/nexyra-passw_0.5.0_amd64.deb
# if the menu still shows a cached old icon:
sudo gtk-update-icon-cache -f -t /usr/share/icons/hicolor || true
```

Close the old app process before launching the updated version.
