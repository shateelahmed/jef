//! `jef pull <branch>: the scenarios of tests/pull.bats and the pull spec.

mod common;

use std::fs;

use common::{stdout_of, Fixture};

/// Create `branch` on origin only (a scratch clone, so no repository gets a tracking ref).
fn origin_branch(f: &Fixture, repo: &str, branch: &str) {
    let scratch = f.root.join(format!("scratch-origin-{repo}"));
    let origin = f.origin(repo);
    f.git(
        &f.root,
        &[
            "clone",
            "-q",
            origin.to_str().unwrap(),
            scratch.to_str().unwrap(),
        ],
    );
    let spec = format!("HEAD:refs/heads/{branch}");
    f.git(&scratch, &["push", "-q", "origin", spec.as_str()]);
    fs::remove_dir_all(&scratch).unwrap();
}

/// Run jef with the git trace on; returns stdout and the trace (one "built-in: git ..." line per git run).
fn traced(f: &Fixture, args: &[&str]) -> (String, String) {
    let trace = f.root.join("git-trace.log");
    let _ = fs::remove_file(&trace);
    let out = f.jef(args).env("GIT_TRACE", &trace).output().unwrap();
    let log = fs::read_to_string(&trace).unwrap_or_default();
    (stdout_of(&out), log)
}

fn git_runs(trace: &str, command: &str) -> usize {
    let needle = format!("built-in: git {command}");
    trace.lines().filter(|line| line.contains(&needle)).count()
}

#[test]
fn fetches_and_pulls_new_upstream_commits() {
    let f = Fixture::new();
    f.remote_commit("alpha", "main", "new.txt");
    let out = f
        .jef(&["pull", "main"])
        .assert()
        .success()
        .get_output()
        .clone();
    let stdout = stdout_of(&out);
    assert!(stdout.contains("Branch to pull: main"), "{stdout}");
    assert!(stdout.contains("Working directory alpha"));
    assert!(stdout.contains("Working directory beta"));
    assert!(!stdout.contains("Working directory skipme"));
    assert!(!stdout.contains("Working directory plain"));
    assert!(f.repo("alpha").join("new.txt").exists());
}

#[test]
fn only_repositories_whose_remote_has_the_branch_are_pulled_and_checked_out() {
    let f = Fixture::new();
    origin_branch(&f, "alpha", "develop");
    f.remote_commit("alpha", "develop", "d.txt");
    let stdout = stdout_of(
        &f.jef(&["pull", "develop"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Working directory alpha"));
    assert!(!stdout.contains("Working directory beta"));
    assert_eq!(f.current_branch("alpha"), "develop");
    assert!(f.repo("alpha").join("d.txt").exists());
    assert_eq!(f.current_branch("beta"), "main");
}

#[test]
fn a_local_only_branch_is_ignored() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "localonly");
    let stdout = stdout_of(
        &f.jef(&["pull", "localonly"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(!stdout.contains("Working directory"), "{stdout}");
}

#[test]
fn requires_exactly_one_argument() {
    let f = Fixture::new();
    f.jef(&["pull"]).assert().code(2);
}

#[test]
fn does_not_ask_ls_remote_and_fetches_each_repository_once() {
    let f = Fixture::new();
    let (_, log) = traced(&f, &["pull", "main"]);
    assert_eq!(git_runs(&log, "ls-remote"), 0, "{log}");
    assert_eq!(git_runs(&log, "fetch --all --prune"), 3, "{log}");
}

#[test]
fn a_branch_deleted_on_the_remote_is_pruned_and_the_repository_skipped() {
    let f = Fixture::new();
    f.git_in("alpha", &["branch", "gone"]);
    f.git_in("alpha", &["push", "-q", "origin", "gone"]);
    f.git_in("alpha", &["branch", "-q", "-D", "gone"]);
    let first = stdout_of(
        &f.jef(&["pull", "gone"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(first.contains("Working directory alpha"), "{first}");
    f.git(&f.origin("alpha"), &["branch", "-q", "-D", "gone"]);
    let second = stdout_of(
        &f.jef(&["pull", "gone"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(!second.contains("Working directory"), "{second}");
}

#[test]
fn repo_filter_pulls_only_the_named_repositories() {
    let f = Fixture::new();
    f.remote_commit("alpha", "main", "a.txt");
    f.remote_commit("beta", "main", "b.txt");
    f.remote_commit("gamma", "main", "c.txt");
    let stdout = stdout_of(
        &f.jef(&["pull", "main", "-m", "alpha", "--repo", "beta"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Working directory alpha"));
    assert!(stdout.contains("Working directory beta"));
    assert!(!stdout.contains("Working directory gamma"));
    assert!(f.repo("alpha").join("a.txt").exists());
    assert!(f.repo("beta").join("b.txt").exists());
    assert!(!f.repo("gamma").join("c.txt").exists());
}

#[test]
fn a_failed_checkout_is_reported_and_nothing_is_pulled() {
    let f = Fixture::new();
    origin_branch(&f, "alpha", "develop");
    f.remote_commit("alpha", "develop", "d.txt");
    // an untracked file that the checkout would overwrite
    fs::write(f.repo("alpha").join("d.txt"), "local\n").unwrap();
    let out = f
        .jef(&["pull", "develop"])
        .assert()
        .code(3)
        .get_output()
        .clone();
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("Could not checkout to develop. skipping..."),
        "{stdout}"
    );
    assert!(
        stdout.contains("Summary: 0 done, 1 failed, 2 skipped"),
        "{stdout}"
    );
    assert_eq!(f.current_branch("alpha"), "main");
}
