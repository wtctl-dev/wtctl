use std::fmt;

/// Identifies something wtctl keeps track of, such as a project.
///
/// It is eight lower-case letters and digits, and starts with a letter. It can
/// then be part of the name of a database or a container: it is short, it has
/// no capitals, and nothing takes it for a number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Id(String);

impl Id {
    /// Makes an ID out of random bytes. Every ID is as likely as any other.
    #[must_use]
    pub fn from_random(bytes: [u8; 8]) -> Self {
        const CHARACTERS: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";
        const LETTERS: u64 = 26;

        // One number instead of a byte for each character, because 256 is not
        // a multiple of 36, and some characters would come up more often.
        let mut rest = u64::from_le_bytes(bytes);
        let mut id = String::with_capacity(8);
        for count in [LETTERS, 36, 36, 36, 36, 36, 36, 36] {
            let [index, ..] = (rest % count).to_le_bytes();
            id.push(char::from(CHARACTERS[usize::from(index)]));
            rest /= count;
        }
        Self(id)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn any_bytes_give_the_right_form() {
        let all = [
            [0; 8],
            [u8::MAX; 8],
            // The last letter, then only digits.
            (26 * 36_u64.pow(7) - 1).to_le_bytes(),
            [7, 99, 200, 13, 54, 181, 32, 240],
        ];
        for bytes in all {
            let id = Id::from_random(bytes).to_string();
            assert_eq!(id.len(), 8, "{id}");
            assert!(id.starts_with(|c: char| c.is_ascii_lowercase()), "{id}");
            assert!(
                id.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()),
                "{id}"
            );
        }
    }
}
