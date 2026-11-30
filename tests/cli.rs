//! The command-line surface: help, version, usage errors, global options, stubs.

mod common;

use common::{stdout_of, Fixture};
use predicates::prelude::*;

const SUBCOMMANDS: [&str; 17] = [
    "checkout",
    "delete",
    "exec",
    "fetch",
    "find",
    "merge",
    "merged",
    "migrate",
    "pull",
    "push",
    "rebase",
    "stash",
    "status",
    "sync",
    "which",
    "config",
    "completions",
];

#[test]
fn help_lists_every_subcommand() {
    let f = Fixture::empty();
    let out = f.jef(&["--help"]).assert().success().get_output().clone();
    let stdout = stdout_of(&out);
    for name in SUBCOMMANDS {
        assert!(
            stdout.contains(&format!("  {name} ")),
            "{name} missing from:\n{stdout}"
        );
    }
    for flag in ["--directory", "--repo", "--jobs", "--no-color", "--version"] {
        assert!(stdout.contains(flag), "{flag} missing");
    }
}

#[test]
fn every_subcommand_has_help() {
    let f = Fixture::empty();
    for name in SUBCOMMANDS {
        f.jef(&[name, "--help"])
            .assert()
            .success()
            .stdout(predicate::str::contains("Usage: jef"))
            .stdout(predicate::str::contains("--repo"));
    }
    f.jef(&["help", "checkout"]).assert().success();
}

#[test]
fn version() {
    let f = Fixture::empty();
    f.jef(&["--version"])
        .assert()
        .success()
        .stdout(format!("jef {}\n", env!("CARGO_PKG_VERSION")));
    f.jef(&["-V"]).assert().success();
}

#[test]
fn usage_errors_exit_2() {
    let f = Fixture::empty();
    f.jef(&[]).assert().code(2);
    f.jef(&["bogus"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("bogus"));
    f.jef(&["which", "--bogus"]).assert().code(2);
    f.jef(&["which", "-j", "0"]).assert().code(2);
    f.jef(&["which", "-j", "x"]).assert().code(2);
    f.jef(&["checkout"]).assert().code(2);
    f.jef(&["fetch", "-c"]).assert().code(2);
    f.jef(&["fetch", "--clear-proxy"]).assert().code(2);
    f.jef(&["merge", "a"]).assert().code(2);
    f.jef(&["stash", "pop", "-u"]).assert().code(2);
}

#[test]
fn global_options_after_the_subcommand() {
    let f = Fixture::new();
    f.write_config("");
    f.jef(&[
        "which",
        "-d",
        f.ws.to_str().unwrap(),
        "-m",
        "beta",
        "-j",
        "2",
        "--no-color",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("beta        main"))
    .stdout(predicate::str::contains("alpha").not());
}

#[test]
fn exec_rejects_an_unknown_option_before_the_command() {
    let f = Fixture::new();
    f.jef(&["exec", "--bogus", "git", "status"])
        .assert()
        .code(2);
    // after the first command word everything belongs to the command
    f.jef(&["exec", "-n", "git", "log", "-1", "--bogus", "-h"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Would run: git log -1 --bogus -h"));
    // -- lets the command itself start with a dash
    f.jef(&["exec", "-n", "--", "-weird"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Would run: -weird"));
}

#[test]
fn completions_for_every_shell() {
    let f = Fixture::empty();
    for shell in ["bash", "zsh", "fish", "powershell", "elvish"] {
        f.jef(&["completions", shell])
            .assert()
            .success()
            .stdout(predicate::str::contains("jef"));
    }
    f.jef(&["completions", "tcsh"]).assert().code(2);
}

#[test]
fn no_progress_is_a_global_option_and_nothing_reaches_a_non_terminal_stderr() {
    let f = Fixture::new();
    for args in [
        &["--no-progress", "which"][..],
        &["which", "--no-progress"],
        &["which"],
    ] {
        let output = f.jef(args).assert().success().get_output().clone();
        assert!(
            String::from_utf8_lossy(&output.stderr).is_empty(),
            "{args:?}"
        );
    }
}
