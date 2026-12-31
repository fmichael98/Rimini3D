//! Project automation, run as `cargo xtask <task>`.
//!
//! * `cargo xtask arch`  — checks that every crate only depends on what the
//!   architecture allows (see `docs/ARCHITECTURE.md`).
//! * `cargo xtask check` — everything CI checks: format, lints, tests, `arch`.
//! * `cargo xtask check --core` — the same without the Bevy crates: quick,
//!   and enough when only the rules of the game were touched.

use std::collections::BTreeSet;
use std::process::{Command, ExitCode};

/// The hexagon, written down: for each workspace crate, the complete list of
/// crates it may depend on.
///
/// Dependencies point inwards: adapters → app → domain; the generators of
/// geometry and textures (`worldgen`, `materials`) are as pure as the domain.
/// A crate that is not listed here, or a dependency that is not listed for
/// its crate, fails the check. **Adding a line here is an architecture
/// decision** — say why in `docs/adr/`. The core (`domain`, `app`,
/// `worldgen`, `materials`) must stay free of engines, file formats and I/O.
const ALLOWED: &[(&str, &[&str])] = &[
    ("rimini-domain", &["glam", "libm", "thiserror"]),
    (
        "rimini-worldgen",
        &[
            "rimini-domain",
            "rimini-materials",
            "glam",
            "i_overlay",
            "i_triangle",
        ],
    ),
    ("rimini-materials", &[]),
    ("rimini-app", &["rimini-domain", "glam", "thiserror"]),
    (
        "rimini-scans",
        &[
            "rimini-materials",
            "jpeg-decoder",
            "serde",
            "serde_json",
            "thiserror",
        ],
    ),
    (
        "rimini-osm",
        &[
            "rimini-domain",
            "rimini-app",
            "glam",
            // Cutting a footprint into its bodies (docs/adr/0006).
            "i_overlay",
            // Reading the picture of the town from the air (docs/adr/0007).
            "jpeg-decoder",
            "serde",
            "serde_json",
            "flate2",
            "thiserror",
        ],
    ),
    (
        "rimini-client",
        &[
            "rimini-domain",
            "rimini-app",
            "rimini-worldgen",
            "rimini-materials",
            "bevy",
        ],
    ),
    // The little server of the web preview: it knows nothing of the city,
    // it hands out files (docs/adr/0005).
    ("rimini-web", &["tiny_http", "thiserror"]),
    (
        "rimini-tools",
        &[
            "rimini-domain",
            "rimini-app",
            "rimini-osm",
            "rimini-worldgen",
            "rimini-materials",
            "rimini-scans",
            "serde_json",
            "glam",
            "clap",
            "png",
            "jpeg-encoder",
            "flate2",
            // The sums of the files of the package (docs/adr/0012).
            "sha2",
        ],
    ),
    (
        "rimini",
        &[
            "rimini-domain",
            "rimini-app",
            "rimini-osm",
            "rimini-scans",
            "rimini-materials",
            "rimini-client",
            "clap",
        ],
    ),
    ("xtask", &["serde_json"]),
];

/// Extra crates allowed as dev-dependencies (tests only), for every crate.
const ALLOWED_IN_TESTS: &[&str] = &["proptest", "rimini-domain"];

/// The crates that pull in Bevy (slow to build); skipped by `check --core`.
const ENGINE_CRATES: &[&str] = &["rimini-client", "rimini"];

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let result = match arguments.as_slice() {
        ["arch"] => arch(),
        ["check"] => check(false),
        ["check", "--core"] => check(true),
        _ => Err("usage: cargo xtask <arch | check [--core]>".to_owned()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("xtask: {message}");
            ExitCode::FAILURE
        }
    }
}

fn cargo() -> Command {
    Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned()))
}

fn arch() -> Result<(), String> {
    let output = cargo()
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .output()
        .map_err(|error| format!("cannot run cargo metadata: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| format!("cannot parse cargo metadata: {error}"))?;
    let packages = metadata["packages"]
        .as_array()
        .ok_or("cargo metadata has no packages")?;

    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    for package in packages {
        let name = package["name"].as_str().unwrap_or_default();
        seen.insert(name.to_owned());
        let Some((_, allowed)) = ALLOWED.iter().find(|(krate, _)| *krate == name) else {
            problems.push(format!(
                "crate `{name}` is not in the architecture table (xtask/src/main.rs)"
            ));
            continue;
        };
        for dependency in package["dependencies"].as_array().into_iter().flatten() {
            let dependency_name = dependency["name"].as_str().unwrap_or_default();
            let in_tests = dependency["kind"].as_str() == Some("dev");
            let ok = allowed.contains(&dependency_name)
                || (in_tests && ALLOWED_IN_TESTS.contains(&dependency_name));
            if !ok {
                problems.push(format!(
                    "`{name}` must not depend on `{dependency_name}`{}",
                    if in_tests { " (even in tests)" } else { "" }
                ));
            }
        }
    }
    for (krate, _) in ALLOWED {
        if !seen.contains(*krate) {
            problems.push(format!(
                "crate `{krate}` is in the architecture table but not in the workspace"
            ));
        }
    }

    if problems.is_empty() {
        println!(
            "architecture: ok ({} crates, dependencies point inwards)",
            packages.len()
        );
        Ok(())
    } else {
        Err(format!(
            "architecture violations:\n  - {}\nSee docs/ARCHITECTURE.md before changing the table in xtask/src/main.rs.",
            problems.join("\n  - ")
        ))
    }
}

fn check(core_only: bool) -> Result<(), String> {
    let mut scope = vec!["--workspace"];
    if core_only {
        for krate in ENGINE_CRATES {
            scope.extend(["--exclude", krate]);
        }
    }

    run("format", cargo().args(["fmt", "--all", "--check"]))?;
    run(
        "lints",
        cargo().arg("clippy").args(&scope).args([
            "--all-targets",
            "--all-features",
            "--",
            "-D",
            "warnings",
        ]),
    )?;
    run(
        "tests",
        cargo().arg("test").args(&scope).arg("--all-features"),
    )?;
    arch()?;
    println!(
        "check: all good{}",
        if core_only {
            " (core only: Bevy crates skipped)"
        } else {
            ""
        }
    );
    Ok(())
}

fn run(step: &str, command: &mut Command) -> Result<(), String> {
    println!("--- {step}: {command:?}");
    let status = command
        .status()
        .map_err(|error| format!("cannot run {step}: {error}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{step} failed"))
    }
}
