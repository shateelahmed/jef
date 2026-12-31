//! `jef checkout <branch>` and `jef checkout -b <new_branch> <base>` (with `-m`; the picker
//! needs a terminal, its key handling is unit-tested in src/ui/picker.rs).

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

fn has_local(f: &Fixture, repo: &str, branch: &str) -> bool {
    f.git_command(
        &f.repo(repo),
        &[
            "show-ref",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )
    .status()
    .unwrap()
    .success()
}

/// A branch with one commit of its own, pushed and kept locally (HEAD stays).
fn branch_with_commit(f: &Fixture, repo: &str, branch: &str) {
    f.commit_on(repo, branch, &format!("{branch}.txt"));
    f.git_in(repo, &["push", "-q", "origin", branch]);
}

fn config_get(f: &Fixture, repo: &str, key: &str) -> bool {
    f.git_command(&f.repo(repo), &["config", "--get", key])
        .output()
        .unwrap()
        .status
        .success()
}

#[test]
fn switches_repositories_that_have_the_branch() {
    let f = Fixture::new();
    for repo in ["alpha", "beta", "skipme"] {
        f.add_local_branch(repo, "feat");
    }
    let all = expect(&f, &["checkout", "feat"], 0);
    has(&all, &format!("Target directory: {}", f.ws.display()));
    has(&all, "Branch to checkout: feat");
    has(&all, "Working directory alpha");
    has(&all, "Working directory beta");
    has(&all, "Checked out");
    lacks(&all, "Working directory gamma");
    lacks(&all, "Working directory skipme");
    lacks(&all, "Working directory plain");
    has(&all, "Summary: 2 done, 0 failed, 1 skipped");
    assert_eq!(f.current_branch("alpha"), "feat");
    assert_eq!(f.current_branch("beta"), "feat");
    assert_eq!(f.current_branch("gamma"), "main");
    assert_eq!(f.current_branch("skipme"), "main");
}

#[test]
fn branch_nowhere_prints_no_repository() {
    let f = Fixture::new();
    let all = expect(&f, &["checkout", "nope"], 0);
    lacks(&all, "Working directory");
}

#[test]
fn a_remote_only_branch_is_not_checked_out() {
    let f = Fixture::new();
    f.remote_only_branch("alpha", "feat");
    let all = expect(&f, &["checkout", "feat"], 0);
    lacks(&all, "Working directory alpha");
    assert_eq!(f.current_branch("alpha"), "main");
}

#[test]
fn already_on_the_branch_still_reports_checked_out() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    f.checkout("alpha", "feat");
    let all = expect(&f, &["checkout", "feat"], 0);
    has(&all, "Working directory alpha");
    has(&all, "Checked out");
    assert_eq!(f.current_branch("alpha"), "feat");
}

#[test]
fn a_failing_checkout_is_reported_and_exits_3() {
    let f = Fixture::new();
    f.commit_on("alpha", "feat", "README.md");
    std::fs::write(f.repo("alpha").join("README.md"), "dirty\n").unwrap();
    f.add_local_branch("beta", "feat");
    let all = expect(&f, &["checkout", "feat"], 3);
    has(&all, "Could not checkout");
    has(&all, "Summary: 1 done, 1 failed, 1 skipped");
    assert_eq!(f.current_branch("alpha"), "main");
    assert_eq!(f.current_branch("beta"), "feat");
}

#[test]
fn requires_exactly_one_branch() {
    let f = Fixture::new();
    expect(&f, &["checkout"], 2);
    let all = expect(&f, &["checkout", "a", "b"], 2);
    lacks(&all, "Working directory");
    let all = expect(&f, &["checkout", "--", "-x"], 2);
    has(&all, "'-x' is not a valid branch name");
}

#[test]
fn new_branch_with_repo_filter_is_created_at_the_base() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "dev");
    branch_with_commit(&f, "beta", "dev");
    let all = expect(
        &f,
        &["checkout", "-b", "feat", "dev", "-m", "alpha,beta"],
        0,
    );
    has(&all, "New branch: feat");
    has(&all, "Base: dev");
    has(&all, "Working directory alpha");
    has(&all, "Created and checked out");
    has(&all, "2 done, 0 failed, 0 skipped");
    for repo in ["alpha", "beta"] {
        assert_eq!(f.current_branch(repo), "feat");
        assert_eq!(
            f.git_in(repo, &["rev-parse", "feat"]),
            f.git_in(repo, &["rev-parse", "dev"])
        );
    }
    assert!(!has_local(&f, "gamma", "feat"));
    assert_eq!(f.current_branch("gamma"), "main");
}

#[test]
fn a_remote_base_does_not_become_the_upstream() {
    let f = Fixture::new();
    let all = expect(
        &f,
        &["checkout", "-b", "feat", "origin/main", "-m", "alpha"],
        0,
    );
    has(&all, "Created and checked out");
    assert_eq!(f.current_branch("alpha"), "feat");
    assert!(!config_get(&f, "alpha", "branch.feat.merge"));
}

