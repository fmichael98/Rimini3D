//! Which file a request means, and what kind of file it is.
//!
//! A request can only name files inside the folder of the page: the path is
//! taken apart and put together again from pieces that cannot climb out of it.

use std::fs::File;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// Folders a path may go down through, at most.
const DEEPEST: usize = 6;
/// Longest name of a file or folder.
const LONGEST_NAME: usize = 100;

/// The path of a file of the site, relative to its folder: plain names
/// separated by `/`, never hidden files, never `..`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SitePath(String);

impl SitePath {
    /// Reads the path out of the address of a request (`/dati/citta.json?x=1`).
    /// A folder means its `index.html`. Nothing, if the path is not one of ours.
    pub fn parse(address: &str) -> Option<Self> {
        let path = address
            .split(['?', '#'])
            .next()
            .unwrap_or_default()
            .strip_prefix('/')?;
        let mut names: Vec<&str> = path.split('/').collect();
        if names.last().is_none_or(|last| last.is_empty()) {
            names.pop();
            names.push("index.html");
        }
        let plain = |name: &&str| {
            !name.is_empty()
                && name.len() <= LONGEST_NAME
                && !name.starts_with('.')
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-'))
        };
        (names.len() <= DEEPEST && names.iter().all(plain)).then(|| Self(names.join("/")))
    }

    /// The path, as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// What the browser is told the file is, from its extension.
    pub fn content_type(&self) -> &'static str {
        match self
            .0
            .rsplit_once('.')
            .map(|(_, extension)| extension.to_ascii_lowercase())
            .as_deref()
        {
            Some("html") => "text/html; charset=utf-8",
            Some("css") => "text/css; charset=utf-8",
            Some("js") => "text/javascript; charset=utf-8",
            Some("json") => "application/json",
            Some("svg") => "image/svg+xml",
            Some("jpg" | "jpeg") => "image/jpeg",
            Some("png") => "image/png",
            Some("txt") => "text/plain; charset=utf-8",
            _ => "application/octet-stream",
        }
    }
}

/// A file found, ready to be sent.
#[derive(Debug)]
pub struct Found {
    /// The file, open.
    pub file: File,
    /// How long it is.
    pub length: u64,
    /// A tag that changes when the file does: the browser shows it to ask "still the same?".
    pub tag: String,
}

/// Opens a file of the site. Nothing if it is not there (or is a folder).
pub fn open(root: &Path, path: &SitePath) -> std::io::Result<Option<Found>> {
    let file = match File::open(root.join(path.as_str())) {
        Ok(file) => file,
        Err(error)
            if matches!(
                error.kind(),
                std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(None);
        }
        Err(error) => return Err(error),
    };
    let facts = file.metadata()?;
    if !facts.is_file() {
        return Ok(None);
    }
    let changed = facts
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_secs());
    Ok(Some(Found {
        file,
        length: facts.len(),
        tag: format!("\"{:x}-{changed:x}\"", facts.len()),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_made_of_plain_names_and_a_folder_means_its_index() {
        let path = |address| SitePath::parse(address).map(|path| path.as_str().to_owned());
        assert_eq!(path("/").as_deref(), Some("index.html"));
        assert_eq!(path("/app.js?v=3").as_deref(), Some("app.js"));
        assert_eq!(
            path("/dati/tex512/roof_tiles_c.jpg#x").as_deref(),
            Some("dati/tex512/roof_tiles_c.jpg")
        );
        assert_eq!(path("/dati/").as_deref(), Some("dati/index.html"));
        assert_eq!(
            path("/dati/citta-1.bin").as_deref(),
            Some("dati/citta-1.bin")
        );
    }

    #[test]
    fn a_path_that_tries_to_leave_the_folder_is_not_a_path() {
        for address in [
            "",
            "index.html",
            "/../etc/passwd",
            "/dati/../../etc/passwd",
            "/.env",
            "/dati/.nascosto",
            "//etc/passwd",
            "/dati//citta.json",
            "/%2e%2e/etc/passwd",
            "/dati\\..\\x",
            "/a/b/c/d/e/f/g.txt",
            "/con spazio.txt",
            "/città.json",
            "/x\0y",
        ] {
            assert_eq!(SitePath::parse(address), None, "{address:?}");
        }
        assert_eq!(
            SitePath::parse(&format!("/{}", "a".repeat(LONGEST_NAME + 1))),
            None
        );
    }

    #[test]
    fn the_extension_says_what_a_file_is() {
        let kind = |address| SitePath::parse(address).map(|path| path.content_type());
        assert_eq!(kind("/"), Some("text/html; charset=utf-8"));
        assert_eq!(kind("/app.js"), Some("text/javascript; charset=utf-8"));
        assert_eq!(kind("/dati/citta.json"), Some("application/json"));
        assert_eq!(kind("/dati/tex/brick_c.JPG"), Some("image/jpeg"));
        assert_eq!(kind("/dati/citta-1.bin"), Some("application/octet-stream"));
        assert_eq!(kind("/senza-estensione"), Some("application/octet-stream"));
    }

    #[test]
    fn a_file_is_found_with_its_length_and_a_tag_that_follows_its_content() {
        let folder = std::env::temp_dir().join(format!("rimini-web-files-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("dati")).expect("a folder");
        std::fs::write(folder.join("dati/citta.json"), b"{}").expect("a file");
        let path = SitePath::parse("/dati/citta.json").expect("a path");
        let found = open(&folder, &path).expect("readable").expect("there");
        assert_eq!(found.length, 2);
        assert!(
            found.tag.starts_with("\"2-") && found.tag.ends_with('"'),
            "{}",
            found.tag
        );
        std::fs::write(folder.join("dati/citta.json"), b"{\"a\":1}").expect("a file");
        assert_ne!(
            open(&folder, &path).expect("readable").expect("there").tag,
            found.tag
        );
        // Not there, a folder, a file used as a folder: all "nothing".
        for address in ["/manca.txt", "/dati", "/dati/citta.json/x"] {
            let path = SitePath::parse(address).expect("a path");
            assert!(
                open(&folder, &path).expect("readable").is_none(),
                "{address}"
            );
        }
        std::fs::remove_dir_all(&folder).expect("cleaned");
    }
}
