//! What to answer to a request.
//!
//! Every request passes the same gate ([`Site::answer`]): who is not in goes
//! to the door, who has a password that was given chooses another, and what
//! is under `/admin` and `/api/admin/` is only for who looks after the rest.

use std::io::Read;
use std::net::IpAddr;
use std::sync::{Mutex, PoisonError};

use ariminum_core::accounts::{AccountError, Accounts};
use ariminum_core::downloads::Origin;
use ariminum_core::maps::{Card, MapId};
use ariminum_core::throttle::Throttle;
use ariminum_core::user::{Role, User, UserError};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::VERSION;
use crate::config::Config;
use crate::files::{self, Found, SitePath};
use crate::shelf::{self, GameError, Shelf};
use crate::workshop::{ORIGINAL, SendError, Work, Workshop, free_room, map_of, name_of};

/// The name of the session in the browser.
pub const COOKIE: &str = "ariminum_sessione";
/// The page puts this header on whatever changes something: another site can
/// send forms here, but not headers.
pub const OURS: &str = "X-Ariminum";
/// Where a map is sent: the one request with a body of any size.
pub const MAPS: &str = "/api/admin/maps";
/// And where the game for Windows is: the other one.
pub const GAME: &str = "/api/admin/windows";
/// Where the two are taken from.
const TAKE_GAME: &str = "/scarica/gioco";
const TAKE_MAP: &str = "/scarica/mappa";

const STYLE: &str = include_str!("accesso.css");
const ICON: &str = include_str!("icona.svg");

/// What a request asks, as far as the answer depends on it.
#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    /// `GET`, `HEAD`, …
    pub method: &'a str,
    /// Path and query, as sent.
    pub address: &'a str,
    /// The `If-None-Match` header: the tag of the copy the browser has.
    pub if_none_match: Option<&'a str>,
    /// The `Cookie` header.
    pub cookies: Option<&'a str>,
    /// Whether it has the header [`OURS`].
    pub ours: bool,
    /// The `Origin` header, and the `Host` one.
    pub origin: Option<&'a str>,
    /// See `origin`.
    pub host: Option<&'a str>,
    /// Its body, if it is a short one.
    pub body: &'a str,
    /// Who asks.
    pub from: IpAddr,
    /// Seconds from 1970.
    pub now: u64,
}

