//! `rimini-web`: the little server that hands the web preview of the city
//! (the page in `web/` and the data made by `rimini-tools web`) to a browser.
//!
//! It does one thing: it serves the files of one folder, to whoever reaches it
//! (no password: there is nothing private in a map).
//! No rules of the city live here; the page itself is plain files.
//!
//! ```text
//! rimini-web [--config FILE]     serve (default: /etc/rimini/config.toml)
//! rimini-web --version
//! rimini-web check-config FILE   say whether a config file is good
//! ```

use std::path::Path;
use std::process::ExitCode;

mod config;
mod files;
mod serve;

use config::Config;

/// The version of this program, the one `/api/version` answers.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Where the config is, unless `--config` says otherwise.
const DEFAULT_CONFIG: &str = "/etc/rimini/config.toml";
const USAGE: &str = "uso: rimini-web [--config FILE] | --version | check-config FILE";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match run(&words) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("rimini-web: {problem}");
            ExitCode::FAILURE
        }
    }
}

fn run(words: &[&str]) -> Result<(), String> {
    match words {
        ["--version" | "-V"] => println!("rimini-web {VERSION}"),
        ["check-config", file] => {
            let config = Config::read(Path::new(file)).map_err(|error| error.to_string())?;
            println!(
                "ok: ascolto su {}, pagine in {}",
                config.bind,
                config.web_dir.display()
            );
        }
        [] | ["--config", _] => {
            let file = words.get(1).copied().unwrap_or(DEFAULT_CONFIG);
            let config = Config::read(Path::new(file)).map_err(|error| error.to_string())?;
            serve::run(&config).map_err(|error| error.to_string())?;
        }
        _ => return Err(USAGE.to_owned()),
    }
    Ok(())
}
