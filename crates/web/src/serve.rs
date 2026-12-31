//! Requests in, answers out.
//!
//! `Site::answer` decides (pure, apart from opening the file); `respond`
//! writes the decision as HTTP. A few threads take turns at the socket:
//! enough for a house, with no machinery to keep an eye on.

use std::io::Read;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use tiny_http::{Header, Request, Response, Server, StatusCode};

use crate::VERSION;
use crate::config::Config;
use crate::files::{self, Found, SitePath};

/// Threads answering requests. A browser opens six connections at most, and
/// each of the two big files of the city keeps one busy for a while.
const WORKERS: usize = 12;
/// What a page of the site may load: itself and nothing else.
const POLICY: &str = "default-src 'self'; img-src 'self' data: blob:; object-src 'none'; base-uri 'none'; form-action 'none'; frame-ancestors 'self'";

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
}

/// What to answer.
#[derive(Debug)]
pub enum Reply {
    /// Name and version of the program: asked by whoever watches over the services.
    Version,
    /// A file of the site.
    File {
        /// The file.
        found: Found,
        /// Its content type.
        kind: &'static str,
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

/// The site: a folder, open to whoever reaches it.
#[derive(Debug)]
pub struct Site {
    root: PathBuf,
}

impl Site {
    /// The site a config describes.
    pub fn new(config: &Config) -> Self {
        Self {
            root: config.web_dir.clone(),
        }
    }

    /// Decides the answer to a request.
    pub fn answer(&self, asked: &Asked<'_>) -> Reply {
        if !matches!(asked.method, "GET" | "HEAD") {
            return Reply::BadMethod;
        }
        if asked.address.split('?').next() == Some("/api/version") {
            return Reply::Version;
        }
        let Some(path) = SitePath::parse(asked.address) else {
            return Reply::NotFound;
        };
        match files::open(&self.root, &path) {
            Ok(Some(found)) if asked.if_none_match == Some(found.tag.as_str()) => {
                Reply::NotModified(found.tag)
            }
            Ok(Some(found)) => Reply::File {
                found,
                kind: path.content_type(),
            },
            Ok(None) => Reply::NotFound,
            Err(_) => Reply::Broken,
        }
    }
}

/// A response with the headers every answer carries, and its own.
fn dressed<R: Read>(response: Response<R>, own: &[(&str, &str)]) -> Response<R> {
    let always = [
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "no-referrer"),
        ("Content-Security-Policy", POLICY),
        // Always ask whether the copy is still good: an update shows at once, and the answer is a few bytes.
        ("Cache-Control", "private, no-cache"),
    ];
    always
        .iter()
        .chain(own)
        .filter_map(|(name, value)| Header::from_bytes(name.as_bytes(), value.as_bytes()).ok())
        .fold(response, Response::with_header)
}

fn text(status: u16, words: &str, own: &[(&str, &str)]) -> Response<std::io::Cursor<Vec<u8>>> {
    let own: Vec<(&str, &str)> = own
        .iter()
        .copied()
        .chain([("Content-Type", "text/plain; charset=utf-8")])
        .collect();
    dressed(
        Response::from_string(words).with_status_code(StatusCode(status)),
        &own,
    )
}

/// Writes the answer. A browser that went away in the meantime is nobody's fault.
fn respond(request: Request, reply: Reply) {
    let sent = match reply {
        Reply::Version => {
            let body = format!("{{\"app\":\"rimini\",\"version\":\"{VERSION}\"}}");
            request.respond(dressed(
                Response::from_string(body),
                &[("Content-Type", "application/json")],
            ))
        }
        Reply::File { found, kind } => {
            let length = usize::try_from(found.length).ok();
            let response = Response::new(StatusCode(200), Vec::new(), found.file, length, None);
            request.respond(dressed(
                response,
                &[("Content-Type", kind), ("ETag", &found.tag)],
            ))
        }
        Reply::NotModified(tag) => {
            request.respond(dressed(Response::empty(StatusCode(304)), &[("ETag", &tag)]))
        }
        Reply::NotFound => request.respond(text(404, "Qui non c'è niente.\n", &[])),
        Reply::BadMethod => request.respond(text(
            405,
            "Qui si legge soltanto.\n",
            &[("Allow", "GET, HEAD")],
        )),
        Reply::Broken => request.respond(text(500, "Il file c'è ma non si legge.\n", &[])),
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

/// Answers requests until the server is told to stop.
fn work(server: &Server, site: &Site) {
    while let Ok(request) = server.recv() {
        let method = request.method().as_str().to_owned();
        let asked = Asked {
            method: &method,
            address: request.url(),
            if_none_match: header(&request, "If-None-Match"),
        };
        let reply = site.answer(&asked);
        respond(request, reply);
    }
}

/// Listens and answers, for as long as the program lives.
pub fn run(config: &Config) -> Result<(), ServeError> {
    let server = Server::http(config.bind).map_err(|source| ServeError::Bind {
        address: config.bind,
        reason: source.to_string(),
    })?;
    let (server, site) = (Arc::new(server), Arc::new(Site::new(config)));
    eprintln!(
        "rimini-web {VERSION}: ascolto su http://{}, pagine in {}",
        config.bind,
        config.web_dir.display()
    );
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

    /// A site in a temporary folder: a page and a data file.
    fn site(name: &str) -> (Site, PathBuf) {
        let root = std::env::temp_dir().join(format!("rimini-web-{name}-{}", std::process::id()));
        std::fs::create_dir_all(root.join("dati")).expect("a folder");
        std::fs::write(
            root.join("index.html"),
            "<!DOCTYPE html><title>Rimini</title>",
        )
        .expect("a page");
        std::fs::write(root.join("dati/citta-1.bin"), [7_u8; 4096]).expect("data");
        let config = Config {
            bind: SocketAddr::from(([127, 0, 0, 1], 0)),
            web_dir: root.clone(),
        };
        (Site::new(&config), root)
    }

    fn asked(address: &str) -> Asked<'_> {
        Asked {
            method: "GET",
            address,
            if_none_match: None,
        }
    }

    #[test]
    fn whoever_asks_gets_the_version_and_the_files_of_the_site_and_nothing_else() {
        let (site, root) = site("answer");
        assert!(matches!(
            site.answer(&asked("/api/version")),
            Reply::Version
        ));
        let Reply::File { found, kind } = site.answer(&asked("/")) else {
            panic!("the page was expected");
        };
        assert_eq!((found.length, kind), (36, "text/html; charset=utf-8"));
        let Reply::File { found, kind } = site.answer(&asked("/dati/citta-1.bin?x")) else {
            panic!("the data was expected");
        };
        assert_eq!((found.length, kind), (4096, "application/octet-stream"));

        // The browser's copy is still good: no need to send it again.
        let again = Asked {
            if_none_match: Some(&found.tag),
            ..asked("/dati/citta-1.bin")
        };
        assert!(matches!(site.answer(&again), Reply::NotModified(tag) if tag == found.tag));

        for nowhere in ["/manca.html", "/../etc/passwd"] {
            assert!(matches!(site.answer(&asked(nowhere)), Reply::NotFound));
        }
        let writing = Asked {
            method: "POST",
            ..asked("/")
        };
        assert!(matches!(site.answer(&writing), Reply::BadMethod));
        std::fs::remove_dir_all(&root).expect("cleaned");
    }

    /// One request over a real socket; returns status line, headers and body as text.
    fn get(to: SocketAddr, address: &str) -> String {
        let mut stream = TcpStream::connect(to).expect("connected");
        write!(
            stream,
            "GET {address} HTTP/1.1\r\nHost: prova\r\nConnection: close\r\n\r\n"
        )
        .expect("sent");
        let mut answer = Vec::new();
        stream.read_to_end(&mut answer).expect("answered");
        String::from_utf8_lossy(&answer).into_owned()
    }

    #[test]
    fn over_a_real_socket_the_answers_are_proper_http() {
        let (site, root) = site("socket");
        let server = Arc::new(Server::http("127.0.0.1:0").expect("a free port"));
        let address = server.server_addr().to_ip().expect("an address");
        let worker = {
            let server = Arc::clone(&server);
            std::thread::spawn(move || work(&server, &site))
        };

        let version = get(address, "/api/version");
        assert!(
            version.starts_with("HTTP/1.1 200")
                && version.ends_with(&format!("{{\"app\":\"rimini\",\"version\":\"{VERSION}\"}}")),
            "{version}"
        );

        let page = get(address, "/");
        assert!(
            !page.contains("WWW-Authenticate"),
            "a password was asked for: {page}"
        );
        assert!(
            page.starts_with("HTTP/1.1 200") && page.ends_with("<title>Rimini</title>"),
            "{page}"
        );
        for wanted in [
            "Content-Type: text/html; charset=utf-8",
            "Content-Length: 36",
            "ETag: \"24-",
            "X-Content-Type-Options: nosniff",
            "Content-Security-Policy: default-src 'self'",
        ] {
            assert!(page.contains(wanted), "{wanted} is missing in {page}");
        }

        let missing = get(address, "/manca");
        assert!(missing.starts_with("HTTP/1.1 404"), "{missing}");

        server.unblock();
        worker.join().expect("the worker stops when told");
        std::fs::remove_dir_all(&root).expect("cleaned");
    }
}
