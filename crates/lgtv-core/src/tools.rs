//! Small string helpers ported from the C++ code.

/// Split `input` into words at any of the (ASCII) characters in `token`.
/// A word that starts with `"` runs until the next `"` and the quotes are removed.
///
/// Port of: Common/tools.cpp tools::stringsplit()
pub fn stringsplit(input: &str, token: &str) -> Vec<String> {
    let tokens = token.as_bytes();
    let is_token = |b: u8| tokens.contains(&b);
    let mut result = Vec::new();

    let mut s: &str = input;
    if let Some(first) = find_first_not_of(s, &is_token, 0) {
        s = &s[first..];
    }
    while !s.is_empty() {
        if s.as_bytes()[0] == b'"' {
            // quotation marks
            match s[1..].find('"').map(|i| i + 1) {
                Some(index) => {
                    // PORT-NOTE: C++ tests `index - 2 > 0` on a size_t, which is false only
                    // for index == 2. So `"a"` (a one-character quoted word) is dropped,
                    // while `""` yields an empty word. Kept as is.
                    if index != 2 {
                        result.push(s[1..index].to_string());
                    }
                    s = match find_first_not_of(s, &is_token, index + 1) {
                        Some(next) => &s[next..],
                        None => "",
                    };
                }
                None => {
                    result.push(s.to_string());
                    s = "";
                }
            }
        } else {
            // not quotation marks
            match s.bytes().position(is_token) {
                Some(index) => {
                    result.push(s[..index].to_string());
                    s = match find_first_not_of(s, &is_token, index + 1) {
                        Some(next) => &s[next..],
                        None => "",
                    };
                }
                None => {
                    result.push(s.to_string());
                    s = "";
                }
            }
        }
    }
    result
}

/// Byte index of the first character at or after `from` that is not a token.
/// Always a char boundary, because tokens are ASCII.
fn find_first_not_of(s: &str, is_token: &impl Fn(u8) -> bool, from: usize) -> Option<usize> {
    s.as_bytes()
        .get(from..)?
        .iter()
        .position(|&b| !is_token(b))
        .map(|p| p + from)
}

/// The C runtime's `atoi()`, as used for numeric arguments throughout Console.cpp:
/// skips leading whitespace, accepts one optional sign, reads digits until the first
/// non-digit. Anything unparseable gives 0. Saturates at the `i32` limits on overflow,
/// like MSVC's implementation.
pub fn atoi(text: &str) -> i32 {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r') {
        i += 1;
    }
    let mut negative = false;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        negative = b[i] == b'-';
        i += 1;
    }
    let limit = i64::from(i32::MAX) + 1;
    let mut value: i64 = 0;
    while i < b.len() && b[i].is_ascii_digit() {
        value = (value * 10 + i64::from(b[i] - b'0')).min(limit);
        i += 1;
    }
    let value = if negative { -value } else { value };
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Case-insensitive lookup of `argument` in a space-separated list of valid values.
/// Returns the value as spelled in the list (e.g. `hgig` → `HGIG`), or "" if not found.
///
/// Port of: LGTV Companion Console/Console.cpp ValidateArgument()
pub fn validate_argument(argument: &str, validation_list: &str) -> String {
    if argument.is_empty() {
        return String::new();
    }
    let argument = argument.to_ascii_lowercase();
    stringsplit(validation_list, " ")
        .into_iter()
        .find(|item| item.to_ascii_lowercase() == argument)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(s: &str) -> Vec<String> {
        stringsplit(s, " ")
    }

    #[test]
    fn stringsplit_plain_words() {
        assert_eq!(split("a b  c"), ["a", "b", "c"]);
        assert_eq!(split("  lead and trail  "), ["lead", "and", "trail"]);
        assert_eq!(split(""), Vec::<String>::new());
        // all separators: C++ returns one empty word
        assert_eq!(split("   "), [""]);
    }

    #[test]
    fn stringsplit_quotes() {
        assert_eq!(split("x \"two words\" y"), ["x", "two words", "y"]);
        assert_eq!(split("\"unterminated rest"), ["\"unterminated rest"]);
        assert_eq!(split("\"\" z"), ["", "z"]);
        // C++ quirk: a quoted single character is dropped
        assert_eq!(split("\"a\" z"), ["z"]);
    }

    #[test]
    fn stringsplit_dots() {
        assert_eq!(stringsplit("192.168.1.10", "."), ["192", "168", "1", "10"]);
    }

    #[test]
    fn atoi_like_c() {
        assert_eq!(atoi("42"), 42);
        assert_eq!(atoi("  -17xyz"), -17);
        assert_eq!(atoi("+5"), 5);
        assert_eq!(atoi("abc"), 0);
        assert_eq!(atoi(""), 0);
        assert_eq!(atoi("- 5"), 0);
        assert_eq!(atoi("99999999999"), i32::MAX);
        assert_eq!(atoi("-99999999999"), i32::MIN);
    }

    #[test]
    fn validate_argument_returns_canonical_spelling() {
        assert_eq!(validate_argument("hgig", "on off HGIG"), "HGIG");
        assert_eq!(validate_argument("OFF", "on off HGIG"), "off");
        assert_eq!(validate_argument("nope", "on off HGIG"), "");
        assert_eq!(validate_argument("", "on off"), "");
    }
}
