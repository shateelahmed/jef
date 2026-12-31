//! `jef exec: the scenarios of tests/exec.bats and the exec specs. Scenarios that run a
//! shell string or a POSIX tool are Unix only.

mod common;

use common::{stderr_of, stdout_of, Fixture};

#[test]
fn a_command_runs_in_every_repository_with_its_header_and_output() {
    let f = Fixture::new();
    f.git_in("beta", &["checkout", "-q", "-b", "dev"]);
    let stdout = stdout_of(
        &f.jef(&[
            "exec",
            "-m",
            "alpha,beta",
            "git",
            "rev-parse",
            "--abbrev-ref",
            "HEAD",
        ])
        .assert()
        .success()
        .get_output()
        .clone(),
    );
    assert!(stdout.contains("Working directory alpha\nmain"), "{stdout}");
    assert!(stdout.contains("Working directory beta\ndev"), "{stdout}");
    assert!(
        stdout.contains("Summary: 2 done, 0 failed, 0 skipped"),
        "{stdout}"
    );
    assert!(!stdout.contains("Working directory gamma"));
}

#[test]
fn the_banner_shows_target_repositories_command_branch_filter_jobs_and_dry_run() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&["exec", "-m", "alpha", "git", "log", "-1"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(
        stdout.contains(&format!("Target directory: {}", f.ws.display())),
        "{stdout}"
    );
    assert!(stdout.contains("Repositories: alpha"));
    assert!(stdout.contains("Command: git log -1"));
    assert!(stdout.contains("Branch filter: any"));
    assert!(stdout.contains("Jobs: 1"));
    assert!(stdout.contains("Dry run: false"));
}

#[cfg(unix)]
#[test]
fn a_failing_command_is_reported_the_others_still_run_and_exit_is_3() {
    let f = Fixture::new();
    let out = f
        .jef(&["exec", r#"[ "$JEF_REPO" != alpha ]"#])
        .assert()
        .code(3)
        .get_output()
        .clone();
    let stdout = stdout_of(&out);
    assert!(
        stdout.contains("Working directory alpha\nExited with status 1"),
        "{stdout}"
    );
    assert!(stdout.contains("Working directory beta"));
    assert!(stdout.contains("Working directory gamma"));
    assert!(
        stdout.contains("Summary: 2 done, 1 failed, 0 skipped"),
        "{stdout}"
    );
}

#[test]
fn no_command_is_a_usage_error() {
    let f = Fixture::new();
    f.jef(&["exec"])
        .assert()
        .code(2)
        .stderr(stderr_contains("<COMMAND>"));
    f.jef(&["exec", "-m", "alpha", "-n"]).assert().code(2);
}

#[cfg(unix)]
#[test]
fn one_argument_is_a_shell_string_with_pipes_and_quotes() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&[
            "exec",
            "-m",
            "alpha",
            r#"git log --oneline | wc -l | tr -d " ""#,
        ])
        .assert()
        .success()
        .get_output()
        .clone(),
    );
    assert!(stdout.contains("Working directory alpha\n1"), "{stdout}");
}

#[test]
fn several_arguments_are_the_command_as_given() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&["exec", "-m", "alpha", "git", "log", "-1", "--format=%h %s"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains(" initial"), "{stdout}");
    assert!(!stdout.contains("fatal"));
}

#[cfg(unix)]
#[test]
fn jef_repo_holds_the_repository_directory_name() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&["exec", r#"echo "$JEF_REPO""#])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    for name in ["alpha", "beta", "gamma"] {
        assert!(
            stdout.contains(&format!("Working directory {name}\n{name}")),
            "{stdout}"
        );
    }
}

#[cfg(unix)]
#[test]
fn stdin_is_the_null_device_so_a_command_never_waits_for_input() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&["exec", "-m", "alpha", r#"read -r line; echo "got:$line""#])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Working directory alpha\ngot:"), "{stdout}");
}

#[cfg(unix)]
#[test]
fn options_after_the_command_belong_to_the_command() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&["exec", "-m", "alpha", "printf", "%s\n", "--dry-run", "-h"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(!stdout.contains("Dry run: true"));
    assert!(!stdout.contains("Would run"));
    assert!(
        stdout.contains("Working directory alpha\n--dry-run\n-h"),
        "{stdout}"
    );
    assert!(!stdout.contains("Working directory beta"));
}

#[cfg(unix)]
#[test]
fn help_inside_the_command_does_not_print_jef_usage() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&["exec", "-m", "alpha", "grep", "-h", "alpha", "README.md"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(
        stdout.contains("Working directory alpha\nalpha"),
        "{stdout}"
    );
    assert!(!stdout.contains("Usage: jef exec"));
}

