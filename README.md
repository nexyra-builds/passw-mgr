> **v0.5.2:** Guided first-install wizard, optional OS-authorized Linux TPM access, 20-minute inactivity locking, no key-file-path text boxes or crypto labels in the everyday UI. See [Guided Setup and Device Access](docs/SETUP_WIZARD_DEVICE_ACCESS.md). Hardware availability probes are not hardware-enrollment tests.

# NEXYRA PASSW v0.5.2 — MATTE DARK / HEAVIER TEXT / RECOVERY SETUP FIX

This source ZIP is a direct update from **v0.4.8** and retains the separate Passw vault,
Rust-only native GUI/CLI, TPM/Secure Enclave code, portable KDBX4 storage and existing
release/build scripts. Native compilation, hardware checks, installer signing and an
independent security audit remain required before real credential use.

**New:** entirely solid matte dark UI matching the provided purple/indigo PASSW icon
(no gradient / glow / bottom shine in the app), white foreground, higher-contrast
secondary text, true Montserrat SemiBold 600 body and Bold 700 title fallback,
and +3 logical points across title/body/button/supporting type.

**Desktop icon fix:** Linux uses the matching `nexyra-passw` Wayland app ID, an
identically named `.desktop` entry, hicolor icons at multiple sizes and a pixmaps
fallback. Windows embeds the ICO into the executable and uses explicit shortcut
icons. Apple Silicon macOS packages an actual `AppIcon.icns` bundle resource.

## Local Intel/AMD Ubuntu build

```bash
bash build-linux.sh
bash scripts/package-amd64-linux.sh
sudo apt install ./dist/nexyra-passw_0.5.2_amd64.deb
```

Exit and re-launch any old instance after installing. If GNOME/Ubuntu still shows
a cached icon, run `gtk-update-icon-cache -f -t /usr/share/icons/hicolor || true`,
then log out and in (or restart the desktop shell where supported).

The single dual-CPU universal Debian package still requires CI-produced AMD64 and
ARM64 ELF slices. It is **not** required to install the standalone AMD64 package
on an Intel i9; ordinary x86-64 CPUs from both Intel and AMD are supported where
system library dependencies are satisfied.

## Build fonts without modifying system Python

`build-linux.sh` and `scripts/build-macos-apple-silicon.sh` create `.fontbuild-venv`
and prepare the SIL-OFL Montserrat fonts when needed. The Windows CI job uses a
Windows venv. All font binaries are embedded at build time, none are contained
in this source archive, and no font download occurs at runtime.

See `docs/RELEASE_CHANGES_0.5.2.md` for details and limitations.

---

# Nexyra Passw Generator 0.5.2 — Rust-native, single Linux installer build

**Release status: DEVELOPMENT / NOT AUDITED.** This is updated Rust source and release automation, not yet a verified compiled Windows/macOS/Linux release. It must pass native CI, TPM/Secure Enclave functional tests, KDBX interoperability tests, and independent review before storing production secrets.

## Local Intel / AMD x86-64 Debian installer (new packaging fix)

On an Intel i9 or other x86-64 Ubuntu/Debian machine, the **single-command local build** now compiles and tests the native AMD64 slice, stages executables correctly for `dpkg-shlibdeps`, then creates a conventional Intel/AMD package:

```bash
bash build-linux.sh
# or, if the current native slice has already been built:
bash scripts/package-amd64-linux.sh
```

Output: `dist/nexyra-passw_0.5.2_amd64.deb`. This one-file package installs on **compatible** Intel and AMD x86-64 Debian/Ubuntu systems. It is **not** bound to the specific i9 CPU and it is **not** the multi-CPU `Architecture: all` package. ABI requirements are derived from actual binaries using `dpkg-shlibdeps` during the build; ensure the target OS meets them. The fix stages copies of the binaries under `debian/nexyra-passw/usr/bin/` before dependency scanning. Host-specific `libc6` diversion warnings may still appear and require independent diagnosis; they are different from the old staging warning.

`bash scripts/package-intel-linux.sh` is an alias for `package-amd64-linux.sh`. The existing CI workflow still combines independently built **AMD64 + ARM64** binaries into one downloadable custom `all.deb` for users who need both CPUs.

See [`docs/AMD64_DEB_PACKAGING.md`](docs/AMD64_DEB_PACKAGING.md).

## Exactly one Linux `.deb` for AMD64 + ARM64

The CI workflow in `.github/workflows/native-build.yml` builds two **internal** native Rust binary slices (one on x86_64 Ubuntu, one on ARM64 Ubuntu), then combines them into **one** user-facing artifact:

`nexyra-passw_0.5.2_all.deb`

It includes `nexyra-passw` (desktop GUI) and `passw` (CLI) for both architectures. The identical shell launchers in `/usr/bin` automatically execute the native `amd64/` or `arm64/` copy under `/usr/lib/nexyra-passw/`. No downloading or compilation is required **after** installing the package. This is a custom fat Debian package intended for direct distribution, **not** the Debian archive's normal architecture-independent packaging design. It supports 64-bit x86 and ARM Linux, not arbitrary architectures or distros. Standard Debian/Ubuntu runtime libraries are **not bundled**; their compatible versions must be present or installable through APT.

**On your Ubuntu PC**, build and test the **native** Linux slice:

