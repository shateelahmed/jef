//! `jef status: the scenarios of tests/status.bats and the status specs.

mod common;

use std::fs;

use common::{stderr_of, stdout_of, Fixture};

/// The cells of `name`'s row (the table pads with two or more spaces, so cells are split on those).
fn row(stdout: &str, name: &str) -> Option<Vec<String>> {
    stdout
        .lines()
        .find(|line| line.split_whitespace().next() == Some(name))
        .map(|line| {
            line.split("  ")
                .map(str::trim)
                .filter(|cell| !cell.is_empty())
                .map(String::from)
                .collect()
        })
}

fn cells(stdout: &str, name: &str) -> Vec<String> {
    row(stdout, name).unwrap_or_else(|| panic!("no row for {name} in:\n{stdout}"))
}

fn assert_row(stdout: &str, name: &str, expected: &[&str]) {
    assert_eq!(cells(stdout, name), expected, "{stdout}");
}

/// Everything a status run must leave alone in alpha.
fn snapshot(f: &Fixture) -> String {
    [
        f.git_in("alpha", &["rev-parse", "HEAD"]),
        f.git_in("alpha", &["branch", "--list"]),
        f.git_in("alpha", &["status", "--porcelain"]),
        f.git_in("alpha", &["stash", "list"]),
        f.git_in("alpha", &["for-each-ref"]),
    ]
    .join("\n")
}

fn run_status(f: &Fixture, args: &[&str]) -> (i32, String, String) {
    let out = f.jef(args).output().unwrap();
    (
        out.status.code().unwrap_or(-1),
        stdout_of(&out),
        stderr_of(&out),
    )
}

#[test]
fn one_row_per_repository_and_a_clean_repository_is_up_to_date_and_clean() {
    let f = Fixture::new();
    let stdout = stdout_of(&f.jef(&["status"]).assert().success().get_output().clone());
    assert!(stdout.contains(&format!("Target directory: {}", f.ws.display())));
    assert!(stdout.contains("Repositories: all"));
    assert!(stdout.contains("Fetch: false"));
    assert_row(
        &stdout,
        "Repository",
        &[
            "Repository",
            "Branch",
            "Origin",
            "Changes",
            "Stashes",
            "State",
        ],
    );
    for name in ["alpha", "beta", "gamma"] {
        assert_row(&stdout, name, &[name, "main", "up to date", "clean", "-"]);
    }
    assert!(
        stdout.contains("Total: 3 repositories, 0 with changes, 0 not up to date, 0 in progress")
    );
}

#[test]
fn skipped_directories_and_non_repositories_have_no_row() {
    let f = Fixture::new();
    let stdout = stdout_of(&f.jef(&["status"]).assert().success().get_output().clone());
    assert!(row(&stdout, "skipme").is_none());
    assert!(row(&stdout, "plain").is_none());
    assert!(!stdout.contains("loose-file"));
}

#[test]
fn ahead_two_and_behind_one_of_origin() {
    let f = Fixture::new();
    f.git_in("alpha", &["branch", "feat"]);
    f.git_in("alpha", &["push", "-q", "origin", "feat"]);
    f.remote_commit("alpha", "feat", "r.txt");
    f.git_in("alpha", &["fetch", "-q", "origin"]);
    f.checkout("alpha", "feat");
    f.commit_on("alpha", "feat", "a1.txt");
    f.commit_on("alpha", "feat", "a2.txt");
    let stdout = stdout_of(&f.jef(&["status"]).assert().success().get_output().clone());
    assert_row(
        &stdout,
        "alpha",
        &["alpha", "feat", "ahead 2, behind 1", "clean", "-"],
    );
}

#[test]
fn a_branch_that_is_not_on_origin_shows_not_on_origin() {
    let f = Fixture::new();
    f.git_in("alpha", &["checkout", "-q", "-b", "loc"]);
    let stdout = stdout_of(&f.jef(&["status"]).assert().success().get_output().clone());
    assert_row(
        &stdout,
        "alpha",
        &["alpha", "loc", "not on origin", "clean", "-"],
    );
}

#[test]
fn a_detached_head_shows_its_short_sha_and_no_origin_position() {
    let f = Fixture::new();
    let sha = f.git_in("alpha", &["rev-parse", "--short", "HEAD"]);
    f.git_in("alpha", &["checkout", "-q", "--detach"]);
    let stdout = stdout_of(&f.jef(&["status"]).assert().success().get_output().clone());
    let detached = format!("(detached {sha})");
    assert_row(
        &stdout,
        "alpha",
        &["alpha", detached.as_str(), "-", "clean", "-"],
    );
}

#[test]
fn modified_and_untracked_files_are_counted() {
    let f = Fixture::new();
    f.commit_on("alpha", "main", "a.txt");
    f.commit_on("alpha", "main", "b.txt");
    f.git_in("alpha", &["push", "-q", "origin", "main"]);
    fs::write(f.repo("alpha").join("a.txt"), "more\n").unwrap();
    fs::write(f.repo("alpha").join("b.txt"), "more\n").unwrap();
    fs::write(f.repo("alpha").join("c.txt"), "new\n").unwrap();
    let stdout = stdout_of(&f.jef(&["status"]).assert().success().get_output().clone());
    assert_row(
        &stdout,
        "alpha",
        &["alpha", "main", "up to date", "2 changed, 1 untracked", "-"],
    );
}

