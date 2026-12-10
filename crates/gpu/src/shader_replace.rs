//! Runtime hand-written HLSL shader replacement (`shader-replace/` folder).
//!
//! Ported from `victory-rx580` (`27342e9`, `GPL-3.0-or-later`), adapted from
//! `larp` / `larp-gtx-edition` for `ephemeral-gpu`'s `HostShader` binding ABI.
//!
//! ## Activation (default OFF)
//! - `EPHEMERAL_SHADER_REPLACE=1` (or `<folder>`): enable from startup,
//!   loading `<16hex>.<compute|vertex|pixel|mesh>.dxil` files from
//!   `<exe_dir>/shader-replace` (or the specified folder).
//! - `EPHEMERAL_SHADER_REPLACE_ANY_WAVE=1` (or `RADV_DEBUG=wave64`): allows
//!   wave64-authored replacements on GPUs whose `WaveLaneCountMin < 64`
//!   (e.g. RDNA1/2/3).

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

use ephemeral_shader::emit::{HostShader, ROOT_CBV_SPACE, SAMPLER_SPACE, USER_DATA_SPACE};
use ephemeral_shader::{Container, DxilProgram, FourCC, ShaderKind};

const STAGES: [(&str, ShaderKind); 4] = [
    ("vertex", ShaderKind::Vertex),
    ("pixel", ShaderKind::Pixel),
    ("compute", ShaderKind::Compute),
    ("mesh", ShaderKind::Mesh),
];

/// One `PSV0` resource binding record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Binding {
    /// PSV resource type: 1 sampler, 2 CBV, 4 raw SRV, 7 raw UAV, etc.
    kind: u32,
    space: u32,
    lower: u32,
    upper: u32,
}

impl fmt::Display for Binding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let letter = match self.kind {
            1 => "s",
            2 => "b",
            3 | 4 | 5 => "t",
            6 | 7 | 8 => "u",
            _ => "?",
        };
        let detail = match self.kind {
            1 => "sampler",
            2 => "CBV",
            3 => "typed SRV",
            4 => "raw SRV",
            5 => "structured SRV",
            6 => "typed UAV",
            7 => "raw UAV",
            8 => "structured UAV",
            _ => "unknown resource",
        };
        if self.lower == self.upper {
            write!(f, "{letter}{} space{} ({detail})", self.lower, self.space)
        } else {
            write!(
                f,
                "{letter}{}..{} space{} ({detail})",
                self.lower, self.upper, self.space
            )
        }
    }
}

struct File {
    path: PathBuf,
    bytes: Vec<u8>,
    bindings: Vec<Binding>,
}

static FOLDER: OnceLock<HashMap<(String, &'static str), File>> = OnceLock::new();
static READY: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);

/// Whether `EPHEMERAL_SHADER_REPLACE` is active (default OFF).
#[inline(always)]
pub(crate) fn on() -> bool {
    static ENV: OnceLock<bool> = OnceLock::new();
    *ENV.get_or_init(|| {
        let Some(val) = std::env::var_os("EPHEMERAL_SHADER_REPLACE") else {
            return false;
        };
        let s = val.to_string_lossy();
        let trimmed = s.trim();
        !trimmed.is_empty() && !matches!(trimmed, "0" | "false" | "off" | "no" | "FALSE" | "OFF")
    })
}

fn explicit_folder() -> Option<PathBuf> {
    let val = std::env::var_os("EPHEMERAL_SHADER_REPLACE")?;
    let s = val.to_string_lossy();
    let trimmed = s.trim();
    if trimmed.is_empty()
        || matches!(
            trimmed,
            "0" | "1"
                | "true"
                | "false"
                | "on"
                | "off"
                | "yes"
                | "no"
                | "TRUE"
                | "FALSE"
                | "ON"
                | "OFF"
        )
    {
        return None;
    }
    Some(PathBuf::from(val))
}

fn find_folder() -> Option<PathBuf> {
    if let Some(dir) = explicit_folder() {
        return Some(dir);
    }
    let exe = std::env::current_exe().ok()?;
    let at = exe.parent()?;
    [Some(at), at.parent(), at.parent().and_then(Path::parent)]
        .into_iter()
        .flatten()
        .map(|d| d.join("shader-replace"))
        .find(|d| d.is_dir())
}

