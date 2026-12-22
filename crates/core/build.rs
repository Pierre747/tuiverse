//! Embeds every `catalog/*.toml` file so the binary works offline.
use std::{env, fmt::Write, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=catalog");
    let dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("catalog");
    let mut files: Vec<_> = fs::read_dir(&dir)
        .expect("catalog directory")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "toml"))
        .collect();
    files.sort();
    let mut out = String::from("pub const ENTRIES: &[(&str, &str)] = &[\n");
    for f in files {
        let stem = f.file_stem().unwrap().to_str().expect("UTF-8 file name");
        writeln!(out, "    ({stem:?}, include_str!({f:?})),").unwrap();
    }
    out.push_str("];\n");
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("catalog.rs"),
        out,
    )
    .unwrap();
}
