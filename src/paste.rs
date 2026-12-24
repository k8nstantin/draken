//! What pasted text and dropped files become before a program gets them.

use std::path::Path;

/// What stands in a word of a shell as it is, beside letters and digits. constant: none of them means anything to zsh,
/// bash or fish inside of a path that begins at the top of the disk.
const BARE: &str = "/._-+,:@%=";

/// A paste above the limit; none of it is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLarge {
    /// How large it was.
    pub bytes: usize,
}

/// Why the path of a file cannot be pasted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unfit {
    /// A character in it would act as a key, such as a line break.
    ControlCharacter,
    /// Its name is not text.
    NotText,
}

/// A path as one word of a shell: a backslash stands before what a shell would take for something else.
///
/// # Errors
/// When no word can stand for the path without pressing a key or changing it.
pub fn shell_word(path: &Path) -> Result<String, Unfit> {
    let text = path.to_str().ok_or(Unfit::NotText)?;
    if text.contains(char::is_control) {
        return Err(Unfit::ControlCharacter);
    }
    let mut word = String::with_capacity(text.len());
    for char in text.chars() {
        if char.is_ascii() && !char.is_ascii_alphanumeric() && !BARE.contains(char) {
            word.push('\\');
        }
        word.push(char);
    }
    Ok(word)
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
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;

    #[test]
    fn a_path_is_one_word_of_a_shell() {
        for (path, word) in [
            ("/tmp/a.png", "/tmp/a.png"),
            ("/a/b_c-d+e,f:g@h%i=j.k", "/a/b_c-d+e,f:g@h%i=j.k"),
            ("/tmp/my cat.png", r"/tmp/my\ cat.png"),
            ("/tmp/it's \"it\"", r#"/tmp/it\'s\ \"it\""#),
            ("/tmp/$HOME (1)[2]{3}", r"/tmp/\$HOME\ \(1\)\[2\]\{3\}"),
            (r"/tmp/a\b", r"/tmp/a\\b"),
            ("/tmp/Grüße 猫", r"/tmp/Grüße\ 猫"),
        ] {
            assert_eq!(shell_word(Path::new(path)).as_deref(), Ok(word));
        }
    }

    #[test]
    fn a_path_that_would_press_a_key_or_is_no_text_is_refused() {
        for path in [
            "/tmp/a\nb",
            "/tmp/a\rb",
            "/tmp/a\tb",
            "/tmp/a\u{1b}b",
            "/tmp/a\u{7f}",
            "/a\u{9b}b",
        ] {
            assert_eq!(
                shell_word(Path::new(path)),
                Err(Unfit::ControlCharacter),
                "{path:?}"
            );
        }
        let broken = Path::new(OsStr::from_bytes(b"/tmp/\xff"));
        assert_eq!(shell_word(broken), Err(Unfit::NotText));
    }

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
