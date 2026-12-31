//! `jef rebase <branch> <onto> [-p] [-n] [-y]`.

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

/// `branch` gets a commit of its own (pushed), then `base` gets one too, so rebasing has to
/// replay a commit. HEAD stays on what it was (main).
fn diverge(f: &Fixture, repo: &str, branch: &str, base: &str) {
    f.commit_on(repo, branch, &format!("{branch}.txt"));
    f.git_in(repo, &["push", "-q", "origin", branch]);
    f.commit_on(repo, base, &format!("{base}-{branch}.txt"));
}

fn is_ancestor(f: &Fixture, repo: &str, a: &str, b: &str) -> bool {
    f.git_command(&f.repo(repo), &["merge-base", "--is-ancestor", a, b])
        .status()
        .unwrap()
        .success()
}

fn rebase_in_progress(f: &Fixture, repo: &str) -> bool {
    let git = f.repo(repo).join(".git");
    git.join("rebase-merge").exists() || git.join("rebase-apply").exists()
}

fn origin_rev(f: &Fixture, repo: &str, branch: &str) -> Option<String> {
    let out = f
        .git_command(
            &f.origins,
            &[
                "--git-dir",
                f.origin(repo).to_str().unwrap(),
                "rev-parse",
                "--verify",
                "-q",
                &format!("refs/heads/{branch}"),
            ],
        )
        .output()
        .unwrap();
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

/// Both sides change README.md, so rebasing feat onto main conflicts.
fn conflicting(f: &Fixture, repo: &str) {
    f.commit_on(repo, "feat", "README.md");
    std::fs::write(f.repo(repo).join("README.md"), "main side\n").unwrap();
    f.git_in(repo, &["commit", "-q", "-am", "main"]);
}

#[test]
fn replays_the_branch_where_both_exist() {
    let f = Fixture::new();
    diverge(&f, "alpha", "feat", "main");
    f.add_local_branch("beta", "feat"); // already contains main: up to date
    let before = f.git_in("alpha", &["rev-parse", "feat"]);
    let all = expect(&f, &["rebase", "-y", "feat", "main"], 0);
    for text in [
        "Branch: feat",
        "Onto: main",
        "Push: false",
        "Dry run: false",
        "Will rebase 'feat' onto 'main':",
        "  alpha: 1 commit",
        "  beta: already up to date",
        "Working directory alpha",
        "feat is already up to date with main",
        "Summary: 1 done, 0 failed, 2 skipped",
    ] {
        has(&all, text);
    }
    assert_eq!(f.current_branch("alpha"), "feat");
    assert!(is_ancestor(&f, "alpha", "main", "feat"));
    assert_ne!(f.git_in("alpha", &["rev-parse", "feat"]), before);
    assert!(f.repo("alpha").join("main-feat.txt").exists());
    assert!(f.repo("alpha").join("feat.txt").exists());
}

#[test]
fn repositories_lacking_a_branch_are_skipped_silently() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    f.add_local_branch("beta", "other");
    let all = expect(&f, &["rebase", "-y", "feat", "other"], 0);
    lacks(&all, "Working directory");
    lacks(&all, "Will rebase");
    has(&all, "Summary: 0 done, 0 failed, 3 skipped");
}

#[test]
fn up_to_date_is_skipped_and_not_checked_out() {
    let f = Fixture::new();
    f.commit_on("alpha", "feat", "f.txt");
    let all = expect(&f, &["rebase", "feat", "main"], 0); // no prompt: nothing to rebase
    has(&all, "already up to date");
    lacks(&all, "Will rebase");
    assert_eq!(f.current_branch("alpha"), "main");
    has(&all, "Summary: 0 done, 0 failed, 3 skipped");
}

