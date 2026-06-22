use std::fmt;

const FNV_1A_64_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_1A_64_PRIME: u64 = 1_099_511_628_211;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Fingerprint(pub u64);

impl Fingerprint {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn from_canonical_str(input: &str) -> Self {
        let mut hash = FNV_1A_64_OFFSET_BASIS;
        for byte in input.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV_1A_64_PRIME);
        }
        Self(hash)
    }

    pub const fn as_u64(self) -> u64 {
        self.0
    }

    pub fn to_hex_string(self) -> String {
        format!("fp:{:016x}", self.0)
    }
}

impl fmt::Display for Fingerprint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hex_string())
    }
}

pub fn fingerprint_lines(input: &str) -> Fingerprint {
    Fingerprint::from_canonical_str(input)
}

#[cfg(test)]
mod tests {
    use crate::{fingerprint::fingerprint_lines, Fingerprint};

    #[test]
    fn fingerprint_formatting_is_fixed_width_lowercase_hex() {
        assert_eq!(
            Fingerprint::new(0x0123_4567_89ab_cdef).to_hex_string(),
            "fp:0123456789abcdef"
        );
    }

    #[test]
    fn same_string_produces_same_fingerprint() {
        assert_eq!(fingerprint_lines("same"), fingerprint_lines("same"));
    }

    #[test]
    fn different_strings_produce_different_fingerprints_for_simple_examples() {
        assert_ne!(fingerprint_lines("alpha"), fingerprint_lines("beta"));
    }

    #[test]
    fn fnv_1a_known_vectors_are_stable() {
        assert_eq!(
            Fingerprint::from_canonical_str("").to_hex_string(),
            "fp:cbf29ce484222325"
        );
        assert_eq!(
            Fingerprint::from_canonical_str("hello").to_hex_string(),
            "fp:a430d84680aabd0b"
        );
    }

    #[test]
    fn fingerprint_does_not_use_default_hasher() {
        let source = include_str!("fingerprint.rs");
        let forbidden = ["Default", "Hasher"].concat();
        assert!(!source.contains(&forbidden));
    }
}
