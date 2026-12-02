//! RFC 6238 TOTP generation compatible with the original `TOTPGenerator.kt`.

use hmac::{Hmac, Mac};
use sha1::Sha1;

pub const TOTP_PERIOD_SECONDS: u64 = 30;
pub const TOTP_DIGITS: u32 = 6;

const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

type HmacSha1 = Hmac<Sha1>;

/// Decode a Base32 secret using the same cleanup rules as the Kotlin implementation.
///
/// ASCII spaces, hyphens, and padding are ignored, and lowercase letters are
/// accepted. Invalid characters and an empty cleaned secret return `None`.
/// Like the Kotlin implementation, incomplete trailing bits are discarded.
pub fn base32_decode(input: &str) -> Option<Vec<u8>> {
    let cleaned = clean_base32(input);
    if cleaned.is_empty() {
        return None;
    }

    let mut output = Vec::with_capacity(cleaned.len() * 5 / 8);
    let mut buffer = 0u32;
    let mut bits_left = 0u32;

    for character in cleaned.chars() {
        let index = BASE32_ALPHABET
            .iter()
            .position(|candidate| u32::from(*candidate) == character as u32)?
            as u32;
        buffer = (buffer << 5) | index;
        bits_left += 5;

        if bits_left >= 8 {
            bits_left -= 8;
            output.push(((buffer >> bits_left) & 0xff) as u8);
        }
    }

    Some(output)
}

/// Validate a Base32 secret using the original Kotlin validation rules.
///
/// Spaces and hyphens are ignored, lowercase is accepted, and `=` is allowed.
/// This deliberately mirrors `TOTPGenerator.isValidBase32`; use
/// [`base32_decode`] when actual decodability is required.
pub fn is_valid_base32(input: &str) -> bool {
    let cleaned: String = input
        .chars()
        .filter(|character| !matches!(character, ' ' | '-'))
        .flat_map(char::to_uppercase)
        .collect();

    !cleaned.is_empty()
        && cleaned.chars().all(|character| {
            character == '='
                || (character.is_ascii() && BASE32_ALPHABET.contains(&(character as u8)))
        })
}

/// Extract and normalize the `secret` query parameter from an `otpauth://` URI.
///
/// The scheme check is case-sensitive, matching `startsWith("otpauth://")` in
/// Kotlin. Percent escapes are decoded, while a literal `+` remains a plus sign
/// (and is therefore not treated as a space).
pub fn extract_secret(otpauth_uri: &str) -> Option<String> {
    let after_scheme = otpauth_uri.strip_prefix("otpauth://")?;
    let without_fragment = after_scheme.split('#').next()?;
    let query = without_fragment.split_once('?')?.1;

    for parameter in query.split('&') {
        let (raw_name, raw_value) = parameter.split_once('=').unwrap_or((parameter, ""));
        let Ok(name) = percent_decode(raw_name) else {
            continue;
        };
        if name != "secret" {
            continue;
        }

        let value = percent_decode(raw_value).ok()?;
        let cleaned = clean_base32(&value);
        if !is_valid_base32(&cleaned) {
            return None;
        }
        return Some(cleaned);
    }

    None
}

/// Generate a six-digit RFC 6238 TOTP using HMAC-SHA1 and a 30-second period.
///
/// `unix_seconds` is an absolute Unix timestamp in seconds. The returned code is
/// always zero-padded to six digits.
pub fn generate(secret: &str, unix_seconds: u64) -> Option<String> {
    let key = base32_decode(secret)?;
    let counter = unix_seconds / TOTP_PERIOD_SECONDS;

    let mut mac = HmacSha1::new_from_slice(&key).ok()?;
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();

    let offset = usize::from(digest[19] & 0x0f);
    let binary = (u32::from(digest[offset] & 0x7f) << 24)
        | (u32::from(digest[offset + 1]) << 16)
        | (u32::from(digest[offset + 2]) << 8)
        | u32::from(digest[offset + 3]);
    let code = binary % 1_000_000;

    Some(format!("{code:0width$}", width = TOTP_DIGITS as usize))
}

/// Seconds remaining in the current TOTP period.
///
/// This matches the Kotlin countdown expression `30 - (unixSeconds % 30)`, so
/// an exact period boundary reports 30 seconds remaining.
pub fn remaining_seconds(unix_seconds: u64) -> u64 {
    TOTP_PERIOD_SECONDS - (unix_seconds % TOTP_PERIOD_SECONDS)
}

fn clean_base32(input: &str) -> String {
    input
        .chars()
        .filter(|character| !matches!(character, ' ' | '-' | '='))
        .flat_map(char::to_uppercase)
        .collect()
}

