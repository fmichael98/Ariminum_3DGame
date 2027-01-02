//! Requests in, answers out.
//!
//! `Site::answer` decides; `respond` writes the decision as HTTP. A few
//! threads take turns at the socket: enough for a house, with no machinery to
//! keep an eye on.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom, Take};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flate2::read::GzDecoder;
use tiny_http::{Header, Request, Response, Server, StatusCode};

use crate::VERSION;
use crate::files::Found;
use crate::site::{Asked, COOKIE, GAME, MAPS, OURS, Reply, Site};

/// Threads answering requests. A browser opens six connections at most.
const WORKERS: usize = 16;
/// How many take something large home at the same time. Each has a thread of
/// its own: those above are for who plays.
const MOST_DOWNLOADS: usize = 8;
/// A download looks whether somebody is waiting for a file of the page every
/// so many bytes, and lets them go first, for a while.
const LOOKS_EVERY: usize = 256 * 1024;
const GIVES_WAY: Duration = Duration::from_millis(20);
const GIVES_WAY_TIMES: u32 = 10;
/// Longest body that is read, but for a map.
const LONGEST_BODY: u64 = 16 * 1024;
/// How long who types a wrong password waits for the answer.
const SLOW: Duration = Duration::from_millis(700);
/// What a page of the site may load: itself and nothing else. WebAssembly has
/// to be allowed by name; React writes some styles in the page.
const POLICY: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self' data: blob:; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'self'";

const DOOR: &str = include_str!("accesso.html");
const CHOICE: &str = include_str!("parola.html");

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

/// A response with the headers every answer carries, and its own.
fn dressed<R: Read>(response: Response<R>, own: &[(&str, &str)]) -> Response<R> {
    let always = [
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "same-origin"),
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

/// One of our two forms, with what went wrong the last time. The words are
/// ours, but a name typed by somebody may be among them.
fn form(page: &str, problem: Option<String>) -> Response<std::io::Cursor<Vec<u8>>> {
    let status = if problem.is_some() { 401 } else { 200 };
    let problem = problem.map(|words| {
        let words = words.replace('&', "&amp;").replace('<', "&lt;");
        format!("<p class=\"errore\" role=\"alert\">{words}</p>")
    });
    let page = page.replace("<!--errore-->", &problem.unwrap_or_default());
    words(status, "text/html; charset=utf-8", &page, &[])
}

/// The cookie of a session, or of none.
fn cookie(session: &str, seconds: u64, secure: bool) -> String {
    let secure = if secure { "; Secure" } else { "" };
    format!("{COOKIE}={session}; HttpOnly; SameSite=Lax; Path=/; Max-Age={seconds}{secure}")
}

/// Who is being served now.
#[derive(Debug, Default)]
struct Traffic {
    /// Files of the page on their way.
    page: AtomicUsize,
    /// Large things being taken home.
    downloads: AtomicUsize,
}

/// One more of them, until it is dropped.
struct Counted<'a>(&'a AtomicUsize);

impl<'a> Counted<'a> {
    /// Nothing, if there are already so many.
    fn below(count: &'a AtomicUsize, most: usize) -> Option<Self> {
        let more = |now| (now < most).then(|| now + 1);
        match count.try_update(Ordering::AcqRel, Ordering::Acquire, more) {
            Ok(_) => Some(Self(count)),
            Err(_) => None,
        }
    }
}

impl Drop for Counted<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// A file read for who takes it home: whoever plays goes first.
struct Courteous<'a> {
    file: Take<File>,
    page: &'a AtomicUsize,
    since: usize,
}

impl Read for Courteous<'_> {
    fn read(&mut self, into: &mut [u8]) -> std::io::Result<usize> {
        if self.since >= LOOKS_EVERY {
            self.since = 0;
            for _ in 0..GIVES_WAY_TIMES {
                if self.page.load(Ordering::Acquire) == 0 {
                    break;
                }
                std::thread::sleep(GIVES_WAY);
            }
        }
        let read = self.file.read(into)?;
        self.since += read;
        Ok(read)
    }
}

/// Which part of a file is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Whole,
    /// From this byte, so many.
    Some(u64, u64),
    /// Beyond its end.
    Beyond,
}

