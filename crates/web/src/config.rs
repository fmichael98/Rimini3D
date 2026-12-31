//! The config file: a handful of `key = value` lines (the part of TOML the
//! other services of the house use, so the same tools can read and edit it).

use std::net::SocketAddr;
use std::path::{Path, PathBuf};

/// Where the page and its data are, unless the config says otherwise.
const DEFAULT_WEB_DIR: &str = "/usr/local/share/rimini/web";

/// What is wrong with a config file.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The file cannot be read.
    #[error("non riesco a leggere {path}: {source}")]
    Read {
        /// The file.
        path: PathBuf,
        /// Why.
        source: std::io::Error,
    },
    /// A line that is not `key = value`.
    #[error("riga {0} del config: non è nella forma chiave = valore")]
    Line(usize),
    /// A key that must be there.
    #[error("nel config manca «{0}»")]
    Missing(&'static str),
    /// A value that is not what its key needs.
    #[error("nel config «{key}» non va: {value}")]
    Value {
        /// The key.
        key: &'static str,
        /// What was found.
        value: String,
    },
}

/// What the server needs to know, already checked.
#[derive(Debug)]
pub struct Config {
    /// Address and port to listen on.
    pub bind: SocketAddr,
    /// Folder with the page and its data.
    pub web_dir: PathBuf,
}

/// One `key = value` line, or nothing for a blank line or a comment.
fn line(number: usize, text: &str) -> Result<Option<(&str, &str)>, ConfigError> {
    let text = text.trim();
    if text.is_empty() || text.starts_with('#') {
        return Ok(None);
    }
    let (key, value) = text.split_once('=').ok_or(ConfigError::Line(number))?;
    let (key, value) = (key.trim(), value.trim());
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(ConfigError::Line(number));
    }
    let value = match value.strip_prefix('"') {
        // A quoted text: up to the closing quote; after it, only a comment.
        Some(quoted) => {
            let (inside, after) = quoted.split_once('"').ok_or(ConfigError::Line(number))?;
            let after = after.trim();
            if inside.contains('\\') || !(after.is_empty() || after.starts_with('#')) {
                return Err(ConfigError::Line(number));
            }
            inside
        }
        // A number: up to a comment, if any.
        None => value.split('#').next().unwrap_or_default().trim(),
    };
    Ok(Some((key, value)))
}

impl Config {
    /// Reads and checks a config file.
    pub fn read(path: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|source| ConfigError::Read {
            path: path.to_owned(),
            source,
        })?;
        Self::parse(&text)
    }

    /// Checks the text of a config file. Keys it does not know are for
    /// somebody else (the public address is the reverse proxy's business), or
    /// left from when the site had a password.
    pub fn parse(text: &str) -> Result<Self, ConfigError> {
        let (mut bind, mut web_dir) = (None, None);
        for (index, text) in text.lines().enumerate() {
            let Some((key, value)) = line(index + 1, text)? else {
                continue;
            };
            match key {
                "bind" => {
                    let address = value.parse::<SocketAddr>();
                    bind = Some(address.map_err(|_| ConfigError::Value {
                        key: "bind",
                        value: value.to_owned(),
                    })?);
                }
                "web_dir" => web_dir = Some(PathBuf::from(value)),
                _ => {}
            }
        }
        let web_dir = web_dir.unwrap_or_else(|| PathBuf::from(DEFAULT_WEB_DIR));
        if !web_dir.is_absolute() {
            return Err(ConfigError::Value {
                key: "web_dir",
                value: web_dir.display().to_string(),
            });
        }
        Ok(Self {
            bind: bind.ok_or(ConfigError::Missing("bind"))?,
            web_dir,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_config_like_the_installed_one_is_read() {
        let text = "# Rimini sul web\nbind = \"0.0.0.0:8108\"   # porta di casa\npublic_host = \"esempio.example\"\npublic_port = 21443\n\nweb_dir = \"/srv/rimini/web\"\n";
        let config = Config::parse(text).expect("a good config");
        assert_eq!(config.bind.to_string(), "0.0.0.0:8108");
        assert_eq!(config.web_dir, PathBuf::from("/srv/rimini/web"));
    }

    #[test]
    fn what_a_password_left_behind_is_no_trouble() {
        let text = "bind = \"0.0.0.0:8112\"\npassword_hash = \"pbkdf2-sha256$10000$x$y\"\nmax_fails = 5\nlock_minutes = 15\n";
        let config = Config::parse(text).expect("a config of before");
        assert_eq!(config.bind.port(), 8112);
    }

    #[test]
    fn what_is_not_said_has_its_default_and_what_must_be_said_is_asked_for() {
        let config = Config::parse("bind = \"127.0.0.1:8108\"\n").expect("a good config");
        assert_eq!(config.web_dir, PathBuf::from(DEFAULT_WEB_DIR));
        assert!(matches!(
            Config::parse("web_dir = \"/srv/rimini/web\"\n"),
            Err(ConfigError::Missing("bind"))
        ));
    }

    #[test]
    fn a_bad_config_says_what_is_wrong() {
        let good = "bind = \"127.0.0.1:8108\"\n";
        for (line, bad) in [
            (2, "questa riga non va\n"),
            (2, "web_dir = \"senza fine\n"),
            (2, "web_dir = \"/a\" e poi altro\n"),
        ] {
            assert!(matches!(
                Config::parse(&format!("{good}{bad}")),
                Err(ConfigError::Line(number)) if number == line
            ));
        }
        assert!(matches!(
            Config::parse(&format!("{good}web_dir = \"relativa/web\"\n")),
            Err(ConfigError::Value { key: "web_dir", .. })
        ));
        assert!(matches!(
            Config::parse("bind = \"casa:porta\"\n"),
            Err(ConfigError::Value { key: "bind", .. })
        ));
        assert!(matches!(
            Config::read(Path::new("/non/esiste/config.toml")),
            Err(ConfigError::Read { .. })
        ));
    }
}
