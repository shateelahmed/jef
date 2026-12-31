//! `jef sync`: pull the default branch and bring it into every other local branch, then push
//! (ported from tests/sync.bats).

mod common;

use common::{stderr_of, stdout_of, Fixture};

/// Run jef with an empty stdin (never a terminal); returns (exit code, stdout, stderr).
fn run(f: &Fixture, args: &[&str]) -> (i32, String, String) {
    let out = f.jef(args).write_stdin("").output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        stdout_of(&out),
        stderr_of(&out),
    )
}

#[track_caller]
fn assert_has(out: &str, text: &str) {
    assert!(out.contains(text), "expected {text:?} in:\n{out}");
}

#[track_caller]
fn refute_has(out: &str, text: &str) {
    assert!(!out.contains(text), "unexpected {text:?} in:\n{out}");
}

fn rev(f: &Fixture, repo: &str, rev: &str) -> String {
    f.git_in(repo, &["rev-parse", rev])
}

fn origin_sha(f: &Fixture, repo: &str, branch: &str) -> String {
    let git_dir = format!("--git-dir={}", f.origin(repo).display());
    f.git(
        &f.root,
        &[&git_dir, "rev-parse", &format!("refs/heads/{branch}")],
    )
}

fn origin_has_branch(f: &Fixture, repo: &str, branch: &str) -> bool {
    let git_dir = format!("--git-dir={}", f.origin(repo).display());
    f.git_command(
        &f.root,
        &[
            &git_dir,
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

fn is_ancestor(f: &Fixture, repo: &str, a: &str, b: &str) -> bool {
    f.git_command(&f.repo(repo), &["merge-base", "--is-ancestor", a, b])
        .status()
        .unwrap()
        .success()
}

fn merge_in_progress(f: &Fixture, repo: &str) -> bool {
    f.repo(repo).join(".git").join("MERGE_HEAD").exists()
}

fn rebase_in_progress(f: &Fixture, repo: &str) -> bool {
    let git = f.repo(repo).join(".git");
    git.join("rebase-merge").is_dir() || git.join("rebase-apply").is_dir()
}

/// A branch with one commit of its own, pushed and kept locally (HEAD stays).
fn branch_with_commit(f: &Fixture, repo: &str, branch: &str) {
    f.add_local_branch(repo, branch);
    f.commit_on(repo, branch, &format!("{branch}.txt"));
    f.git_in(repo, &["push", "-q", "origin", branch]);
}

/// A local-only branch with a commit of its own (HEAD stays).
fn local_branch_with_commit(f: &Fixture, repo: &str, branch: &str) {
    f.add_local_branch(repo, branch);
    f.commit_on(repo, branch, &format!("{branch}.txt"));
}

/// <branch> (pushed) and main both add c.txt with different content; HEAD ends on main.
fn conflict_on(f: &Fixture, repo: &str, branch: &str) {
    f.add_local_branch(repo, branch);
    f.commit_on(repo, branch, "c.txt");
    f.git_in(repo, &["push", "-q", "origin", branch]);
    f.checkout(repo, "main");
    f.commit_on(repo, "main", "c.txt");
}

#[test]
fn merges_the_default_branch_into_pushed_and_local_only_branches() {
    let f = Fixture::new();
    f.remote_commit("alpha", "main", "r.txt"); // origin's main is ahead
    branch_with_commit(&f, "alpha", "feat");
    f.remote_commit("alpha", "feat", "f2.txt"); // origin's feat is ahead too
    local_branch_with_commit(&f, "alpha", "loc");
    f.checkout("alpha", "feat");
    let (code, out, _) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "Default branch: main");
    assert_has(&out, "Mode: merge");
    assert_has(&out, "Total: 2 branches in 1 repository");
    assert_has(&out, "alpha (2)");
    assert_has(&out, "- feat");
    assert_has(&out, "no other branches");
    assert_eq!(rev(&f, "alpha", "main"), origin_sha(&f, "alpha", "main"));
    assert!(is_ancestor(&f, "alpha", "main", "feat"));
    assert!(is_ancestor(&f, "alpha", "main", "loc"));
    assert_eq!(rev(&f, "alpha", "feat"), origin_sha(&f, "alpha", "feat"));
    f.git_in("alpha", &["cat-file", "-e", "feat:f2.txt"]); // pulled from origin
    assert!(!origin_has_branch(&f, "alpha", "loc")); // local only: never pushed
    assert_eq!(f.current_branch("alpha"), "feat"); // the starting branch is back
    assert_has(&out, "    - main (pulled)");
    assert_has(&out, "- feat (merged 1 commit from main, pushed)");
    assert_has(&out, "- loc (local only, merged 1 commit from main)");
    assert_has(&out, "Summary: 1 done, 0 failed, 2 skipped");
}

#[test]
fn rebase_rebases_onto_the_default_branch_and_force_pushes() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "feat");
    f.commit_on("alpha", "main", "m.txt");
    let before = rev(&f, "alpha", "feat");
    let (code, out, _) = run(&f, &["sync", "-r", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "Mode: rebase");
    assert!(is_ancestor(&f, "alpha", "main", "feat"));
    assert_ne!(rev(&f, "alpha", "feat"), before);
    assert_eq!(
        f.git_in("alpha", &["rev-list", "--merges", "main..feat"]),
        ""
    );
    assert_eq!(rev(&f, "alpha", "feat"), origin_sha(&f, "alpha", "feat"));
    assert_eq!(f.current_branch("alpha"), "main");
    assert_has(&out, "- feat (rebased onto main (1 new commit), pushed)");
}

#[test]
fn nothing_to_do_changes_nothing_and_counts_as_skipped() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "feat");
    f.commit_on("alpha", "main", "m.txt");
    f.git_in("alpha", &["push", "-q", "origin", "main"]);
    let (code, out, _) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 0, "{out}");
    let before = origin_sha(&f, "alpha", "feat");
    let (code, out, _) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "- feat (up to date)");
    assert_eq!(origin_sha(&f, "alpha", "feat"), before);
    assert_has(&out, "Summary: 0 done, 0 failed, 3 skipped");
}