#[cfg(unix)]
#[test]
fn double_dash_ends_jef_options_so_a_command_with_a_dash_runs() {
    let f = Fixture::new();
    let out = f
        .jef(&["exec", "-m", "alpha", "--", "-weird-command"])
        .assert()
        .code(3)
        .get_output()
        .clone();
    assert!(
        stdout_of(&out).contains("weird-command"),
        "{}",
        stdout_of(&out)
    );
}

#[test]
fn dry_run_prints_what_would_run_under_each_header_and_runs_nothing() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&["exec", "-n", "touch", "x"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Dry run: true"));
    assert!(
        stdout.contains("Working directory alpha\nWould run: touch x"),
        "{stdout}"
    );
    assert!(
        stdout.contains("Working directory gamma\nWould run: touch x"),
        "{stdout}"
    );
    assert!(
        stdout.contains("Summary: 3 done, 0 failed, 0 skipped"),
        "{stdout}"
    );
    assert!(!f.repo("alpha").join("x").exists());
    assert!(!f.repo("beta").join("x").exists());
    let stdout = stdout_of(
        &f.jef(&["exec", "-m", "alpha", "--dry-run", "touch", "y"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Would run: touch y"), "{stdout}");
    assert!(!f.repo("alpha").join("y").exists());
}

#[test]
fn dry_run_shows_several_arguments_joined_with_spaces() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&["exec", "-n", "-m", "alpha", "git", "log", "--oneline", "-1"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(
        stdout.contains("Would run: git log --oneline -1"),
        "{stdout}"
    );
}

#[test]
fn several_arguments_are_shown_quoted_where_needed_so_the_display_can_be_pasted_back() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&[
            "exec",
            "-n",
            "git",
            "log",
            "-1",
            "--format=%h %s",
            "it's",
            "plain",
        ])
        .assert()
        .success()
        .get_output()
        .clone(),
    );
    assert!(
        stdout.contains("Command: git log -1 '--format=%h %s' 'it'\\''s' plain"),
        "{stdout}"
    );
    assert!(
        stdout.contains("Would run: git log -1 '--format=%h %s' 'it'\\''s' plain"),
        "{stdout}"
    );
}

#[cfg(unix)]
#[test]
fn branch_filter_runs_only_where_that_branch_is_checked_out() {
    let f = Fixture::new();
    f.git_in("beta", &["checkout", "-q", "-b", "dev"]);
    let stdout = stdout_of(
        &f.jef(&["exec", "-b", "dev", r#"echo "$JEF_REPO""#])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    assert!(stdout.contains("Branch filter: dev"));
    assert!(
        stdout.contains("Working directory alpha\non main, not dev. skipping..."),
        "{stdout}"
    );
    assert!(stdout.contains("Working directory beta\nbeta"), "{stdout}");
    assert!(
        stdout.contains("Summary: 1 done, 0 failed, 2 skipped"),
        "{stdout}"
    );
    f.jef(&["exec", "--branch=-x", "echo", "hi"])
        .assert()
        .code(2)
        .stderr(stderr_contains("not a valid branch name"));
}

#[cfg(unix)]
#[test]
fn ordered_output_is_the_same_for_one_and_four_jobs() {
    let f = Fixture::new();
    let command = r#"sleep 0.2; echo "$JEF_REPO"; [ "$JEF_REPO" != gamma ]"#;
    let one = f
        .jef(&["exec", command])
        .assert()
        .code(3)
        .get_output()
        .clone();
    let four = f
        .jef(&["exec", "-j", "4", command])
        .assert()
        .code(3)
        .get_output()
        .clone();
    let seq = stdout_of(&one).replace("Jobs: 1", "Jobs: 4");
    let par = stdout_of(&four);
    common::assert_same_output(&par, &seq);
    assert!(par.contains("Jobs: 4"));
    assert!(
        par.contains("Summary: 2 done, 1 failed, 0 skipped"),
        "{par}"
    );
}

#[test]
fn an_invalid_job_count_is_a_usage_error() {
    let f = Fixture::new();
    let out = f
        .jef(&["exec", "-j", "0", "true"])
        .assert()
        .code(2)
        .get_output()
        .clone();
    assert!(stderr_of(&out).contains("needs a positive integer"));
    f.jef(&["exec", "-j", "x", "true"]).assert().code(2);
}

fn stderr_contains(text: &'static str) -> predicates::str::ContainsPredicate {
    predicates::str::contains(text)
}

#[cfg(unix)]
#[test]
fn parallel_output_keeps_stdout_and_stderr_in_the_order_written() {
    let f = Fixture::new();
    let stdout = stdout_of(
        &f.jef(&["exec", "-j", "2", "echo one; echo two >&2; echo three"])
            .assert()
            .success()
            .get_output()
            .clone(),
    );
    for name in ["alpha", "beta", "gamma"] {
        assert!(
            stdout.contains(&format!("Working directory {name}\none\ntwo\nthree\n")),
            "{stdout}"
        );
    }
}
