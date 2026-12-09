use sha2::{Digest, Sha256};

/// Lower-case hexadecimal SHA-256 digest.
///
/// Used for idempotency request fingerprints and for storing refresh tokens as
/// one-way hashes so a database leak cannot be replayed against the API.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut output = String::with_capacity(digest.len() * 2);

    for byte in digest {
        use std::fmt::Write as _;
        let _ = write!(output, "{byte:02x}");
    }

    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn produces_stable_lowercase_hex() {
        let digest = sha256_hex(b"hello");
        assert_eq!(digest.len(), 64);
        assert_eq!(
            digest,
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
    }
}
