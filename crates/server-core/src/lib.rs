//! # ariminum-core
//!
//! What the little server has to be right about, without files, network,
//! clock or ciphers:
//!
//! * [`user`] — a name, a role, a password to be changed or not;
//! * [`accounts`] — who comes in, and what an administrator does to others;
//! * [`throttle`] — who types wrong passwords has to wait;
//! * [`maps`] — which map is in use, which are kept, what an update does;
//! * [`ports`] — what all this asks of the outside.

pub mod accounts;
pub mod maps;
pub mod ports;
pub mod throttle;
pub mod user;
