//! Who can come in.

use core::fmt;

use thiserror::Error;

/// Shortest password somebody can choose, in characters.
pub const SHORTEST: usize = 8;
/// Longest: hashing takes its time with every one that is tried.
pub const LONGEST: usize = 200;
/// The name of the first administrator.
pub const FIRST: &str = "admin";

/// Why something about a user is not done: words for who asked.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UserError {
    /// The name is not one.
    #[error("nome utente: da 2 a 32 caratteri fra lettere, cifre, punto, trattino e _")]
    Name,
    /// The new password is too short, or endless.
    #[error("la password deve avere almeno {SHORTEST} caratteri, e non più di {LONGEST}")]
    Length,
    /// The new password is no better than the one before.
    #[error("scegli una password diversa da quella di prima e dal nome utente")]
    SamePassword,
    /// The old password is not right.
    #[error("la password attuale non è giusta")]
    WrongPassword,
    /// There is one with that name already.
    #[error("«{0}» c'è già")]
    Taken(Username),
    /// There is nobody with that name.
    #[error("non c'è un utente «{0}»")]
    Nobody(Username),
    /// One does not shut oneself out.
    #[error("questo non lo puoi fare a te stesso")]
    Oneself,
    /// Somebody has to keep the keys.
    #[error("serve almeno un amministratore che possa entrare")]
    LastAdmin,
}

/// A name one comes in with: written as one likes, kept in small letters.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Username(String);

impl Username {
    /// Reads a name.
    pub fn parse(text: &str) -> Result<Self, UserError> {
        let name = text.trim().to_ascii_lowercase();
        let plain = |one: char| {
            one.is_ascii_lowercase() || one.is_ascii_digit() || matches!(one, '.' | '-' | '_')
        };
        if (2..=32).contains(&name.len()) && name.chars().all(plain) {
            Ok(Self(name))
        } else {
            Err(UserError::Name)
        }
    }

    /// As it is kept.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Username {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        to.write_str(&self.0)
    }
}

/// What one may do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Plays, and looks after users and maps.
    Admin,
    /// Plays.
    Player,
}

/// What is kept of a password.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Password {
    /// The hash of one that somebody chose for themselves.
    Own(String),
    /// The hash of one that was given: it only serves to choose another.
    Given(String),
}

impl Password {
    /// The hash, whichever it is.
    pub fn hash(&self) -> &str {
        match self {
            Self::Own(hash) | Self::Given(hash) => hash,
        }
    }
}

/// Somebody who can come in, or could.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    /// The name.
    pub name: Username,
    /// What they may do.
    pub role: Role,
    /// What is kept of their password.
    pub password: Password,
    /// Shut out, for now.
    pub suspended: bool,
    /// When they last came in: seconds from 1970.
    pub last_in: Option<u64>,
}

impl User {
    /// Whether all they can do is choose a password.
    pub fn must_choose(&self) -> bool {
        matches!(self.password, Password::Given(_))
    }

    /// Whether they look after the others, now.
    pub fn is_in_charge(&self) -> bool {
        self.role == Role::Admin && !self.suspended
    }
}

/// Whether a password somebody chooses will do; `old` is the one they have.
pub fn check_choice(name: &Username, old: &str, new: &str) -> Result<(), UserError> {
    if !(SHORTEST..=LONGEST).contains(&new.chars().count()) {
        Err(UserError::Length)
    } else if new == old || new.eq_ignore_ascii_case(name.as_str()) {
        Err(UserError::SamePassword)
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_kept_in_small_letters_and_has_no_surprises() {
        let name = Username::parse("  Mario.Rossi ").expect("a name");
        assert_eq!(name.as_str(), "mario.rossi");
        for odd in [
            "m",
            "con spazio",
            "àccento",
            "a/b",
            "a;b",
            "",
            &"a".repeat(33),
        ] {
            assert_eq!(Username::parse(odd), Err(UserError::Name), "{odd}");
        }
    }

    #[test]
    fn a_password_is_long_enough_and_a_new_one() {
        let name = Username::parse("mariorossi").expect("a name");
        let check = |new: &str| check_choice(&name, "quella-vecchia", new);
        assert_eq!(check("corta"), Err(UserError::Length));
        assert_eq!(check(&"a".repeat(201)), Err(UserError::Length));
        assert_eq!(check("quella-vecchia"), Err(UserError::SamePassword));
        assert_eq!(check("MarioRossi"), Err(UserError::SamePassword));
        assert_eq!(check("una-nuova-di-zecca"), Ok(()));
    }
}
