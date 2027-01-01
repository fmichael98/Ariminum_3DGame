//! Passwords and signatures: Argon2 for the first, HMAC for the others.

use argon2::password_hash::rand_core::{OsRng, RngCore};
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Argon2, password_hash};
use ariminum_core::ports::{Locksmith, Outside};
use hmac::{Hmac, Mac};
use sha2::Sha256;

/// Letters nobody takes for others when a password is read out.
const LETTERS: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz234567892";
/// What is signed is ours and of this kind: a signature of something else
/// made with the same key would be no good.
const KIND: &[u8] = b"ariminum-sessione-2:";

/// Whether a text is a hash we can check a password against.
pub fn is_hash(text: &str) -> bool {
    PasswordHash::new(text).is_ok()
}

/// The hash of a password.
pub fn hash(password: &str) -> Result<String, password_hash::Error> {
    let salt = SaltString::generate(&mut OsRng);
    let hash = Argon2::default().hash_password(password.as_bytes(), &salt)?;
    Ok(hash.to_string())
}

/// See the [module docs](self).
#[derive(Debug, Clone, Copy)]
pub struct Locks;

fn signer(key: &str, words: &str) -> Option<Hmac<Sha256>> {
    let mut signer = Hmac::<Sha256>::new_from_slice(key.as_bytes()).ok()?;
    signer.update(KIND);
    signer.update(words.as_bytes());
    Some(signer)
}

impl Locksmith for Locks {
    fn hash(&self, password: &str) -> Result<String, Outside> {
        hash(password).map_err(|problem| Outside(format!("impronta della password: {problem}")))
    }

    fn opens(&self, password: &str, hash: &str) -> bool {
        PasswordHash::new(hash).is_ok_and(|hash| {
            Argon2::default()
                .verify_password(password.as_bytes(), &hash)
                .is_ok()
        })
    }

    /// Three times four letters: sixty bits, and five tries before waiting.
    fn invent(&self) -> String {
        let mut dice = [0; 12];
        OsRng.fill_bytes(&mut dice);
        let letters: Vec<char> = dice
            .iter()
            .map(|one| char::from(LETTERS[usize::from(one % 32)]))
            .collect();
        let parts: Vec<String> = letters
            .chunks(4)
            .map(|four| four.iter().collect())
            .collect();
        parts.join("-")
    }

    fn sign(&self, key: &str, words: &str) -> String {
        // A key of any length is good: there is always a signer.
        let signature = signer(key, words).map(|signer| signer.finalize().into_bytes());
        signature
            .iter()
            .flatten()
            .flat_map(|byte| [byte >> 4, byte & 15])
            .filter_map(|digit| char::from_digit(digit.into(), 16))
            .collect()
    }

    fn is_signed(&self, key: &str, words: &str, signature: &str) -> bool {
        let (pairs, []) = signature.as_bytes().as_chunks::<2>() else {
            return false;
        };
        let byte = |pair: &[u8; 2]| {
            let text = core::str::from_utf8(pair).ok()?;
            u8::from_str_radix(text, 16).ok()
        };
        let signature: Option<Vec<u8>> = pairs.iter().map(byte).collect();
        match (signature, signer(key, words)) {
            (Some(signature), Some(signer)) => signer.verify_slice(&signature).is_ok(),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_password_and_only_that() {
        let hash = hash("una parola di prova").expect("a hash");
        assert!(is_hash(&hash) && !is_hash("una parola di prova"));
        assert!(Locks.opens("una parola di prova", &hash));
        assert!(!Locks.opens("una parola di prova ", &hash) && !Locks.opens("", &hash));
    }

    #[test]
    fn a_signature_is_of_its_words_and_of_its_key() {
        let good = Locks.sign("chiave", "100.luisa");
        assert_eq!(good.len(), 64);
        assert!(Locks.is_signed("chiave", "100.luisa", &good));
        assert!(!Locks.is_signed("chiave", "900.luisa", &good));
        assert!(!Locks.is_signed("altra", "100.luisa", &good));
        for odd in ["", "zz", "abc", "è0", &good[..62]] {
            assert!(!Locks.is_signed("chiave", "100.luisa", odd), "{odd}");
        }
    }

    #[test]
    fn an_invented_password_is_long_and_never_the_same() {
        let (one, other) = (Locks.invent(), Locks.invent());
        assert!(one.len() == 14 && one != other, "{one} {other}");
        assert!(
            one.chars()
                .all(|c| c == '-' || LETTERS.contains(&(c as u8)))
        );
    }
}
