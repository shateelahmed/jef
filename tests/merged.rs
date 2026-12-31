//! `jef merged`: listing, deletion, protected branches and the compare-and-delete safety net
//! (ported from tests/merged.bats and tests/merged-safety.bats).

mod common;

use std::fs;
#[cfg(unix)]
use std::path::Path;

use common::{stderr_of, stdout_of, Fixture};

/// Run jef with an empty stdin (never a terminal); returns (exit code, stdout, stderr).
fn run(f: &Fixture, args: &[&str]) -> (i32, String, String) {
    run_with(f, args, &[])
}

fn run_with(f: &Fixture, args: &[&str], env: &[(&str, String)]) -> (i32, String, String) {
    let mut cmd = f.jef(args);
    for (k, v) in env {
        cmd.env(k, v);
    }
    let out = cmd.write_stdin("").output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        stdout_of(&out),
        stderr_of(&out),
    )
}

fn has_line(out: &str, line: &str) -> bool {
    out.lines().any(|l| l == line)
}

#[track_caller]
fn assert_line(out: &str, line: &str) {
    assert!(has_line(out, line), "expected a line {line:?} in:\n{out}");
}

#[track_caller]
fn refute_line(out: &str, line: &str) {
    assert!(!has_line(out, line), "unexpected line {line:?} in:\n{out}");
}

#[track_caller]
fn assert_has(out: &str, text: &str) {
    assert!(out.contains(text), "expected {text:?} in:\n{out}");
}

#[track_caller]
fn refute_has(out: &str, text: &str) {
    assert!(!out.contains(text), "unexpected {text:?} in:\n{out}");
}

/// The part of the output after "Deleted merged branches:".
fn deleted_part(out: &str) -> &str {
    out.split_once("Deleted merged branches:")
        .map(|(_, rest)| rest)
        .unwrap_or_else(|| panic!("no deletion result in:\n{out}"))
}

/// A branch with one commit, merged (--no-ff) into main, main pushed; HEAD ends on main.
fn merged_local_branch(f: &Fixture, repo: &str, branch: &str) {
    f.add_local_branch(repo, branch);
    f.commit_on(repo, branch, &format!("{}.txt", branch.replace('/', "_")));
    f.checkout(repo, "main");
    f.git_in(
        repo,
        &[
            "merge",
            "-q",
            "--no-ff",
            "-m",
            &format!("merge {branch}"),
            branch,
        ],
    );
    f.git_in(repo, &["push", "-q", "origin", "main"]);
}

/// Like merged_local_branch, also pushed to origin.
fn merged_remote_branch(f: &Fixture, repo: &str, branch: &str) {
    merged_local_branch(f, repo, branch);
    f.git_in(repo, &["push", "-q", "origin", branch]);
}

/// A merged branch on origin only.
fn merged_remote_only_branch(f: &Fixture, repo: &str, branch: &str) {
    merged_remote_branch(f, repo, branch);
    f.git_in(repo, &["branch", "-q", "-D", branch]);
}

/// A branch with one commit of its own, pushed and kept locally (HEAD stays).
fn branch_with_commit(f: &Fixture, repo: &str, branch: &str) {
    f.add_local_branch(repo, branch);
    f.commit_on(repo, branch, &format!("{branch}.txt"));
    f.git_in(repo, &["push", "-q", "origin", branch]);
}

