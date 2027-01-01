use num_bigint::BigInt;

/// Parses decimal digits with an optional sign, with no limit on magnitude.
pub(crate) fn parse(text: &str) -> Option<BigInt> {
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    // BigInt's own parser also accepts '_' separators, which Stout does not.
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}
