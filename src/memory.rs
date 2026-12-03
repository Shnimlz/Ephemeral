// SPDX-License-Identifier: GPL-3.0-or-later

use std::alloc::Layout;

const ALIGNMENT_SHIFT: u64 = 24;

/// Based on VIctory-xmem's xmem.rs at 241c79e303e197dc0184323fbf0cd8dc82a3eb6e.
/// Computes the allocation layout, including room for the allocation header.
pub fn xmem_layout(size: usize, attributes: u64) -> Option<Layout> {
    let align = 1usize << (attributes >> ALIGNMENT_SHIFT & 0x1f).max(4);
    Layout::from_size_align(size.checked_add(align)?, align).ok()
}

/// Adapted from victory-low-end's shadow.rs at 738b5f9cc39e2fb17dcf92494efc1ef430f03ba3.
/// Callers select the policy once per adapter, based on its measured allocation behavior.
pub fn copy_capacity(used: u64, rounded: u64, trim_at_64k: bool) -> Option<u64> {
    const BELOW: u64 = (64 << 10) - 256;
    if used > rounded {
        return None;
    }
    Some(if trim_at_64k && used <= BELOW {
        rounded.min(BELOW)
    } else {
        rounded
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xmem_preserves_alignment_and_rejects_overflow() {
        let default = xmem_layout(1024, 0).unwrap();
        assert_eq!((default.size(), default.align()), (1040, 16));
        let aligned = xmem_layout(1024, 12 << ALIGNMENT_SHIFT).unwrap();
        assert_eq!((aligned.size(), aligned.align()), (5120, 4096));
        assert!(xmem_layout(usize::MAX, 0).is_none());
    }

    #[test]
    fn copy_policy_keeps_the_full_payload_and_is_opt_in() {
        assert_eq!(copy_capacity(65280, 65536, false), Some(65536));
        assert_eq!(copy_capacity(65280, 65536, true), Some(65280));
        assert_eq!(copy_capacity(65281, 65536, true), Some(65536));
        assert_eq!(copy_capacity(4096, 4096, true), Some(4096));
        assert_eq!(copy_capacity(4097, 4096, true), None);
    }
}
