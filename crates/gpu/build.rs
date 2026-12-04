//! Fingerprints the shader translator and cache format at build time.

#[path = "build/fingerprint.rs"]
mod fingerprint;

use std::io;
use std::path::Path;

fn main() -> io::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=build/fingerprint.rs");
    println!(
        "cargo:rerun-if-changed={}",
        root.join("crates/shader/src").display()
    );

    let files = fingerprint::translator_files(&root)?;
    for path in &files {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    let hash = fingerprint::fingerprint(&root, &files)?;
    println!("cargo:rustc-env=EPHEMERAL_TRANSLATOR={}", hash.to_hex());
    Ok(())
}