/// Somebody squash-merges origin/<branch> into main on origin.
fn squash_merge_on_origin(f: &Fixture, repo: &str, branch: &str) {
    let other = f.root.join(format!("other-{repo}"));
    let _ = fs::remove_dir_all(&other);
    f.git(
        &f.root,
        &[
            "clone",
            "-q",
            f.origin(repo).to_str().unwrap(),
            other.to_str().unwrap(),
        ],
    );
    f.git(&other, &["checkout", "-q", "-B", "main", "origin/main"]);
    f.git(
        &other,
        &["merge", "-q", "--squash", &format!("origin/{branch}")],
    );
    f.git(&other, &["commit", "-q", "-m", &format!("squash {branch}")]);
    f.git(&other, &["push", "-q", "origin", "main"]);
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

fn refs_snapshot(f: &Fixture) -> String {
    let mut s = String::new();
    for repo in common::REPOS {
        s += &f.git_in(repo, &["for-each-ref", "refs/heads"]);
    }
    for repo in common::REPOS {
        let git_dir = format!("--git-dir={}", f.origin(repo).display());
        s += &f.git(&f.root, &[&git_dir, "for-each-ref"]);
    }
    s
}

/// Make origin refuse every push.
fn reject_pushes(f: &Fixture, repo: &str) {
    let hook = f.origin(repo).join("hooks").join("pre-receive");
    fs::write(&hook, "#!/bin/sh\nexit 1\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn add_config(f: &Fixture, extra: &str) {
    let text = fs::read_to_string(&f.config).unwrap();
    f.write_config(&format!("{text}{extra}"));
}

// ---------------------------------------------------------------------------------------------
// listing

#[test]
fn lists_ancestor_merged_local_and_remote_branches_per_repository() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "feat-a");
    merged_local_branch(&f, "alpha", "feat-b");
    merged_remote_only_branch(&f, "beta", "feat-c");
    let (code, out, _) = run(&f, &["merged"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, &format!("Target directory: {}", f.ws.display()));
    assert_has(&out, "Branches: local and remote");
    assert_has(&out, "Delete: false");
    assert_has(&out, "Dry run: false");
    refute_has(&out, "Working directory");
    for line in [
        "Total: 4 branches in 2 repositories",
        "alpha (3)",
        "  local (2)",
        "    - feat-a",
        "    - feat-b",
        "  remote (1)",
        "    - origin/feat-a",
        "beta (1)",
        "    - origin/feat-c",
    ] {
        assert_line(&out, line);
    }
    refute_has(&out, "gamma");
    assert_has(&out, "Summary: 2 done, 0 failed, 1 skipped");
    // the total comes before the first block
    assert!(out.find("Total:").unwrap() < out.find("alpha (3)").unwrap());
}

#[test]
fn a_squash_merged_branch_is_listed_an_unmerged_one_is_not() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "squashed");
    branch_with_commit(&f, "alpha", "unmerged");
    squash_merge_on_origin(&f, "alpha", "squashed");
    let (code, out, _) = run(&f, &["merged"]);
    assert_eq!(code, 0, "{out}");
    assert_line(&out, "    - squashed");
    assert_line(&out, "    - origin/squashed");
    refute_has(&out, "unmerged");
    refute_has(&out, "no commits");
}

#[test]
fn the_default_branch_and_origin_head_are_never_listed() {
    let f = Fixture::new();
    f.git_in("alpha", &["remote", "set-head", "origin", "main"]);
    let (code, out, _) = run(&f, &["merged"]);
    assert_eq!(code, 0, "{out}");
    refute_has(&out, "- main");
    refute_has(&out, "origin/main");
    refute_has(&out, "Total:");
    assert_has(&out, "No merged branches found");
    assert_has(&out, "Summary: 0 done, 0 failed, 3 skipped");
}

#[test]
fn a_custom_default_branch_is_respected() {
    let f = Fixture::new();
    merged_local_branch(&f, "alpha", "feat");
    f.git_in("alpha", &["branch", "-q", "trunk"]);
    f.git_in("alpha", &["push", "-q", "origin", "trunk"]);
    f.write_config(&format!(
        "target_dir = {}\nskip_dirs = [\"skipme\"]\ndefault_branch = \"trunk\"\n",
        common::toml_string(&f.ws)
    ));
    let (_, out, _) = run(&f, &["merged"]);
    assert_line(&out, "    - feat");
    refute_line(&out, "    - trunk");
}

#[test]
fn default_branch_unset_exits_1() {
    let f = Fixture::new();
    f.write_config(&format!("target_dir = {}\n", common::toml_string(&f.ws)));
    let (code, out, err) = run(&f, &["merged"]);
    assert_eq!(code, 1);
    assert_eq!(out, "");
    assert_has(
        &err,
        &format!("default_branch is not set in {}", f.config.display()),
    );
}

#[test]
fn local_flag_lists_only_local_branches() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "feat");
    merged_remote_only_branch(&f, "beta", "other");
    let (code, out, _) = run(&f, &["merged", "-l"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "Branches: local\n");
    assert_line(&out, "  local (1)");
    assert_line(&out, "    - feat");
    refute_has(&out, "remote (");
    refute_has(&out, "beta");
}

#[test]
fn remote_flag_lists_only_remote_branches() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "feat");
    merged_remote_only_branch(&f, "beta", "other");
    let (code, out, _) = run(&f, &["merged", "--remote"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "Branches: remote\n");
    assert_line(&out, "    - origin/feat");
    assert_line(&out, "    - origin/other");
    refute_has(&out, "local (");
}

#[test]
fn both_scope_flags_mean_both() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "feat");
    let (_, out, _) = run(&f, &["merged", "-l", "-r"]);
    assert_has(&out, "Branches: local and remote");
    assert_line(&out, "  local (1)");
    assert_line(&out, "    - feat");
    assert_line(&out, "  remote (1)");
    assert_line(&out, "    - origin/feat");
}

