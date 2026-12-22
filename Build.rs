//! Build script: generates compile-time icons and language embedding from JSON.
//! Generated files are written to OUT_DIR (target/.../out/), not the source tree,
//! so nothing clutters `src/` and nothing needs manual cleanup.

use std::collections::BTreeMap;

fn to_slash_path(p: &str) -> String {
    p.replace('\\', "/")
}

fn main() {
    let manifest_dir = to_slash_path(&std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let out_dir = to_slash_path(&std::env::var("OUT_DIR").expect("OUT_DIR"));

    // Tell the Compiler the (Forward-Slash) Path to the Generated Files
    println!("cargo:rustc-env=GEN_DIR={}", out_dir);

    // --- Icons: Generate ICONS from icons.json ---
    let icons_text = std::fs::read_to_string(format!("{}/assets/icons.json", manifest_dir))
        .expect("assets/icons.json must exist");
    let icons: BTreeMap<String, String> = serde_json::from_str(&icons_text)
        .expect("assets/icons.json must be valid JSON");

    let mut icons_code = String::from("pub fn icons_svg(name: &str) -> &'static [u8] {\n");
    icons_code.push_str("    match name {\n");
    for (name, file) in &icons {
        icons_code.push_str(&format!(
            "        \"{}\" => include_bytes!(\"{}/assets/{}\"),\n",
            name, manifest_dir, file
        ));
    }
    icons_code.push_str(&format!(
        "        _ => include_bytes!(\"{}/assets/icons/missing-texture.svg\"),\n",
        manifest_dir
    ));
    icons_code.push_str("    }\n");
    icons_code.push_str("}\n");

    std::fs::write(format!("{}/icons_generated.rs", out_dir), &icons_code)
        .expect("write icons_generated.rs");

    // --- Languages: Generate LANGS from langs.json ---
    let langs_text = std::fs::read_to_string(format!("{}/assets/langs.json", manifest_dir))
        .expect("assets/langs.json must exist");
    let langs: BTreeMap<String, String> = serde_json::from_str(&langs_text)
        .expect("assets/langs.json must be valid JSON");

    let mut langs_code = String::from("pub static LANGS: &[(&str, &[u8], &str)] = &[\n");
    for (locale, display_name) in &langs {
        langs_code.push_str(&format!(
            "    (\"{}\", include_bytes!(\"{}/assets/langs/{}.json\"), \"{}\"),\n",
            locale, manifest_dir, locale, display_name
        ));
    }
    langs_code.push_str("];\n");

    std::fs::write(format!("{}/langs_generated.rs", out_dir), &langs_code)
        .expect("write langs_generated.rs");

    // Re-Run when Assets Change
    println!("cargo:rerun-if-changed=assets/icons.json");
    println!("cargo:rerun-if-changed=assets/langs.json");
}