/// Reads the `Range` of who goes on from where it had stopped. More parts at
/// once, or what is not understood: the whole, as the standard allows.
fn part_of(range: Option<&str>, length: u64) -> Part {
    let asked = || {
        let (from, to) = range?.trim().strip_prefix("bytes=")?.split_once('-')?;
        let number = |text: &str| text.trim().parse::<u64>();
        if from.trim().is_empty() {
            // The last so many.
            let last = number(to).ok()?.min(length);
            return Some((length - last, length.checked_sub(1)));
        }
        let to = if to.trim().is_empty() {
            u64::MAX
        } else {
            number(to).ok()?
        };
        let from = number(from).ok()?;
        (from <= to).then(|| (from, length.checked_sub(1).map(|end| end.min(to))))
    };
    match asked() {
        None => Part::Whole,
        Some((from, Some(to))) if from <= to => Part::Some(from, to - from + 1),
        Some(_) => Part::Beyond,
    }
}

/// Gives a file to take home, whole or from where one had stopped.
fn hand_over(
    request: Request,
    mut found: Found,
    name: &str,
    traffic: &Traffic,
) -> std::io::Result<()> {
    // Half of another file is of no use to who has the first half of this.
    let same = header(&request, "If-Range").is_none_or(|tag| tag.trim() == found.tag);
    let range = header(&request, "Range").filter(|_| same);
    let (status, from, length) = match part_of(range, found.length) {
        Part::Whole => (200, 0, found.length),
        Part::Some(from, length) => (206, from, length),
        Part::Beyond => {
            let whole = format!("bytes */{}", found.length);
            return request.respond(words(
                416,
                "text/plain; charset=utf-8",
                "Il file finisce prima.\n",
                &[("Content-Range", &whole)],
            ));
        }
    };
    found.file.seek(SeekFrom::Start(from))?;
    let (saved, part) = (
        format!("attachment; filename=\"{name}\""),
        format!("bytes {from}-{}/{}", from + length.max(1) - 1, found.length),
    );
    let mut own = vec![
        ("Content-Type", "application/zip"),
        ("Content-Disposition", saved.as_str()),
        ("Accept-Ranges", "bytes"),
        ("ETag", found.tag.as_str()),
        FRESH,
    ];
    if status == 206 {
        own.push(("Content-Range", part.as_str()));
    }
    let file = Courteous {
        file: found.file.take(length),
        page: &traffic.page,
        since: 0,
    };
    let known = usize::try_from(length).ok();
    let response = Response::new(StatusCode(status), Vec::new(), file, known, None)
        .with_chunked_threshold(usize::MAX);
    request.respond(dressed(response, &own))
}

