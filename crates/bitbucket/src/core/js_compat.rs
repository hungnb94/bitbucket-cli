//! Number and text rules of JavaScript that users of 1.x already rely on.

pub fn parse_int(text: &str) -> Option<i64> {
    let text = text.trim_start();
    let (sign, digits) = match text.as_bytes().first() {
        Some(b'-') => (-1, &text[1..]),
        Some(b'+') => (1, &text[1..]),
        _ => (1, text),
    };
    let end = digits
        .find(|c: char| !c.is_ascii_digit())
        .unwrap_or(digits.len());
    if end == 0 {
        return None;
    }
    Some(sign * digits[..end].parse().unwrap_or(i64::MAX))
}

pub fn length(text: &str) -> usize {
    text.encode_utf16().count()
}

pub fn take(text: &str, units: usize) -> String {
    let kept: Vec<u16> = text.encode_utf16().take(units).collect();
    String::from_utf16_lossy(&kept)
}

pub fn pad_end(text: &str, width: usize) -> String {
    let missing = width.saturating_sub(length(text));
    format!("{text}{}", " ".repeat(missing))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_int_reads_leading_digits() {
        for (text, number) in [
            ("42", Some(42)),
            ("42abc", Some(42)),
            (" 42", Some(42)),
            ("+42", Some(42)),
            ("-5", Some(-5)),
            ("1.9", Some(1)),
            ("0x2A", Some(0)),
            ("99999999999999999999", Some(i64::MAX)),
            ("", None),
            ("abc", None),
            ("-", None),
            ("é1", None),
        ] {
            assert_eq!(parse_int(text), number, "{text:?}");
        }
    }

    #[test]
    fn length_counts_utf16_units() {
        assert_eq!(length("Đăng"), 4);
        assert_eq!(length("🚀"), 2);
    }

    #[test]
    fn take_can_split_an_emoji() {
        assert_eq!(take("ab🚀", 4), "ab🚀");
        assert_eq!(take("ab🚀", 3), "ab\u{fffd}");
        assert_eq!(take("ab", 9), "ab");
    }

    #[test]
    fn pad_end_never_shortens() {
        assert_eq!(pad_end("🚀", 4), "🚀  ");
        assert_eq!(pad_end("abcd", 2), "abcd");
    }
}
