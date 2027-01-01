//! The password: kept as a hash, and a session that proves it was typed.
//!
//! A session is a date and its signature. Nothing is written anywhere: the
//! server stays one that only reads, and who is in stays in when it starts
//! again. The signature is made with the hash of the password: a new password
//! throws everybody out.

use std::collections::HashMap;
use std::net::IpAddr;
use std::time::Duration;

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::{Argon2, password_hash};
use hmac::{Hmac, Mac};
use sha2::Sha256;

/// Shorter passwords are refused.
pub const SHORTEST: usize = 8;
/// Addresses remembered at most, or whoever has many could fill the memory.
const MOST_ADDRESSES: usize = 10_000;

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

/// Whether this is the password.
pub fn is_right(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash).is_ok_and(|hash| {
        Argon2::default()
            .verify_password(password.as_bytes(), &hash)
            .is_ok()
    })
}

fn signer(hash: &str, until: u64) -> Option<Hmac<Sha256>> {
    let mut signer = Hmac::<Sha256>::new_from_slice(hash.as_bytes()).ok()?;
    signer.update(b"ariminum-sessione-1:");
    signer.update(&until.to_be_bytes());
    Some(signer)
}

/// A session good until a date (seconds from 1970).
pub fn session(hash: &str, until: u64) -> Option<String> {
    let mut session = format!("{until}.");
    for byte in signer(hash, until)?.finalize().into_bytes() {
        for digit in [byte >> 4, byte & 15] {
            session.push(char::from_digit(digit.into(), 16)?);
        }
    }
    Some(session)
}

/// Whether a session is ours and still good.
pub fn is_in(hash: &str, session: &str, now: u64) -> bool {
    let Some((until, signature)) = session.split_once('.') else {
        return false;
    };
    let Ok(until) = until.parse::<u64>() else {
        return false;
    };
    let (pairs, []) = signature.as_bytes().as_chunks::<2>() else {
        return false;
    };
    let byte = |pair: &[u8; 2]| {
        let text = core::str::from_utf8(pair).ok()?;
        u8::from_str_radix(text, 16).ok()
    };
    let signature: Option<Vec<u8>> = pairs.iter().map(byte).collect();
    let (Some(signature), Some(signer)) = (signature, signer(hash, until)) else {
        return false;
    };
    // `verify_slice` takes the same time whatever is wrong.
    until > now && signer.verify_slice(&signature).is_ok()
}

/// Who typed a wrong password, how many times, and when the last.
#[derive(Debug, Default)]
pub struct Throttle(HashMap<IpAddr, (u32, u64)>);

impl Throttle {
    /// Whether who is at an address has to wait.
    pub fn is_locked(&mut self, from: IpAddr, now: u64, most: u32, lock: Duration) -> bool {
        self.0
            .retain(|_, (_, last)| now.saturating_sub(*last) < lock.as_secs());
        self.0.get(&from).is_some_and(|(fails, _)| *fails >= most)
    }

    /// One more wrong password.
    pub fn fail(&mut self, from: IpAddr, now: u64) {
        if self.0.len() < MOST_ADDRESSES || self.0.contains_key(&from) {
            let (fails, last) = self.0.entry(from).or_default();
            *fails += 1;
            *last = now;
        }
    }

    /// The right one: all is forgotten.
    pub fn forget(&mut self, from: IpAddr) {
        self.0.remove(&from);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_right_password_and_only_that() {
        let hash = hash("una parola di prova").expect("a hash");
        assert!(is_hash(&hash) && !is_hash("una parola di prova"));
        assert!(is_right("una parola di prova", &hash));
        assert!(!is_right("una parola di prova ", &hash) && !is_right("", &hash));
    }

    #[test]
    fn a_session_is_good_until_its_date_and_cannot_be_made_up() {
        let (hash, other) = ("una", "un'altra");
        let good = session(hash, 1000).expect("a session");
        assert!(is_in(hash, &good, 999));
        assert!(!is_in(hash, &good, 1000), "over");
        assert!(!is_in(other, &good, 999), "another password");
        let longer = good.replacen("1000", "9000", 1);
        assert!(!is_in(hash, &longer, 999), "a later date");
        for odd in [
            "", ".", "1000", "1000.", "1000.zz", "1000.abc", "x.00", "1000.è0",
        ] {
            assert!(!is_in(hash, odd, 1), "{odd}");
        }
    }

    #[test]
    fn who_keeps_trying_waits() {
        let (one, other) = (IpAddr::from([10, 0, 0, 5]), IpAddr::from([10, 0, 0, 6]));
        let lock = Duration::from_secs(60);
        let mut throttle = Throttle::default();
        for now in 0..5 {
            assert!(!throttle.is_locked(one, now, 5, lock));
            throttle.fail(one, now);
        }
        assert!(throttle.is_locked(one, 10, 5, lock));
        assert!(!throttle.is_locked(other, 10, 5, lock));
        assert!(!throttle.is_locked(one, 64, 5, lock), "the time is over");
        throttle.fail(one, 70);
        throttle.forget(one);
        assert!(!throttle.is_locked(one, 71, 1, lock));
    }
}