/// An answer that did not get there, unless the browser had just gone away:
/// that is nobody's fault.
fn told(sent: std::io::Result<()>) {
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

/// Something large goes with a thread of its own, and this one is free again
/// for who plays.
fn hand_over_aside(request: Request, found: Found, name: String, traffic: &Arc<Traffic>) {
    let traffic = Arc::clone(traffic);
    std::thread::spawn(move || {
        let Some(_one) = Counted::below(&traffic.downloads, MOST_DOWNLOADS) else {
            let later = "Stanno già scaricando in tanti: riprova fra poco.\n";
            let own = [("Retry-After", "60")];
            told(request.respond(words(503, "text/plain; charset=utf-8", later, &own)));
            return;
        };
        told(hand_over(request, found, &name, &traffic));
    });
}

/// Writes the answer. A browser that went away in the meantime is nobody's fault.
fn respond(request: Request, reply: Reply, seconds: u64, traffic: &Arc<Traffic>) {
    const PLAIN: &str = "text/plain; charset=utf-8";
    let has = |name, wanted: &str| {
        header(&request, name).is_some_and(|value| value.to_ascii_lowercase().contains(wanted))
    };
    let secure = has("X-Forwarded-Proto", "https");
    let unpacks = has("Accept-Encoding", "gzip");
    let sent = match reply {
        Reply::Json(status, value) => {
            request.respond(words(status, "application/json", &value.to_string(), &[]))
        }
        Reply::Door(problem) => request.respond(form(DOOR, problem)),
        Reply::Choice(problem) => request.respond(form(CHOICE, problem)),
        Reply::Ours(kind, content) => request.respond(words(200, kind, content, &[])),
        Reply::In(session) => {
            let cookie = cookie(&session, seconds, secure);
            let own = [("Location", "/"), ("Set-Cookie", cookie.as_str())];
            request.respond(words(303, PLAIN, "", &own))
        }
        Reply::Out => {
            let cookie = cookie("", 0, secure);
            let own = [("Location", "/accesso"), ("Set-Cookie", cookie.as_str())];
            request.respond(words(303, PLAIN, "", &own))
        }
        Reply::Go(to) => request.respond(words(303, PLAIN, "", &[("Location", to)])),
        Reply::File {
            found,
            kind,
            for_good,
        } => {
            let _one = Counted::below(&traffic.page, usize::MAX);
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
        Reply::Download { found, name } => {
            hand_over_aside(request, found, name, traffic);
            Ok(())
        }
        Reply::NotModified(tag) => request.respond(dressed(
            Response::empty(StatusCode(304)),
            &[("ETag", &tag), FRESH],
        )),
        Reply::No(status, why) => request.respond(words(status, PLAIN, why, &[])),
    };
    told(sent);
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

/// Seconds from 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Answers a request.
fn handle(mut request: Request, site: &Site, traffic: &Arc<Traffic>) {
    // The headers outlive the body, that is read while they are looked at.
    let told = |name| header(&request, name).map(str::to_owned);
    let (method, address) = (request.method().to_string(), request.url().to_owned());
    let (tag, cookies) = (told("If-None-Match"), told("Cookie"));
    let (origin, host) = (told("Origin"), told("Host"));
    let ours = told(OURS).is_some_and(|value| value == "1");
    let who = from(&request);
    let sends = (method == "POST").then_some(address.as_str());
    let sends = sends.filter(|to| matches!(*to, MAPS | GAME));
    let mut body = String::new();
    if method == "POST" && sends.is_none() {
        let read = request
            .as_reader()
            .take(LONGEST_BODY)
            .read_to_string(&mut body);
        if read.is_err() {
            body.clear();
        }
    }
    let asked = Asked {
        method: &method,
        address: &address,
        if_none_match: tag.as_deref(),
        cookies: cookies.as_deref(),
        ours,
        origin: origin.as_deref(),
        host: host.as_deref(),
        body: &body,
        from: who,
        now: now(),
    };
    let length = request.body_length().map(|length| length as u64);
    let reply = match sends {
        Some(MAPS) => site.take_map(&asked, length, request.as_reader()),
        Some(_) => site.take_game(&asked, length, request.as_reader()),
        None => site.answer(&asked),
    };
    if address == "/accesso" && matches!(reply, Reply::Door(Some(_))) {
        eprintln!("accesso fallito da {who}");
        std::thread::sleep(SLOW);
    }
    respond(request, reply, site.session(), traffic);
}

/// Answers requests until the server is told to stop.
fn work(server: &Server, site: &Site, traffic: &Arc<Traffic>) {
    while let Ok(request) = server.recv() {
        handle(request, site, traffic);
    }
}

/// Listens and answers, for as long as the program lives.
pub fn run(address: SocketAddr, site: Site) -> Result<(), ServeError> {
    let server = Server::http(address).map_err(|source| ServeError::Bind {
        address,
        reason: source.to_string(),
    })?;
    eprintln!("ariminum {VERSION}: ascolto su http://{address}");
    let (server, site) = (Arc::new(server), Arc::new(site));
    let traffic = Arc::new(Traffic::default());
    let workers: Vec<_> = (0..WORKERS)
        .map(|_| {
            let (server, site) = (Arc::clone(&server), Arc::clone(&site));
            let traffic = Arc::clone(&traffic);
            std::thread::spawn(move || work(&server, &site, &traffic))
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

    use super::*;
    use crate::site::tests::{DOOR, site};

    /// One request over a real socket; what comes back, as text.
    fn send(to: SocketAddr, request: &str) -> String {
        let mut stream = TcpStream::connect(to).expect("connected");
        write!(stream, "{request}").expect("sent");
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).expect("answered");
        String::from_utf8_lossy(&answer).into_owned()
    }

    #[test]
    fn a_part_is_read_as_browsers_ask_for_it() {
        for (range, part) in [
            ("bytes=0-", Part::Some(0, 100)),
            ("bytes=40-", Part::Some(40, 60)),
            ("bytes=40-49", Part::Some(40, 10)),
            ("bytes=40-4000", Part::Some(40, 60)),
            ("bytes=-10", Part::Some(90, 10)),
            ("bytes=-1000", Part::Some(0, 100)),
            ("bytes=100-", Part::Beyond),
            ("bytes=-0", Part::Beyond),
            ("bytes=5-2", Part::Whole),
            ("bytes=0-1,4-5", Part::Whole),
            ("righe=1-2", Part::Whole),
            ("bytes=x-", Part::Whole),
        ] {
            assert_eq!(part_of(Some(range), 100), part, "{range}");
        }
        assert_eq!(part_of(None, 100), Part::Whole);
        assert_eq!(part_of(Some("bytes=0-"), 0), Part::Beyond);
    }

    #[test]
    fn so_many_at_once_and_no_more() {
        let count = AtomicUsize::new(0);
        let held: Vec<_> = (0..3).map(|_| Counted::below(&count, 2)).collect();
        assert_eq!(held.iter().flatten().count(), 2);
        drop(held);
        assert!(Counted::below(&count, 2).is_some());
    }

    #[test]
    fn over_a_real_socket_the_answers_are_proper_http() {
        let (site, root) = site("presa");
        let server = Arc::new(Server::http("127.0.0.1:0").expect("a free port"));
        let address = server.server_addr().to_ip().expect("an address");
        let worker = {
            let server = Arc::clone(&server);
            std::thread::spawn(move || work(&server, &site, &Arc::default()))
        };
        let end = "Host: prova\r\nConnection: close\r\n";
        let door = send(address, &format!("GET / HTTP/1.1\r\n{end}\r\n"));
        assert!(door.starts_with("HTTP/1.1 303") && door.contains("Location: /accesso"));
        let length = DOOR.len();
        let post = format!(
            "POST /accesso HTTP/1.1\r\n{end}Origin: https://prova\r\nContent-Length: {length}\r\nX-Forwarded-Proto: https\r\n\r\n{DOOR}"
        );
        let inside = send(address, &post);
        assert!(inside.starts_with("HTTP/1.1 303"), "{inside}");
        let cookie = inside
            .lines()
            .find_map(|line| line.strip_prefix("Set-Cookie: "))
            .expect("a cookie");
        for wanted in ["HttpOnly", "SameSite=Lax", "; Secure"] {
            assert!(cookie.contains(wanted), "{wanted} is missing in {cookie}");
        }
        let cookie = cookie.split(';').next().expect("a session");

        let ask = |more: &str| {
            let zone = "GET /dati/gioco.bin HTTP/1.1\r\n";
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
        let plain = ask("");
        assert!(!plain.contains("Content-Encoding") && plain.contains("gioco"));

        // The game for Windows, to take home: whole, or from where one had
        // stopped. Without a session, the door.
        let take = |more: &str| {
            send(
                address,
                &format!("GET /scarica/gioco HTTP/1.1\r\n{end}{more}\r\n"),
            )
        };
        assert!(take("").starts_with("HTTP/1.1 303"));
        let inside = format!("Cookie: {cookie}\r\n");
        let whole = take(&inside);
        for wanted in [
            "HTTP/1.1 200",
            "Accept-Ranges: bytes",
            "Content-Length: 14",
            "attachment; filename=\"Ariminum-windows-v0.1.0.zip\"",
        ] {
            assert!(whole.contains(wanted), "{wanted} is missing in {whole}");
        }
        assert!(whole.ends_with("\r\n\r\nil gioco 0.1.0"));
        let tag = whole
            .lines()
            .find_map(|line| line.strip_prefix("ETag: "))
            .expect("a tag");
        let rest = take(&format!("{inside}Range: bytes=9-\r\nIf-Range: {tag}\r\n"));
        for wanted in [
            "HTTP/1.1 206",
            "Content-Range: bytes 9-13/14",
            "Content-Length: 5",
        ] {
            assert!(rest.contains(wanted), "{wanted} is missing in {rest}");
        }
        assert!(rest.ends_with("\r\n\r\n0.1.0"));
        // It is another file by now: again from the beginning.
        let other = take(&format!(
            "{inside}Range: bytes=9-\r\nIf-Range: \"altro\"\r\n"
        ));
        assert!(other.starts_with("HTTP/1.1 200") && other.ends_with("il gioco 0.1.0"));
        let beyond = take(&format!("{inside}Range: bytes=14-\r\n"));
        assert!(beyond.starts_with("HTTP/1.1 416") && beyond.contains("bytes */14"));

        // A map without its header is refused before it is read.
        let map = send(
            address,
            &format!(
                "POST {MAPS} HTTP/1.1\r\n{end}Cookie: {cookie}\r\nContent-Length: 4\r\n\r\nzip!"
            ),
        );
        assert!(map.starts_with("HTTP/1.1 403"), "{map}");

        server.unblock();
        worker.join().expect("the worker stops when told");
        std::fs::remove_dir_all(&root).expect("cleaned");
    }
}