#[test]
fn repo_filter_limits_the_run() {
    let f = Fixture::new();
    for repo in common::REPOS {
        merged_local_branch(&f, repo, "feat");
    }
    let (code, out, _) = run(&f, &["merged", "-m", "beta"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "Repositories: beta");
    assert_line(&out, "beta (1)");
    refute_line(&out, "alpha (1)");
    refute_line(&out, "gamma (1)");
    assert_has(&out, "Summary: 1 done, 0 failed, 0 skipped");

    let (_, out, _) = run(&f, &["merged", "-m", "alpha", "--repo=gamma"]);
    assert_has(&out, "Repositories: alpha gamma");
    assert_line(&out, "alpha (1)");
    assert_line(&out, "gamma (1)");
    refute_line(&out, "beta (1)");
}

#[test]
fn unknown_repository_is_a_usage_error() {
    let f = Fixture::new();
    for name in ["nope", "skipme", "plain"] {
        let (code, out, err) = run(&f, &["merged", "-m", &format!("alpha,{name}")]);
        assert_eq!(code, 2);
        assert_eq!(out, "");
        assert_has(&err, &format!("unknown repository '{name}'"));
    }
}

#[test]
fn takes_no_positional_arguments() {
    let f = Fixture::new();
    let (code, _, err) = run(&f, &["merged", "extra"]);
    assert_eq!(code, 2);
    assert_has(&err, "extra");
}

#[test]
fn a_failed_fetch_marks_the_repository_failed_but_local_branches_are_listed() {
    let f = Fixture::new();
    merged_local_branch(&f, "alpha", "feat");
    merged_remote_branch(&f, "alpha", "fed");
    let missing = f.root.join("does-not-exist.git");
    f.git_in(
        "alpha",
        &["remote", "set-url", "origin", missing.to_str().unwrap()],
    );
    let (code, out, _) = run(&f, &["merged"]);
    assert_eq!(code, 3, "{out}");
    assert_line(&out, "  Could not fetch origin in alpha");
    assert_line(&out, "    - feat");
    assert_line(&out, "    - fed");
    refute_line(&out, "  remote (1)");
    assert_has(&out, "1 failed");
}

#[test]
fn always_fetches_first() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "late");
    squash_merge_on_origin(&f, "alpha", "late");
    let (_, out, _) = run(&f, &["merged"]);
    assert_line(&out, "    - late");
    assert_line(&out, "    - origin/late");
}

#[test]
fn falls_back_to_the_local_default_branch() {
    let f = Fixture::new();
    merged_local_branch(&f, "alpha", "feat");
    let missing = f.root.join("does-not-exist.git");
    f.git_in(
        "alpha",
        &["remote", "set-url", "origin", missing.to_str().unwrap()],
    );
    f.git_in("alpha", &["update-ref", "-d", "refs/remotes/origin/main"]);
    let (_, out, _) = run(&f, &["merged"]);
    assert_line(&out, "    - feat");
}

#[test]
fn singular_total() {
    let f = Fixture::new();
    merged_local_branch(&f, "alpha", "feat");
    let (code, out, _) = run(&f, &["merged"]);
    assert_eq!(code, 0);
    assert_line(&out, "Total: 1 branch in 1 repository");
    assert_line(&out, "alpha (1)");
}

#[test]
fn a_repository_with_only_a_fetch_problem_gets_no_count() {
    let f = Fixture::new();
    merged_local_branch(&f, "alpha", "feat");
    merged_remote_only_branch(&f, "beta", "other");
    let missing = f.root.join("does-not-exist.git");
    f.git_in(
        "beta",
        &["remote", "set-url", "origin", missing.to_str().unwrap()],
    );
    let (code, out, _) = run(&f, &["merged"]);
    assert_eq!(code, 3);
    assert_line(&out, "Total: 1 branch in 1 repository");
    assert_line(&out, "alpha (1)");
    assert_line(&out, "beta");
    assert_line(&out, "  Could not fetch origin in beta");
    refute_has(&out, "beta (");
}

#[test]
fn a_repository_without_the_default_branch_is_skipped_with_a_message() {
    let f = Fixture::new();
    f.write_config(&format!(
        "target_dir = {}\nskip_dirs = [\"skipme\"]\ndefault_branch = \"nosuchbranch\"\n",
        common::toml_string(&f.ws)
    ));
    let (code, out, _) = run(&f, &["merged"]);
    assert_eq!(code, 0, "{out}");
    assert_line(&out, "alpha");
    assert_line(
        &out,
        "  Neither origin/nosuchbranch nor nosuchbranch exists in alpha. skipping...",
    );
    assert_has(&out, "Summary: 0 done, 0 failed, 3 skipped");
}

