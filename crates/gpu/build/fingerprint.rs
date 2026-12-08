use std::fs;
use std::io;
use std::path::{Path, PathBuf};

fn shader_sources(dir: &Path, files: &mut Vec<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            shader_sources(&path, files)?;
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            files.push(path);
        }
    }
    Ok(())
}

pub fn translator_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = [
        "Cargo.lock",
        "Cargo.toml",
        "crates/shader/Cargo.toml",
        "crates/shader/build.rs",
        "crates/gpu/src/shader_cache.rs",
    ]
    .map(|path| root.join(path))
    .to_vec();
    for name in ["rust-toolchain.toml", "rust-toolchain"] {
        let path = root.join(name);
        if path.try_exists()? {
            files.push(path);
        }
    }
    shader_sources(&root.join("crates/shader/src"), &mut files)?;
    files.sort_unstable();
    Ok(files)
}

#[allow(dead_code)]
pub fn experimental_translator_files(root: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files = [
        "Cargo.lock",
        "Cargo.toml",
        "crates/shader-exp/Cargo.toml",
        "crates/shader-exp/build.rs",
        "crates/gpu/src/shader_cache.rs",
    ]
    .map(|path| root.join(path))
    .to_vec();
    for name in ["rust-toolchain.toml", "rust-toolchain"] {
        let path = root.join(name);
        if path.try_exists()? {
            files.push(path);
        }
    }
    shader_sources(&root.join("crates/shader-exp/src"), &mut files)?;
    files.sort_unstable();
    Ok(files)
}

pub fn fingerprint(root: &Path, files: &[PathBuf]) -> io::Result<blake3::Hash> {
    let mut hash = blake3::Hasher::new();
    for path in files {
        let name = path
            .strip_prefix(root)
            .expect("input under the workspace root");
        let name = name.to_string_lossy().replace('\\', "/");
        let bytes = fs::read(path)
            .map_err(|err| io::Error::new(err.kind(), format!("{}: {err}", path.display())))?;
        let mut bytes = bytes.as_slice();
        let mut contents = blake3::Hasher::new();
        while let Some(cr) = bytes.windows(2).position(|pair| pair == b"\r\n") {
            contents.update(&bytes[..cr]);
            bytes = &bytes[cr + 1..];
        }
        contents.update(bytes);
        hash.update(&(name.len() as u64).to_le_bytes());
        hash.update(name.as_bytes());
        hash.update(contents.finalize().as_bytes());
    }
    Ok(hash.finalize())
}
