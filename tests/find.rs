//! `jef find <branch>: the scenarios of tests/find.bats and the find specs.

mod common;

use std::fs;

use common::{stderr_of, stdout_of, Fixture};

/// Create `branch` on origin only (a scratch clone, so no local or tracking ref).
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

/// A branch that exists locally and on origin.
fn add_remote_branch(f: &Fixture, repo: &str, branch: &str) {
    f.add_local_branch(repo, branch);
    f.git_in(repo, &["push", "-q", "origin", branch]);
}

/// The cells of `name`'s row in the bordered table, trimmed.
fn row(stdout: &str, name: &str) -> Option<Vec<String>> {
    stdout
        .lines()
        .filter(|l| l.starts_with('|'))
        .find_map(|line| {
            let cells: Vec<String> = line
                .trim_matches('|')
                .split('|')
                .map(|cell| cell.trim().to_string())
                .collect();
            (cells.first().map(String::as_str) == Some(name)).then_some(cells)
        })
}

fn cells(stdout: &str, name: &str) -> Vec<String> {
    row(stdout, name).unwrap_or_else(|| panic!("no row for {name} in:\n{stdout}"))
}

#[test]
fn shows_local_and_remote_status_per_repository() {
    let f = Fixture::new();
    add_remote_branch(&f, "alpha", "feat");
    f.add_local_branch("beta", "feat");
    origin_branch(&f, "gamma", "feat");
    f.add_local_branch("skipme", "feat");
    let out = f
        .jef(&["find", "feat"])
        .assert()
        .success()
        .get_output()
        .clone();
    let stdout = stdout_of(&out);
    assert!(stdout.contains("Target directory: "), "{stdout}");
    assert!(stdout.contains("Branch to find: feat"));
    assert!(stdout.contains("| Directory"));
    assert_eq!(cells(&stdout, "alpha")[1..], ["✔", "✔"]);
    assert_eq!(cells(&stdout, "beta")[1..], ["✔", "✘"]);
    assert_eq!(cells(&stdout, "gamma")[1..], ["✘", "✔"]);
    assert!(row(&stdout, "skipme").is_none());
    assert!(row(&stdout, "plain").is_none());
}

#[test]
fn omits_skipped_and_non_repositories_from_the_table() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&["find", "feat"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(row(&stdout, "skipme").is_none());
    assert!(row(&stdout, "plain").is_none());
    assert_eq!(cells(&stdout, "alpha")[1..], ["✘", "✘"]);
}

#[test]
fn requires_exactly_one_argument() {
    let f = Fixture::new();
    f.jef(&["find"])
        .assert()
        .code(2)
        .stderr(stderr_contains("<BRANCH>"));
}

#[test]
fn border_header_and_rows_have_the_same_width() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&["find", "main"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    let widths: Vec<usize> = stdout
        .lines()
        .filter(|l| l.starts_with('+') || l.starts_with("| "))
        .map(|l| l.chars().count())
        .collect();
    assert!(widths.len() >= 6, "{stdout}");
    assert!(widths.iter().all(|w| *w == widths[0]), "{stdout}");
}

#[test]
fn repo_filter_looks_up_only_the_named_repositories() {
    let f = Fixture::new();
    f.add_local_branch("alpha", "feat");
    f.add_local_branch("beta", "feat");
    let stdout = stdout_of(
        &f.jef(&["find", "feat", "-m", "alpha"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Repositories: alpha"), "{stdout}");
    assert_eq!(cells(&stdout, "alpha")[1..], ["✔", "✘"]);
    assert!(row(&stdout, "beta").is_none());
    assert!(row(&stdout, "gamma").is_none());
}

#[test]
fn ordered_table_is_the_same_for_any_job_count() {
    let f = Fixture::new();
    f.add_local_branch("gamma", "feat");
    let one = f
        .jef(&["find", "feat", "-j", "1"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let four = f
        .jef(&["find", "feat", "-j", "4"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(one, four);
}

#[test]
fn invalid_job_count_is_a_usage_error() {
    let f = Fixture::new();
    let out = f
        .jef(&["find", "-j", "abc", "feat"])
        .assert()
        .code(2)
        .get_output()
        .clone();
    assert!(stderr_of(&out).contains("needs a positive integer"));
}

#[test]
fn an_empty_branch_name_is_a_usage_error() {
    let f = Fixture::new();
    f.jef(&["find", ""]).assert().code(2);
}

#[test]
fn no_progress_is_written_when_stderr_is_not_a_terminal() {
    let f = Fixture::new();
    let out = f
        .jef(&["find", "feat"])
        .assert()
        .success()
        .get_output()
        .clone();
    assert!(
        !stderr_of(&out).contains("repositories"),
        "{}",
        stderr_of(&out)
    );
}

fn stderr_contains(text: &'static str) -> predicates::str::ContainsPredicate {
    predicates::str::contains(text)
}