/// What to answer.
#[derive(Debug)]
pub enum Reply {
    /// JSON, with a status.
    Json(u16, Value),
    /// The form one comes in from, with what went wrong the last time.
    Door(Option<String>),
    /// The form one chooses a password with, the same way.
    Choice(Option<String>),
    /// Something the forms need: content type and content.
    Ours(&'static str, &'static str),
    /// In, with this session.
    In(String),
    /// Out.
    Out,
    /// Elsewhere.
    Go(&'static str),
    /// A file of the site.
    File {
        /// The file.
        found: Found,
        /// Its content type.
        kind: &'static str,
        /// Whether the browser may keep it for good.
        for_good: bool,
    },
    /// Something large to take home: the whole of it, or the part that is
    /// missing.
    Download {
        /// The file.
        found: Found,
        /// The name it is saved with.
        name: String,
    },
    /// The browser's copy is still good.
    NotModified(String),
    /// Not for this one, or not this way: a status and some words.
    No(u16, &'static str),
}

/// The site: the page, the maps, who may see them.
#[derive(Debug)]
pub struct Site {
    config: Config,
    accounts: Accounts,
    workshop: Workshop,
    shelf: Shelf,
    throttle: Mutex<Throttle>,
    /// When it was opened: seconds from 1970.
    since: u64,
}

fn refused(problem: &AccountError) -> Reply {
    let status = match problem {
        AccountError::User(UserError::Nobody(_)) => 404,
        AccountError::User(UserError::Taken(_)) => 409,
        AccountError::User(_) => 400,
        AccountError::Outside(_) => {
            eprintln!("ERRORE: {problem}");
            500
        }
    };
    trouble(status, &problem.to_string())
}

fn trouble(status: u16, words: &str) -> Reply {
    Reply::Json(status, json!({ "error": words }))
}

fn done() -> Reply {
    Reply::Json(200, json!({ "ok": true }))
}

#[derive(Debug, Deserialize)]
struct NewUser {
    name: String,
    #[serde(default)]
    admin: bool,
}

#[derive(Debug, Deserialize)]
struct Named {
    name: String,
}

#[derive(Debug, Deserialize)]
struct Shut {
    name: String,
    suspended: bool,
}

/// Reads the body of a request, then does something with it.
fn with<T: for<'de> Deserialize<'de>>(body: &str, then: impl FnOnce(T) -> Reply) -> Reply {
    serde_json::from_str(body).map_or_else(|_| trouble(400, "richiesta non valida"), then)
}

impl Site {
    /// Puts it together.
    pub fn new(
        config: Config,
        accounts: Accounts,
        workshop: Workshop,
        shelf: Shelf,
        now: u64,
    ) -> Self {
        Self {
            config,
            accounts,
            workshop,
            shelf,
            throttle: Mutex::default(),
            since: now,
        }
    }

    /// How long a session lasts, in seconds.
    pub fn session(&self) -> u64 {
        self.config.session.as_secs()
    }

    /// Who asks, if they are in.
    fn who(&self, asked: &Asked<'_>) -> Option<User> {
        let cookies = asked.cookies.unwrap_or_default().split(';');
        cookies
            .filter_map(|cookie| cookie.trim().split_once('='))
            .filter(|(name, _)| *name == COOKIE)
            .find_map(|(_, session)| self.accounts.who(session, asked.now))
    }

    /// Whether a request that changes something comes from a page of ours.
    fn is_from_here(asked: &Asked<'_>, api: bool) -> bool {
        if api {
            return asked.ours;
        }
        // A form of another site says where it comes from.
        asked.origin.is_none_or(|origin| {
            let from = origin.split_once("://").map(|(_, host)| host);
            from.is_some() && from == asked.host
        })
    }

    /// Who may go on, to what they ask; otherwise, where they go instead.
    fn gate(&self, asked: &Asked<'_>, path: &str) -> Result<User, Reply> {
        let api = path.starts_with("/api/");
        let Some(user) = self.who(asked) else {
            let page = SitePath::parse(asked.address)
                .is_some_and(|path| path.content_type().starts_with("text/html"));
            let typed = matches!(path, "/admin" | "/parola" | TAKE_GAME | TAKE_MAP);
            return Err(if page || typed {
                Reply::Go("/accesso")
            } else {
                Reply::No(401, "Serve la password.\n")
            });
        };
        if user.must_choose() && path != "/parola" && path != "/api/me" {
            return Err(if api {
                trouble(403, "prima scegli la tua password")
            } else {
                Reply::Go("/parola")
            });
        }
        let in_charge = path.starts_with("/api/admin/") || matches!(path, "/admin" | "/admin.html");
        if in_charge && !user.is_in_charge() {
            return Err(if api {
                trouble(403, "solo per chi amministra")
            } else {
                Reply::Go("/")
            });
        }
        Ok(user)
    }

    /// Decides the answer to a request.
    pub fn answer(&self, asked: &Asked<'_>) -> Reply {
        let path = asked.address.split('?').next().unwrap_or_default();
        let reads = matches!(asked.method, "GET" | "HEAD");
        if !reads && asked.method != "POST" {
            return Reply::No(405, "Qui si legge soltanto.\n");
        }
        if !reads && !Self::is_from_here(asked, path.starts_with("/api/")) {
            return trouble(403, "richiesta non valida");
        }
        // What anybody may ask.
        match (reads, path) {
            (false, "/accesso") => return self.enter(asked),
            (false, "/uscita") => return Reply::Out,
            (true, "/api/version") => {
                return Reply::Json(200, json!({ "app": "ariminum", "version": VERSION }));
            }
            (true, "/accesso.css") => return Reply::Ours("text/css; charset=utf-8", STYLE),
            (true, "/icona.svg") => return Reply::Ours("image/svg+xml", ICON),
            (true, "/accesso") => return Reply::Door(None),
            _ => {}
        }
        let user = match self.gate(asked, path) {
            Ok(user) => user,
            Err(reply) => return reply,
        };
        if let Some(what) = path.strip_prefix("/api/admin/") {
            return self.look_after(&user, reads, what, asked);
        }
        match (reads, path) {
            (true, "/api/me") => Reply::Json(
                200,
                json!({
                    "name": user.name.as_str(),
                    "admin": user.is_in_charge(),
                    "version": VERSION,
                }),
            ),
            (true, "/api/downloads") => self.downloads(),
            (true, TAKE_GAME) => self.game_to_take(),
            (true, TAKE_MAP) => self.map_to_take(),
            (true, "/parola") => Reply::Choice(None),
            (false, "/parola") => self.choose(&user, asked),
            (true, "/admin") => self.file("/admin.html", asked),
            (true, _) => self.file(asked.address, asked),
            (false, _) => Reply::No(405, "Qui si legge soltanto.\n"),
        }
    }

    fn file(&self, address: &str, asked: &Asked<'_>) -> Reply {
        let none = || Reply::No(404, "Qui non c'è niente.\n");
        let Some(path) = SitePath::parse(address) else {
            return none();
        };
        // In the folder of a map, but not for the page: it has its own way.
        if path.as_str().ends_with(ORIGINAL) {
            return none();
        }
        // The files of a map are in the folder of that map.
        let (folders, name) = match path.as_str().strip_prefix("dati/") {
            Some(name) => (self.workshop.folders(name), name),
            None => (vec![self.config.web_dir.clone()], path.as_str()),
        };
        for folder in folders {
            match files::open(&folder, name) {
                Ok(Some(found)) if asked.if_none_match == Some(found.tag.as_str()) => {
                    return Reply::NotModified(found.tag);
                }
                Ok(Some(found)) => {
                    return Reply::File {
                        found,
                        kind: path.content_type(),
                        for_good: path.is_for_good(),
                    };
                }
                Ok(None) => {}
                Err(_) => return Reply::No(500, "Il file c'è ma non si legge.\n"),
            }
        }
        none()
    }

    /// What there is to take home: the game for Windows, and the map in use.
    fn downloads(&self) -> Reply {
        let maps = self.workshop.maps();
        let original = self.workshop.original(maps.using());
        let bytes = original.and_then(|path| Some(path.metadata().ok()?.len()));
        let here = self.shelf.game();
        let opens = match (&here, maps.card()) {
            (Some((here, _)), Some(card)) => here.game.opens(card.package),
            _ => true,
        };
        let map = maps.card().map(|card| {
            json!({
                "address": TAKE_MAP,
                "commit": card.commit,
                "date": card.date,
                // Without it, it has to be sent again: only then it can be taken.
                "bytes": bytes,
            })
        });
        Reply::Json(
            200,
            json!({ "game": here.map(|(here, from)| game_line(&here, from)), "map": map, "opens": opens }),
        )
    }

    fn game_to_take(&self) -> Reply {
        let Some((here, _)) = self.shelf.game() else {
            return Reply::No(404, "Il gioco per Windows qui non c'è.\n");
        };
        let version = plain(&here.game.version);
        let version = if version.is_empty() {
            String::new()
        } else {
            format!("-v{version}")
        };
        take(&here.zip, format!("Ariminum-windows{version}.zip"))
    }

    fn map_to_take(&self) -> Reply {
        let maps = self.workshop.maps();
        let original = self.workshop.original(maps.using());
        let (Some(original), Some(card)) = (original, maps.card()) else {
            return Reply::No(
                404,
                "Di questa mappa non c'è l'originale: va caricata di nuovo dal pannello.\n",
            );
        };
        take(
            &original,
            format!("rimini-mappa-{}.zip", plain(&card.commit)),
        )
    }

    fn enter(&self, asked: &Asked<'_>) -> Reply {
        let config = &self.config;
        // A thread that fell while holding it leaves numbers that are still good.
        let throttle = || self.throttle.lock().unwrap_or_else(PoisonError::into_inner);
        if throttle().is_locked(asked.from, asked.now, config.max_fails, config.lock) {
            let minutes = config.lock.as_secs().div_ceil(60);
            return Reply::Door(Some(format!(
                "Troppi tentativi sbagliati: riprova fra {minutes} minuti."
            )));
        }
        let typed = |name| field(asked.body, name).unwrap_or_default();
        let until = asked.now + config.session.as_secs();
        let session = self
            .accounts
            .enter(&typed("nome"), &typed("password"), asked.now, until);
        match session {
            Ok(Some(session)) => {
                throttle().forget(asked.from);
                Reply::In(session)
            }
            Ok(None) => {
                throttle().fail(asked.from, asked.now);
                Reply::Door(Some("Nome o password sbagliati.".to_owned()))
            }
            Err(problem) => {
                eprintln!("ERRORE accesso: {problem}");
                Reply::Door(Some(
                    "Non riesco a farti entrare: guarda il registro.".to_owned(),
                ))
            }
        }
    }

    fn choose(&self, user: &User, asked: &Asked<'_>) -> Reply {
        let typed = |name| field(asked.body, name).unwrap_or_default();
        let new = typed("nuova");
        if new != typed("ancora") {
            return Reply::Choice(Some("Le due password nuove non sono uguali.".to_owned()));
        }
        let until = asked.now + self.config.session.as_secs();
        self.accounts
            .choose(&user.name, &typed("attuale"), &new, until)
            .map_or_else(
                |problem| Reply::Choice(Some(format!("Non va: {problem}."))),
                Reply::In,
            )
    }

    /// What only an administrator may ask.
    fn look_after(&self, by: &User, reads: bool, what: &str, asked: &Asked<'_>) -> Reply {
        let answer =
            |done_: Result<(), AccountError>| done_.map_or_else(|e| refused(&e), |()| done());
        match (reads, what) {
            (true, "users") => self.users(by),
            (false, "users") => with(asked.body, |new: NewUser| {
                let role = if new.admin { Role::Admin } else { Role::Player };
                self.accounts.create(&new.name, role).map_or_else(
                    |problem| refused(&problem),
                    |(name, given)| {
                        Reply::Json(200, json!({ "name": name.as_str(), "password": given }))
                    },
                )
            }),
            (false, "users/password") => with(asked.body, |one: Named| {
                self.accounts.reset(&by.name, &one.name).map_or_else(
                    |problem| refused(&problem),
                    |given| Reply::Json(200, json!({ "name": one.name, "password": given })),
                )
            }),
            (false, "users/suspended") => with(asked.body, |shut: Shut| {
                answer(self.accounts.suspend(&by.name, &shut.name, shut.suspended))
            }),
            (false, "users/remove") => with(asked.body, |one: Named| {
                answer(self.accounts.remove(&by.name, &one.name))
            }),
            (true, "maps") => self.maps(),
            (false, "maps/use") => with(asked.body, |one: Named| {
                match self.workshop.choose(map_of(&one.name)) {
                    Ok(true) => done(),
                    Ok(false) => trouble(409, "questa mappa non si può usare"),
                    Err(problem) => refused(&problem.into()),
                }
            }),
            (false, "maps/stop") => {
                if self.workshop.stop() {
                    done()
                } else {
                    trouble(409, "non c'è niente da annullare")
                }
            }
            (true, "windows") => self.windows(),
            (true, "system") => self.system(asked.now),
            _ => trouble(404, "qui non c'è niente"),
        }
    }

    fn users(&self, by: &User) -> Reply {
        let users = self.accounts.list().into_iter().map(|user| {
            json!({
                "name": user.name.as_str(),
                "admin": user.role == Role::Admin,
                "you": user.name == by.name,
                "suspended": user.suspended,
                "mustChoose": user.must_choose(),
                "lastIn": user.last_in,
            })
        });
        Reply::Json(200, json!({ "users": users.collect::<Vec<_>>() }))
    }

    fn maps(&self) -> Reply {
        let maps = self.workshop.maps();
        let line = |map: &MapId, card: &Card, sent: Option<u64>| {
            json!({
                "name": name_of(map),
                "using": map == maps.using(),
                "before": Some(map) == maps.before(),
                "fits": maps.fits(map),
                "commit": card.commit,
                "date": card.date,
                "zones": card.zones,
                "bytes": card.bytes,
                "original": self.workshop.original(map).and_then(|path| Some(path.metadata().ok()?.len())),
                "sent": sent,
            })
        };
        let sent = maps.kept().iter().map(|kept| {
            let map = MapId::Sent(kept.folder.clone());
            line(&map, &kept.card, Some(kept.sent))
        });
        let of_the_game = line(&MapId::OfTheGame, maps.of_the_game(), None);
        let work = match self.workshop.work() {
            Work::Idle => json!({ "at": "idle" }),
            Work::Coming(here, whole) => json!({ "at": "coming", "here": here, "whole": whole }),
            Work::Preparing(words, part) => {
                json!({ "at": "preparing", "words": words, "part": part })
            }
            Work::Done(words) => json!({ "at": "done", "words": words }),
            Work::Failed(words) => json!({ "at": "failed", "words": words }),
        };
        Reply::Json(
            200,
            json!({
                "maps": sent.chain([of_the_game]).collect::<Vec<_>>(),
                "work": work,
                "free": free_room(&self.config.data_dir),
                "longest": crate::workshop::LONGEST,
            }),
        )
    }

    fn windows(&self) -> Reply {
        let here = self.shelf.game();
        Reply::Json(
            200,
            json!({
                "game": here.map(|(here, from)| game_line(&here, from)),
                "free": free_room(&self.config.data_dir),
                "longest": shelf::LONGEST,
            }),
        )
    }

    fn system(&self, now: u64) -> Reply {
        let users = self.accounts.list();
        Reply::Json(
            200,
            json!({
                "version": VERSION,
                "up": now.saturating_sub(self.since),
                "users": users.len(),
                "suspended": users.iter().filter(|user| user.suspended).count(),
                "dataDir": self.config.data_dir.display().to_string(),
                "free": free_room(&self.config.data_dir),
            }),
        )
    }

    /// A map that is being sent. Only its beginning is known: who sends it is
    /// asked for the same things as for everything else, before reading it.
    pub fn take_map(&self, asked: &Asked<'_>, length: Option<u64>, from: &mut dyn Read) -> Reply {
        if !Self::is_from_here(asked, true) {
            return trouble(403, "richiesta non valida");
        }
        if let Err(reply) = self.gate(asked, MAPS) {
            return reply;
        }
        match self.workshop.take(from, length, asked.now) {
            Ok(()) => done(),
            Err(problem) => trouble(status_of(&problem), &problem.to_string()),
        }
    }

    /// The same for the game for Windows.
    pub fn take_game(&self, asked: &Asked<'_>, length: Option<u64>, from: &mut dyn Read) -> Reply {
        if !Self::is_from_here(asked, true) {
            return trouble(403, "richiesta non valida");
        }
        if let Err(reply) = self.gate(asked, GAME) {
            return reply;
        }
        match self.shelf.take(from, length, asked.now) {
            Ok(()) => done(),
            Err(problem) => {
                let status = match &problem {
                    GameError::Send(problem) => status_of(problem),
                    GameError::NotAGame(_) => 400,
                    GameError::Older { .. } => 409,
                    GameError::Outside(_) => {
                        eprintln!("ERRORE: {problem}");
                        500
                    }
                };
                trouble(status, &problem.to_string())
            }
        }
    }
}

fn status_of(problem: &SendError) -> u16 {
    match problem {
        SendError::Busy => 409,
        SendError::TooLong(_) => 413,
        SendError::NoRoom { .. } => 507,
        SendError::Broken(_) => 400,
    }
}

/// A game, for the page.
fn game_line(here: &shelf::Here, from: Origin) -> Value {
    json!({
        "address": TAKE_GAME,
        "version": here.game.version,
        "commit": here.game.commit,
        "date": here.game.made,
        "bytes": here.bytes,
        "sent": from == Origin::Sent,
    })
}

/// What a package says of itself, as a part of the name of a file.
fn plain(words: &str) -> String {
    let kept = |one: &char| one.is_ascii_alphanumeric() || matches!(one, '.' | '-');
    words.chars().filter(kept).take(20).collect()
}

/// A file to take home.
fn take(path: &std::path::Path, name: String) -> Reply {
    match files::open_whole(path) {
        Ok(Some(found)) => Reply::Download { found, name },
        Ok(None) => Reply::No(404, "Qui non c'è niente.\n"),
        Err(_) => Reply::No(500, "Il file c'è ma non si legge.\n"),
    }
}

/// A field of a form as a browser sends it (`a=b&c=d%20e`).
fn field(form: &str, name: &str) -> Option<String> {
    let value = form
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == name)?
        .1;
    let mut bytes = value.bytes();
    let mut plain = Vec::new();
    while let Some(byte) = bytes.next() {
        plain.push(match byte {
            b'+' => b' ',
            b'%' => {
                let mut digit = || char::from(bytes.next()?).to_digit(16);
                (digit()? * 16 + digit()?) as u8
            }
            other => other,
        });
    }
    String::from_utf8(plain).ok()
}

#[cfg(test)]
pub(crate) mod tests {
    use std::net::SocketAddr;
    use std::path::PathBuf;
    use std::time::Duration;

