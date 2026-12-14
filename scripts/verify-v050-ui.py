#!/usr/bin/env python3
"""Static checks for v0.5.0 UI. Does not claim native GUI execution."""
import re, struct
from pathlib import Path
r=Path(__file__).resolve().parent.parent
t=(r/'src/typography.rs').read_text()
g=(r/'src/gui.rs').read_text()
versions={x: float(re.search(rf'pub const {x}: f32 = ([0-9.]+);',t).group(1)) for x in ('TITLE_PX','BODY_PX','BUTTON_PX','SMALL_PX')}
assert versions == {'TITLE_PX':29.,'BODY_PX':21.,'BUTTON_PX':20.,'SMALL_PX':18.}, versions
for statement in ('egui::Visuals::dark()', 'v.window_fill = MATTE_PANEL', 'v.panel_fill = MATTE_BG','MONTSERRAT_SEMIBOLD_FONT','MONTSERRAT_BOLD_FONT'):
 assert statement in t,statement
assert 'with_app_id("nexyra-passw")' in g
assert 'egui::Visuals::dark()' in g
assert '.fill(Color32::WHITE)' not in g
assert '.color(Color32::DARK_GRAY)' not in g
assert '.color(Color32::DARK_RED)' not in g
assert 'StartupWMClass=nexyra-passw' in (r/'packaging/linux/nexyra-passw.desktop').read_text()
assert 'Icon=nexyra-passw' in (r/'packaging/linux/nexyra-passw.desktop').read_text()
assert 'res.set_icon("assets/icon.ico")' in (r/'build.rs').read_text()
assert 'AppIcon.icns' in (r/'packaging/macos/Info.plist').read_text()

def rgb(name):
 match=re.search(rf'pub const {name}: Color32 = Color32::from_rgb\((\d+), (\d+), (\d+)\);',t)
 assert match, name
 return tuple(map(int,match.groups()))

def luminance(c):
 v=[x/255 for x in c]
 v=[x/12.92 if x <= .04045 else ((x+.055)/1.055)**2.4 for x in v]
 return .2126*v[0]+.7152*v[1]+.0722*v[2]

def contrast(a,b):
 h,l=sorted([luminance(a),luminance(b)],reverse=True)
 return (h+.05)/(l+.05)

for a,b in [('INK','MATTE_BG'),('INK','MATTE_PANEL'),('MUTED','MATTE_PANEL'),('INK','MATTE_INPUT')]:
 ratio=contrast(rgb(a),rgb(b))
 assert ratio>=7.0, (a,b,ratio)
 print(f'{a} on {b}: {ratio:.2f}:1')
ratio=contrast((255,255,255),rgb('ACCENT'))
assert ratio>=4.5,ratio
print(f'Primary button white: {ratio:.2f}:1')
for size in (16,32,64,128,256,512,1024):
 f=r/'assets'/f'icon-{size}.png'
 header=f.read_bytes()[:24]
 assert header[:8]==bytes.fromhex('89504e470d0a1a0a')
 assert struct.unpack('>II',header[16:24])==(size,size)
print('PASS: UI theme, type scale, icon, launcher identity and contrast checks')
