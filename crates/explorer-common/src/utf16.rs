// Copyright (c) 2026 Lemxy
// SPDX-License-Identifier: MIT OR Apache-2.0
pub(crate) fn whole_units(bytes: usize) -> usize {
    bytes & !1
}

#[cfg(test)]
mod tests {
    use super::whole_units;

    #[test]
    fn odd_byte_lengths_keep_only_whole_units() {
        assert_eq!(whole_units(0), 0);
        assert_eq!(whole_units(3), 2);
        assert_eq!(whole_units(16), 16);
    }
}