#[cfg(unix)]
#[test]
fn old_git_prints_a_notice_once_and_uses_the_ancestor_test_only() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let real_git = real_git(&f);
    let dir = f.root.join("oldgit");
    fs::create_dir_all(&dir).unwrap();
    let script = dir.join("git");
    fs::write(
        &script,
        format!("#!/bin/sh\nif [ \"$1\" = \"--version\" ]; then echo 'git version 2.30.1'; exit 0; fi\nexec '{real_git}' \"$@\"\n"),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    branch_with_commit(&f, "alpha", "squashed");
    branch_with_commit(&f, "beta", "merged-normally");
    f.git_in("beta", &["merge", "-q", "merged-normally"]);
    f.git_in("beta", &["push", "-q", "origin", "main"]);
    squash_merge_on_origin(&f, "alpha", "squashed");
    let (code, out, _) = run_with(&f, &["merged"], &[("PATH", prepend_path(&dir))]);
    assert_eq!(code, 0, "{out}");
    assert_eq!(out.matches("older than 2.38").count(), 1, "{out}");
    refute_has(&out, "squashed");
    assert_has(&out, "merged-normally");
}

#[test]
fn piped_output_has_no_escape_codes() {
    let f = Fixture::new();
    merged_local_branch(&f, "alpha", "feat");
    let out = f
        .jef(&["merged", "-D", "-n"])
        .env_remove("NO_COLOR")
        .env("TERM", "xterm-256color")
        .write_stdin("")
        .output()
        .unwrap();
    assert!(!stdout_of(&out).contains('\x1b'));
}

#[test]
fn parallel_scan_output_matches_sequential() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "feat");
    merged_local_branch(&f, "beta", "b");
    merged_remote_only_branch(&f, "gamma", "g");
    let (_, one, _) = run(&f, &["merged", "-j", "1"]);
    let (_, many, _) = run(&f, &["merged", "-j", "2"]);
    common::assert_same_output(&one, &many);
    let (code, _, _) = run(&f, &["merged", "-j", "0"]);
    assert_eq!(code, 2);
}

// ---------------------------------------------------------------------------------------------
// deletion

#[test]
fn the_checked_out_branch_is_kept() {
    let f = Fixture::new();
    merged_local_branch(&f, "alpha", "feat");
    f.checkout("alpha", "feat");
    let (_, out, _) = run(&f, &["merged"]);
    assert_line(&out, "    - feat (checked out, kept)");
    let (code, out, _) = run(&f, &["merged", "-D", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert_has(deleted_part(&out), "      - feat (checked out, kept)");
    assert_eq!(f.current_branch("alpha"), "feat");
    assert!(has_local(&f, "alpha", "feat"));
}

#[test]
fn delete_yes_deletes_merged_branches_and_keeps_unmerged_ones() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "feat");
    merged_remote_only_branch(&f, "beta", "other");
    branch_with_commit(&f, "gamma", "unmerged");
    let (code, out, _) = run(&f, &["merged", "-D", "-y"]);
    assert_eq!(code, 0, "{out}");
    let plan = out.split("Deleted merged branches:").next().unwrap();
    assert!(
        plan.contains("Will delete these merged branches:\n  Total: 3 branches in 2 repositories\n  alpha (2)\n    local (1)\n      - feat\n    remote (1)\n      - origin/feat\n\n  beta (1)\n"),
        "{out}"
    );
    let expected = "\n  Total: 3 branches in 2 repositories\n  alpha (2)\n    local (1)\n      - feat\n    remote (1)\n      - origin/feat\n\n  beta (1)\n    remote (1)\n      - origin/other\n";
    assert!(deleted_part(&out).starts_with(expected), "{out}");
    refute_has(&out, "Working directory");
    assert_has(
        &out,
        "Summary: 3 deleted, 0 could not be deleted, 0 kept in ",
    );
    assert!(!has_local(&f, "alpha", "feat"));
    assert!(!origin_has_branch(&f, "alpha", "feat"));
    assert!(!origin_has_branch(&f, "beta", "other"));
    assert!(has_local(&f, "gamma", "unmerged"));
    assert!(origin_has_branch(&f, "gamma", "unmerged"));
    assert!(origin_has_branch(&f, "alpha", "main"));
}

