//! `jef delete <branch> [-r] [-n] [-y]`.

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

fn origin_has(f: &Fixture, repo: &str, branch: &str) -> bool {
    f.git_command(
        &f.origins,
        &[
            "--git-dir",
            f.origin(repo).to_str().unwrap(),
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

/// Create and push a branch, keeping it locally.
fn add_remote_branch(f: &Fixture, repo: &str, branch: &str) {
    f.add_local_branch(repo, branch);
    f.git_in(repo, &["push", "-q", "origin", branch]);
}

fn refs_snapshot(f: &Fixture) -> String {
    let mut all = String::new();
    for repo in ["alpha", "beta", "gamma"] {
        all += &f.git_in(repo, &["for-each-ref"]);
        all += &f.git(
            &f.origins,
            &[
                "--git-dir",
                f.origin(repo).to_str().unwrap(),
                "for-each-ref",
            ],
        );
    }
    all
}

#[test]
fn deletes_the_local_branch_and_leaves_the_remote() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.add_local_branch("beta", "feat");
    let all = expect(&f, &["delete", "-y", "feat"], 0);
    has(&all, "Branch to delete: feat");
    has(&all, "Delete remote branch: false");
    has(&all, "local deleted: alpha");
    has(&all, "local deleted: beta");
    assert!(!has_local(&f, "alpha", "feat"));
    assert!(!has_local(&f, "beta", "feat"));
    assert!(origin_has(&f, "alpha", "feat"));
}

#[test]
fn switches_to_the_default_branch_first() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    f.checkout("alpha", "feat");
    let all = expect(&f, &["delete", "-y", "feat"], 0);
    has(&all, "local deleted: alpha");
    assert_eq!(f.current_branch("alpha"), "main");
    assert!(!has_local(&f, "alpha", "feat"));
}

#[test]
fn checked_out_branch_without_default_branch_exits_1() {
    let f = Fixture::new();
    f.write_config(&format!(
        "target_dir = {}\nskip_dirs = [\"skipme\"]\n",
        common::toml_string(&f.ws)
    ));
    f.add_local_branch("alpha", "feat");
    f.checkout("alpha", "feat");
    f.add_local_branch("beta", "feat");
    let all = expect(&f, &["delete", "-y", "feat"], 1);
    has(
        &all,
        &format!("default_branch is not set in {}", f.config.display()),
    );
    assert!(has_local(&f, "alpha", "feat"));
    assert!(has_local(&f, "beta", "feat"));
    // not checked out anywhere: default_branch is not needed
    f.checkout("alpha", "main");
    expect(&f, &["delete", "-y", "feat"], 0);
    assert!(!has_local(&f, "alpha", "feat"));
}

#[test]
fn remote_flag_also_deletes_on_origin() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.add_local_branch("beta", "feat");
    f.remote_only_branch("gamma", "feat");
    let all = expect(&f, &["delete", "-y", "-r", "feat"], 0);
    has(&all, "Delete remote branch: true");
    has(&all, "Will delete branch 'feat':");
    has(&all, "alpha: local and remote (origin)");
    has(&all, "beta: local");
    has(&all, "gamma: remote (origin)");
    lacks(&all, "local only");
    has(&all, "local & remote deleted: alpha");
    has(&all, "local deleted: beta");
    has(&all, "remote deleted: gamma");
    assert!(!origin_has(&f, "alpha", "feat"));
    assert!(!origin_has(&f, "gamma", "feat"));
}

#[test]
fn long_remote_flag_and_its_alias() {
    for flag in ["--remote", "--delete-remote-branch"] {
        let f = Fixture::new();
        add_remote_branch(&f, "alpha", "feat");
        let all = expect(&f, &["delete", "-y", flag, "feat"], 0);
        has(&all, "local & remote deleted: alpha");
        assert!(!origin_has(&f, "alpha", "feat"));
    }
}

#[test]
fn never_deletes_the_remote_default_branch() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    f.checkout("alpha", "feat");
    let all = expect(&f, &["delete", "-y", "-r", "-m", "alpha", "main"], 0);
    has(
        &all,
        &format!(
            "main is the default branch in {}. It cannot be deleted.",
            f.repo("alpha").display()
        ),
    );
    assert!(origin_has(&f, "alpha", "main"));
}

#[test]
fn refuses_when_it_cannot_leave_the_branch() {
    let f = Fixture::new();
    // alpha is on main and default_branch is main, so main cannot be left
    let all = expect(&f, &["delete", "-y", "main"], 3);
    has(&all, "Could not checkout to default branch in");
    has(&all, "Working directory alpha");
    assert!(has_local(&f, "alpha", "main"));
}

#[test]
fn branch_found_nowhere_is_reported_without_a_prompt() {
    let f = Fixture::new();
    f.add_local_branch("skipme", "feat");
    let all = expect(&f, &["delete", "feat"], 0);
    has(&all, "Branch not found in any repository");
    lacks(&all, "[y/N]");
    lacks(&all, "Not running in a terminal");
    assert!(has_local(&f, "skipme", "feat"));
}

#[test]
fn requires_a_branch() {
    let f = Fixture::new();
    expect(&f, &["delete", "-y"], 2);
    let all = expect(&f, &["delete", "-y", "--", "-x"], 2);
    has(&all, "'-x' is not a valid branch name");
}

#[test]
fn remote_default_comes_from_the_local_origin_head() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "develop");
    f.git_in("alpha", &["fetch", "-q", "origin"]);
    f.git_in(
        "alpha",
        &[
            "symbolic-ref",
            "refs/remotes/origin/HEAD",
            "refs/remotes/origin/develop",
        ],
    );
    let all = expect(&f, &["delete", "-y", "-r", "develop"], 0);
    has(
        &all,
        &format!(
            "develop is the default branch in {}. It cannot be deleted.",
            f.repo("alpha").display()
        ),
    );
    assert!(origin_has(&f, "alpha", "develop"));
}