#[test]
fn a_conflict_aborts_and_exits_3_while_others_continue() {
    let f = Fixture::new();
    conflicting(&f, "alpha");
    diverge(&f, "beta", "feat", "main");
    let before = f.git_in("alpha", &["rev-parse", "feat"]);
    let all = expect(&f, &["rebase", "-y", "feat", "main"], 3);
    has(
        &all,
        "Rebase of feat onto main failed in alpha; aborted, nothing changed",
    );
    assert_eq!(f.git_in("alpha", &["rev-parse", "feat"]), before);
    assert!(!rebase_in_progress(&f, "alpha"));
    assert_eq!(f.git_in("alpha", &["status", "--porcelain"]), "");
    assert!(is_ancestor(&f, "beta", "main", "feat"));
    has(&all, "Summary: 1 done, 1 failed, 1 skipped");
}

#[test]
fn a_dirty_tree_fails_without_aborting_anything() {
    let f = Fixture::new();
    diverge(&f, "alpha", "feat", "main");
    std::fs::write(f.repo("alpha").join("README.md"), "local edit\n").unwrap();
    let before = f.git_in("alpha", &["rev-parse", "feat"]);
    let all = expect(&f, &["rebase", "-y", "feat", "main"], 3);
    has(&all, "Rebase of feat onto main failed in alpha");
    assert_eq!(f.git_in("alpha", &["rev-parse", "feat"]), before);
    assert!(!rebase_in_progress(&f, "alpha"));
    let kept = std::fs::read_to_string(f.repo("alpha").join("README.md")).unwrap();
    assert_eq!(kept, "local edit\n");
}

#[test]
fn push_force_pushes_the_rebased_branch() {
    let f = Fixture::new();
    diverge(&f, "alpha", "feat", "main");
    let all = expect(&f, &["rebase", "-y", "-p", "feat", "main"], 0);
    has(&all, "Push: true");
    has(&all, "force-push it to origin");
    assert_eq!(
        origin_rev(&f, "alpha", "feat").unwrap(),
        f.git_in("alpha", &["rev-parse", "feat"])
    );
}

#[test]
fn without_push_origin_is_untouched() {
    let f = Fixture::new();
    diverge(&f, "alpha", "feat", "main");
    let before = origin_rev(&f, "alpha", "feat");
    expect(&f, &["rebase", "-y", "feat", "main"], 0);
    assert_eq!(origin_rev(&f, "alpha", "feat"), before);
}

#[test]
fn push_skips_an_up_to_date_branch() {
    let f = Fixture::new();
    f.commit_on("alpha", "feat", "f.txt");
    expect(&f, &["rebase", "-y", "-p", "feat", "main"], 0);
    assert_eq!(origin_rev(&f, "alpha", "feat"), None);
}

#[test]
fn a_failed_push_fails_the_repository() {
    let f = Fixture::new();
    diverge(&f, "alpha", "feat", "main");
    f.remote_commit("alpha", "feat", "other.txt"); // the lease is stale
    let all = expect(&f, &["rebase", "-y", "-p", "feat", "main"], 3);
    has(&all, "Could not force-push feat to origin in alpha");
    has(&all, "Summary: 0 done, 1 failed, 2 skipped");
}

#[test]
fn dry_run_changes_nothing_even_with_yes() {
    let f = Fixture::new();
    diverge(&f, "alpha", "feat", "main");
    let before = f.git_in("alpha", &["rev-parse", "feat"]);
    let all = expect(&f, &["rebase", "-n", "-y", "-p", "feat", "main"], 0);
    has(&all, "Dry run: true");
    has(&all, "Would rebase feat onto main (1 commit)");
    has(&all, "Would force-push feat to origin");
    lacks(&all, "Will rebase");
    assert_eq!(f.git_in("alpha", &["rev-parse", "feat"]), before);
    assert_eq!(f.current_branch("alpha"), "main");
    has(&all, "Summary: 1 done, 0 failed, 2 skipped");
    let all = expect(&f, &["rebase", "--dry-run", "feat", "main"], 0);
    has(&all, "Would rebase feat onto main");
    lacks(&all, "force-push");
}