fn percent_decode(input: &str) -> Result<String, std::string::FromUtf8Error> {
    let bytes = input.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;

    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) =
                (hex_value(bytes[index + 1]), hex_value(bytes[index + 2]))
        {
            decoded.push((high << 4) | low);
            index += 3;
            continue;
        }
        decoded.push(bytes[index]);
        index += 1;
    }

    String::from_utf8(decoded)
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RFC_SECRET: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    #[test]
    fn decodes_rfc_base32_secret() {
        assert_eq!(base32_decode(RFC_SECRET).unwrap(), b"12345678901234567890");
    }

    #[test]
    fn base32_cleanup_matches_kotlin() {
        let formatted = " gezd-gnbv gy3tqojqgezdgnbvgy3tqojq=== ";
        assert_eq!(base32_decode(formatted).unwrap(), b"12345678901234567890");
        assert!(is_valid_base32(formatted));
        assert!(is_valid_base32("jbswy3dpehpk3pxp"));
        assert!(is_valid_base32("JBSWY3DPEHPK3PXP===="));
    }

    #[test]
    fn base32_discards_incomplete_trailing_bits_like_kotlin() {
        assert_eq!(base32_decode("MY"), Some(b"f".to_vec()));
        assert_eq!(base32_decode("A"), Some(Vec::new()));
    }

    #[test]
    fn rejects_invalid_base32_secrets() {
        for invalid in ["", "   ", "---", "=", "JBSWY3DPEHPK3PX8", "01", "abc!"] {
            assert_eq!(base32_decode(invalid), None, "secret: {invalid:?}");
        }
        for invalid in ["", "   ", "---", "JBSWY3DPEHPK3PX8", "01", "abc!"] {
            assert!(!is_valid_base32(invalid), "secret: {invalid:?}");
        }
    }

    #[test]
    fn generates_rfc_6238_sha1_vectors_as_six_digits() {
        // RFC 6238 Appendix B publishes eight-digit values. The app uses the
        // lower six digits, so each expected value is the published value % 10^6.
        let vectors = [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
            (20_000_000_000, "353130"),
        ];

        for (timestamp, expected) in vectors {
            assert_eq!(generate(RFC_SECRET, timestamp).as_deref(), Some(expected));
        }
    }

    #[test]
    fn code_changes_at_the_thirty_second_boundary() {
        assert_eq!(generate(RFC_SECRET, 29), Some("755224".to_owned()));
        assert_eq!(generate(RFC_SECRET, 30), Some("287082".to_owned()));
        assert_eq!(generate(RFC_SECRET, 59), Some("287082".to_owned()));
        assert_eq!(generate(RFC_SECRET, 60), Some("359152".to_owned()));
    }

    #[test]
    fn generate_accepts_normalized_secret_variants() {
        let expected = generate(RFC_SECRET, 1_111_111_109);
        assert_eq!(
            generate("gezd-gnbv gy3tqojqgezdgnbvgy3tqojq===", 1_111_111_109),
            expected
        );
        assert_eq!(generate("invalid!", 59), None);
        assert_eq!(generate("", 59), None);
    }

    #[test]
    fn extracts_secret_from_otpauth_uri() {
        assert_eq!(
            extract_secret("otpauth://totp/Example:user?secret=JBSWY3DPEHPK3PXP&issuer=Example")
                .as_deref(),
            Some("JBSWY3DPEHPK3PXP")
        );
        assert_eq!(
            extract_secret("otpauth://totp?issuer=Example&secret=jbswy3dpehpk3pxp").as_deref(),
            Some("JBSWY3DPEHPK3PXP")
        );
        assert_eq!(
            extract_secret("otpauth://totp?secret=JBSWY3%2DDPEHPK3PXP%20%3D%3D%3D").as_deref(),
            Some("JBSWY3DPEHPK3PXP")
        );
        assert_eq!(
            extract_secret("otpauth://totp?%73ecret=JBSWY3DPEHPK3PXP").as_deref(),
            Some("JBSWY3DPEHPK3PXP")
        );
    }

    #[test]
    fn uri_extraction_uses_the_first_secret_parameter() {
        assert_eq!(
            extract_secret("otpauth://totp?secret=JBSWY3DPEHPK3PXP&secret=INVALID!").as_deref(),
            Some("JBSWY3DPEHPK3PXP")
        );
    }

    #[test]
    fn rejects_invalid_or_missing_uri_secrets() {
        for uri in [
            "https://example.com/?secret=JBSWY3DPEHPK3PXP",
            "OTPAUTH://totp?secret=JBSWY3DPEHPK3PXP",
            "otpauth://totp",
            "otpauth://totp?issuer=Example",
            "otpauth://totp?secret=",
            "otpauth://totp?secret=INVALID%21",
            "otpauth://totp?secret=JBSWY3DPEHPK3PX8",
            "otpauth://totp?secret=JBSWY3DPEHPK3PXP+",
            "otpauth://totp?secret=%FF",
        ] {
            assert_eq!(extract_secret(uri), None, "uri: {uri:?}");
        }
    }

    #[test]
    fn remaining_seconds_matches_kotlin_countdown() {
        for (timestamp, expected) in [(0, 30), (1, 29), (29, 1), (30, 30), (59, 1)] {
            assert_eq!(remaining_seconds(timestamp), expected);
        }
    }
}