#[test]
fn deletes_several_remote_branches_of_one_repository() {
    let f = Fixture::new();
    merged_remote_only_branch(&f, "alpha", "one");
    merged_remote_only_branch(&f, "alpha", "two");
    let (code, out, _) = run(&f, &["merged", "-D", "-y", "-r"]);
    assert_eq!(code, 0, "{out}");
    assert!(!origin_has_branch(&f, "alpha", "one"));
    assert!(!origin_has_branch(&f, "alpha", "two"));
}

#[test]
fn delete_local_only_leaves_origin_alone() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "feat");
    let (code, out, _) = run(&f, &["merged", "-D", "-l", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert!(!has_local(&f, "alpha", "feat"));
    assert!(origin_has_branch(&f, "alpha", "feat"));
}

#[test]
fn delete_without_a_terminal_exits_2_and_deletes_nothing() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "feat");
    let before = refs_snapshot(&f);
    let (code, out, _) = run(&f, &["merged", "-D"]);
    assert_eq!(code, 2, "{out}");
    assert_has(&out, "Will delete these merged branches:");
    assert_has(
        &out,
        "Not running in a terminal. Re-run with --yes to delete. Nothing was deleted.",
    );
    assert_eq!(refs_snapshot(&f), before);
}

#[test]
fn nothing_to_delete_means_no_prompt() {
    let f = Fixture::new();
    let (code, out, _) = run(&f, &["merged", "-D"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "No merged branches found");
    refute_has(&out, "[y/N]");
}

#[test]
fn dry_run_prints_the_plan_and_changes_nothing_even_with_yes() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "feat");
    merged_local_branch(&f, "beta", "feat");
    let before = refs_snapshot(&f);
    let (code, out, _) = run(&f, &["merged", "-D", "-n", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "Dry run: true");
    assert_has(
        &out,
        "Would delete these merged branches:\n  Total: 3 branches in 2 repositories\n  alpha (2)\n    local (1)\n      - feat\n    remote (1)\n      - origin/feat\n\n  beta (1)\n",
    );
    refute_has(&out, "Working directory");
    refute_has(&out, "[y/N]");
    assert_has(&out, "Summary: 3 to delete, 0 kept");
    assert_eq!(refs_snapshot(&f), before);
}

#[test]
fn dry_run_needs_no_terminal_and_shows_a_singular_total() {
    let f = Fixture::new();
    merged_local_branch(&f, "alpha", "feat");
    let (code, out, _) = run(&f, &["merged", "-D", "-n"]);
    assert_eq!(code, 0, "{out}");
    assert_line(&out, "  Total: 1 branch in 1 repository");
    assert_line(&out, "  alpha (1)");
    assert_line(&out, "    local (1)");
    assert_line(&out, "      - feat");
}

#[test]
fn branches_that_could_not_be_deleted_are_marked() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "feat");
    reject_pushes(&f, "alpha");
    let (code, out, _) = run(&f, &["merged", "-D", "-y"]);
    assert_eq!(code, 3, "{out}");
    let part = deleted_part(&out);
    assert!(part.contains("      - feat\n"), "{out}");
    assert!(
        part.contains("      - origin/feat (could not delete)"),
        "{out}"
    );
    refute_has(&out, "changed since scan");
    assert_has(&out, "Summary: 1 deleted, 1 could not be deleted, 0 kept");
    assert!(!has_local(&f, "alpha", "feat"));
    assert!(origin_has_branch(&f, "alpha", "feat"));
}

// ---------------------------------------------------------------------------------------------
// protected branches, kept branches, compare-and-delete

#[test]
fn protected_names_and_globs_are_never_listed_or_deleted() {
    let f = Fixture::new();
    for b in ["dev", "qa", "release/1.0", "release/2.0", "feat"] {
        merged_remote_branch(&f, "alpha", b);
    }
    add_config(&f, "protected_branches = [\"dev\", \"release/*\"]\n");
    let (code, out, _) = run(&f, &["merged"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "Protected: dev, release/*");
    assert_line(&out, "    - qa");
    assert_line(&out, "    - origin/feat");
    refute_has(&out, "- dev");
    refute_has(&out, "origin/dev");
    refute_has(&out, "release/1");
    refute_has(&out, "release/2");
    let (code, out, _) = run(&f, &["merged", "-D", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert!(!has_local(&f, "alpha", "feat"));
    assert!(!origin_has_branch(&f, "alpha", "qa"));
    assert!(has_local(&f, "alpha", "dev"));
    assert!(origin_has_branch(&f, "alpha", "dev"));
    assert!(has_local(&f, "alpha", "release/1.0"));
    assert!(origin_has_branch(&f, "alpha", "release/2.0"));
}

#[test]
fn protected_branches_of_the_wrong_type_is_a_config_error() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "dev");
    add_config(&f, "protected_branches = \"dev qa\"\n");
    let before = refs_snapshot(&f);
    let (code, _, err) = run(&f, &["merged", "-D", "-y"]);
    assert_eq!(code, 1);
    // TODO(core): the spec wants the message to name protected_branches; Config::parse only
    // passes on toml's message ("invalid type: string ..., expected a sequence")
    assert_has(&err, "Invalid config file");
    assert_eq!(refs_snapshot(&f), before);
}

#[test]
fn without_protected_branches_only_the_default_branch_is_protected() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "dev");
    let (_, out, _) = run(&f, &["merged"]);
    assert_has(&out, "Protected: default branch only");
    assert_line(&out, "    - dev");
}

