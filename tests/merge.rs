//! `jef merge <source> <target>` and `jef merge --abort`.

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

fn is_ancestor(f: &Fixture, repo: &str, a: &str, b: &str) -> bool {
    f.git_command(&f.repo(repo), &["merge-base", "--is-ancestor", a, b])
        .status()
        .unwrap()
        .success()
}

fn merge_head(f: &Fixture, repo: &str) -> bool {
    f.git_command(
        &f.repo(repo),
        &["rev-parse", "-q", "--verify", "MERGE_HEAD"],
    )
    .output()
    .unwrap()
    .status
    .success()
}

/// Leave a conflicted merge of feat into main (both change README.md).
fn make_conflict(f: &Fixture, repo: &str) {
    f.commit_on(repo, "feat", "README.md");
    std::fs::write(f.repo(repo).join("README.md"), "main side\n").unwrap();
    f.git_in(repo, &["commit", "-q", "-am", "main"]);
    let merged = f
        .git_command(&f.repo(repo), &["merge", "-q", "feat"])
        .output()
        .unwrap();
    assert!(!merged.status.success());
    assert!(merge_head(f, repo));
}

#[test]
fn merges_source_into_target_where_both_exist() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "dst");
    f.commit_on("alpha", "src", "s.txt");
    f.add_local_branch("beta", "src"); // beta lacks dst: skipped
    let all = expect(&f, &["merge", "src", "dst"], 0);
    has(&all, "Source branch: src");
    has(&all, "Target branch: dst");
    has(&all, "Dry run: false");
    has(&all, "Working directory alpha");
    lacks(&all, "Working directory beta");
    has(&all, "Summary: 1 done, 0 failed, 2 skipped");
    assert_eq!(f.current_branch("alpha"), "dst");
    assert!(is_ancestor(&f, "alpha", "src", "dst"));
    assert!(f.repo("alpha").join("s.txt").exists());
}

#[test]
fn branch_missing_everywhere_exits_2_and_changes_nothing() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "src");
    let all = expect(&f, &["merge", "src", "nosuch"], 2);
    has(&all, "Branch 'nosuch' does not exist in any repository");
    lacks(&all, "Branch 'src' does not exist");
    lacks(&all, "Working directory");
    assert_eq!(f.current_branch("alpha"), "main");
    let all = expect(&f, &["merge", "nosuch", "src"], 2);
    has(&all, "Branch 'nosuch' does not exist in any repository");
}

#[test]
fn both_branches_missing_print_both_lines() {
    let f = Fixture::new();
    let all = expect(&f, &["merge", "nosuch1", "nosuch2"], 2);
    has(&all, "Branch 'nosuch1' does not exist in any repository");
    has(&all, "Branch 'nosuch2' does not exist in any repository");
}

#[test]
fn dry_run_also_exits_2_for_a_missing_branch() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "src");
    let all = expect(&f, &["merge", "-n", "src", "nosuch"], 2);
    has(&all, "Branch 'nosuch' does not exist in any repository");
    lacks(&all, "Would merge");
}

#[test]
fn dry_run_changes_nothing() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "dst");
    f.commit_on("alpha", "src", "s.txt");
    let all = expect(&f, &["merge", "-n", "src", "dst"], 0);
    has(&all, "Dry run: true");
    has(&all, "Would merge src into dst");
    has(&all, "Summary: 1 done, 0 failed, 2 skipped");
    assert_eq!(f.current_branch("alpha"), "main");
    assert!(!is_ancestor(&f, "alpha", "src", "dst"));
}

#[test]
fn branch_in_some_repositories_only_is_not_an_error() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "src");
    f.add_local_branch("beta", "dst");
    let all = expect(&f, &["merge", "src", "dst"], 0);
    has(&all, "Summary: 0 done, 0 failed, 3 skipped");
}

#[test]
fn skip_dirs_repositories_are_ignored() {
    let f = Fixture::new();
    f.add_local_branch("skipme", "dst");
    f.add_local_branch("skipme", "src");
    let all = expect(&f, &["merge", "src", "dst"], 2);
    lacks(&all, "Working directory skipme");
}

#[test]
fn requires_two_branches() {
    let f = Fixture::new();
    expect(&f, &["merge", "only-one"], 2);
    expect(&f, &["merge"], 2);
}

#[test]
fn invalid_branch_names_exit_2() {
    let f = Fixture::new();
    let all = expect(&f, &["merge", "--", "-bad", "main"], 2);
    has(&all, "'-bad' is not a valid branch name");
}