    use super::*;
    use crate::book::UserFile;
    use crate::locks::{self, Locks};
    use crate::shelf::tests::{with_the_application, zip};
    use crate::workshop::tests::{bench, prepared};

    pub(crate) const DOOR: &str = "nome=admin&password=una+parola%20di+prova";

    /// A whole site in a temporary folder, as an update from 0.1.0 finds it:
    /// a password in the config, and nobody in the book.
    pub(crate) fn site(name: &str) -> (Site, PathBuf) {
        let (places, root) = bench(name);
        let web = root.join("web");
        std::fs::write(web.join("index.html"), "<title>Ariminum</title>").expect("a page");
        std::fs::write(web.join("admin.html"), "<title>Pannello</title>").expect("a page");
        let config = Config {
            bind: SocketAddr::from(([127, 0, 0, 1], 0)),
            web_dir: web,
            data_dir: places.data.clone(),
            cook: places.cook.clone(),
            windows_dir: root.join("windows"),
            password_hash: locks::hash("una parola di prova").expect("a hash"),
            session: Duration::from_secs(1000),
            max_fails: 2,
            lock: Duration::from_secs(60),
        };
        let workshop = Workshop::open(places.clone()).expect("a workshop");
        let book = UserFile(places.data.join("utenti.json"));
        let accounts = Accounts::open(Box::new(book), Box::new(Locks), &config.password_hash);
        let accounts = accounts.expect("accounts");
        with_the_application(&config.windows_dir, "0.1.0", "2027-01-02T10:00");
        let shelf = Shelf::open(
            &config.windows_dir,
            places.data.join("windows"),
            places.cook.clone(),
        );
        let shelf = shelf.expect("a shelf");
        (Site::new(config, accounts, workshop, shelf, 50), root)
    }

