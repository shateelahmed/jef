//! `jef stash [push]`, `stash pop`, `stash clear` and `stash list`.

mod common;

use common::{stderr_of, stdout_of, Fixture};

/// Run jef; (exit code, stdout, stderr).
fn run(f: &Fixture, args: &[&str]) -> (i32, String, String) {
    let out = f.jef(args).output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        stdout_of(&out),
        stderr_of(&out),
    )
}

/// Run jef and expect exit `code`; stdout followed by stderr.
fn expect(f: &Fixture, args: &[&str], code: i32) -> String {
    let (got, stdout, stderr) = run(f, args);
    let all = format!("{stdout}{stderr}");
    assert_eq!(got, code, "jef {args:?} exited {got}:\n{all}");
    all
}

/// stdout only (git's own messages go to stderr, straight through with -j 1).
fn stdout_only(f: &Fixture, args: &[&str]) -> String {
    let (code, stdout, stderr) = run(f, args);
    assert!(
        code == 0 || code == 3,
        "jef {args:?} exited {code}:\n{stdout}{stderr}"
    );
    stdout
}

fn has(all: &str, text: &str) {
    assert!(all.contains(text), "expected {text:?} in:\n{all}");
}

fn lacks(all: &str, text: &str) {
    assert!(!all.contains(text), "did not expect {text:?} in:\n{all}");
}

/// Modify the tracked README.md.
fn change_tracked(f: &Fixture, repo: &str) {
    let path = f.repo(repo).join("README.md");
    let mut text = std::fs::read_to_string(&path).unwrap();
    text.push_str("changed\n");
    std::fs::write(path, text).unwrap();
}

/// One stash entry (a changed tracked file, stashed).
fn make_stash(f: &Fixture, repo: &str) {
    // distinct content each time: identical stashes made within a second share their commit
    let n = stash_count(f, repo);
    std::fs::write(f.repo(repo).join("README.md"), format!("stash {n}\n")).unwrap();
    f.git_in(repo, &["stash", "push", "-q"]);
}

fn stash_count(f: &Fixture, repo: &str) -> usize {
    f.git_in(repo, &["stash", "list"]).lines().count()
}

fn porcelain(f: &Fixture, repo: &str) -> String {
    f.git_in(repo, &["status", "--porcelain"])
}

#[test]
fn stashes_a_modified_tracked_file() {
    for args in [&["stash"][..], &["stash", "push"]] {
        let f = Fixture::new();
        change_tracked(&f, "alpha");
        let all = expect(&f, args, 0);
        has(&all, "Action: stash");
        has(&all, "Include untracked: false");
        has(&all, "Working directory alpha");
        has(&all, "Stashed");
        has(&all, "1 done, 0 failed, 2 skipped");
        lacks(&all, "Working directory beta");
        lacks(&all, "Working directory gamma");
        assert_eq!(stash_count(&f, "alpha"), 1);
        assert_eq!(porcelain(&f, "alpha"), "");
    }
}

#[test]
fn untracked_only_is_skipped_without_u_and_stashed_with_it() {
    let f = Fixture::new();
    std::fs::write(f.repo("beta").join("new.txt"), "new\n").unwrap();
    let all = expect(&f, &["stash"], 0);
    lacks(&all, "Working directory beta");
    assert!(f.repo("beta").join("new.txt").exists());
    let all = expect(&f, &["stash", "-u"], 0);
    has(&all, "Include untracked: true");
    has(&all, "Working directory beta");
    has(&all, "Stashed");
    assert!(!f.repo("beta").join("new.txt").exists());
    assert_eq!(porcelain(&f, "beta"), "");
}

#[test]
fn dry_run_leaves_the_change() {
    for args in [&["stash", "-n"][..], &["stash", "push", "-n"]] {
        let f = Fixture::new();
        change_tracked(&f, "alpha");
        let all = expect(&f, args, 0);
        has(&all, "Dry run: true");
        has(&all, "Would stash");
        has(&all, "1 done, 0 failed, 2 skipped");
        lacks(&all, "Stashed");
        assert_ne!(porcelain(&f, "alpha"), "");
        assert_eq!(stash_count(&f, "alpha"), 0);
    }
}