#[test]
fn a_protected_pattern_is_not_expanded_against_files() {
    let f = Fixture::new();
    merged_remote_branch(&f, "alpha", "qa-two");
    add_config(&f, "protected_branches = [\"qa*\"]\n");
    // jef runs in the fixture root
    fs::write(f.root.join("qa-file"), "").unwrap();
    let (code, out, _) = run(&f, &["merged"]);
    assert_eq!(code, 0, "{out}");
    refute_has(&out, "qa-two");
    assert_has(&out, "Protected: qa*");
}

#[cfg(unix)]
fn real_git(f: &Fixture) -> String {
    let out = std::process::Command::new("sh")
        .args(["-c", "command -v git"])
        .current_dir(&f.root)
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[cfg(unix)]
fn prepend_path(dir: &Path) -> String {
    format!(
        "{}:{}",
        dir.display(),
        std::env::var("PATH").unwrap_or_default()
    )
}

/// A git wrapper on PATH that, the first time jef runs "git -C <dir> <subcommand>", adds a
/// commit to <branch> in <git_dir> (somebody moving the branch between scan and deletion).
#[cfg(unix)]
fn race_env(
    f: &Fixture,
    subcommand: &str,
    git_dir: &Path,
    branch: &str,
) -> Vec<(&'static str, String)> {
    use std::os::unix::fs::PermissionsExt;
    let dir = f.root.join("race");
    fs::create_dir_all(&dir).unwrap();
    let script = dir.join("git");
    let done = f.root.join("race.done");
    let real = real_git(f);
    let gd = git_dir.display();
    fs::write(
        &script,
        format!(
            r#"#!/bin/sh
if [ "$1" = "-C" ] && [ "$3" = "{subcommand}" ] && [ ! -e '{done}' ]; then
    touch '{done}'
    old=$('{real}' --git-dir='{gd}' rev-parse 'refs/heads/{branch}')
    tree=$('{real}' --git-dir='{gd}' rev-parse "$old^{{tree}}")
    new=$('{real}' --git-dir='{gd}' commit-tree "$tree" -p "$old" -m race)
    '{real}' --git-dir='{gd}' update-ref 'refs/heads/{branch}' "$new"
fi
exec '{real}' "$@"
"#,
            done = done.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    vec![("PATH", prepend_path(&dir))]
}

#[cfg(unix)]
#[test]
fn a_remote_branch_pushed_to_after_the_scan_is_kept() {
    let f = Fixture::new();
    merged_remote_only_branch(&f, "alpha", "moved");
    merged_remote_only_branch(&f, "alpha", "still");
    let env = race_env(&f, "push", &f.origin("alpha"), "moved");
    let (code, out, _) = run_with(&f, &["merged", "-D", "-y"], &env);
    assert_eq!(code, 0, "{out}");
    let part = deleted_part(&out);
    assert!(
        part.contains("      - origin/moved (changed since scan, kept)"),
        "{out}"
    );
    assert!(part.contains("      - origin/still\n"), "{out}");
    refute_has(&out, "could not delete");
    assert!(origin_has_branch(&f, "alpha", "moved"));
    assert!(!origin_has_branch(&f, "alpha", "still"));
    assert_has(&out, "Summary: 1 deleted, 0 could not be deleted, 1 kept");
}

#[cfg(unix)]
#[test]
fn a_local_branch_moved_after_the_scan_is_kept() {
    let f = Fixture::new();
    merged_local_branch(&f, "alpha", "moved");
    merged_local_branch(&f, "alpha", "still");
    let before = f.git_in("alpha", &["rev-parse", "moved"]);
    let env = race_env(&f, "update-ref", &f.repo("alpha").join(".git"), "moved");
    let (code, out, _) = run_with(&f, &["merged", "-D", "-y"], &env);
    assert_eq!(code, 0, "{out}");
    assert!(
        deleted_part(&out).contains("      - moved (changed since scan, kept)"),
        "{out}"
    );
    assert!(has_local(&f, "alpha", "moved"));
    assert_ne!(f.git_in("alpha", &["rev-parse", "moved"]), before);
    assert!(!has_local(&f, "alpha", "still"));
}

#[test]
fn a_rejected_remote_deletion_is_marked_per_branch() {
    let f = Fixture::new();
    merged_remote_only_branch(&f, "alpha", "one");
    reject_pushes(&f, "alpha");
    let (code, out, _) = run(&f, &["merged", "-D", "-y"]);
    assert_eq!(code, 3, "{out}");
    assert_has(&out, "      - origin/one (could not delete)");
    refute_has(&out, "changed since scan");
    assert!(origin_has_branch(&f, "alpha", "one"));
}

#[test]
fn a_branch_checked_out_in_another_worktree_is_kept() {
    let f = Fixture::new();
    merged_local_branch(&f, "alpha", "feat");
    merged_local_branch(&f, "alpha", "other");
    let wt = f.root.join("wt-feat");
    f.git_in(
        "alpha",
        &["worktree", "add", "-q", wt.to_str().unwrap(), "feat"],
    );
    let (_, out, _) = run(&f, &["merged"]);
    assert_line(&out, "    - feat (checked out, kept)");
    let (code, out, _) = run(&f, &["merged", "-D", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert_has(deleted_part(&out), "      - feat (checked out, kept)");
    assert!(has_local(&f, "alpha", "feat"));
    assert!(!has_local(&f, "alpha", "other"));
}

#[test]
fn a_branch_without_commits_is_listed_as_kept_and_not_deleted() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "empty");
    f.git_in("alpha", &["push", "-q", "origin", "empty"]);
    merged_local_branch(&f, "alpha", "real");
    let (_, out, _) = run(&f, &["merged"]);
    assert_line(&out, "    - empty (no commits, kept)");
    assert_line(&out, "    - origin/empty (no commits, kept)");
    assert_line(&out, "    - real");
    let (_, out, _) = run(&f, &["merged", "-D", "-n"]);
    assert_line(&out, "      - empty (no commits, kept)");
    assert_line(&out, "      - origin/empty (no commits, kept)");
    let (code, out, _) = run(&f, &["merged", "-D", "-y"]);
    assert_eq!(code, 0, "{out}");
    assert_has(deleted_part(&out), "      - empty (no commits, kept)");
    assert!(has_local(&f, "alpha", "empty"));
    assert!(origin_has_branch(&f, "alpha", "empty"));
    assert!(!has_local(&f, "alpha", "real"));
}

#[test]
fn the_confirmation_count_excludes_kept_branches() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "empty");
    merged_local_branch(&f, "alpha", "real");
    let (code, out, _) = run(&f, &["merged", "-D"]);
    assert_eq!(code, 2);
    // the plan lists both but counts only what would be deleted
    assert_has(
        &out,
        "Will delete these merged branches:\n  Total: 1 branch in 1 repository\n  alpha (1)\n    local (1)\n",
    );
    assert_has(&out, "      - empty (no commits, kept)");
}

#[test]
fn only_kept_branches_means_no_question_and_nothing_deleted() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "empty");
    let (code, out, _) = run(&f, &["merged", "-D"]);
    assert_eq!(code, 0, "{out}");
    refute_has(&out, "[y/N]");
    refute_has(&out, "Not running in a terminal");
    assert_line(&out, "      - empty (no commits, kept)");
    assert!(has_local(&f, "alpha", "empty"));
}