#[test]
fn a_merge_conflict_aborts_and_stops_that_repository_only() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "a-first");
    conflict_on(&f, "alpha", "feat");
    branch_with_commit(&f, "alpha", "zeta");
    branch_with_commit(&f, "beta", "feat");
    f.commit_on("beta", "main", "m.txt");
    let zeta_before = rev(&f, "alpha", "zeta");
    let (code, out, _) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 3, "{out}");
    assert_has(
        &out,
        "    - feat (conflict while merging main; merge aborted, stopped)\n        CONFLICT (add/add): Merge conflict in c.txt\n",
    );
    assert_has(&out, "    - zeta (not attempted)");
    assert!(!merge_in_progress(&f, "alpha"));
    assert_eq!(f.git_in("alpha", &["status", "--porcelain"]), "");
    assert_eq!(rev(&f, "alpha", "zeta"), zeta_before);
    assert_eq!(f.current_branch("alpha"), "main");
    assert!(is_ancestor(&f, "alpha", "main", "a-first")); // synced before the conflict
    assert!(is_ancestor(&f, "beta", "main", "feat")); // the other repository carried on
    assert_eq!(rev(&f, "beta", "feat"), origin_sha(&f, "beta", "feat"));
    assert_has(
        &out,
        "  Total: 2 synced, 0 up to date, 1 failed, 1 not attempted in 3 repositories",
    );
    assert_has(&out, "Summary: 1 done, 1 failed, 1 skipped");
}

#[test]
fn a_rebase_conflict_is_aborted_too() {
    let f = Fixture::new();
    conflict_on(&f, "alpha", "feat");
    let before = rev(&f, "alpha", "feat");
    let (code, out, _) = run(&f, &["sync", "-r", "-y"]);
    assert_eq!(code, 3, "{out}");
    assert_has(
        &out,
        "- feat (conflict while rebasing onto main; rebase aborted, stopped)",
    );
    assert!(!rebase_in_progress(&f, "alpha"));
    assert_eq!(rev(&f, "alpha", "feat"), before);
    assert_eq!(f.current_branch("alpha"), "main");
}

#[test]
fn a_conflict_while_pulling_the_branch_is_aborted() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "feat");
    f.commit_on("alpha", "feat", "c.txt");
    f.remote_commit("alpha", "feat", "c.txt");
    let (code, out, _) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 3, "{out}");
    assert_has(
        &out,
        "- feat (conflict while pulling origin/feat; merge aborted, stopped)",
    );
    assert!(!merge_in_progress(&f, "alpha"));
    assert_eq!(f.git_in("alpha", &["status", "--porcelain"]), "");
}