#[test]
fn a_conflicted_merge_shows_conflicted_and_merging() {
    let f = Fixture::new();
    f.git_in("alpha", &["checkout", "-q", "-b", "side"]);
    f.commit_on("alpha", "side", "c.txt");
    f.checkout("alpha", "main");
    f.commit_on("alpha", "main", "c.txt");
    // the merge conflicts on purpose; its failure is the state under test
    let _ = f
        .git_command(&f.repo("alpha"), &["merge", "-q", "side"])
        .output();
    let stdout = stdout_of(&f.jef(&["status"]).assert().success().get_output().clone());
    assert_row(
        &stdout,
        "alpha",
        &["alpha", "main", "ahead 1", "1 conflicted", "-", "merging"],
    );
}

#[test]
fn two_stash_entries_show_2_in_stashes() {
    let f = Fixture::new();
    fs::write(f.repo("alpha").join("README.md"), "one\n").unwrap();
    f.git_in("alpha", &["stash", "push", "-q"]);
    fs::write(f.repo("alpha").join("README.md"), "two\n").unwrap();
    f.git_in("alpha", &["stash", "push", "-q"]);
    let stdout = stdout_of(&f.jef(&["status"]).assert().success().get_output().clone());
    assert_row(
        &stdout,
        "alpha",
        &["alpha", "main", "up to date", "clean", "2"],
    );
}

#[test]
fn totals_count_repositories_changes_origin_position_and_progress() {
    let f = Fixture::new();
    fs::write(f.repo("alpha").join("new.txt"), "x\n").unwrap();
    f.commit_on("beta", "main", "extra.txt");
    let out = f.jef(&["status"]).assert().success().get_output().clone();
    assert!(stdout_of(&out)
        .contains("Total: 3 repositories, 1 with changes, 1 not up to date, 0 in progress"));
}

#[test]
fn without_f_origin_is_as_last_fetched_and_with_f_it_is_fetched_first() {
    let f = Fixture::new();
    f.remote_commit("alpha", "main", "r.txt");
    let (code, stdout, _) = run_status(&f, &["status"]);
    assert_eq!(code, 0);
    assert_row(
        &stdout,
        "alpha",
        &["alpha", "main", "up to date", "clean", "-"],
    );
    let (code, stdout, _) = run_status(&f, &["status", "-f"]);
    assert_eq!(code, 0);
    assert_row(
        &stdout,
        "alpha",
        &["alpha", "main", "behind 1", "clean", "-"],
    );
}

#[test]
fn an_unreachable_origin_with_f_shows_fetch_failed_and_exits_3() {
    let f = Fixture::new();
    let nowhere = f.root.join("nowhere.git");
    f.git_in(
        "alpha",
        &["remote", "set-url", "origin", nowhere.to_str().unwrap()],
    );
    let (code, stdout, _) = run_status(&f, &["status", "-f"]);
    assert_eq!(code, 3, "{stdout}");
    assert_row(
        &stdout,
        "alpha",
        &["alpha", "main", "fetch failed", "clean", "-"],
    );
    assert_row(
        &stdout,
        "beta",
        &["beta", "main", "up to date", "clean", "-"],
    );
    assert!(stdout.contains("Total: 3 repositories"));
}

#[test]
fn repo_filter_limits_the_table_and_the_totals() {
    let f = Fixture::new();
    let (code, stdout, _) = run_status(&f, &["status", "-m", "alpha"]);
    assert_eq!(code, 0);
    assert_row(
        &stdout,
        "alpha",
        &["alpha", "main", "up to date", "clean", "-"],
    );
    assert!(row(&stdout, "beta").is_none());
    assert!(row(&stdout, "gamma").is_none());
    assert!(stdout.contains("Total: 1 repository, 0 with changes, 0 not up to date, 0 in progress"));
}

#[test]
fn an_unknown_repository_is_a_usage_error() {
    let f = Fixture::new();
    let (code, _, stderr) = run_status(&f, &["status", "-m", "nosuch"]);
    assert_eq!(code, 2);
    assert!(stderr.contains("unknown repository 'nosuch'"), "{stderr}");
}

#[test]
fn status_changes_nothing() {
    let f = Fixture::new();
    f.commit_on("alpha", "main", "ahead.txt");
    fs::write(f.repo("alpha").join("README.md"), "dirty\n").unwrap();
    fs::write(f.repo("alpha").join("new.txt"), "x\n").unwrap();
    f.git_in("alpha", &["stash", "push", "-q"]);
    let before = snapshot(&f);
    f.jef(&["status"]).assert().success();
    assert_eq!(snapshot(&f), before);
}

#[test]
fn a_repository_with_no_commits_yet_still_gets_a_row() {
    let f = Fixture::new();
    let fresh = f.ws.join("fresh");
    fs::create_dir(&fresh).unwrap();
    f.git(&fresh, &["init", "-q", "-b", "main"]);
    let stdout = stdout_of(&f.jef(&["status"]).assert().success().get_output().clone());
    assert_row(
        &stdout,
        "fresh",
        &["fresh", "main", "not on origin", "clean", "-"],
    );
}

#[test]
fn the_same_output_for_any_job_count() {
    let f = Fixture::new();
    let one = f
        .jef(&["status", "-j", "1"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let three = f
        .jef(&["status", "-j", "3"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(one, three);
}

#[test]
fn an_invalid_job_count_is_a_usage_error() {
    let f = Fixture::new();
    f.jef(&["status", "-j", "0"]).assert().code(2);
}
