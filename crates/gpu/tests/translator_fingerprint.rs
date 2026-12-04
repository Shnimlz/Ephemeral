#[path = "../build/fingerprint.rs"]
mod fingerprint;

use std::fs;

#[test]
fn nested_translator_changes_invalidate_the_cache() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for name in [
        "Cargo.lock",
        "Cargo.toml",
        "crates/shader/Cargo.toml",
        "crates/shader/build.rs",
        "crates/gpu/src/shader_cache.rs",
    ] {
        let path = root.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"fixture\n").unwrap();
    }
    let shader = root.join("crates/shader/src/emit/nested.rs");
    fs::create_dir_all(shader.parent().unwrap()).unwrap();
    fs::write(&shader, b"original\n").unwrap();

    let files = fingerprint::translator_files(root).unwrap();
    let original = fingerprint::fingerprint(root, &files).unwrap();
    fs::write(&shader, b"original\r\n").unwrap();
    assert_eq!(original, fingerprint::fingerprint(root, &files).unwrap());
    fs::write(&shader, b"modified\n").unwrap();
    assert_ne!(original, fingerprint::fingerprint(root, &files).unwrap());
    fs::remove_file(shader).unwrap();
    assert!(fingerprint::fingerprint(root, &files).is_err());
}