#[test]
fn skip_dirs_repositories_are_not_touched() {
    let f = Fixture::new();
    change_tracked(&f, "skipme");
    let all = expect(&f, &["stash"], 0);
    lacks(&all, "Working directory skipme");
    assert_ne!(porcelain(&f, "skipme"), "");
}

#[test]
fn takes_no_arguments() {
    let f = Fixture::new();
    let all = expect(&f, &["stash", "extra"], 2);
    lacks(&all, "Working directory");
}

#[test]
fn a_failing_stash_is_reported_and_exits_3() {
    let f = Fixture::new();
    change_tracked(&f, "alpha");
    change_tracked(&f, "beta");
    // a stale index.lock makes git stash push fail; git status still reads the repository
    std::fs::write(f.repo("alpha").join(".git").join("index.lock"), "").unwrap();
    let all = expect(&f, &["stash"], 3);
    has(&all, "Could not stash");
    has(&all, "Working directory beta");
    has(&all, "1 done, 1 failed, 1 skipped");
    assert_ne!(porcelain(&f, "alpha"), "");
    assert_eq!(porcelain(&f, "beta"), "");
}

#[test]
fn clear_with_yes_clears_the_repositories_that_have_stashes() {
    let f = Fixture::new();
    make_stash(&f, "alpha");
    make_stash(&f, "alpha");
    let all = expect(&f, &["stash", "clear", "-y"], 0);
    has(&all, "Action: clear");
    has(&all, "Will clear these stashes:");
    has(&all, "  alpha: 2 stashes");
    has(&all, "Working directory alpha");
    has(&all, "Cleared 2 stashes");
    has(&all, "1 done, 0 failed, 2 skipped");
    lacks(&all, "beta");
    assert_eq!(stash_count(&f, "alpha"), 0);
}

#[test]
fn clear_without_stashes_asks_nothing() {
    let f = Fixture::new();
    let all = expect(&f, &["stash", "clear"], 0);
    has(&all, "No stashes to clear");
    lacks(&all, "[y/N]");
    lacks(&all, "Will clear");
}

#[test]
fn clear_without_terminal_exits_2_and_keeps_the_stashes() {
    let f = Fixture::new();
    make_stash(&f, "alpha");
    let all = expect(&f, &["stash", "clear"], 2);
    has(
        &all,
        "Not running in a terminal. Re-run with --yes to clear. Nothing was cleared.",
    );
    assert_eq!(stash_count(&f, "alpha"), 1);
}

#[test]
fn clear_dry_run_prints_the_plan_and_keeps_the_stashes() {
    let f = Fixture::new();
    make_stash(&f, "alpha");
    let all = expect(&f, &["stash", "clear", "-n"], 0);
    has(&all, "Dry run: true");
    has(&all, "Would clear these stashes:");
    has(&all, "  alpha: 1 stash\n");
    has(&all, "1 done, 0 failed, 2 skipped");
    lacks(&all, "[y/N]");
    lacks(&all, "Cleared");
    assert_eq!(stash_count(&f, "alpha"), 1);
}

#[test]
fn push_options_do_not_go_with_other_actions() {
    let f = Fixture::new();
    make_stash(&f, "alpha");
    for args in [
        &["stash", "clear", "-u"][..],
        &["stash", "-u", "clear"],
        &["stash", "-y"],
        &["stash", "pop", "-u"],
        &["stash", "list", "-n"],
        &["stash", "list", "-y"],
        &["stash", "pop", "clear"],
    ] {
        let all = expect(&f, args, 2);
        lacks(&all, "Working directory");
    }
    assert_eq!(stash_count(&f, "alpha"), 1);
}

#[test]
fn pop_restores_the_change() {
    let f = Fixture::new();
    make_stash(&f, "alpha");
    let all = expect(&f, &["stash", "pop"], 0);
    has(&all, "Action: pop");
    has(&all, "Working directory alpha");
    has(&all, "Popped stash@{0}: WIP on main");
    has(&all, "1 done, 0 failed, 2 skipped");
    lacks(&all, "Working directory beta");
    assert_ne!(porcelain(&f, "alpha"), "");
    assert_eq!(stash_count(&f, "alpha"), 0);
}