#[test]
fn include_empty_deletes_branches_without_commits_too() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "empty");
    f.git_in("alpha", &["push", "-q", "origin", "empty"]);
    let (code, out, _) = run(&f, &["merged", "-D", "-y", "--include-empty"]);
    assert_eq!(code, 0, "{out}");
    refute_has(&out, "no commits");
    assert!(!has_local(&f, "alpha", "empty"));
    assert!(!origin_has_branch(&f, "alpha", "empty"));
}

#[test]
fn include_empty_without_delete_only_lists() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "empty");
    let (code, out, _) = run(&f, &["merged", "--include-empty"]);
    assert_eq!(code, 0, "{out}");
    assert_line(&out, "    - empty (no commits, kept)");
    assert!(has_local(&f, "alpha", "empty"));
}

#[test]
fn a_squash_merged_branch_is_never_treated_as_empty() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "squashed");
    squash_merge_on_origin(&f, "alpha", "squashed");
    let (code, out, _) = run(&f, &["merged", "-D", "-y"]);
    assert_eq!(code, 0, "{out}");
    refute_has(&out, "no commits");
    assert!(!has_local(&f, "alpha", "squashed"));
    assert!(!origin_has_branch(&f, "alpha", "squashed"));
}

#[test]
fn a_fast_forward_merged_branch_counts_as_empty() {
    let f = Fixture::new();
    branch_with_commit(&f, "alpha", "ff");
    f.git_in("alpha", &["merge", "-q", "--ff-only", "ff"]);
    f.git_in("alpha", &["push", "-q", "origin", "main"]);
    let (_, out, _) = run(&f, &["merged"]);
    assert_line(&out, "    - ff (no commits, kept)");
}

