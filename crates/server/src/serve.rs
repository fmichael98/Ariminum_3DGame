//! Requests in, answers out.
//!
//! `Site::answer` decides (pure, apart from opening the file); `respond`
//! writes the decision as HTTP. A few threads take turns at the socket:
//! enough for a house, with no machinery to keep an eye on.

use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flate2::read::GzDecoder;
use tiny_http::{Header, Request, Response, Server, StatusCode};

use crate::VERSION;
use crate::config::Config;
use crate::files::{self, Found, SitePath};
use crate::password::{self, Throttle};

/// Threads answering requests. A browser opens six connections at most.
const WORKERS: usize = 16;
/// Longest form that is read.
const LONGEST_FORM: u64 = 4096;
/// The name of the session in the browser.
const COOKIE: &str = "ariminum_sessione";
/// How long who types a wrong password waits for the answer.
const SLOW: Duration = Duration::from_millis(700);
/// What a page of the site may load: itself and nothing else. WebAssembly has
/// to be allowed by name; React writes some styles in the page.
const POLICY: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self' data: blob:; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'self'";

const PAGE: &str = include_str!("accesso.html");
const STYLE: &str = include_str!("accesso.css");
const ICON: &str = include_str!("icona.svg");

/// Why the server could not start.
#[derive(Debug, thiserror::Error)]
pub enum ServeError {
    /// The address is taken, or not ours to take.
    #[error("non riesco ad ascoltare su {address}: {reason}")]
    Bind {
        /// The address asked for.
        address: SocketAddr,
        /// What the system said.
        reason: String,
    },
}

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
    /// What was typed in the form, if it is one.
    pub form: &'a str,
    /// Who asks.
    pub from: IpAddr,
    /// Seconds from 1970.
    pub now: u64,
}

/// What to answer.
#[derive(Debug)]
pub enum Reply {
    /// Name and version of the program: asked by whoever watches over the services.
    Version,
    /// The form of the password, with what went wrong the last time.
    Door(Option<String>),
    /// Something the door needs: content type and content.
    Ours(&'static str, &'static str),
    /// In, with this session.
    In(String),
    /// Out.
    Out,
    /// To the door.
    Away,
    /// Not without a password.
    Locked,
    /// A file of the site.
    File {
        /// The file.
        found: Found,
        /// Its content type.
        kind: &'static str,
        /// Whether the browser may keep it for good.
        for_good: bool,
    },
    /// The browser's copy is still good.
    NotModified(String),
    /// No such file.
    NotFound,
    /// Only reading is allowed here.
    BadMethod,
    /// The file is there but cannot be read.
    Broken,
}

/// The site: a folder, open to who knows the password.
#[derive(Debug)]
pub struct Site {
    config: Config,
    throttle: Mutex<Throttle>,
}

impl Site {
    /// The site a config describes.
    pub fn new(config: Config) -> Self {
        Self {
            config,
            throttle: Mutex::default(),
        }
    }

    /// Decides the answer to a request.
    pub fn answer(&self, asked: &Asked<'_>) -> Reply {
        let path = asked.address.split('?').next().unwrap_or_default();
        match (asked.method, path) {
            ("POST", "/accesso") => return self.enter(asked),
            ("POST", "/uscita") => return Reply::Out,
            ("GET" | "HEAD", "/api/version") => return Reply::Version,
            ("GET" | "HEAD", "/accesso.css") => {
                return Reply::Ours("text/css; charset=utf-8", STYLE);
            }
            ("GET" | "HEAD", "/icona.svg") => return Reply::Ours("image/svg+xml", ICON),
            ("GET" | "HEAD", "/accesso") => return Reply::Door(None),
            ("GET" | "HEAD", _) => {}
            _ => return Reply::BadMethod,
        }
        let parsed = SitePath::parse(asked.address);
        if !self.is_in(asked) {
            // A page sends one to the door, a file says why it does not come.
            let page = parsed.is_some_and(|path| path.content_type().starts_with("text/html"));
            return if page { Reply::Away } else { Reply::Locked };
        }
        let Some(path) = parsed else {
            return Reply::NotFound;
        };
        match files::open(&self.config.web_dir, &path) {
            Ok(Some(found)) if asked.if_none_match == Some(found.tag.as_str()) => {
                Reply::NotModified(found.tag)
            }
            Ok(Some(found)) => Reply::File {
                found,
                kind: path.content_type(),
                for_good: path.is_for_good(),
            },
            Ok(None) => Reply::NotFound,
            Err(_) => Reply::Broken,
        }
    }