#[test]
fn prints_no_raw_git_output_only_the_plan_and_the_result() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "feat");
    f.commit_on("alpha", "main", "m.txt");
    let (code, out, _) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 0, "{out}");
    for noise in [
        "Working directory",
        "Switched to branch",
        "Already up to date",
        "Merge made by",
        "FETCH_HEAD",
    ] {
        refute_has(&out, noise);
    }
    assert_has(
        &out,
        "Will sync these branches (merge main into each, then push where on origin):\n  Total: 1 branch in 1 repository\n\n  alpha (1)\n    - feat\n\n  beta\n    no other branches\n",
    );
    assert_has(
        &out,
        "Synced branches:\n  Total: 1 synced, 0 up to date, 0 failed, 0 not attempted in 3 repositories\n\n  alpha (2)\n    - main (up to date)\n    - feat (merged 1 commit from main, pushed)\n\n  beta (1)\n    - main (up to date)\n",
    );
}

#[test]
fn a_dirty_working_tree_fails_the_repository_without_touching_it() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "feat");
    f.commit_on("alpha", "main", "m.txt");
    let readme = f.repo("alpha").join("README.md");
    std::fs::write(&readme, "local edit\n").unwrap();
    std::fs::write(f.repo("beta").join("untracked.txt"), "x\n").unwrap();
    let before = rev(&f, "alpha", "feat");
    let (code, out, _) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 3, "{out}");
    assert_has(
        &out,
        "- main (uncommitted changes; nothing was changed, stopped)",
    );
    assert_has(&out, "- feat (not attempted)");
    assert_eq!(rev(&f, "alpha", "feat"), before);
    assert_eq!(std::fs::read_to_string(&readme).unwrap(), "local edit\n");
    // untracked files do not block a sync
    assert_has(&out, "Summary: 0 done, 1 failed, 2 skipped");
    refute_has(&out, "beta (1)\n    - main (uncommitted");
}

#[test]
fn a_default_branch_that_cannot_fast_forward_stops_the_repository() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "feat");
    f.commit_on("alpha", "main", "local.txt");
    f.remote_commit("alpha", "main", "remote.txt");
    let (code, out, _) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 3, "{out}");
    assert_has(&out, "- main (diverged from origin/main; stopped)");
    assert_has(&out, "- feat (not attempted)");
    assert!(!merge_in_progress(&f, "alpha"));
}

#[test]
fn a_fetch_failure_stops_the_repository() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "feat");
    let missing = f.root.join("does-not-exist.git");
    f.git_in(
        "alpha",
        &["remote", "set-url", "origin", missing.to_str().unwrap()],
    );
    let (code, out, _) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 3, "{out}");
    assert_has(&out, "- main (could not fetch origin; stopped)");
    assert_has(&out, "- feat (not attempted)");
}

#[test]
fn protected_branches_are_synced_like_any_other() {
    let f = Fixture::new();
    let text = std::fs::read_to_string(&f.config).unwrap();
    f.write_config(&format!("{text}protected_branches = [\"dev\", \"qa\"]\n"));
    branch_with_commit(&f, "alpha", "dev");
    f.commit_on("alpha", "main", "m.txt");
    let (code, out, _) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert!(is_ancestor(&f, "alpha", "main", "dev"));
    assert_eq!(rev(&f, "alpha", "dev"), origin_sha(&f, "alpha", "dev"));
}

#[test]
fn repo_filter_limits_the_run_and_the_summary() {
    let f = Fixture::new();
    for repo in ["alpha", "beta"] {
        branch_with_commit(&f, repo, "feat");
        f.commit_on(repo, "main", "m.txt");
    }
    let beta_before = rev(&f, "beta", "feat");
    let (code, out, _) = run(&f, &["sync", "-y", "-m", "alpha"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "Repositories: alpha");
    assert_has(&out, "alpha (2)");
    refute_has(&out, "beta");
    assert!(is_ancestor(&f, "alpha", "main", "feat"));
    assert_eq!(rev(&f, "beta", "feat"), beta_before);
    assert_has(&out, "Summary: 1 done, 0 failed, 0 skipped");
}

#[test]
fn repo_filter_accepts_lists_and_rejects_unknown_names() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "feat");
    f.commit_on("alpha", "main", "m.txt");
    let (code, out, _) = run(&f, &["sync", "-y", "-m", "alpha,beta", "-m", "gamma"]);
    assert_eq!(code, 0, "{out}");
    let before = rev(&f, "alpha", "feat");
    let (code, out, err) = run(&f, &["sync", "-y", "-m", "alpha,nosuch"]);
    assert_eq!(code, 2);
    assert_eq!(out, "");
    assert_has(&err, "unknown repository 'nosuch'");
    assert_eq!(rev(&f, "alpha", "feat"), before);
}

#[test]
fn without_a_terminal_and_without_yes_it_exits_2_and_changes_nothing() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "feat");
    f.commit_on("alpha", "main", "m.txt");
    let before = rev(&f, "alpha", "feat");
    let (code, out, _) = run(&f, &["sync"]);
    assert_eq!(code, 2, "{out}");
    assert_has(&out, "Will sync these branches");
    assert_has(
        &out,
        "Not running in a terminal. Re-run with --yes to sync. Nothing was synced.",
    );
    assert_eq!(rev(&f, "alpha", "feat"), before);
}