#[test]
fn pop_dry_run_keeps_the_stash() {
    let f = Fixture::new();
    make_stash(&f, "alpha");
    let all = expect(&f, &["stash", "pop", "-n"], 0);
    has(&all, "Dry run: true");
    has(&all, "Would pop stash@{0}: WIP on main");
    has(&all, "1 done, 0 failed, 2 skipped");
    lacks(&all, "Popped");
    assert_eq!(porcelain(&f, "alpha"), "");
    assert_eq!(stash_count(&f, "alpha"), 1);
}

#[test]
fn a_conflicting_pop_fails_and_keeps_the_stash() {
    let f = Fixture::new();
    make_stash(&f, "alpha");
    std::fs::write(
        f.repo("alpha").join("README.md"),
        "conflicting local change\n",
    )
    .unwrap();
    let all = expect(&f, &["stash", "pop"], 3);
    has(&all, "Could not pop (the stash is kept)");
    has(&all, "0 done, 1 failed, 2 skipped");
    assert_eq!(stash_count(&f, "alpha"), 1);
}

#[test]
fn pop_restores_untracked_files_stashed_with_u() {
    let f = Fixture::new();
    std::fs::write(f.repo("beta").join("new.txt"), "new\n").unwrap();
    expect(&f, &["stash", "-u"], 0);
    assert!(!f.repo("beta").join("new.txt").exists());
    let all = expect(&f, &["stash", "pop"], 0);
    has(&all, "Popped stash@{0}");
    assert!(f.repo("beta").join("new.txt").exists());
    assert_eq!(stash_count(&f, "beta"), 0);
}

#[test]
fn list_shows_the_stashes_and_changes_nothing() {
    let f = Fixture::new();
    make_stash(&f, "alpha");
    make_stash(&f, "alpha");
    let before = f.git_in("alpha", &["stash", "list"]);
    let all = expect(&f, &["stash", "list"], 0);
    has(&all, "Action: list");
    lacks(&all, "Dry run");
    has(&all, "\nTotal: 2 stashes in 1 repository\n\nalpha (2)\n");
    has(&all, "  - stash@{0} (");
    has(&all, "  - stash@{1} (");
    has(&all, ") WIP on main: ");
    lacks(&all, "beta");
    lacks(&all, "Summary");
    assert_eq!(f.git_in("alpha", &["stash", "list"]), before);
    assert_eq!(porcelain(&f, "alpha"), "");
}

#[test]
fn list_dates_are_minutes() {
    let f = Fixture::new();
    make_stash(&f, "alpha");
    let all = expect(&f, &["stash", "list"], 0);
    let line = all.lines().find(|l| l.contains("stash@{0}")).unwrap();
    let date = &line[line.find('(').unwrap() + 1..line.find(')').unwrap()];
    assert_eq!(date.len(), 16, "{line}");
    assert_eq!(&date[10..11], " ", "{line}");
}

#[test]
fn list_without_stashes() {
    let f = Fixture::new();
    let all = expect(&f, &["stash", "list"], 0);
    has(&all, "No stashes");
}

#[test]
fn repo_filter_stashes_only_the_named_repositories() {
    let f = Fixture::new();
    change_tracked(&f, "alpha");
    change_tracked(&f, "beta");
    let all = expect(&f, &["stash", "-m", "alpha"], 0);
    has(&all, "Repositories: alpha");
    lacks(&all, "Working directory beta");
    assert_eq!(porcelain(&f, "alpha"), "");
    assert_ne!(porcelain(&f, "beta"), "");
}

#[test]
fn parallel_output_matches_sequential() {
    let f = Fixture::new();
    make_stash(&f, "alpha");
    make_stash(&f, "gamma");
    for action in ["list", "pop"] {
        let mut args = vec!["stash", action];
        if action == "pop" {
            args.push("-n");
        }
        let one = stdout_only(&f, &[&args[..], &["-j", "1"]].concat());
        let many = stdout_only(&f, &[&args[..], &["-j", "3"]].concat());
        common::assert_same_output(&one, &many);
    }
}