fn folder() -> &'static HashMap<(String, &'static str), File> {
    FOLDER.get_or_init(|| {
        let Some(dir) = find_folder() else {
            tracing::debug!("shader replacements: no shader-replace folder found");
            return HashMap::new();
        };
        read_dir(&dir)
    })
}

fn read_dir(dir: &Path) -> HashMap<(String, &'static str), File> {
    let mut files = HashMap::new();
    let entries = match std::fs::read_dir(dir) {
        Ok(e) => e,
        Err(e) => {
            tracing::warn!(folder = %dir.display(), error = %e, "shader replacements: folder unreadable");
            return files;
        }
    };
    let mut paths: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|ext| ext == "dxil"))
        .collect();
    paths.sort();
    let mut refused = 0u64;
    for path in paths {
        match load(&path) {
            Ok((key, file)) => {
                files.insert(key, file);
            }
            Err(why) => {
                refused += 1;
                tracing::warn!(
                    file = %path.display(),
                    "shader replacement refused: {why}; the translation is used"
                );
            }
        }
    }
    if refused > 0 {
        REFUSED.fetch_add(refused, Relaxed);
    }
    if !files.is_empty() || refused > 0 {
        tracing::info!(
            folder = %dir.display(),
            usable = files.len(),
            refused,
            active = on(),
            "shader replacements: folder read"
        );
    }
    files
}

/// Parses `<16 lower-case hex digits>.<stage><suffix>`.
fn key(name: &str, suffix: &str) -> Option<(String, &'static str, ShaderKind)> {
    name.strip_suffix(suffix)
        .and_then(|stem| stem.split_once('.'))
        .filter(|(hash, _)| {
            hash.len() == 16 && hash.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
        })
        .and_then(|(hash, stage)| {
            STAGES
                .iter()
                .find(|s| s.0 == stage)
                .map(|s| (hash.to_owned(), s.0, s.1))
        })
}

fn load(path: &Path) -> Result<((String, &'static str), File), String> {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    let Some((hash, stage, kind)) = key(name, ".dxil") else {
        return Err(
            "not named <16 lower-case hex digits>.<vertex|pixel|compute|mesh>.dxil".to_owned(),
        );
    };
    let bytes = std::fs::read(path).map_err(|e| format!("unreadable: {e}"))?;
    let file = parse_container(path.to_owned(), bytes, stage, kind)?;
    Ok(((hash, stage), file))
}

fn parse_container(
    path: PathBuf,
    bytes: Vec<u8>,
    stage: &'static str,
    kind: ShaderKind,
) -> Result<File, String> {
    let c = Container::parse(&bytes).map_err(|e| format!("container does not parse ({e})"))?;
    let declared_size = bytes
        .get(0x18..0x1c)
        .map(|b| u32::from_le_bytes(b.try_into().expect("4 bytes")) as usize)
        .ok_or_else(|| "container header truncated".to_owned())?;
    if declared_size != bytes.len() {
        return Err(format!(
            "{} bytes, container header says {declared_size}",
            bytes.len()
        ));
    }
    let part = c
        .part(FourCC::DXIL)
        .ok_or_else(|| "container without a DXIL part".to_owned())?;
    let program =
        DxilProgram::parse(part.data).map_err(|e| format!("DXIL part does not parse: {e}"))?;
    if program.kind != kind {
        return Err(format!("a {:?} program, named {stage}", program.kind));
    }
    if c.part(FourCC::RTS0).is_some() {
        return Err(
            "it has a root signature of its own (RTS0); the host's is made from the translation"
                .to_owned(),
        );
    }
    let bindings = parse_psv0_bindings(&c)?;
    Ok(File {
        path,
        bytes,
        bindings,
    })
}

/// Parses resource binding records from the `PSV0` container part.
fn parse_psv0_bindings(c: &Container<'_>) -> Result<Vec<Binding>, String> {
    let psv = c
        .part(FourCC::PSV0)
        .ok_or_else(|| "no PSV0 part: its bindings cannot be checked".to_owned())?
        .data;
    let word = |at: usize| {
        psv.get(at..at + 4)
            .map(|b| u32::from_le_bytes(b.try_into().expect("4 bytes")))
            .ok_or_else(|| "PSV0 part cut short".to_owned())
    };
    let info = word(0)? as usize;
    let count = word(4 + info)? as usize;
    if count == 0 {
        return Ok(Vec::new());
    }
    let stride = word(8 + info)? as usize;
    if stride < 16 {
        return Err(format!("PSV0 resource records of {stride} bytes"));
    }
    (0..count)
        .map(|i| {
            let at = 12 + info + i * stride;
            Ok(Binding {
                kind: word(at)?,
                space: word(at + 4)?,
                lower: word(at + 8)?,
                upper: word(at + 12)?,
            })
        })
        .collect()
}

