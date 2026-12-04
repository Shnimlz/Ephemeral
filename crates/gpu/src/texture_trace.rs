//! Address filter shared by the XMem, DirectStorage and GPU diagnostics.

use std::ops::Range;
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn range() -> Option<&'static Range<u64>> {
    static RANGE: OnceLock<Option<Range<u64>>> = OnceLock::new();
    RANGE
        .get_or_init(|| {
            let value = std::env::var("EPHEMERAL_TEXTURE_TRACE").ok()?;
            let range = parse_range(&value);
            if range.is_none() {
                tracing::warn!(
                    "EPHEMERAL_TEXTURE_TRACE expects a hexadecimal address and byte count"
                );
            }
            range
        })
        .as_ref()
}

fn parse_range(value: &str) -> Option<Range<u64>> {
    let (start, len) = value.split_once('+')?;
    let hex = |s: &str| u64::from_str_radix(s.strip_prefix("0x").unwrap_or(s), 16).ok();
    let start = hex(start)?;
    let len = hex(len)?;
    (len != 0).then_some(start..start.checked_add(len)?)
}

pub fn overlaps(at: u64, bytes: u64) -> bool {
    range().is_some_and(|r| bytes != 0 && at < r.end && r.start < at.saturating_add(bytes))
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texture_ranges_are_nonempty_and_do_not_wrap() {
        assert_eq!(
            parse_range("0x644e60000+0x10000"),
            Some(0x644e60000..0x644e70000)
        );
        assert_eq!(parse_range("644e60000"), None);
        assert_eq!(parse_range("1+0"), None);
        assert_eq!(parse_range("ffffffffffffffff+1"), None);
    }
}
