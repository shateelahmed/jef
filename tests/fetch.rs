//! `jef fetch: the scenarios of tests/fetch.bats and the fetch specs.

mod common;

use std::fs;
use std::path::Path;

use common::{stderr_of, stdout_of, Fixture};

/// Create `branch` on origin only, from a scratch clone, so no repository has a
/// remote-tracking ref for it until it fetches.
fn origin_branch(f: &Fixture, repo: &str, branch: &str) {
    let scratch = f.root.join(format!("scratch-origin-{repo}"));
    let origin = f.origin(repo);
    f.git(
        &f.root,
        &["clone", "-q", path_str(&origin), path_str(&scratch)],
    );
    let spec = format!("HEAD:refs/heads/{branch}");
    f.git(&scratch, &["push", "-q", "origin", spec.as_str()]);
    fs::remove_dir_all(&scratch).unwrap();
}

/// A branch that exists locally and on origin (its remote-tracking ref is created by the push).
fn add_remote_branch(f: &Fixture, repo: &str, branch: &str) {
    f.add_local_branch(repo, branch);
    f.git_in(repo, &["push", "-q", "origin", branch]);
}

fn has_ref(f: &Fixture, repo: &str, full_ref: &str) -> bool {
    f.git_command(
        &f.repo(repo),
        &["show-ref", "--verify", "--quiet", full_ref],
    )
    .status()
    .unwrap()
    .success()
}

fn path_str(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn fetches_every_repository_and_prints_the_headers() {
    let f = Fixture::new();
    origin_branch(&f, "alpha", "feat");
    origin_branch(&f, "beta", "feat");
    f.remote_commit("alpha", "feat", "a.txt");
    f.remote_commit("beta", "feat", "b.txt");
    let out = f.jef(&["fetch"]).assert().success().get_output().clone();
    let stdout = stdout_of(&out);
    assert!(stdout.contains(&format!("Target directory: {}", f.ws.display())));
    for name in ["alpha", "beta", "gamma"] {
        assert!(
            stdout.contains(&format!("Working directory: {name}\n")),
            "{stdout}"
        );
    }
    assert!(!stdout.contains("Working directory: skipme"));
    assert!(!stdout.contains("Working directory: plain"));
    assert!(has_ref(&f, "alpha", "refs/remotes/origin/feat"));
    assert!(has_ref(&f, "beta", "refs/remotes/origin/feat"));
}

#[test]
fn prunes_remote_tracking_refs_deleted_upstream() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.git(&f.origin("alpha"), &["branch", "-q", "-D", "feat"]);
    assert!(has_ref(&f, "alpha", "refs/remotes/origin/feat"));
    f.jef(&["fetch"]).assert().success();
    assert!(!has_ref(&f, "alpha", "refs/remotes/origin/feat"));
}

#[test]
fn repo_filter_fetches_only_the_named_repositories() {
    let f = Fixture::new();
    for name in ["alpha", "beta", "gamma"] {
        origin_branch(&f, name, "feat");
        f.remote_commit(name, "feat", "x.txt");
    }
    let out = f
        .jef(&["fetch", "-m", "alpha,gamma"])
        .assert()
        .success()
        .get_output()
        .clone();
    let stdout = stdout_of(&out);
    assert!(stdout.contains("Repositories: alpha,gamma"), "{stdout}");
    assert!(stdout.contains("Working directory: alpha"));
    assert!(stdout.contains("Working directory: gamma"));
    assert!(!stdout.contains("Working directory: beta"));
    assert!(
        stdout.contains("Summary: 2 done, 0 failed, 0 skipped"),
        "{stdout}"
    );
    assert!(has_ref(&f, "alpha", "refs/remotes/origin/feat"));
    assert!(has_ref(&f, "gamma", "refs/remotes/origin/feat"));
    assert!(!has_ref(&f, "beta", "refs/remotes/origin/feat"));
}

#[test]
fn ordered_output_is_the_same_for_any_job_count() {
    let f = Fixture::new();
    let one = f
        .jef(&["fetch", "-j", "1"])
        .assert()
        .success()
        .get_output()
        .clone();
    let four = f
        .jef(&["fetch", "-j", "4"])
        .assert()
        .success()
        .get_output()
        .clone();
    common::assert_same_output(&stdout_of(&one), &stdout_of(&four));
    let out = stdout_of(&four);
    let summary = out.lines().last().unwrap();
    assert!(
        summary.starts_with("Summary: 3 done, 0 failed, 0 skipped in ") && summary.ends_with('s'),
        "{summary}"
    );
}

#[test]
fn invalid_job_count_is_a_usage_error() {
    let f = Fixture::new();
    let out = f
        .jef(&["fetch", "-j", "0"])
        .assert()
        .code(2)
        .get_output()
        .clone();
    assert!(stderr_of(&out).contains("needs a positive integer"));
}

#[test]
fn one_failing_repository_gives_exit_3_and_is_counted() {
    let f = Fixture::new();
    let nowhere = f.root.join("nowhere.git");
    f.git_in("beta", &["remote", "set-url", "origin", path_str(&nowhere)]);
    let out = f
        .jef(&["fetch", "-j", "2"])
        .assert()
        .code(3)
        .get_output()
        .clone();
    assert!(
        stdout_of(&out).contains("Summary: 2 done, 1 failed, 0 skipped"),
        "{}",
        stdout_of(&out)
    );
}
