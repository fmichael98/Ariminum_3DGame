//! Who comes in, and what an administrator does to the others.
//!
//! A session is a date, a name and their signature, made with the hash of
//! the password of who came in. Nobody keeps a list of them: a new password,
//! a suspension or a removal end them all the same, at the next request.

use std::sync::{Mutex, MutexGuard, PoisonError};

use thiserror::Error;

use crate::ports::{Book, Locksmith, Outside};
use crate::user::{FIRST, Password, Role, User, UserError, Username, check_choice};

/// Why something is not done.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AccountError {
    /// What was asked is not right.
    #[error(transparent)]
    User(#[from] UserError),
    /// Something outside does not work.
    #[error(transparent)]
    Outside(#[from] Outside),
}

/// See the [module docs](self).
pub struct Accounts {
    book: Box<dyn Book>,
    locksmith: Box<dyn Locksmith>,
    users: Mutex<Vec<User>>,
    /// The hash of nothing: who types a name that is not there waits as long
    /// as who types a wrong password, and learns nothing.
    nobody: String,
}

impl core::fmt::Debug for Accounts {
    fn fmt(&self, to: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        to.debug_struct("Accounts").finish_non_exhaustive()
    }
}

impl Accounts {
    /// Opens the book. The first time there is nobody: the first
    /// administrator comes in with the password whose hash is `first`.
    pub fn open(
        book: Box<dyn Book>,
        locksmith: Box<dyn Locksmith>,
        first: &str,
    ) -> Result<Self, AccountError> {
        let users = if let Some(users) = book.read()? {
            users
        } else {
            let users = vec![User {
                name: Username::parse(FIRST)?,
                role: Role::Admin,
                password: Password::Own(first.to_owned()),
                suspended: false,
                last_in: None,
            }];
            book.write(&users)?;
            users
        };
        Ok(Self {
            nobody: locksmith.hash(&locksmith.invent())?,
            book,
            locksmith,
            users: Mutex::new(users),
        })
    }

    fn users(&self) -> MutexGuard<'_, Vec<User>> {
        // A change is made on a copy: who fell holding this left it whole.
        self.users.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the users, in the book and here, or nowhere.
    fn change<T>(
        &self,
        how: impl FnOnce(&mut Vec<User>) -> Result<T, UserError>,
    ) -> Result<T, AccountError> {
        let mut users = self.users();
        let mut next = users.clone();
        let done = how(&mut next)?;
        if !next.iter().any(User::is_in_charge) {
            return Err(UserError::LastAdmin.into());
        }
        self.book.write(&next)?;
        *users = next;
        Ok(done)
    }

    /// Everybody, by name.
    pub fn list(&self) -> Vec<User> {
        let mut users = self.users().clone();
        users.sort_by(|one, other| one.name.cmp(&other.name));
        users
    }

    /// Somebody types a name and a password: a session good until a date, if
    /// both are right and they are not shut out. Nobody is told which of the
    /// three it was.
    pub fn enter(
        &self,
        name: &str,
        password: &str,
        now: u64,
        until: u64,
    ) -> Result<Option<String>, AccountError> {
        let name = Username::parse(name).ok();
        let found = self
            .users()
            .iter()
            .find(|user| Some(&user.name) == name.as_ref())
            .cloned();
        // Out of the lock: it is made to be slow.
        let hash = found
            .as_ref()
            .map_or(&*self.nobody, |user| user.password.hash());
        let opens = self.locksmith.opens(password, hash);
        let Some(user) = found.filter(|user| opens && !user.suspended) else {
            return Ok(None);
        };
        self.change(|users| {
            one(users, &user.name)?.last_in = Some(now);
            Ok(())
        })?;
        Ok(Some(self.session(&user, until)))
    }

    fn session(&self, user: &User, until: u64) -> String {
        let words = format!("{until}.{}", user.name);
        let signature = self.locksmith.sign(user.password.hash(), &words);
        format!("{signature}.{words}")
    }

    /// Whose session this is, if it is still good.
    pub fn who(&self, session: &str, now: u64) -> Option<User> {
        let (signature, words) = session.split_once('.')?;
        let (until, name) = words.split_once('.')?;
        let until: u64 = until.parse().ok()?;
        let users = self.users();
        let user = users.iter().find(|user| user.name.as_str() == name)?;
        let good = !user.suspended
            && until > now
            && self
                .locksmith
                .is_signed(user.password.hash(), words, signature);
        good.then(|| user.clone())
    }

    /// Somebody chooses their own password: a new session, for the old one
    /// ends with the password.
    pub fn choose(
        &self,
        name: &Username,
        old: &str,
        new: &str,
        until: u64,
    ) -> Result<String, AccountError> {
        let user = self.one(name)?;
        if !self.locksmith.opens(old, user.password.hash()) {
            return Err(UserError::WrongPassword.into());
        }
        check_choice(name, old, new)?;
        let hash = self.locksmith.hash(new)?;
        let user = self.change(|users| {
            let user = one(users, name)?;
            user.password = Password::Own(hash);
            Ok(user.clone())
        })?;
        Ok(self.session(&user, until))
    }

    fn one(&self, name: &Username) -> Result<User, UserError> {
        one(&mut self.users(), name).cloned()
    }

    /// A new user; gives the password to hand over, seen only now.
    pub fn create(&self, name: &str, role: Role) -> Result<(Username, String), AccountError> {
        let name = Username::parse(name)?;
        let (given, hash) = self.given()?;
        self.change(|users| {
            if users.iter().any(|user| user.name == name) {
                return Err(UserError::Taken(name.clone()));
            }
            users.push(User {
                name: name.clone(),
                role,
                password: Password::Given(hash),
                suspended: false,
                last_in: None,
            });
            Ok(())
        })?;
        Ok((name, given))
    }

    fn given(&self) -> Result<(String, String), Outside> {
        let given = self.locksmith.invent();
        let hash = self.locksmith.hash(&given)?;
        Ok((given, hash))
    }

    /// Another password to hand over, for who has forgotten theirs.
    pub fn reset(&self, by: &Username, name: &str) -> Result<String, AccountError> {
        let name = not_oneself(by, name)?;
        self.reset_anybody(&name)
    }

    /// The same for anybody: for who has the keys of the whole machine.
    pub fn reset_anybody(&self, name: &Username) -> Result<String, AccountError> {
        let (given, hash) = self.given()?;
        self.change(|users| {
            one(users, name)?.password = Password::Given(hash);
            Ok(())
        })?;
        Ok(given)
    }

    /// Shuts somebody out, or lets them in again.
    pub fn suspend(&self, by: &Username, name: &str, shut: bool) -> Result<(), AccountError> {
        let name = not_oneself(by, name)?;
        self.change(|users| {
            one(users, &name)?.suspended = shut;
            Ok(())
        })
    }

    /// Removes somebody.
    pub fn remove(&self, by: &Username, name: &str) -> Result<(), AccountError> {
        let name = not_oneself(by, name)?;
        self.change(|users| {
            one(users, &name)?;
            users.retain(|user| user.name != name);
            Ok(())
        })
    }
}

fn one<'a>(users: &'a mut [User], name: &Username) -> Result<&'a mut User, UserError> {
    let found = users.iter_mut().find(|user| user.name == *name);
    found.ok_or_else(|| UserError::Nobody(name.clone()))
}

