use std::fmt;

use zeroize::Zeroizing;

/// The camera login has 32 bytes for the code.
const MAX_LENGTH: usize = 32;

/// The printer's access code. It is wiped from memory when dropped and never shows up in `Debug`.
#[derive(Clone)]
pub struct AccessCode(Zeroizing<String>);

impl AccessCode {
    /// Returns `None` when the text cannot be an access code.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let valid = !text.is_empty()
            && text.len() <= MAX_LENGTH
            && text.bytes().all(|byte| byte.is_ascii_graphic());
        valid.then(|| Self(Zeroizing::new(text.to_owned())))
    }

    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for AccessCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccessCode(***)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_hides_the_code() {
        let code = AccessCode::parse(" 12345678\r\n").unwrap();
        assert_eq!(code.expose(), "12345678");
        assert_eq!(format!("{code:?}"), "AccessCode(***)");
    }

    #[test]
    fn rejects_what_would_break_a_login() {
        for text in ["", "  ", "12 34", "12\r\n34", "é1234567", &"1".repeat(33)] {
            assert!(AccessCode::parse(text).is_none(), "{text:?}");
        }
    }
}
