//! `jef push <branch>: the scenarios of tests/push.bats and the push specs.

mod common;

use std::fs;

use common::{stderr_of, stdout_of, Fixture};

/// A branch that exists locally and on origin (pushed without upstream tracking).
fn add_remote_branch(f: &Fixture, repo: &str, branch: &str) {
    f.add_local_branch(repo, branch);
    f.git_in(repo, &["push", "-q", "origin", branch]);
}

fn origin_has(f: &Fixture, repo: &str, branch: &str) -> bool {
    let refspec = format!("refs/heads/{branch}");
    f.git_command(
        &f.origin(repo),
        &["show-ref", "--verify", "--quiet", refspec.as_str()],
    )
    .status()
    .unwrap()
    .success()
}

fn origin_tip(f: &Fixture, repo: &str, branch: &str) -> String {
    let refspec = format!("refs/heads/{branch}");
    f.git(&f.origin(repo), &["rev-parse", refspec.as_str()])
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
fn pushes_the_branch_from_repositories_that_have_it_locally() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    f.add_local_branch("beta", "feat");
    f.add_local_branch("skipme", "feat");
    let stdout = stdout_of(
        &f.jef(&["push", "feat"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Branch to push: feat"), "{stdout}");
    assert!(stdout.contains("Working directory alpha"));
    assert!(stdout.contains("Working directory beta"));
    assert!(!stdout.contains("Working directory gamma"));
    assert!(!stdout.contains("Working directory skipme"));
    assert!(origin_has(&f, "alpha", "feat"));
    assert!(origin_has(&f, "beta", "feat"));
    assert!(!origin_has(&f, "gamma", "feat"));
    assert!(!origin_has(&f, "skipme", "feat"));
    assert_eq!(f.current_branch("alpha"), "feat");
    assert_eq!(
        f.git_in("alpha", &["rev-parse", "--abbrev-ref", "feat@{upstream}"]),
        "origin/feat"
    );
}

#[test]
fn pushes_new_commits_on_an_already_published_branch() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.commit_on("alpha", "feat", "p.txt");
    f.jef(&["push", "feat"]).assert().success();
    assert_eq!(
        origin_tip(&f, "alpha", "feat"),
        f.git_in("alpha", &["rev-parse", "feat"])
    );
}

#[test]
fn requires_exactly_one_argument() {
    let f = Fixture::new();
    f.jef(&["push"]).assert().code(2);
}

#[test]
fn an_up_to_date_branch_is_not_pushed_nor_checked_out() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    let (stdout, log) = traced(&f, &["push", "feat"]);
    assert!(stdout.contains("Nothing to push"), "{stdout}");
    assert!(
        stdout.contains("Summary: 0 done, 0 failed, 3 skipped"),
        "{stdout}"
    );
    assert_eq!(git_runs(&log, "push"), 0, "{log}");
    assert_eq!(f.current_branch("alpha"), "main");
}

#[test]
fn an_up_to_date_branch_without_upstream_gets_tracking_set() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.git_in("alpha", &["fetch", "-q", "origin"]);
    let before = f
        .git_command(
            &f.repo("alpha"),
            &["rev-parse", "--abbrev-ref", "feat@{upstream}"],
        )
        .output()
        .unwrap();
    assert!(!before.status.success());
    let stdout = stdout_of(
        &f.jef(&["push", "feat"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Nothing to push"));
    assert_eq!(
        f.git_in("alpha", &["rev-parse", "--abbrev-ref", "feat@{upstream}"]),
        "origin/feat"
    );
    assert_eq!(f.current_branch("alpha"), "main");
}

#[test]
fn a_new_branch_is_pushed() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    let stdout = stdout_of(
        &f.jef(&["push", "feat"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(!stdout.contains("Nothing to push"));
    assert!(origin_has(&f, "alpha", "feat"));
}

#[test]
fn the_number_of_commits_being_pushed_is_reported() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.checkout("alpha", "feat");
    f.commit_on("alpha", "feat", "one.txt");
    f.commit_on("alpha", "feat", "two.txt");
    let stdout = stdout_of(
        &f.jef(&["push", "feat"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Pushing 2 commits"), "{stdout}");
    assert_eq!(
        origin_tip(&f, "alpha", "feat"),
        f.git_in("alpha", &["rev-parse", "feat"])
    );
    f.commit_on("alpha", "feat", "three.txt");
    let stdout = stdout_of(
        &f.jef(&["push", "feat"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Pushing 1 commit"), "{stdout}");
    assert!(!stdout.contains("1 commits"));
}

#[test]
fn a_branch_behind_origin_is_not_pushed() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.remote_commit("alpha", "feat", "r.txt");
    f.git_in("alpha", &["fetch", "-q", "origin"]);
    let (stdout, log) = traced(&f, &["push", "feat"]);
    assert!(
        stdout.contains("Nothing to push (behind origin)"),
        "{stdout}"
    );
    assert!(
        stdout.contains("Summary: 0 done, 0 failed, 3 skipped"),
        "{stdout}"
    );
    assert_eq!(git_runs(&log, "push"), 0, "{log}");
    assert_eq!(f.current_branch("alpha"), "main");
}

#[test]
fn a_diverged_branch_is_attempted_and_fails() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.checkout("alpha", "feat");
    f.commit_on("alpha", "feat", "mine.txt");
    f.remote_commit("alpha", "feat", "theirs.txt");
    let out = f
        .jef(&["push", "feat"])
        .assert()
        .code(3)
        .get_output()
        .clone();
    assert!(stdout_of(&out).contains("1 failed"), "{}", stdout_of(&out));
}

#[test]
fn an_unknown_remote_tip_is_attempted_and_fails() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.remote_commit("alpha", "feat", "r.txt");
    let (_, log) = traced(&f, &["push", "feat"]);
    assert_eq!(git_runs(&log, "push"), 1, "{log}");
}

#[test]
fn an_unreachable_origin_fails_the_repository_without_pushing() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    let nowhere = f.root.join("does-not-exist.git");
    f.git_in(
        "alpha",
        &["remote", "set-url", "origin", nowhere.to_str().unwrap()],
    );
    let (stdout, log) = traced(&f, &["push", "feat"]);
    assert!(stdout.contains("Could not reach origin"), "{stdout}");
    assert_eq!(git_runs(&log, "push"), 0, "{log}");
    assert_eq!(f.current_branch("alpha"), "main");
}

#[test]
fn dry_run_says_nothing_to_push_for_an_up_to_date_branch() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    let stdout = stdout_of(
        &f.jef(&["push", "-n", "feat"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Nothing to push"));
    assert!(!stdout.contains("Would push"));
}

#[test]
fn dry_run_says_nothing_to_push_for_a_branch_behind_origin() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.remote_commit("alpha", "feat", "r.txt");
    f.git_in("alpha", &["fetch", "-q", "origin"]);
    let stdout = stdout_of(
        &f.jef(&["push", "-n", "feat"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Nothing to push (behind origin)"));
    assert!(!stdout.contains("Would push"));
}

#[test]
fn dry_run_reports_a_new_branch_and_the_commit_count_without_changing_anything() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    add_remote_branch(&f, "beta", "feat");
    f.checkout("beta", "feat");
    f.commit_on("beta", "feat", "x.txt");
    f.checkout("beta", "main");
    let stdout = stdout_of(
        &f.jef(&["push", "-n", "feat"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Dry run: true"), "{stdout}");
    assert!(stdout.contains("Would push feat to origin"), "{stdout}");
    assert!(stdout.contains("Would push 1 commit"), "{stdout}");
    assert!(!origin_has(&f, "alpha", "feat"));
    assert_eq!(f.current_branch("alpha"), "main");
    assert_eq!(f.current_branch("beta"), "main");
}

#[test]
fn repo_filter_pushes_only_the_named_repositories() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    f.add_local_branch("beta", "feat");
    let stdout = stdout_of(
        &f.jef(&["push", "feat", "-m", "alpha"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Repositories: alpha"));
    assert!(stdout.contains("Working directory alpha"));
    assert!(!stdout.contains("Working directory beta"));
    assert!(origin_has(&f, "alpha", "feat"));
    assert!(!origin_has(&f, "beta", "feat"));
}

#[test]
fn an_unknown_repository_is_a_usage_error_and_pushes_nothing() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    let out = f
        .jef(&["push", "feat", "-m", "alpha,nosuch"])
        .assert()
        .code(2)
        .get_output()
        .clone();
    assert!(stderr_of(&out).contains("unknown repository 'nosuch'"));
    assert!(!origin_has(&f, "alpha", "feat"));
}

#[test]
fn a_failed_checkout_is_reported_and_nothing_is_pushed() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    f.checkout("alpha", "feat");
    f.commit_on("alpha", "feat", "conflict.txt");
    f.checkout("alpha", "main");
    // an untracked file that the checkout would overwrite
    fs::write(f.repo("alpha").join("conflict.txt"), "local\n").unwrap();
    let out = f
        .jef(&["push", "feat"])
        .assert()
        .code(3)
        .get_output()
        .clone();
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("Could not checkout to feat. skipping..."),
        "{stdout}"
    );
    assert!(!origin_has(&f, "alpha", "feat"));
    assert_eq!(f.current_branch("alpha"), "main");
}
