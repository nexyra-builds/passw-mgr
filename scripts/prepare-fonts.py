#!/usr/bin/env python3
"""Prepare real Montserrat SemiBold (600) and Bold (700) static instances.

Google Fonts distributes Montserrat as a variable font. Feeding an uninstanced
variable TTF to egui can select an unexpectedly thin default, so instantiate
named weights at build time using fontTools. No network access at runtime.
The SIL OFL text is retained alongside build inputs for packaging.
"""
from pathlib import Path
from urllib.request import urlopen, Request
from urllib.error import URLError
import io, sys

PROJECT = Path(__file__).resolve().parent.parent
DEST = PROJECT / "assets" / "fonts"
BASE = "https://raw.githubusercontent.com/google/fonts/main/ofl/montserrat/"
WEIGHTS = {"Montserrat-SemiBold.ttf": 600, "Montserrat-Bold.ttf": 700}

def download(remote: str) -> bytes:
    req = Request(BASE + remote, headers={"User-Agent": "Nexyra-Passw-Release-Build/0.5.2"})
    with urlopen(req, timeout=40) as resp:
        return resp.read(3_500_000)

def main():
    DEST.mkdir(parents=True, exist_ok=True)
    if all((DEST / name).stat().st_size > 25_000 for name in WEIGHTS if (DEST / name).is_file()) \
            and all((DEST / name).is_file() for name in WEIGHTS) \
            and (DEST / "OFL-Montserrat.txt").is_file():
        print("Using previously prepared static Montserrat SemiBold and Bold fonts")
        return
    try:
        from fontTools.ttLib import TTFont
        from fontTools.varLib.instancer import instantiateVariableFont
    except ImportError as exc:
        sys.exit("Build dependency missing: install fonttools (e.g. python3 -m pip install fonttools in a venv). " + str(exc))
    try:
        variable = download("Montserrat%5Bwght%5D.ttf")
        ofl = download("OFL.txt")
    except (URLError, OSError, TimeoutError) as exc:
        sys.exit(f"Montserrat download unavailable: {exc}. Build offline by providing the two static fonts and OFL text in assets/fonts/.")
    if not variable.startswith((b"\x00\x01\x00\x00",b"OTTO",b"true")) or len(variable)<25000:
        sys.exit("Unexpected Montserrat variable-font bytes")
    if b"SIL OPEN FONT LICENSE" not in ofl:
        sys.exit("Unexpected Montserrat licensing data")
    for filename, weight in WEIGHTS.items():
        font = TTFont(io.BytesIO(variable), recalcBBoxes=True, recalcTimestamp=False)
        if "fvar" not in font:
            sys.exit("The supplied Montserrat is not variable")
        static = instantiateVariableFont(font, {"wght": weight}, inplace=True, optimize=True)
        static.save(DEST / filename)
        assert (DEST / filename).stat().st_size > 25_000
        print(f"Prepared static Montserrat weight {weight}: {filename}")
    (DEST / "OFL-Montserrat.txt").write_bytes(ofl)
    print("Prepared SIL OFL license; files are embedded in release binaries, never loaded remotely")
    if not any((DEST/n).is_file() for n in ("Nexyra-Display.ttf","Nexyra-Display.otf")):
        print("NOTE: Authentic Nexyra Display font not supplied; headings use Montserrat Bold. Exact Nexyra vector logo is embedded.")

if __name__ == "__main__": main()