```bash
bash build-linux.sh
```

This creates `dist/linux-bin/amd64/` (or `arm64/`) with your actual compiled Rust binaries, SHA256 checksums, and ABI dependency manifest. On AMD64, the top-level command additionally creates the **conventional AMD64-only `.deb`**; it never misrepresents it as a universal file. CI continues to use `scripts/build-linux.sh` to build native slices before combining them. The one-file installer is created by CI after both real architecture builds pass:

```bash
bash scripts/package-universal-linux.sh dist/linux-bin/amd64 dist/linux-bin/arm64
```

Run this last command only when **both** fully compiled/tested CPU slices are present, such as in the GitHub Actions `linux-universal-package` job.

To get the installer, push this source to a GitHub repository, select **Actions → Nexyra Passw native releases → Run workflow**, and download `nexyra-linux-universal-deb` or the final combined release artifact after its jobs pass. CI validates installation and CLI startup on Debian 12/13 and Ubuntu 22.04/24.04 for both CPUs. If a target cannot satisfy dependencies, CI fails instead of claiming universality.

See [`docs/UNIVERSAL_DEB.md`](docs/UNIVERSAL_DEB.md) for exact package structure and what “universal” does and does not mean.

## macOS (Apple Silicon only) and Windows

The same native Rust GUI and shared vault engine are built on all supported OSes. **Intel Macs are no longer supported**; the macOS artifact contains a single ARM64 slice (not Universal 2). The CI pipeline also targets one **Apple Silicon ARM64-only** `.dmg` for M1 and newer Macs running macOS 12+, and separate Windows x64 and Windows ARM64 `.exe` installers. These have not been compiled in this environment and require signing/notarization for production release.

## GUI style and icon (v0.5.2)

The OS icon assets are all generated by resizing the **exact user-supplied**
`icon.webp` (no logo redraw or substitute font). The Rust GUI now uses flat,
matte dark indigo/purple backgrounds with no bottom shine or decorative glow;
all primary text is nearly white and supporting text is pale, high-contrast
slate. Button accents use Nexyra blue and cyan. The window icon comes from
embedded PNG bytes, and Linux also sets `with_app_id("nexyra-passw")` to match
the installed launcher file. Linux packages install six hicolor sizes and a
pixmaps fallback. Windows embeds an EXE icon resource and uses explicit
shortcut icons; macOS packages the supplied artwork as `AppIcon.icns`.

Typography across all operating systems: 29 logical-point uppercase display
headings, 21pt Montserrat SemiBold 600 body/input text, 20pt buttons and 18pt
small/support copy. A licensed Nexyra Display font can be embedded at build
time; Montserrat Bold 700 is the explicit fallback when the proprietary font
is not supplied. OS-controlled title bars use system fonts.

## Independent Authenticator isolation

Passw stores data under its dedicated `nexyra-passw` application-data namespace on Windows, macOS and Linux. It does not read or modify Nexyra Authenticator data. The applications have separate vaults, credentials and hardware enrollment identifiers. This is data/cryptographic namespace separation, **not** a same-user OS sandbox.

## Security and build limitations

There is no browser/webview, JS, Swift, web service or cloud component in the app itself; GUI, CLI, and vault logic are Rust. Native platform libraries such as TPM TSS are still linked as OS dependencies. Security claims remain limited to source-level design until tests and audits run; this file is not an independent audit.

### Optional hardware protection (never a prerequisite to launch)

- **macOS M1+:** the Secure Enclave/Keychain P-256 second-factor enrollment is optional. Without enrollment, use the independent recovery key-file and master passphrase. The enclave does not store the KDBX file and its availability on a particular system is confirmed only by successful enrollment. No silent software fallback masquerades as hardware.
- **Windows:** TPM 2.0 via the Microsoft Platform Crypto Provider is optional. Windows Hello enforcement is NOT part of the current adapter. A master passphrase plus portable factor file remains available without TPM hardware.
- **Linux:** TPM 2.0 via the TSS2 library is optional **at unlock/enrollment**: systems with no physical TPM may use the recovery key-file. The TPM-enabled release binary still links to TSS2 **runtime libraries** supplied by package dependencies; missing shared libraries can prevent launch and are not equivalent to a missing TPM device.
- These platform adapters have NOT received physical-hardware validation or independent audit. Do not store production credentials yet.

No complete `Cargo.lock` is included in this source snapshot (Cargo will generate it). Release CI resolves a single lock and distributes the same lock across builders. Check it into the repository for reproducible future builds.

For dependencies, previous compiler fixes, recovery requirements, and validation, see `docs/`.


## Font preparation and offline operation

Run the normal OS build script to download Google Fonts' Montserrat variable
font and instantiate static SemiBold/Bold weights inside a temporary Python
virtual environment. See `assets/fonts/README.md`. The source ZIP does not
contain font binaries; the compiled application embeds its permitted font data
and does not request the network to display its interface.

## Verified in this source archive

Static code, font-preparation script syntax, YAML/TOML/plist structure, icon
file validity, dependency staging scripts, contrast calculations and ZIP
integrity can be checked without Rust. A native compilation and GUI/hardware
smoke test must still be run on Windows, Ubuntu/Debian and Apple Silicon.
This is not an independently audited release; see `docs/SECURITY_AUDIT.md`.