fn not_oneself(by: &Username, name: &str) -> Result<Username, UserError> {
    let name = Username::parse(name)?;
    if name == *by {
        Err(UserError::Oneself)
    } else {
        Ok(name)
    }
}

#[cfg(test)]
mod tests {
    use std::hash::{DefaultHasher, Hash, Hasher};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

    use super::*;

    /// A book in memory, that can refuse to be written.
    #[derive(Default, Clone)]
    struct Paper {
        users: Arc<Mutex<Option<Vec<User>>>>,
        full: Arc<AtomicBool>,
    }

    impl Book for Paper {
        fn read(&self) -> Result<Option<Vec<User>>, Outside> {
            Ok(self.users.lock().expect("a book").clone())
        }

        fn write(&self, users: &[User]) -> Result<(), Outside> {
            if self.full.load(Ordering::Relaxed) {
                return Err(Outside("il disco è pieno".to_owned()));
            }
            *self.users.lock().expect("a book") = Some(users.to_vec());
            Ok(())
        }
    }

    /// Ciphers a child could break.
    #[derive(Default)]
    struct Toy(AtomicU32);

    impl Locksmith for Toy {
        fn hash(&self, password: &str) -> Result<String, Outside> {
            Ok(format!("#{password}"))
        }

        fn opens(&self, password: &str, hash: &str) -> bool {
            hash == format!("#{password}")
        }

        fn invent(&self) -> String {
            format!("data-{}", self.0.fetch_add(1, Ordering::Relaxed))
        }

        fn sign(&self, key: &str, words: &str) -> String {
            let mut sum = DefaultHasher::new();
            (key, words).hash(&mut sum);
            format!("{:x}", sum.finish())
        }

        fn is_signed(&self, key: &str, words: &str, signature: &str) -> bool {
            self.sign(key, words) == signature
        }
    }

    const ADMIN: &str = "la-prima-password";

    fn house(paper: &Paper) -> Accounts {
        let book = Box::new(paper.clone());
        Accounts::open(book, Box::new(Toy::default()), &format!("#{ADMIN}")).expect("a house")
    }

    fn reopened(paper: &Paper) -> Accounts {
        house(paper)
    }