#[test]
fn repeated_repo_flags_and_space_separated_names() {
    let f = Fixture::new();
    let all = expect(
        &f,
        &[
            "checkout",
            "--new",
            "feat",
            "main",
            "--repo",
            "alpha",
            "--repo",
            "beta gamma",
        ],
        0,
    );
    has(&all, "3 done");
}

#[test]
fn new_branch_requires_two_arguments_and_valid_names() {
    let f = Fixture::new();
    expect(&f, &["checkout", "-b", "feat"], 2);
    expect(&f, &["checkout", "-b", "a", "b", "c"], 2);
    expect(
        &f,
        &["checkout", "-b", "bad name", "main", "-m", "alpha"],
        2,
    );
    let all = expect(&f, &["checkout", "-b", "feat", "--", "-base"], 2);
    has(&all, "'-base' is not a valid base");
    assert!(!has_local(&f, "alpha", "feat"));
    assert!(!has_local(&f, "alpha", "a"));
}

#[test]
fn repo_filter_without_new_checks_out_only_there() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    f.add_local_branch("beta", "feat");
    let all = expect(&f, &["checkout", "-m", "alpha", "feat"], 0);
    has(&all, "Repositories: alpha");
    has(&all, "Working directory alpha");
    lacks(&all, "Working directory beta");
    assert_eq!(f.current_branch("alpha"), "feat");
    assert_eq!(f.current_branch("beta"), "main");
}

#[test]
fn unknown_repository_exits_2_and_changes_nothing() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    let all = expect(&f, &["checkout", "-m", "nosuch", "feat"], 2);
    has(&all, "unknown repository 'nosuch'");
    assert_eq!(f.current_branch("alpha"), "main");
    let all = expect(
        &f,
        &["checkout", "-b", "new", "main", "-m", "alpha,nosuch"],
        2,
    );
    has(&all, "unknown repository 'nosuch'");
    assert!(!has_local(&f, "alpha", "new"));
}

#[test]
fn new_branch_without_terminal_or_repo_filter_exits_2() {
    let f = Fixture::new();
    let all = expect(&f, &["checkout", "-b", "feat", "main"], 2);
    has(
        &all,
        "Not running in a terminal. Re-run with --repo to choose repositories. Nothing was created.",
    );
    assert!(!has_local(&f, "alpha", "feat"));
}

#[test]
fn unavailable_named_repositories_are_reported_and_skipped() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "dev");
    branch_with_commit(&f, "beta", "dev");
    f.add_local_branch("beta", "feat"); // beta already has feat
    let all = expect(
        &f,
        &["checkout", "-b", "feat", "dev", "-m", "alpha,beta,gamma"],
        0,
    );
    has(&all, "Skipped: branch exists");
    has(&all, "Skipped: no dev");
    has(&all, "1 done, 0 failed, 2 skipped");
    assert_eq!(f.current_branch("alpha"), "feat");
    assert_eq!(f.current_branch("beta"), "main");
    assert_eq!(f.current_branch("gamma"), "main");
}

#[test]
fn a_failing_creation_exits_3_and_the_next_repository_still_runs() {
    let f = Fixture::new();
    // alpha: a dirty README that differs between main and the base, so git refuses to switch
    f.commit_on("alpha", "other", "README.md");
    std::fs::write(f.repo("alpha").join("README.md"), "dirty\n").unwrap();
    f.add_local_branch("beta", "other");
    let all = expect(
        &f,
        &["checkout", "-b", "feat", "other", "-m", "alpha,beta"],
        3,
    );
    has(&all, "Could not create");
    has(&all, "Created and checked out");
    has(&all, "1 done, 1 failed, 0 skipped");
    assert_eq!(f.current_branch("beta"), "feat");
    assert_eq!(f.current_branch("alpha"), "main");
}

#[test]
fn a_base_only_on_origin_is_used_and_not_tracked() {
    let f = Fixture::new();
    f.remote_only_branch("alpha", "dev");
    let all = expect(&f, &["checkout", "-b", "feat", "dev", "-m", "alpha"], 0);
    has(&all, "Created from origin/dev and checked out");
    assert_eq!(f.current_branch("alpha"), "feat");
    assert_eq!(
        f.git_in("alpha", &["rev-parse", "feat"]),
        f.git_in("alpha", &["rev-parse", "origin/dev"])
    );
    assert!(!config_get(&f, "alpha", "branch.feat.remote"));
}

#[test]
fn parallel_output_matches_sequential() {
    let f = Fixture::new();
    for repo in ["alpha", "beta", "gamma"] {
        f.add_local_branch(repo, "feat");
    }
    let one = stdout_only(&f, &["checkout", "-j", "1", "feat"]);
    for repo in ["alpha", "beta", "gamma"] {
        f.checkout(repo, "main");
    }
    let many = stdout_only(&f, &["checkout", "-j", "3", "feat"]);
    // buffered runs collect git's own messages (stderr) into the output; -j 1 leaves them
    // on stderr: compare jef's lines only
    let own = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|l| !l.starts_with("Switched to branch"))
            .map(str::to_string)
            .collect()
    };
    common::assert_same_output(&own(&one).join("\n"), &own(&many).join("\n"));
}
