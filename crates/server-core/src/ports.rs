//! What the rules ask of the outside.

use thiserror::Error;

use crate::user::User;

/// Something outside does not work: words for the log and for who asked.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{0}")]
pub struct Outside(pub String);

/// Where the users are written.
pub trait Book: Send + Sync {
    /// Everybody; nothing if nobody has ever been written.
    fn read(&self) -> Result<Option<Vec<User>>, Outside>;
    /// Writes everybody, all or nothing.
    fn write(&self, users: &[User]) -> Result<(), Outside>;
}

/// Passwords and signatures.
pub trait Locksmith: Send + Sync {
    /// What is kept of a password.
    fn hash(&self, password: &str) -> Result<String, Outside>;
    /// Whether this is the password.
    fn opens(&self, password: &str, hash: &str) -> bool;
    /// A password nobody can guess, easy to read out.
    fn invent(&self) -> String;
    /// The signature of some words with a key.
    fn sign(&self, key: &str, words: &str) -> String;
    /// Whether a signature is right; it takes the same time whatever is wrong.
    fn is_signed(&self, key: &str, words: &str, signature: &str) -> bool;
}