    fn admin() -> Username {
        Username::parse("admin").expect("a name")
    }

    #[test]
    fn the_password_there_was_becomes_the_one_of_the_first_administrator() {
        let paper = Paper::default();
        let house = house(&paper);
        let session = house.enter("Admin", ADMIN, 5, 100).expect("a book");
        let who = house.who(&session.expect("in"), 50).expect("a session");
        assert!(who.is_in_charge() && !who.must_choose());
        assert_eq!(who.last_in, Some(5));
        // Opened again, the book counts and not the first password.
        let token = house.choose(&admin(), ADMIN, "una-tutta-nuova", 100);
        assert!(house.who(&token.expect("changed"), 50).is_some());
        let again = reopened(&paper);
        assert_eq!(again.enter("admin", ADMIN, 5, 100), Ok(None));
        let new = again.enter("admin", "una-tutta-nuova", 5, 100);
        assert!(new.expect("a book").is_some());
    }

    #[test]
    fn who_is_new_chooses_a_password_before_anything_else() {
        let house = house(&Paper::default());
        let (name, given) = house.create("Luisa", Role::Player).expect("a user");
        let session = house.enter("luisa", &given, 1, 100).expect("a book");
        let session = session.expect("in");
        assert!(house.who(&session, 50).expect("in").must_choose());
        assert_eq!(
            house.choose(&name, "sbagliata", "abbastanza-lunga", 100),
            Err(UserError::WrongPassword.into())
        );
        assert_eq!(
            house.choose(&name, &given, "corta", 100),
            Err(UserError::Length.into())
        );
        let fresh = house.choose(&name, &given, "abbastanza-lunga", 100);
        let fresh = fresh.expect("chosen");
        let who = house.who(&fresh, 50).expect("in");
        assert!(!who.must_choose() && who.role == Role::Player);
        assert!(house.who(&session, 50).is_none(), "the old one has ended");
        assert!(matches!(
            house.create("LUISA", Role::Player),
            Err(AccountError::User(UserError::Taken(_)))
        ));
    }

    #[test]
    fn who_is_shut_out_or_removed_is_out_at_once() {
        let house = house(&Paper::default());
        let (_, given) = house.create("luisa", Role::Player).expect("a user");
        let enter = || house.enter("luisa", &given, 1, 100).expect("a book");
        let session = enter().expect("in");
        house.suspend(&admin(), "luisa", true).expect("shut out");
        assert!(house.who(&session, 50).is_none() && enter().is_none());
        house.suspend(&admin(), "luisa", false).expect("let in");
        assert!(house.who(&session, 50).is_some());
        let other = house.reset(&admin(), "luisa").expect("another password");
        assert!(house.who(&session, 50).is_none() && enter().is_none());
        assert!(
            house
                .enter("luisa", &other, 1, 100)
                .expect("a book")
                .is_some()
        );
        house.remove(&admin(), "luisa").expect("removed");
        assert!(
            house
                .enter("luisa", &other, 1, 100)
                .expect("a book")
                .is_none()
        );
        assert!(matches!(
            house.remove(&admin(), "luisa"),
            Err(AccountError::User(UserError::Nobody(_)))
        ));
    }

    #[test]
    fn somebody_always_keeps_the_keys() {
        let house = house(&Paper::default());
        let (second, _) = house.create("vice", Role::Admin).expect("a user");
        for tried in [
            house.suspend(&admin(), "admin", true),
            house.remove(&admin(), "Admin"),
            house.reset(&admin(), "admin").map(drop),
        ] {
            assert_eq!(tried, Err(UserError::Oneself.into()));
        }
        house
            .suspend(&second, "admin", true)
            .expect("there is another");
        assert_eq!(
            house.remove(&admin(), "vice"),
            Err(UserError::LastAdmin.into())
        );
        assert_eq!(house.list().len(), 2);
    }

    #[test]
    fn a_session_is_good_until_its_date_and_cannot_be_made_up() {
        let house = house(&Paper::default());
        house.create("luisa", Role::Player).expect("a user");
        let good = house.enter("admin", ADMIN, 1, 100).expect("a book");
        let good = good.expect("in");
        assert!(house.who(&good, 99).is_some() && house.who(&good, 100).is_none());
        for odd in [
            good.replace("100", "900"),
            good.replace("admin", "luisa"),
            String::new(),
            "...".to_owned(),
            "abc".to_owned(),
        ] {
            assert!(house.who(&odd, 1).is_none(), "{odd}");
        }
    }

    #[test]
    fn what_is_not_written_has_not_happened() {
        let paper = Paper::default();
        let house = house(&paper);
        paper.full.store(true, Ordering::Relaxed);
        assert!(matches!(
            house.create("luisa", Role::Player),
            Err(AccountError::Outside(_))
        ));
        assert_eq!(house.list().len(), 1);
    }
}