#[test]
fn remote_default_falls_back_to_the_remote() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "develop");
    let _ = f
        .git_command(&f.repo("alpha"), &["remote", "set-head", "origin", "-d"])
        .output();
    expect(&f, &["delete", "-y", "-r", "develop"], 0);
    assert!(!origin_has(&f, "alpha", "develop"));
    f.git_in("alpha", &["checkout", "-q", "-b", "other"]);
    let all = expect(&f, &["delete", "-y", "-r", "-m", "alpha", "main"], 0);
    has(&all, "main is the default branch in");
    assert!(origin_has(&f, "alpha", "main"));
}

#[test]
fn plan_without_remote_lists_local_only() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.remote_only_branch("gamma", "feat");
    let all = expect(&f, &["delete", "-y", "feat"], 0);
    has(&all, "(local only; add -r to also delete on origin)");
    has(&all, "  alpha: local\n");
    lacks(&all, "gamma:");
    assert!(origin_has(&f, "gamma", "feat"));
}

#[test]
fn plan_lists_repositories_that_fail_or_skip_the_remote() {
    let f = Fixture::new();
    // default_branch = feat: alpha (on feat) cannot leave it, beta can be deleted
    f.write_config(&format!(
        "target_dir = {}\nskip_dirs = [\"skipme\"]\ndefault_branch = \"feat\"\n",
        common::toml_string(&f.ws)
    ));
    f.add_local_branch("alpha", "feat");
    f.checkout("alpha", "feat");
    f.add_local_branch("beta", "feat");
    let all = expect(&f, &["delete", "-y", "feat"], 3);
    has(&all, "alpha: will fail: cannot leave the branch");
    has(&all, "beta: local");
    // a repository on a side branch whose remote default branch is the one being deleted
    f.write_default_config();
    f.git_in("gamma", &["checkout", "-q", "-b", "side"]);
    let all = expect(&f, &["delete", "-y", "-r", "-m", "gamma", "main"], 0);
    has(
        &all,
        "gamma: local; remote skipped: is the remote default branch",
    );
}

#[test]
fn no_terminal_without_yes_exits_2_and_deletes_nothing() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.add_local_branch("beta", "feat");
    let before = refs_snapshot(&f);
    let all = expect(&f, &["delete", "-r", "feat"], 2);
    has(&all, "alpha: local and remote (origin)");
    has(
        &all,
        "Not running in a terminal. Re-run with --yes to delete. Nothing was deleted.",
    );
    assert_eq!(refs_snapshot(&f), before);
}

#[test]
fn yes_skips_the_prompt_but_prints_the_plan() {
    for flag in ["-y", "--yes"] {
        let f = Fixture::new();
        f.add_local_branch("alpha", "feat");
        let all = expect(&f, &["delete", flag, "feat"], 0);
        has(&all, "alpha: local");
        lacks(&all, "[y/N]");
        assert!(!has_local(&f, "alpha", "feat"));
    }
}

#[test]
fn help_lists_yes() {
    let f = Fixture::new();
    let all = expect(&f, &["delete", "--help"], 0);
    has(&all, "-y, --yes");
    has(&all, "Delete without asking for confirmation");
}

#[test]
fn dry_run_never_prompts_and_wins_over_yes() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.checkout("alpha", "feat");
    let before = refs_snapshot(&f);
    let all = expect(&f, &["delete", "-n", "-r", "feat"], 0);
    lacks(&all, "[y/N]");
    lacks(&all, "Will delete");
    has(&all, "Would switch to main");
    has(&all, "Would delete local branch feat");
    has(&all, "Would delete remote branch feat");
    has(&all, "Summary: 1 done, 0 failed, 2 skipped");
    let all = expect(&f, &["delete", "-n", "-y", "feat"], 0);
    has(&all, "Would delete local branch feat");
    lacks(&all, "deleted:");
    assert_eq!(refs_snapshot(&f), before);
    assert_eq!(f.current_branch("alpha"), "feat");
}

#[test]
fn headers_only_for_repositories_with_something_to_say() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    let all = expect(&f, &["delete", "-y", "feat"], 0);
    has(&all, "Working directory alpha");
    lacks(&all, "Working directory beta");
    lacks(&all, "Working directory gamma");
    has(&all, "Summary: 1 done, 0 failed, 2 skipped");
}

#[test]
fn repo_filter_deletes_only_in_the_named_repositories() {
    let f = Fixture::new();
    for repo in ["alpha", "beta", "gamma"] {
        f.add_local_branch(repo, "feat");
    }
    let all = expect(&f, &["delete", "-y", "-m", "alpha,gamma", "feat"], 0);
    has(&all, "Repositories: alpha,gamma");
    has(&all, "local deleted: alpha");
    has(&all, "local deleted: gamma");
    lacks(&all, "beta");
    assert!(!has_local(&f, "alpha", "feat"));
    assert!(!has_local(&f, "gamma", "feat"));
    assert!(has_local(&f, "beta", "feat"));
}

#[test]
fn parallel_output_matches_sequential() {
    let f = Fixture::new();
    for repo in ["alpha", "beta"] {
        add_remote_branch(&f, repo, "feat");
    }
    let one = stdout_only(&f, &["delete", "-n", "-r", "-j", "1", "feat"]);
    let many = stdout_only(&f, &["delete", "-n", "-r", "-j", "4", "feat"]);
    common::assert_same_output(&one, &many);
}
