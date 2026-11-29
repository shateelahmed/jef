//! `jef which`: banner and a "Repository  Branch" table of the target's repositories.

mod common;

use common::{stdout_of, Fixture};
use predicates::prelude::*;

#[test]
fn lists_repositories_with_their_branches() {
    let f = Fixture::new();
    f.add_local_branch("beta", "feat");
    f.checkout("beta", "feat");
    let out = f.jef(&["which"]).assert().success().get_output().clone();
    let stdout = stdout_of(&out);
    let expected = format!(
        "Target directory: {}\nRepositories: all\n\nRepository  Branch\nalpha       main\nbeta        feat\ngamma       main\n",
        f.ws.display()
    );
    assert_eq!(stdout, expected);
}

#[test]
fn skipped_and_non_repositories_are_absent() {
    let f = Fixture::new();
    f.jef(&["which"])
        .assert()
        .success()
        .stdout(predicate::str::contains("skipme").not())
        .stdout(predicate::str::contains("plain").not())
        .stdout(predicate::str::contains("loose-file").not());
}

#[test]
fn repo_filter_keeps_order_and_shows_names_as_given() {
    let f = Fixture::new();
    let out = f
        .jef(&["which", "-m", "gamma,alpha"])
        .assert()
        .success()
        .get_output()
        .clone();
    let stdout = stdout_of(&out);
    assert!(stdout.contains("Repositories: gamma,alpha\n"), "{stdout}");
    assert!(
        stdout.ends_with("Repository  Branch\nalpha       main\ngamma       main\n"),
        "{stdout}"
    );
}

#[test]
fn repeated_repo_flags_accumulate() {
    let f = Fixture::new();
    f.jef(&["-m", "alpha", "which", "--repo", "beta"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Repositories: alpha beta"))
        .stdout(predicate::str::contains("beta        main"))
        .stdout(predicate::str::contains("gamma").not());
}

#[test]
fn unknown_repo_exits_2_before_any_output() {
    let f = Fixture::new();
    for name in ["nosuch", "skipme", "plain"] {
        f.jef(&["which", "-m", &format!("alpha,{name}")])
            .assert()
            .code(2)
            .stdout("")
            .stderr(predicate::str::contains(format!(
                "unknown repository '{name}' (not a git repository in the target directory, or listed in skip_dirs)"
            )));
    }
}

#[test]
fn directory_flag_overrides_config_and_env() {
    let f = Fixture::new();
    let other = f.root.join("other");
    std::fs::create_dir(&other).unwrap();
    f.jef(&["which", "-d", other.to_str().unwrap()])
        .env("JEF_TARGET_DIR", &f.ws)
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(
            "Target directory: {}",
            other.display()
        )))
        .stdout(predicate::str::contains("alpha").not());
}

#[test]
fn env_target_overrides_config() {
    let f = Fixture::new();
    let other = f.root.join("other");
    std::fs::create_dir(&other).unwrap();
    f.jef(&["which"])
        .env("JEF_TARGET_DIR", &other)
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(
            "Target directory: {}",
            other.display()
        )));
}

#[test]
fn missing_or_invalid_target_exits_1() {
    let f = Fixture::new();
    f.write_config("");
    f.jef(&["which"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("Target directory is not set."));
    let missing = f.root.join("missing");
    f.jef(&["which", "-d", missing.to_str().unwrap()])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(format!(
            "{} is not a valid directory",
            missing.display()
        )));
}

#[test]
fn invalid_config_exits_1_naming_the_key() {
    let f = Fixture::new();
    f.write_config("target_dri = \"/x\"\n");
    f.jef(&["which"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("target_dri"));
}

#[test]
fn parallel_output_matches_sequential() {
    let f = Fixture::new();
    f.add_local_branch("gamma", "g");
    f.checkout("gamma", "g");
    let one = f
        .jef(&["which", "-j", "1"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let many = f
        .jef(&["which", "-j", "8"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    assert_eq!(one, many);
}

#[test]
fn detached_head_is_shown() {
    let f = Fixture::new();
    let sha = f.git_in("alpha", &["rev-parse", "--short", "HEAD"]);
    f.git_in("alpha", &["checkout", "-q", "--detach"]);
    f.jef(&["which", "-m", "alpha"])
        .assert()
        .success()
        .stdout(predicate::str::contains(format!(
            "alpha       (detached {sha})"
        )));
}

#[test]
fn piped_output_has_no_escape_codes() {
    let f = Fixture::new();
    f.jef(&["which"])
        .env_remove("NO_COLOR")
        .assert()
        .success()
        .stdout(predicate::str::contains("\x1b").not());
}

#[test]
fn worktree_with_a_git_file_counts_as_a_repository() {
    let f = Fixture::new();
    f.git_in(
        "alpha",
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "wt",
            f.ws.join("alpha-wt").to_str().unwrap(),
        ],
    );
    f.jef(&["which"])
        .assert()
        .success()
        .stdout(predicate::str::contains("alpha-wt    wt"));
}