#[test]
fn no_terminal_without_yes_exits_2_and_changes_nothing() {
    let f = Fixture::new();
    diverge(&f, "alpha", "feat", "main");
    let before = f.git_in("alpha", &["rev-parse", "feat"]);
    let all = expect(&f, &["rebase", "feat", "main"], 2);
    has(&all, "Will rebase 'feat' onto 'main':");
    has(
        &all,
        "Not running in a terminal. Re-run with --yes to rebase. Nothing was rebased.",
    );
    assert_eq!(f.git_in("alpha", &["rev-parse", "feat"]), before);
    assert_eq!(f.current_branch("alpha"), "main");
}

#[test]
fn branch_missing_everywhere_exits_2_before_any_plan() {
    let f = Fixture::new();
    diverge(&f, "alpha", "feat", "main");
    for args in [
        &["rebase", "-y", "feat", "nosuch"][..],
        &["rebase", "-n", "feat", "nosuch"],
        &["rebase", "feat", "nosuch"],
    ] {
        let all = expect(&f, args, 2);
        has(&all, "Branch 'nosuch' does not exist in any repository");
        lacks(&all, "Branch 'feat' does not exist");
        lacks(&all, "Will rebase");
        lacks(&all, "[y/N]");
        lacks(&all, "Not running in a terminal");
    }
    let all = expect(&f, &["rebase", "-y", "nosuch1", "nosuch2"], 2);
    has(&all, "Branch 'nosuch1' does not exist in any repository");
    has(&all, "Branch 'nosuch2' does not exist in any repository");
    assert_eq!(f.current_branch("alpha"), "main");
}

#[test]
fn a_remote_only_branch_counts_as_absent() {
    let f = Fixture::new();
    diverge(&f, "alpha", "feat", "main");
    f.remote_only_branch("alpha", "onlyremote");
    let all = expect(&f, &["rebase", "-y", "feat", "onlyremote"], 2);
    has(&all, "Branch 'onlyremote' does not exist in any repository");
}

#[test]
fn requires_two_branches_and_valid_names() {
    let f = Fixture::new();
    expect(&f, &["rebase", "only-one"], 2);
    expect(&f, &["rebase"], 2);
    let all = expect(&f, &["rebase", "--", "-bad", "main"], 2);
    has(&all, "'-bad' is not a valid branch name");
    let all = expect(&f, &["rebase", "--", "feat", "-bad"], 2);
    has(&all, "'-bad' is not a valid branch name");
}

#[test]
fn skip_dirs_repositories_are_ignored() {
    let f = Fixture::new();
    diverge(&f, "skipme", "feat", "main");
    let all = expect(&f, &["rebase", "-y", "feat", "main"], 2);
    lacks(&all, "Working directory skipme");
    lacks(&all, "Will rebase");
}

#[test]
fn repo_filter_rebases_only_the_named_repositories() {
    let f = Fixture::new();
    diverge(&f, "alpha", "feat", "main");
    diverge(&f, "beta", "feat", "main");
    let all = expect(&f, &["rebase", "-y", "-m", "alpha", "feat", "main"], 0);
    has(&all, "Repositories: alpha");
    lacks(&all, "Working directory beta");
    has(&all, "Summary: 1 done, 0 failed, 0 skipped");
    assert!(is_ancestor(&f, "alpha", "main", "feat"));
    assert!(!is_ancestor(&f, "beta", "main", "feat"));
}

#[test]
fn parallel_output_matches_sequential() {
    let f = Fixture::new();
    for repo in ["alpha", "beta", "gamma"] {
        diverge(&f, repo, "feat", "main");
    }
    let one = stdout_only(&f, &["rebase", "-n", "-j", "1", "feat", "main"]);
    let many = stdout_only(&f, &["rebase", "-n", "-j", "3", "feat", "main"]);
    common::assert_same_output(&one, &many);
}
