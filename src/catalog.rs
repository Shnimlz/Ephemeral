use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::path::Path;

#[derive(Deserialize)]
struct Shader {
    stage: String,
    #[serde(default)]
    mesh_compute: Option<serde::de::IgnoredAny>,
    #[serde(default)]
    wave64_emulated: bool,
}

#[derive(Default)]
struct Summary {
    stages: BTreeMap<String, usize>,
    mesh_compute: usize,
    wave64_emulated: usize,
}

pub fn inspect(root: &Path, verify_files: bool) -> Result<(), String> {
    let primary = read_index(root, verify_files)?;
    let library = read_index(&root.join("library"), verify_files)?;
    println!("Catálogo SPIR-V de Gaby");
    print_summary("Principal", &primary);
    print_summary("Biblioteca", &library);
    if verify_files {
        println!("Cabeceras SPIR-V verificadas.");
    }
    Ok(())
}

fn read_index(dir: &Path, verify_files: bool) -> Result<Summary, String> {
    let path = dir.join("index.json");
    let file = File::open(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let shaders: BTreeMap<String, Shader> = serde_json::from_reader(BufReader::new(file))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut summary = Summary::default();
    for (name, shader) in shaders {
        if !valid_key(&name) {
            return Err(format!("{}: clave de shader inválida", path.display()));
        }
        if verify_files {
            let module = dir.join(format!("{name}.spv"));
            verify_module(&module).map_err(|e| format!("{}: {e}", module.display()))?;
        }
        *summary.stages.entry(shader.stage).or_default() += 1;
        summary.mesh_compute += usize::from(shader.mesh_compute.is_some());
        summary.wave64_emulated += usize::from(shader.wave64_emulated);
    }
    Ok(summary)
}

fn valid_key(key: &str) -> bool {
    !matches!(key, "" | "." | "..")
        && !key.contains(['/', '\\', ':'])
        && !key.chars().any(char::is_control)
}

fn verify_module(path: &Path) -> io::Result<()> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let mut header = [0u8; 20];
    file.read_exact(&mut header)?;
    if size % 4 != 0 || header[..4] != [0x03, 0x02, 0x23, 0x07] {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "cabecera SPIR-V inválida",
        ));
    }
    Ok(())
}

fn print_summary(label: &str, summary: &Summary) {
    let total: usize = summary.stages.values().sum();
    println!("{label}: {total} módulos");
    for (stage, count) in &summary.stages {
        println!("  {stage:<3} {count:>6}");
    }
    println!("  mesh mediante compute: {}", summary.mesh_compute);
    println!("  wave64 emulada: {}", summary.wave64_emulated);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_accepts_mesh_metadata_and_defaults_missing_flags() {
        let mesh: Shader = serde_json::from_str(
            r#"{"stage":"ms","mesh_compute":{"slot_bytes":64},"wave64_emulated":true}"#,
        )
        .unwrap();
        let library: Shader = serde_json::from_str(r#"{"stage":"cs"}"#).unwrap();
        assert!(mesh.mesh_compute.is_some() && mesh.wave64_emulated);
        assert!(library.mesh_compute.is_none() && !library.wave64_emulated);
    }

    #[test]
    fn keys_cannot_escape_the_catalog() {
        for key in ["", ".", "..", "../outside", "dir\\file", "Z:drive"] {
            assert!(!valid_key(key), "{key}");
        }
        assert!(valid_key("!shader~17"));
    }
}
