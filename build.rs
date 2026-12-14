//! Embed owner-supplied typeface assets at compile time, never load executable fonts from user input at runtime.
//! Source distribution contains no font files. Build scripts explicitly fetch Montserrat
//! (OFL) before Cargo and may embed a separately authorized Nexyra-Display font.
use std::{env, fs, path::{Path, PathBuf}};

fn font_source(root: &Path, basename: &str) -> Option<PathBuf> {
    let local = root.join("assets").join("fonts").join(basename);
    if local.is_file() { return Some(local); }
    None
}
fn embed(root: &Path, out: &Path, out_name: &str, name: &str) -> Option<String> {
    let input = font_source(root, name)?;
    let raw = fs::read(&input).ok()?;
    if raw.len() < 1024 || !( &raw[..4] == b"OTTO" || &raw[..4] == b"true" || &raw[..4] == b"\x00\x01\x00\x00") {
        panic!("Invalid TTF/OTF font supplied: {}", input.display());
    }
    let target = out.join(out_name);
    fs::write(target, raw).expect("Cannot stage font at build time");
    Some(format!("Some(include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{out_name}\")))"))
}
fn main() {
    #[cfg(windows)] embed_windows_icon();
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
    for name in ["Montserrat-SemiBold.ttf", "Montserrat-Bold.ttf", "Nexyra-Display.ttf", "Nexyra-Display.otf"] {
        println!("cargo:rerun-if-changed=assets/fonts/{name}");
    }
    let body = embed(&root, &out, "embedded-montserrat-semibold.ttf", "Montserrat-SemiBold.ttf");
    let bold = embed(&root, &out, "embedded-montserrat-bold.ttf", "Montserrat-Bold.ttf");
    if env::var("PROFILE").as_deref() == Ok("release") && (body.is_none() || bold.is_none()) {
        panic!("Release builds require static Montserrat SemiBold and Bold: run python3 scripts/prepare-fonts.py before cargo build --release");
    }
    let display = embed(&root, &out, "embedded-nexyra.ttf", "Nexyra-Display.ttf")
        .or_else(|| embed(&root, &out, "embedded-nexyra.otf", "Nexyra-Display.otf"));
    let body_expr = body.unwrap_or_else(|| "None".to_string());
    let bold_expr = bold.unwrap_or_else(|| "None".to_string());
    let display_expr = display.unwrap_or_else(|| "None".to_string());
    let generated = format!("pub const MONTSERRAT_SEMIBOLD_FONT: Option<&'static [u8]> = {body_expr};\npub const MONTSERRAT_BOLD_FONT: Option<&'static [u8]> = {bold_expr};\npub const NEXYRA_DISPLAY_FONT: Option<&'static [u8]> = {display_expr};\n");
    fs::write(out.join("nexyra_embedded_fonts.rs"), generated).expect("Could not generate embedded font module");
}

#[cfg(windows)]
fn embed_windows_icon() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/icon.ico");
    res.compile().expect("Embedding Nexyra icon into Windows binary failed");
}
