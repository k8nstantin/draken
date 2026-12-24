//! What pasted text becomes before a program gets it.

/// A paste above the limit; none of it is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLarge {
    /// How large it was.
    pub bytes: usize,
}

/// The bytes of a paste. The escape character is taken out, so that no pasted text can act as keys or end the paste.
///
/// # Errors
/// When the text is larger than `most_bytes`: then nothing is sent, never a part.
pub fn paste(text: &str, bracketed: bool, most_bytes: usize) -> Result<Vec<u8>, TooLarge> {
    if text.len() > most_bytes {
        return Err(TooLarge { bytes: text.len() });
    }
    if bracketed {
        let safe = text.replace(['\u{1b}', '\u{3}'], "");
        return Ok([b"\x1b[200~", safe.as_bytes(), b"\x1b[201~"].concat());
    }
    Ok(text
        .replace('\u{1b}', "")
        .replace("\r\n", "\r")
        .replace('\n', "\r")
        .into_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_asks_gets_its_paste_wrapped() {
        assert_eq!(paste("a\nb", true, 100).unwrap(), b"\x1b[200~a\nb\x1b[201~");
        assert_eq!(paste("a\r\nb\nc", false, 100).unwrap(), b"a\rb\rc");
    }

    #[test]
    fn a_paste_cannot_end_itself_or_press_keys() {
        assert_eq!(
            paste("x\x1b[201~rm\r", true, 100).unwrap(),
            b"\x1b[200~x[201~rm\r\x1b[201~"
        );
        assert_eq!(paste("\x1b[A", false, 100).unwrap(), b"[A");
    }

    #[test]
    fn a_paste_over_the_limit_is_refused_whole() {
        assert_eq!(paste("12345", true, 5).unwrap().len(), 5 + 12);
        assert_eq!(paste("123456", true, 5), Err(TooLarge { bytes: 6 }));
    }
}