    fn is_in(&self, asked: &Asked<'_>) -> bool {
        let cookies = asked.cookies.unwrap_or_default().split(';');
        cookies
            .filter_map(|cookie| cookie.trim().split_once('='))
            .filter(|(name, _)| *name == COOKIE)
            .any(|(_, session)| password::is_in(&self.config.password_hash, session, asked.now))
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
        let typed = field(asked.form, "password").unwrap_or_default();
        if !password::is_right(&typed, &config.password_hash) {
            throttle().fail(asked.from, asked.now);
            return Reply::Door(Some("Password sbagliata.".to_owned()));
        }
        throttle().forget(asked.from);
        let until = asked.now + config.session.as_secs();
        password::session(&config.password_hash, until).map_or(Reply::Broken, Reply::In)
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

/// A response with the headers every answer carries, and its own.
fn dressed<R: Read>(response: Response<R>, own: &[(&str, &str)]) -> Response<R> {
    let always = [
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
        ("Cross-Origin-Opener-Policy", "same-origin"),
        ("Cross-Origin-Resource-Policy", "same-origin"),
        (
            "Permissions-Policy",
            "camera=(), microphone=(), geolocation=()",
        ),
        ("Content-Security-Policy", POLICY),
    ];
    always
        .iter()
        .chain(own)
        .filter_map(|(name, value)| Header::from_bytes(name.as_bytes(), value.as_bytes()).ok())
        .fold(response, Response::with_header)
}

/// Always ask whether the copy is still good: an update shows at once.
const FRESH: (&str, &str) = ("Cache-Control", "private, no-cache");
/// It never changes: another one has another name.
const FOR_GOOD: (&str, &str) = ("Cache-Control", "private, max-age=31536000, immutable");

fn words(
    status: u16,
    kind: &str,
    words: &str,
    own: &[(&str, &str)],
) -> Response<std::io::Cursor<Vec<u8>>> {
    let all: Vec<(&str, &str)> = own
        .iter()
        .copied()
        .chain([("Content-Type", kind), FRESH])
        .collect();
    dressed(
        Response::from_string(words).with_status_code(StatusCode(status)),
        &all,
    )
}

/// The cookie of a session, or of none.
fn cookie(session: &str, seconds: u64, secure: bool) -> String {
    let secure = if secure { "; Secure" } else { "" };
    format!("{COOKIE}={session}; HttpOnly; SameSite=Lax; Path=/; Max-Age={seconds}{secure}")
}

/// Writes the answer. A browser that went away in the meantime is nobody's fault.
fn respond(request: Request, reply: Reply, days: Duration) {
    const PLAIN: &str = "text/plain; charset=utf-8";
    let has = |name, wanted: &str| {
        header(&request, name).is_some_and(|value| value.to_ascii_lowercase().contains(wanted))
    };
    let secure = has("X-Forwarded-Proto", "https");
    let unpacks = has("Accept-Encoding", "gzip");
    let sent = match reply {
        Reply::Version => {
            let body = format!("{{\"app\":\"ariminum\",\"version\":\"{VERSION}\"}}");
            request.respond(words(200, "application/json", &body, &[]))
        }
        Reply::Door(problem) => {
            let status = if problem.is_some() { 401 } else { 200 };
            let problem = problem.map(|words| format!("<p class=\"errore\">{words}</p>"));
            let page = PAGE.replace("<!--errore-->", &problem.unwrap_or_default());
            request.respond(words(status, "text/html; charset=utf-8", &page, &[]))
        }
        Reply::Ours(kind, content) => request.respond(words(200, kind, content, &[])),
        Reply::In(session) => {
            let cookie = cookie(&session, days.as_secs(), secure);
            let own = [("Location", "/"), ("Set-Cookie", cookie.as_str())];
            request.respond(words(303, PLAIN, "", &own))
        }
        Reply::Out => {
            let cookie = cookie("", 0, secure);
            let own = [("Location", "/accesso"), ("Set-Cookie", cookie.as_str())];
            request.respond(words(303, PLAIN, "", &own))
        }
        Reply::Away => request.respond(words(303, PLAIN, "", &[("Location", "/accesso")])),
        Reply::Locked => request.respond(words(401, PLAIN, "Serve la password.\n", &[])),
        Reply::File {
            found,
            kind,
            for_good,
        } => {
            let keep = if for_good { FOR_GOOD } else { FRESH };
            let mut own = vec![("Content-Type", kind), ("ETag", found.tag.as_str()), keep];
            if found.packed {
                own.push(("Vary", "Accept-Encoding"));
            }
            if found.packed && !unpacks {
                // Nobody does this any more, but it costs a line.
                let plain = GzDecoder::new(found.file);
                let response = Response::new(StatusCode(200), Vec::new(), plain, None, None);
                request.respond(dressed(response, &own))
            } else {
                if found.packed {
                    own.push(("Content-Encoding", "gzip"));
                }
                let length = usize::try_from(found.length).ok();
                let response = Response::new(StatusCode(200), Vec::new(), found.file, length, None)
                    // Who downloads shows how far it is: chunks would not say.
                    .with_chunked_threshold(usize::MAX);
                request.respond(dressed(response, &own))
            }
        }
        Reply::NotModified(tag) => request.respond(dressed(
            Response::empty(StatusCode(304)),
            &[("ETag", &tag), FRESH],
        )),
        Reply::NotFound => request.respond(words(404, PLAIN, "Qui non c'è niente.\n", &[])),
        Reply::BadMethod => request.respond(words(
            405,
            PLAIN,
            "Qui si legge soltanto.\n",
            &[("Allow", "GET, HEAD")],
        )),
        Reply::Broken => request.respond(words(500, PLAIN, "Il file c'è ma non si legge.\n", &[])),
    };
    let gone = |kind| {
        matches!(
            kind,
            std::io::ErrorKind::BrokenPipe
                | std::io::ErrorKind::ConnectionReset
                | std::io::ErrorKind::ConnectionAborted
        )
    };
    if let Err(error) = sent
        && !gone(error.kind())
    {
        eprintln!("risposta non consegnata: {error}");
    }
}

fn header<'a>(request: &'a Request, name: &'static str) -> Option<&'a str> {
    request
        .headers()
        .iter()
        .find(|header| header.field.equiv(name))
        .map(|header| header.value.as_str())
}

/// Who asks: behind the reverse proxy of this same machine, who it says.
fn from(request: &Request) -> IpAddr {
    let peer = request
        .remote_addr()
        .map_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED), SocketAddr::ip);
    let told = || {
        // The last one is the one the proxy itself has seen.
        let all = header(request, "X-Forwarded-For")?;
        all.rsplit(',').next()?.trim().parse().ok()
    };
    if peer.is_loopback() {
        told().unwrap_or(peer)
    } else {
        peer
    }
}

