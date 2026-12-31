//! Bytes as letters that a QR code and a message carry: base64 with the letters of addresses, without padding.

/// The 64 letters in their order. constant: base64url of RFC 4648.
const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// The bytes as letters.
#[must_use]
pub fn written(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for part in bytes.chunks(3) {
        let at = |place: usize| u32::from(part.get(place).copied().unwrap_or(0));
        let all = at(0) << 16 | at(1) << 8 | at(2);
        for place in 0..=part.len() {
            let six = all >> (18 - 6 * place) & 63;
            let letter = usize::try_from(six).ok().and_then(|six| LETTERS.get(six)); // safe-because: below 64
            text.extend(letter.map(|letter| char::from(*letter)));
        }
    }
    text
}

/// The bytes of such letters; none when they are not what `written` makes.
#[must_use]
pub fn read(text: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3 + 2);
    for part in text.as_bytes().chunks(4) {
        let mut all = 0_u32;
        for place in 0..4 {
            let six = match part.get(place) {
                Some(letter) => LETTERS.iter().position(|one| one == letter)?,
                None => 0,
            };
            all = all << 6 | u32::try_from(six).ok()?; // safe-because: below 64
        }
        let [_, first, second, third] = all.to_be_bytes();
        bytes.extend([first, second, third].iter().take(part.len() - 1));
    }
    // One letter alone, or bits that are over, are not of `written`.
    (written(&bytes) == text).then_some(bytes)
}

/// So many bytes of such letters; none when they are others or not so many.
#[must_use]
pub fn read_as<const COUNT: usize>(text: &str) -> Option<[u8; COUNT]> {
    if text.len() != (COUNT * 4).div_ceil(3) {
        return None;
    }
    read(text)?.try_into().ok() // safe-because: another count is no answer
}

#[cfg(test)]
mod tests {
    use super::{read, read_as, written};

    #[test]
    fn bytes_are_written_as_the_standard_has_them_and_read_back() {
        for (bytes, text) in [
            (&b""[..], ""),
            (b"f", "Zg"),
            (b"fo", "Zm8"),
            (b"foo", "Zm9v"),
            (b"foobar", "Zm9vYmFy"),
            (&[0xfb, 0xff, 0xfe], "-__-"),
        ] {
            assert_eq!(written(bytes), text);
            assert_eq!(read(text).as_deref(), Some(bytes));
        }
    }

    #[test]
    fn what_was_not_written_so_is_not_read() {
        for text in ["Z", "Zh", "Zm9v=", "Zm9+", "Zm 9", "Zm9vZ", "é"] {
            assert_eq!(read(text), None, "{text}");
        }
        assert_eq!(read_as::<3>("Zm9v"), Some(*b"foo"));
        assert_eq!(read_as::<3>("Zm8"), None);
        assert_eq!(read_as::<2>("Zm9v"), None);
    }
}