    fn asked(address: &str) -> Asked<'_> {
        Asked {
            method: "GET",
            address,
            if_none_match: None,
            cookies: None,
            ours: false,
            origin: None,
            host: Some("casa:8118"),
            body: "",
            from: IpAddr::from([10, 0, 0, 1]),
            now: 100,
        }
    }

    fn typing<'a>(address: &'a str, body: &'a str) -> Asked<'a> {
        Asked {
            method: "POST",
            body,
            origin: Some("http://casa:8118"),
            ..asked(address)
        }
    }

    /// Comes in; gives the cookie.
    fn enter(site: &Site, form: &str) -> String {
        match site.answer(&typing("/accesso", form)) {
            Reply::In(session) => format!("altro=1; {COOKIE}={session}"),
            other => panic!("not in: {other:?}"),
        }
    }

    /// Sends a map that stands for a zip, and waits for it to be in use.
    fn send_map(
        site: &Site,
        root: &std::path::Path,
        cookies: &str,
        commit: &str,
        now: u64,
    ) -> Value {
        prepared(&root.join(commit), commit, "2027-01-02");
        let text = format!("{}\n", root.join(commit).display());
        let sending = Asked {
            method: "POST",
            cookies: Some(cookies),
            ours: true,
            now,
            ..asked(MAPS)
        };
        let sent = site.take_map(&sending, Some(text.len() as u64), &mut text.as_bytes());
        assert!(matches!(sent, Reply::Json(200, _)), "{sent:?}");
        loop {
            let (_, maps) = ask(site, cookies, MAPS, None);
            if maps["work"]["at"] == "done" {
                return maps;
            }
            assert_ne!(maps["work"]["at"], "failed", "{maps}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// A request of the page, with its header.
    fn ask(site: &Site, cookies: &str, address: &str, body: Option<&str>) -> (u16, Value) {
        let asked = Asked {
            method: if body.is_some() { "POST" } else { "GET" },
            cookies: Some(cookies),
            ours: body.is_some(),
            body: body.unwrap_or_default(),
            ..asked(address)
        };
        match site.answer(&asked) {
            Reply::Json(status, value) => (status, value),
            other => panic!("{address}: {other:?}"),
        }
    }

    /// Everything an administrator can ask.
    const IN_CHARGE: [(&str, Option<&str>); 10] = [
        ("/api/admin/users", None),
        ("/api/admin/users", Some(r#"{"name":"altro"}"#)),
        ("/api/admin/users/password", Some(r#"{"name":"admin"}"#)),
        (
            "/api/admin/users/suspended",
            Some(r#"{"name":"admin","suspended":true}"#),
        ),
        ("/api/admin/users/remove", Some(r#"{"name":"admin"}"#)),
        ("/api/admin/maps", None),
        ("/api/admin/maps/use", Some(r#"{"name":"gioco"}"#)),
        ("/api/admin/maps/stop", Some("{}")),
        ("/api/admin/windows", None),
        ("/api/admin/system", None),
    ];

    /// Makes a player, who has chosen a password; gives the cookie.
    fn player(site: &Site, name: &str) -> String {
        let admin = enter(site, DOOR);
        let new = format!("{{\"name\":\"{name}\"}}");
        let (status, made) = ask(site, &admin, "/api/admin/users", Some(&new));
        assert_eq!(status, 200, "{made}");
        let given = made["password"].as_str().expect("a password").to_owned();
        let cookies = enter(site, &format!("nome={name}&password={given}"));
        let form = format!("attuale={given}&nuova=scelta-da-me&ancora=scelta-da-me");
        let choosing = Asked {
            cookies: Some(&cookies),
            ..typing("/parola", &form)
        };
        match site.answer(&choosing) {
            Reply::In(session) => format!("{COOKIE}={session}"),
            other => panic!("not chosen: {other:?}"),
        }
    }

    #[test]
    fn without_a_name_and_a_password_one_sees_the_door_and_nothing_else() {
        let (site, root) = site("porta");
        for page in [
            "/",
            "/index.html",
            "/admin",
            "/admin.html",
            "/parola",
            TAKE_GAME,
            TAKE_MAP,
        ] {
            let reply = site.answer(&asked(page));
            assert!(matches!(reply, Reply::Go("/accesso")), "{page}: {reply:?}");
        }
        let closed = ["/dati/gioco.bin", "/api/me", "/api/downloads"];
        let open = ["/accesso", "/api/version"];
        for file in closed {
            assert!(matches!(site.answer(&asked(file)), Reply::No(401, _)));
        }
        for free in open {
            let reply = site.answer(&asked(free));
            assert!(matches!(reply, Reply::Door(None) | Reply::Json(200, _)));
        }
        for (address, body) in IN_CHARGE {
            let asked = Asked {
                method: if body.is_some() { "POST" } else { "GET" },
                ours: true,
                body: body.unwrap_or_default(),
                ..asked(address)
            };
            assert!(
                matches!(site.answer(&asked), Reply::No(401, _)),
                "{address}"
            );
        }
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    #[test]
    fn who_plays_plays_and_does_not_look_after_the_others() {
        let (site, root) = site("giocatore");
        let luisa = player(&site, "luisa");
        let page = Asked {
            cookies: Some(&luisa),
            ..asked("/")
        };
        assert!(matches!(site.answer(&page), Reply::File { .. }));
        let (_, me) = ask(&site, &luisa, "/api/me", None);
        assert_eq!(
            (me["name"].as_str(), me["admin"].as_bool()),
            (Some("luisa"), Some(false))
        );
        for (address, body) in IN_CHARGE {
            assert_eq!(ask(&site, &luisa, address, body).0, 403, "{address}");
        }
        for panel in ["/admin", "/admin.html"] {
            let asked = Asked {
                address: panel,
                ..page
            };
            assert!(matches!(site.answer(&asked), Reply::Go("/")));
        }
        let sending = Asked {
            method: "POST",
            address: MAPS,
            ours: true,
            ..page
        };
        let reply = site.take_map(&sending, Some(4), &mut "zip!".as_bytes());
        assert!(matches!(reply, Reply::Json(403, _)), "{reply:?}");
        let reply = site.take_game(&sending, Some(4), &mut "zip!".as_bytes());
        assert!(matches!(reply, Reply::Json(403, _)), "{reply:?}");
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    #[test]
    fn who_has_a_password_that_was_given_only_chooses_another() {
        let (site, root) = site("provvisoria");
        let admin = enter(&site, DOOR);
        let (_, made) = ask(
            &site,
            &admin,
            "/api/admin/users",
            Some(r#"{"name":"piero","admin":true}"#),
        );
        let given = made["password"].as_str().expect("a password");
        let piero = enter(&site, &format!("nome=piero&password={given}"));
        let inside = |address| Asked {
            cookies: Some(&piero),
            ..asked(address)
        };
        for page in ["/", "/admin", "/dati/gioco.bin"] {
            assert!(matches!(site.answer(&inside(page)), Reply::Go("/parola")));
        }
        assert_eq!(ask(&site, &piero, "/api/admin/users", None).0, 403);
        assert!(matches!(
            site.answer(&inside("/parola")),
            Reply::Choice(None)
        ));
        let wrong = format!("attuale={given}&nuova=abbastanza&ancora=abbastanz");
        let choosing = Asked {
            cookies: Some(&piero),
            ..typing("/parola", &wrong)
        };
        assert!(matches!(site.answer(&choosing), Reply::Choice(Some(_))));
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    #[test]
    fn what_changes_something_has_to_come_from_our_page() {
        let (site, root) = site("altrove");
        let admin = enter(&site, DOOR);
        for (address, body) in IN_CHARGE {
            let Some(body) = body else { continue };
            let foreign = Asked {
                method: "POST",
                cookies: Some(&admin),
                body,
                ..asked(address)
            };
            let reply = site.answer(&foreign);
            assert!(matches!(reply, Reply::Json(403, _)), "{address}: {reply:?}");
        }
        for origin in ["http://altrove.example", "null", "http://casa:9999"] {
            let foreign = Asked {
                origin: Some(origin),
                ..typing("/accesso", DOOR)
            };
            assert!(
                matches!(site.answer(&foreign), Reply::Json(403, _)),
                "{origin}"
            );
        }
        let deleting = Asked {
            method: "DELETE",
            cookies: Some(&admin),
            ..asked("/")
        };
        assert!(matches!(site.answer(&deleting), Reply::No(405, _)));
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    #[test]
    fn who_keeps_trying_waits_even_with_the_right_one() {
        let (site, root) = site("tentativi");
        for form in ["nome=admin&password=no", "nome=nessuno&password=no"] {
            assert!(matches!(
                site.answer(&typing("/accesso", form)),
                Reply::Door(Some(words)) if words == "Nome o password sbagliati."
            ));
        }
        assert!(matches!(
            site.answer(&typing("/accesso", DOOR)),
            Reply::Door(Some(words)) if words.contains("1 minuti")
        ));
        let other = Asked {
            from: IpAddr::from([10, 0, 0, 2]),
            ..typing("/accesso", DOOR)
        };
        assert!(matches!(site.answer(&other), Reply::In(_)));
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    #[test]
    fn a_map_that_is_sent_is_the_one_of_everybody_and_who_plays_goes_on() {
        let (site, root) = site("mappa");
        let admin = enter(&site, DOOR);
        let maps = send_map(&site, &root, &admin, "abc", 100);
        assert_eq!(maps["maps"][0]["commit"], "abc");
        assert_eq!(
            (&maps["maps"][0]["using"], &maps["maps"][1]["before"]),
            (&json!(true), &json!(true))
        );
        for file in ["/dati/abc.bin", "/dati/gioco.bin", "/dati/citta.json"] {
            let asked = Asked {
                cookies: Some(&admin),
                ..asked(file)
            };
            let reply = site.answer(&asked);
            assert!(matches!(reply, Reply::File { .. }), "{file}: {reply:?}");
        }
        assert_eq!(
            ask(
                &site,
                &admin,
                "/api/admin/maps/use",
                Some(r#"{"name":"gioco"}"#)
            )
            .0,
            200
        );
        assert_eq!(
            ask(
                &site,
                &admin,
                "/api/admin/maps/use",
                Some(r#"{"name":"m7"}"#)
            )
            .0,
            409
        );
        let (_, maps) = ask(&site, &admin, MAPS, None);
        assert_eq!(maps["maps"][1]["using"], true);
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    /// What is taken home from an address, and under which name.
    fn taken(site: &Site, cookies: &str, address: &str) -> Result<(String, String), u16> {
        let asked = Asked {
            cookies: Some(cookies),
            ..asked(address)
        };
        match site.answer(&asked) {
            Reply::Download { found, name } => {
                let text = std::io::read_to_string(found.file).expect("a file");
                Ok((name, text))
            }
            Reply::No(status, _) => Err(status),
            other => panic!("{address}: {other:?}"),
        }
    }

    #[test]
    fn who_is_in_takes_home_the_game_and_the_map_as_it_was_sent() {
        let (site, root) = site("scarica");
        let (admin, luisa) = (enter(&site, DOOR), player(&site, "luisa"));
        let game = taken(&site, &luisa, TAKE_GAME).expect("the game");
        assert_eq!(game.0, "Ariminum-windows-v0.1.0.zip");
        assert_eq!(game.1, "il gioco 0.1.0");

        // The map that came with the application is not the one of the game.
        assert_eq!(taken(&site, &luisa, TAKE_MAP), Err(404));
        let (_, told) = ask(&site, &luisa, "/api/downloads", None);
        assert_eq!(
            (&told["map"]["commit"], &told["map"]["bytes"]),
            (&json!("gioco"), &Value::Null)
        );
        assert_eq!(
            (&told["game"]["version"], &told["opens"]),
            (&json!("0.1.0"), &json!(true))
        );

        send_map(&site, &root, &admin, "abc", 100);
        let text = format!("{}\n", root.join("abc").display());
        let map = taken(&site, &luisa, TAKE_MAP).expect("the map");
        assert_eq!(map, ("rimini-mappa-abc.zip".to_owned(), text.clone()));
        let (_, told) = ask(&site, &luisa, "/api/downloads", None);
        assert_eq!(told["map"]["bytes"], text.len());
        // Nobody finds it among the files of the page, where it would be kept for good.
        let inside = Asked {
            cookies: Some(&luisa),
            ..asked("/dati/originale.zip")
        };
        assert!(matches!(site.answer(&inside), Reply::No(404, _)));

        // Two more, and the first is gone with its package.
        send_map(&site, &root, &admin, "def", 101);
        let maps = send_map(&site, &root, &admin, "ghi", 102);
        assert_eq!(maps["maps"].as_array().map(Vec::len), Some(3));
        assert!(!root.join("dati/mappe/m100").exists());
        assert_eq!(
            taken(&site, &luisa, TAKE_MAP).expect("the map").0,
            "rimini-mappa-ghi.zip"
        );

        // A more recent game, that reads maps of another format.
        let sending = Asked {
            method: "POST",
            cookies: Some(&admin),
            ours: true,
            ..asked(GAME)
        };
        let new = zip("0.9/../x", "2027-03-01T10:00", 2);
        let reply = site.take_game(&sending, Some(new.len() as u64), &mut new.as_bytes());
        assert!(matches!(reply, Reply::Json(200, _)), "{reply:?}");
        let name = taken(&site, &luisa, TAKE_GAME).expect("the game").0;
        assert_eq!(name, "Ariminum-windows-v0.9..x.zip");
        let (_, told) = ask(&site, &luisa, "/api/downloads", None);
        assert_eq!(
            (&told["opens"], &told["game"]["sent"]),
            (&json!(false), &json!(true))
        );
        let old = zip("0.0.1", "2026-01-01T10:00", 1);
        let reply = site.take_game(&sending, Some(old.len() as u64), &mut old.as_bytes());
        assert!(matches!(reply, Reply::Json(409, _)), "{reply:?}");
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    #[test]
    fn a_form_is_read_as_browsers_write_it() {
        let form = "a=1&password=p%C3%A8+%26%3D&b";
        assert_eq!(field(form, "password").as_deref(), Some("pè &="));
        assert_eq!(field(form, "c"), None);
        assert_eq!(field("password=%4", "password"), None);
        assert_eq!(field("password=%zz", "password"), None);
    }
}