/// Answers requests until the server is told to stop.
fn work(server: &Server, site: &Site) {
    while let Ok(mut request) = server.recv() {
        let method = request.method().as_str().to_owned();
        let mut form = String::new();
        if method == "POST" {
            let mut body = request.as_reader().take(LONGEST_FORM);
            if body.read_to_string(&mut form).is_err() {
                form.clear();
            }
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        let asked = Asked {
            method: &method,
            address: request.url(),
            if_none_match: header(&request, "If-None-Match"),
            cookies: header(&request, "Cookie"),
            form: &form,
            from: from(&request),
            now,
        };
        let (who, reply) = (asked.from, site.answer(&asked));
        if matches!(reply, Reply::Door(Some(_))) {
            eprintln!("accesso fallito da {who}");
            std::thread::sleep(SLOW);
        }
        respond(request, reply, site.config.session);
    }
}

/// Listens and answers, for as long as the program lives.
pub fn run(config: Config) -> Result<(), ServeError> {
    let server = Server::http(config.bind).map_err(|source| ServeError::Bind {
        address: config.bind,
        reason: source.to_string(),
    })?;
    eprintln!(
        "ariminum {VERSION}: ascolto su http://{}, pagine in {}",
        config.bind,
        config.web_dir.display()
    );
    let (server, site) = (Arc::new(server), Arc::new(Site::new(config)));
    let workers: Vec<_> = (0..WORKERS)
        .map(|_| {
            let (server, site) = (Arc::clone(&server), Arc::clone(&site));
            std::thread::spawn(move || work(&server, &site))
        })
        .collect();
    for worker in workers {
        if worker.join().is_err() {
            eprintln!("un filo di lavoro si è fermato male");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;
    use std::net::TcpStream;
    use std::path::PathBuf;

    use flate2::Compression;
    use flate2::write::GzEncoder;

    use super::*;

    const TYPED: &str = "password=una+parola%20di+prova";

    /// A site in a temporary folder: a page, and a zone that is compressed.
    fn site(name: &str) -> (Site, PathBuf) {
        let root = std::env::temp_dir().join(format!("ariminum-{name}-{}", std::process::id()));
        std::fs::create_dir_all(root.join("dati")).expect("a folder");
        std::fs::write(root.join("index.html"), "<title>Ariminum</title>").expect("a page");
        let mut packed = GzEncoder::new(Vec::new(), Compression::default());
        packed.write_all(&[b'z'; 5000]).expect("packed");
        let packed = packed.finish().expect("packed");
        std::fs::write(root.join("dati/e00n00.1.bin.gz"), packed).expect("data");
        let config = Config {
            bind: SocketAddr::from(([127, 0, 0, 1], 0)),
            web_dir: root.clone(),
            password_hash: password::hash("una parola di prova").expect("a hash"),
            session: Duration::from_secs(1000),
            max_fails: 2,
            lock: Duration::from_secs(60),
        };
        (Site::new(config), root)
    }

    fn asked(address: &str) -> Asked<'_> {
        Asked {
            method: "GET",
            address,
            if_none_match: None,
            cookies: None,
            form: "",
            from: IpAddr::from([10, 0, 0, 1]),
            now: 100,
        }
    }

    fn typing(form: &str) -> Asked<'_> {
        Asked {
            method: "POST",
            form,
            ..asked("/accesso")
        }
    }

    #[test]
    fn without_the_password_one_sees_the_door_and_nothing_else() {
        let (site, root) = site("porta");
        assert!(matches!(site.answer(&asked("/")), Reply::Away));
        assert!(matches!(site.answer(&asked("/index.html")), Reply::Away));
        let zone = asked("/dati/e00n00.1.bin");
        assert!(matches!(site.answer(&zone), Reply::Locked));
        assert!(matches!(site.answer(&asked("/non-c-e")), Reply::Locked));
        assert!(matches!(site.answer(&asked("/accesso")), Reply::Door(None)));
        assert!(matches!(
            site.answer(&asked("/api/version")),
            Reply::Version
        ));
        let false_one = Asked {
            cookies: Some("ariminum_sessione=9999.00"),
            ..zone
        };
        assert!(matches!(site.answer(&false_one), Reply::Locked));
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    #[test]
    fn with_the_password_one_is_in_for_a_while() {
        let (site, root) = site("dentro");
        let Reply::In(session) = site.answer(&typing(TYPED)) else {
            panic!("the password is right");
        };
        let cookies = format!("altro=1; {COOKIE}={session}");
        let inside = |address| Asked {
            cookies: Some(&cookies),
            ..asked(address)
        };
        let Reply::File { found, kind, .. } = site.answer(&inside("/")) else {
            panic!("the page was expected");
        };
        assert_eq!((found.packed, kind), (false, "text/html; charset=utf-8"));
        let zone = site.answer(&inside("/dati/e00n00.1.bin?x"));
        let Reply::File {
            found, for_good, ..
        } = zone
        else {
            panic!("the zone was expected");
        };
        assert!(found.packed && for_good);
        let again = Asked {
            if_none_match: Some(&found.tag),
            ..inside("/dati/e00n00.1.bin")
        };
        assert!(matches!(site.answer(&again), Reply::NotModified(_)));
        assert!(matches!(site.answer(&inside("/../etc")), Reply::NotFound));
        let writing = Asked {
            method: "PUT",
            ..inside("/")
        };
        assert!(matches!(site.answer(&writing), Reply::BadMethod));
        let later = Asked {
            now: 1101,
            ..inside("/")
        };
        assert!(matches!(site.answer(&later), Reply::Away));
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    #[test]
    fn who_keeps_trying_waits_even_with_the_right_one() {
        let (site, root) = site("tentativi");
        for form in ["password=no", ""] {
            assert!(matches!(
                site.answer(&typing(form)),
                Reply::Door(Some(words)) if words == "Password sbagliata."
            ));
        }
        assert!(matches!(
            site.answer(&typing(TYPED)),
            Reply::Door(Some(words)) if words.contains("1 minuti")
        ));
        let other = Asked {
            from: IpAddr::from([10, 0, 0, 2]),
            ..typing(TYPED)
        };
        assert!(matches!(site.answer(&other), Reply::In(_)));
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

    /// One request over a real socket; what comes back, as text.
    fn send(to: SocketAddr, request: &str) -> String {
        let mut stream = TcpStream::connect(to).expect("connected");
        write!(stream, "{request}").expect("sent");
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).expect("answered");
        String::from_utf8_lossy(&answer).into_owned()
    }

    #[test]
    fn over_a_real_socket_the_answers_are_proper_http() {
        let (site, root) = site("presa");
        let server = Arc::new(Server::http("127.0.0.1:0").expect("a free port"));
        let address = server.server_addr().to_ip().expect("an address");
        let worker = {
            let server = Arc::clone(&server);
            std::thread::spawn(move || work(&server, &site))
        };
        let end = "Host: prova\r\nConnection: close\r\n";
        let door = send(address, &format!("GET / HTTP/1.1\r\n{end}\r\n"));
        assert!(door.starts_with("HTTP/1.1 303") && door.contains("Location: /accesso"));
        let length = TYPED.len();
        let post = format!(
            "POST /accesso HTTP/1.1\r\n{end}Content-Length: {length}\r\nX-Forwarded-Proto: https\r\n\r\n{TYPED}"
        );
        let inside = send(address, &post);
        assert!(inside.starts_with("HTTP/1.1 303"), "{inside}");
        let cookie = inside
            .lines()
            .find_map(|line| line.strip_prefix("Set-Cookie: "))
            .expect("a cookie");
        assert!(
            cookie.contains("HttpOnly") && cookie.contains("; Secure"),
            "{cookie}"
        );
        let cookie = cookie.split(';').next().expect("a session");

        let ask = |more: &str| {
            let zone = "GET /dati/e00n00.1.bin HTTP/1.1\r\n";
            send(
                address,
                &format!("{zone}{end}Cookie: {cookie}\r\n{more}\r\n"),
            )
        };
        let packed = ask("Accept-Encoding: gzip, deflate\r\n");
        for wanted in [
            "HTTP/1.1 200",
            "Content-Encoding: gzip",
            "immutable",
            "Content-Length: ",
            "X-Content-Type-Options: nosniff",
            "'wasm-unsafe-eval'",
        ] {
            assert!(packed.contains(wanted), "{wanted} is missing in {packed}");
        }
        assert!(packed.len() < 2000);
        let plain = ask("");
        assert!(!plain.contains("Content-Encoding"));
        assert_eq!(plain.matches('z').count() / 1000, 5);

        server.unblock();
        worker.join().expect("the worker stops when told");
        std::fs::remove_dir_all(&root).expect("cleaned");
    }
}