#[test]
fn a_conflict_fails_the_repository_and_exits_3() {
    let f = Fixture::new();
    f.commit_on("alpha", "feat", "README.md");
    std::fs::write(f.repo("alpha").join("README.md"), "main side\n").unwrap();
    f.git_in("alpha", &["commit", "-q", "-am", "main"]);
    let all = expect(&f, &["merge", "feat", "main"], 3);
    has(&all, "Summary: 0 done, 1 failed, 2 skipped");
}

#[test]
fn abort_aborts_the_conflicted_merge_only_where_there_is_one() {
    let f = Fixture::new();
    make_conflict(&f, "alpha");
    let head = f.git_in("alpha", &["rev-parse", "HEAD"]);
    let all = expect(&f, &["merge", "--abort"], 0);
    has(&all, "Action: abort");
    has(&all, "Working directory alpha");
    has(&all, "Aborted the merge");
    has(&all, "1 done, 0 failed, 2 skipped");
    lacks(&all, "Working directory beta");
    assert!(!merge_head(&f, "alpha"));
    assert_eq!(f.git_in("alpha", &["status", "--porcelain"]), "");
    assert_eq!(f.git_in("alpha", &["rev-parse", "HEAD"]), head);
}

#[test]
fn abort_without_merges_says_so() {
    let f = Fixture::new();
    let all = expect(&f, &["merge", "--abort"], 0);
    has(&all, "Action: abort");
    has(&all, "No merge in progress");
    lacks(&all, "Working directory");
    lacks(&all, "Summary");
}

#[test]
fn abort_dry_run_keeps_the_merge() {
    let f = Fixture::new();
    make_conflict(&f, "alpha");
    let all = expect(&f, &["merge", "--abort", "-n"], 0);
    has(&all, "Dry run: true");
    has(&all, "Would abort the merge");
    has(&all, "1 done, 0 failed, 2 skipped");
    lacks(&all, "Aborted the merge");
    assert!(merge_head(&f, "alpha"));
}

#[test]
fn a_failing_abort_is_reported_and_the_others_still_abort() {
    let f = Fixture::new();
    make_conflict(&f, "alpha");
    make_conflict(&f, "beta");
    // a stale index.lock makes git merge --abort fail; MERGE_HEAD stays
    std::fs::write(f.repo("alpha").join(".git").join("index.lock"), "").unwrap();
    let all = expect(&f, &["merge", "--abort"], 3);
    has(&all, "Could not abort the merge");
    has(&all, "Working directory beta");
    has(&all, "Aborted the merge");
    has(&all, "1 done, 1 failed, 1 skipped");
    assert!(merge_head(&f, "alpha"));
    assert!(!merge_head(&f, "beta"));
}

#[test]
fn abort_with_branches_is_a_usage_error() {
    let f = Fixture::new();
    make_conflict(&f, "alpha");
    let all = expect(&f, &["merge", "--abort", "feat", "main"], 2);
    lacks(&all, "Working directory");
    assert!(merge_head(&f, "alpha"));
}

#[test]
fn help_lists_abort() {
    let f = Fixture::new();
    let all = expect(&f, &["merge", "--help"], 0);
    has(&all, "--abort");
}

#[test]
fn repo_filter_hides_branches_of_other_repositories() {
    let f = Fixture::new();
    f.add_local_branch("beta", "feat");
    let all = expect(&f, &["merge", "-m", "alpha", "feat", "main"], 2);
    has(&all, "Branch 'feat' does not exist in any repository");
    lacks(&all, "Working directory");
}

#[test]
fn repo_filter_merges_only_the_named_repositories() {
    let f = Fixture::new();
    for repo in ["alpha", "beta"] {
        f.add_local_branch(repo, "dst");
        f.commit_on(repo, "src", "s.txt");
    }
    let all = expect(&f, &["merge", "-m", "alpha", "src", "dst"], 0);
    has(&all, "Repositories: alpha");
    lacks(&all, "Working directory beta");
    assert_eq!(f.current_branch("alpha"), "dst");
    assert_eq!(f.current_branch("beta"), "main");
}

#[test]
fn abort_with_repo_filter_aborts_only_there() {
    let f = Fixture::new();
    make_conflict(&f, "alpha");
    make_conflict(&f, "beta");
    let all = expect(&f, &["merge", "--abort", "-m", "alpha"], 0);
    lacks(&all, "Working directory beta");
    assert!(!merge_head(&f, "alpha"));
    assert!(merge_head(&f, "beta"));
}

#[test]
fn parallel_output_matches_sequential() {
    let f = Fixture::new();
    make_conflict(&f, "alpha");
    let one = stdout_only(&f, &["merge", "--abort", "-n", "-j", "1"]);
    let many = stdout_only(&f, &["merge", "--abort", "-n", "-j", "4"]);
    common::assert_same_output(&one, &many);
}
