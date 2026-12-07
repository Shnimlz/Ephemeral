//! Opt-in translation trace, scoped to one shader on its worker thread.
use std::cell::Cell;
use std::fmt::Arguments;
use std::sync::OnceLock;

thread_local! { static ID: Cell<Option<[u8; 16]>> = const { Cell::new(None) }; }

fn filters() -> &'static Vec<String> {
    static FILTER: OnceLock<Vec<String>> = OnceLock::new();
    FILTER.get_or_init(|| {
        std::env::var("EPHEMERAL_SHADER_TRACE")
            .unwrap_or_default()
            .split(',')
            .map(str::trim)
            .filter(|s| s.len() == 16 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_ascii_lowercase)
            .collect()
    })
}

const COMPOSITE: &str = "6318f669e4f17d65";

fn unity_exposure_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("EPHEMERAL_TEST_UNITY_EXPOSURE").is_some_and(|v| v == "1"))
}

pub(super) fn unity_exposure() -> bool {
    unity_exposure_enabled() && ID.get().is_some_and(|id| id == COMPOSITE.as_bytes())
}

fn zero_bloom_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        std::env::var_os("EPHEMERAL_TEST_ZERO_COMPOSITE_BLOOM").is_some_and(|v| v == "1")
    })
}

pub(super) fn zero_bloom() -> bool {
    zero_bloom_enabled() && ID.get().is_some_and(|id| id == COMPOSITE.as_bytes())
}

fn selected(container: &[u8]) -> Option<[u8; 16]> {
    let filters = filters();
    let experiment = unity_exposure_enabled() || zero_bloom_enabled();
    if filters.is_empty() && !experiment {
        return None;
    }
    let hash = blake3::hash(container).to_hex();
    let id = &hash.as_str()[..16];
    (filters.iter().any(|f| f == id) || (experiment && id == COMPOSITE))
        .then(|| id.as_bytes().try_into().unwrap())
}

/// Whether this shader should bypass the persistent translation cache.
pub fn shader_trace_selected(container: &[u8]) -> bool {
    selected(container).is_some()
}

/// Keep a shader's identity while generating a related stage (such as mesh VS).
pub fn with_shader_trace<R>(container: &[u8], run: impl FnOnce() -> R) -> R {
    let _scope = Scope(ID.replace(selected(container)));
    run()
}

struct Scope(Option<[u8; 16]>);
impl Drop for Scope {
    fn drop(&mut self) {
        ID.set(self.0);
    }
}

pub(super) fn event(stage: &str, fields: Arguments<'_>) {
    if let Some(id) = ID.get() {
        eprintln!(
            "SHADER-TRACE {} {stage}: {fields}",
            std::str::from_utf8(&id).unwrap()
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nested_scope_restores_the_shader_on_unwind() {
        let _outer = Scope(ID.replace(Some(*b"30332cf87c4e0eae")));
        let _ = std::panic::catch_unwind(|| {
            let _inner = Scope(ID.replace(None));
            assert!(ID.get().is_none());
            panic!("test unwind");
        });
        assert_eq!(ID.get(), Some(*b"30332cf87c4e0eae"));
    }
}