/// Make origin refuse any push that deletes `branch`, rejecting the whole push the way
/// GitLab's protected-branch check does.
#[cfg(unix)]
fn reject_deleting(f: &Fixture, repo: &str, branch: &str) {
    let hook = f.origin(repo).join("hooks").join("pre-receive");
    fs::write(
        &hook,
        format!(
            "#!/bin/sh\nwhile read old new ref; do\n  if [ \"$ref\" = refs/heads/{branch} ] && [ \"$new\" = 0000000000000000000000000000000000000000 ]; then\n    echo \"{branch} is protected\" >&2\n    exit 1\n  fi\ndone\n"
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn one_refused_remote_branch_does_not_stop_the_others() {
    let f = Fixture::new();
    merged_remote_only_branch(&f, "alpha", "one");
    merged_remote_only_branch(&f, "alpha", "locked");
    merged_remote_only_branch(&f, "alpha", "two");
    reject_deleting(&f, "alpha", "locked");
    let (code, out, _) = run(&f, &["merged", "-D", "-y", "-r"]);
    assert_eq!(code, 3, "{out}");
    assert!(!origin_has_branch(&f, "alpha", "one"), "{out}");
    assert!(!origin_has_branch(&f, "alpha", "two"), "{out}");
    assert!(origin_has_branch(&f, "alpha", "locked"));
    let part = deleted_part(&out);
    assert_has(part, "      - origin/locked (could not delete)");
    assert_has(part, "locked is protected");
    // only the deleted branches are counted
    assert_line(part, "  Total: 2 branches in 1 repository");
    assert_line(part, "  alpha (2)");
    assert_line(part, "    remote (2)");
}

#[test]
fn kept_branches_are_listed_but_not_counted_when_deleting() {
    let f = Fixture::new();
    merged_local_branch(&f, "alpha", "old");
    merged_local_branch(&f, "alpha", "feat");
    f.checkout("alpha", "feat");
    let (code, out, _) = run(&f, &["merged", "-D", "-y", "-l"]);
    assert_eq!(code, 0, "{out}");
    let (plan, result) = out.split_once("Deleted merged branches:").unwrap();
    for part in [plan, result] {
        assert_line(part, "  Total: 1 branch in 1 repository");
        assert_line(part, "  alpha (1)");
        assert_line(part, "    local (1)");
        assert_line(part, "      - old");
    }
    assert_line(result, "      - feat (checked out, kept)");
    assert!(!has_local(&f, "alpha", "old"));
    assert!(has_local(&f, "alpha", "feat"));
}

#[cfg(unix)]
#[test]
fn the_summary_counts_branches_when_some_are_refused() {
    let f = Fixture::new();
    for repo in ["alpha", "beta"] {
        merged_remote_branch(&f, repo, "one");
        merged_remote_only_branch(&f, repo, "locked");
        reject_deleting(&f, repo, "locked");
    }
    merged_local_branch(&f, "gamma", "kept");
    f.checkout("gamma", "kept");
    let (code, out, _) = run(&f, &["merged", "-D", "-y"]);
    assert_eq!(code, 3, "{out}");
    // per repository: local one, origin/one deleted, origin/locked refused
    assert_has(&out, "Summary: 4 deleted, 2 could not be deleted, 1 kept");
    assert_line(deleted_part(&out), "  Total: 4 branches in 2 repositories");
}

#[test]
fn the_dry_run_summary_counts_branches() {
    let f = Fixture::new();
    merged_local_branch(&f, "alpha", "old");
    merged_local_branch(&f, "alpha", "feat");
    f.checkout("alpha", "feat");
    let (code, out, _) = run(&f, &["merged", "-D", "-n", "-l"]);
    assert_eq!(code, 0, "{out}");
    assert_has(&out, "Summary: 1 to delete, 1 kept");
}
