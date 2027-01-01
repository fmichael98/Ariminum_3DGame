//! Requests in, answers out.
//!
//! `Site::answer` decides; `respond` writes the decision as HTTP. A few
//! threads take turns at the socket: enough for a house, with no machinery to
//! keep an eye on.

use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flate2::read::GzDecoder;
use tiny_http::{Header, Request, Response, Server, StatusCode};

use crate::VERSION;
use crate::site::{Asked, COOKIE, MAPS, OURS, Reply, Site};

/// Threads answering requests. A browser opens six connections at most.
const WORKERS: usize = 16;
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

/// Writes the answer. A browser that went away in the meantime is nobody's fault.
fn respond(request: Request, reply: Reply, seconds: u64) {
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
        Reply::No(status, why) => request.respond(words(status, PLAIN, why, &[])),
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

/// Seconds from 1970.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Answers a request.
fn handle(mut request: Request, site: &Site) {
    // The headers outlive the body, that is read while they are looked at.
    let told = |name| header(&request, name).map(str::to_owned);
    let (method, address) = (request.method().to_string(), request.url().to_owned());
    let (tag, cookies) = (told("If-None-Match"), told("Cookie"));
    let (origin, host) = (told("Origin"), told("Host"));
    let ours = told(OURS).is_some_and(|value| value == "1");
    let who = from(&request);
    let sends_a_map = method == "POST" && address == MAPS;
    let mut body = String::new();
    if method == "POST" && !sends_a_map {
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
    let reply = if sends_a_map {
        let length = request.body_length().map(|length| length as u64);
        site.take_map(&asked, length, request.as_reader())
    } else {
        site.answer(&asked)
    };
    if address == "/accesso" && matches!(reply, Reply::Door(Some(_))) {
        eprintln!("accesso fallito da {who}");
        std::thread::sleep(SLOW);
    }
    respond(request, reply, site.session());
}

/// Answers requests until the server is told to stop.
fn work(server: &Server, site: &Site) {
    while let Ok(request) = server.recv() {
        handle(request, site);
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