/// Whether our host root signature for `host` declares register `register` of
/// binding `b`'s kind.
fn declared(host: &HostShader, b: &Binding, register: u32) -> bool {
    let root = |slots: &[u8]| {
        b.space == ROOT_CBV_SPACE && u8::try_from(register).is_ok_and(|r| slots.contains(&r))
    };
    match b.kind {
        2 => {
            (b.space == USER_DATA_SPACE && register == 0 && host.user_data_dwords() > 0)
                || root(&host.root_cbvs)
        }
        4 => root(&host.root_srvs),
        7 => root(&host.root_uavs),
        1 => b.space == SAMPLER_SPACE && (register as usize) < host.static_samplers.len(),
        _ => false,
    }
}

fn validate_bindings(host: &HostShader, bindings: &[Binding]) -> Result<(), Binding> {
    for &b in bindings {
        let unbounded = b.upper < b.lower || b.upper - b.lower >= 256;
        if unbounded || (b.lower..=b.upper).any(|r| !declared(host, &b, r)) {
            return Err(b);
        }
    }
    Ok(())
}

/// Formats `host`'s declared binding interface for diagnostics.
fn interface(host: &HostShader) -> String {
    let slots = |s: &[u8]| s.iter().map(u8::to_string).collect::<Vec<_>>().join(",");
    format!(
        "user_data b0 space0 {} dwords; root_cbvs b space1 [{}]; raw_srvs t space1 [{}]; raw_uavs u space1 [{}]; static_samplers s0..s{} space0",
        host.user_data_dwords(),
        slots(&host.root_cbvs),
        slots(&host.root_srvs),
        slots(&host.root_uavs),
        host.static_samplers.len() as i64 - 1,
    )
}

fn wave64_host_ok() -> bool {
    static ALLOW: OnceLock<bool> = OnceLock::new();
    *ALLOW.get_or_init(|| {
        let env_any = std::env::var_os("EPHEMERAL_SHADER_REPLACE_ANY_WAVE")
            .is_some_and(|v| matches!(v.to_string_lossy().trim(), "1" | "true" | "on"));
        let radv_wave64 = std::env::var("RADV_DEBUG")
            .ok()
            .is_some_and(|v| v.split(',').any(|t| t.trim() == "wave64"));
        env_any || radv_wave64
    })
}

/// Looks up and validates a replacement DXIL container for `(hash, stage)`
/// against `host`'s binding interface.
pub(crate) fn lookup(hash: &str, stage: &'static str, host: &HostShader) -> Option<&'static [u8]> {
    if !on() {
        return None;
    }
    let files = folder();
    if files.is_empty() {
        return None;
    }
    let file = files.get(&(hash.to_owned(), stage))?;
    if !wave64_host_ok() {
        REFUSED.fetch_add(1, Relaxed);
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            tracing::warn!(
                "hand-written shader replacements refused on wave32-capable host; \
                 set RADV_DEBUG=wave64 or EPHEMERAL_SHADER_REPLACE_ANY_WAVE=1 to test them"
            );
        });
        return None;
    }
    if let Err(b) = validate_bindings(host, &file.bindings) {
        REFUSED.fetch_add(1, Relaxed);
        tracing::warn!(
            hash,
            stage,
            file = %file.path.display(),
            "shader replacement refused: it binds {b}, which the host does not declare (declares: {})",
            interface(host)
        );
        return None;
    }
    READY.fetch_add(1, Relaxed);
    tracing::info!(
        hash,
        stage,
        file = %file.path.display(),
        size = file.bytes.len(),
        "shader replacement validated and ready"
    );
    Some(&file.bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn key_requires_16_hex_digits_and_known_stage() {
        assert_eq!(
            key("a1f6cdf8874960a9.compute.dxil", ".dxil"),
            Some((
                "a1f6cdf8874960a9".to_owned(),
                "compute",
                ShaderKind::Compute
            ))
        );
        assert_eq!(key("A1F6CDF8874960A9.compute.dxil", ".dxil"), None);
        assert_eq!(key("short.compute.dxil", ".dxil"), None);
        assert_eq!(key("a1f6cdf8874960a9.hull.dxil", ".dxil"), None);
    }
}
