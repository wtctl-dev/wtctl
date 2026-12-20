use wtctl_model::TextLength;

use super::{Context, ValueHandler};
use crate::ChangeError;

/// They work in the name of a domain, a database or a container, in a URL and in
/// a shell. Domain names and some file systems ignore case, so capitals could
/// make two texts the same.
const CHARACTERS: &[u8; 36] = b"abcdefghijklmnopqrstuvwxyz0123456789";

/// The random bytes from here up are thrown away. 256 is not a multiple of 36, so
/// some characters would come up more often.
const BYTE_LIMIT: u8 = 252;

/// A random text that nobody can guess, unless it is short.
pub(super) struct Text {
    pub(super) length: TextLength,
}

impl ValueHandler for Text {
    fn create(&self, _context: &Context<'_>) -> Result<String, ChangeError> {
        Ok(random(self.length)?)
    }

    fn renew(&self, context: &Context<'_>, _old: &str) -> Result<String, ChangeError> {
        self.create(context)
    }
}

fn random(length: TextLength) -> Result<String, getrandom::Error> {
    let length = length.characters();
    let mut text = String::with_capacity(length);
    while text.len() < length {
        let mut bytes = [0; 64];
        getrandom::fill(&mut bytes)?;
        let characters = bytes
            .into_iter()
            .filter(|byte| *byte < BYTE_LIMIT)
            .map(|byte| char::from(CHARACTERS[usize::from(byte) % CHARACTERS.len()]));
        text.extend(characters.take(length - text.len()));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn a_text_has_its_length_and_only_letters_and_digits() {
        for characters in ["1", "8", "64", "1024"] {
            let text = random(TextLength::parse(characters).unwrap()).unwrap();
            assert_eq!(text.len().to_string(), characters);
        }

        // In this many, a character is missing by chance once in far more runs
        // than there will ever be.
        let texts: String = (0..8)
            .map(|_| random(TextLength::LONGEST).unwrap())
            .collect();
        let found: BTreeSet<_> = texts.chars().collect();
        assert_eq!(found, ('0'..='9').chain('a'..='z').collect());
    }
}