#[test]
fn dry_run_shows_the_plan_asks_nothing_and_changes_nothing() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "feat");
    f.commit_on("alpha", "main", "m.txt");
    let before = rev(&f, "alpha", "feat");
    let (code, out, _) = run(&f, &["sync", "-n"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "Dry run: true");
    assert_has(
        &out,
        "Would sync these branches (merge main into each, then push where on origin):",
    );
    assert_has(&out, "Total: 1 branch in 1 repository");
    assert_has(&out, "alpha (1)");
    assert_has(&out, "- feat");
    refute_has(&out, "[y/N]");
    refute_has(&out, "Synced branches:");
    assert_eq!(rev(&f, "alpha", "feat"), before);
    assert_eq!(f.current_branch("alpha"), "main");
    let (_, out, _) = run(&f, &["sync", "-n", "-r"]);
    assert_has(
        &out,
        "Would sync these branches (rebase onto main, then force-push where on origin):",
    );
}

#[test]
fn default_branch_unset_exits_1() {
    let f = Fixture::new();
    f.write_config(&format!(
        "target_dir = {}\nskip_dirs = [\"skipme\"]\n",
        common::toml_string(&f.ws)
    ));
    let (code, out, err) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert_has(
        &err,
        &format!("default_branch is not set in {}", f.config.display()),
    );
}

#[test]
fn a_repository_without_a_local_default_branch_is_skipped() {
    let f = Fixture::new();
    f.git_in("gamma", &["checkout", "-q", "-b", "other"]);
    f.git_in("gamma", &["branch", "-q", "-D", "main"]);
    branch_with_commit(&f, "alpha", "feat");
    f.commit_on("alpha", "main", "m.txt");
    let (code, out, _) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "  gamma\n    no main, skipped\n");
    assert_eq!(f.current_branch("gamma"), "other");
    assert_has(&out, "in 2 repositories");
    assert_has(&out, "Summary: 1 done, 0 failed, 2 skipped");
}

#[test]
fn no_positional_arguments_are_accepted() {
    let f = Fixture::new();
    let (code, _, err) = run(&f, &["sync", "-y", "extra"]);
    assert_eq!(code, 2);
    assert_has(&err, "extra");
}

#[test]
fn one_job_gives_the_same_result_as_the_default() {
    let f = Fixture::new();
    for repo in ["alpha", "beta"] {
        branch_with_commit(&f, repo, "feat");
        f.commit_on(repo, "main", "m.txt");
    }
    let g = Fixture::new();
    for repo in ["alpha", "beta"] {
        branch_with_commit(&g, repo, "feat");
        g.commit_on(repo, "main", "m.txt");
    }
    let (code, one, _) = run(&f, &["sync", "-y", "-j", "1"]);
    assert_eq!(code, 0, "{one}");
    assert_has(&one, "Jobs: 1\n");
    for repo in ["alpha", "beta"] {
        assert!(is_ancestor(&f, repo, "main", "feat"));
        assert_eq!(rev(&f, repo, "feat"), origin_sha(&f, repo, "feat"));
    }
    assert_has(&one, "Summary: 2 done, 0 failed, 1 skipped");
    let (code, many, _) = run(&g, &["sync", "-y", "-j", "3"]);
    assert_eq!(code, 0, "{many}");
    let body = |s: &str, f: &Fixture| {
        s.split_once("Dry run:")
            .unwrap()
            .1
            .replace(&f.ws.display().to_string(), "WS")
    };
    common::assert_same_output(&body(&one, &f), &body(&many, &g));
}

#[test]
fn the_jobs_banner_shows_the_job_count() {
    let f = Fixture::new();
    let (code, out, _) = run(&f, &["sync", "-n", "-j", "2"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "Jobs: 2\n");
    let (code, _, _) = run(&f, &["sync", "-n", "-j", "0"]);
    assert_eq!(code, 2);
}

#[test]
fn returns_to_a_detached_head() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "feat");
    f.commit_on("alpha", "main", "m.txt");
    let head = rev(&f, "alpha", "HEAD");
    f.git_in("alpha", &["checkout", "-q", "--detach"]);
    let (code, out, _) = run(&f, &["sync", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(f.current_branch("alpha"), "");
    assert_eq!(rev(&f, "alpha", "HEAD"), head);
    assert!(is_ancestor(&f, "alpha", "main", "feat"));
}
