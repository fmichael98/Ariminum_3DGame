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
/// Dependencies point inwards: adapters (`map`, `client`) → app → domain.
/// A crate that is not listed here, or a dependency that is not listed for
/// its crate, fails the check. **Adding a line here is an architecture
/// decision** — say why in `docs/adr/`. The core (`domain`, `app`) must stay
/// free of engines, file formats and I/O; the client never knows the map
/// package, and the reader of the package never knows Bevy.
const ALLOWED: &[(&str, &[&str])] = &[
    ("game-domain", &["glam", "libm", "rapier3d", "thiserror"]),
    ("game-app", &["game-domain", "glam", "thiserror"]),
    (
        "game-map",
        &[
            "game-domain",
            "game-app",
            "glam",
            "gltf",
            "image",
            "serde",
            "serde_json",
            "thiserror",
        ],
    ),
    ("game-client", &["game-domain", "game-app", "bevy"]),
    ("game", &["game-app", "game-map", "game-client", "clap"]),
    // The light edition for a browser (docs/adr/0010).
    (
        "game-lite",
        &[
            "game-domain",
            "game-app",
            "game-map",
            "flate2",
            "glam",
            "image",
            "serde",
            "serde_json",
            "sha2",
            "thiserror",
            "zip",
        ],
    ),
    (
        "game-browser",
        &[
            "game-domain",
            "game-app",
            "game-map",
            "game-lite",
            "glam",
            "serde",
            "serde_json",
            "thiserror",
            "wasm-bindgen",
        ],
    ),
    // The little server: it knows nothing of the game. Its rules are apart.
    ("ariminum-core", &["thiserror"]),
    (
        "ariminum",
        &[
            "ariminum-core",
            "argon2",
            "flate2",
            "hmac",
            "rustix",
            "serde",
            "serde_json",
            "sha2",
            "thiserror",
            "tiny_http",
        ],
    ),
    ("xtask", &["serde_json"]),
];

/// Extra crates allowed as dev-dependencies (tests only), for every crate.
const ALLOWED_IN_TESTS: &[&str] = &["proptest", "game-domain"];

/// The crates that pull in Bevy (slow to build); skipped by `check --core`.
const ENGINE_CRATES: &[&str] = &["game-client", "game"];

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
