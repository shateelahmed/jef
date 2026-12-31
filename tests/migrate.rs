//! `jef migrate [-n] [-b BRANCH]` with the `[migrate]` table.

mod common;

use common::{stderr_of, stdout_of, toml_string, Fixture};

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

fn has(all: &str, text: &str) {
    assert!(all.contains(text), "expected {text:?} in:\n{all}");
}

fn lacks(all: &str, text: &str) {
    assert!(!all.contains(text), "did not expect {text:?} in:\n{all}");
}

/// The default config plus a `[migrate]` table with these lines.
fn migrate_config(f: &Fixture, entries: &str) {
    f.write_config(&format!(
        "target_dir = {}\nskip_dirs = [\"skipme\"]\ndefault_branch = \"main\"\n\n[migrate]\n{entries}\n",
        toml_string(&f.ws)
    ));
}

fn read(f: &Fixture, repo: &str, file: &str) -> Option<String> {
    std::fs::read_to_string(f.repo(repo).join(file))
        .ok()
        .map(|s| s.trim().to_string())
}

#[test]
fn runs_each_repositorys_command_and_skips_the_others() {
    let f = Fixture::new();
    migrate_config(
        &f,
        "alpha = \"echo ran> migrated.txt\"\nbeta = \"echo ran> migrated.txt\"",
    );
    let all = expect(&f, &["migrate"], 0);
    has(&all, &format!("Target directory: {}", f.ws.display()));
    has(&all, "Branch filter: any");
    has(&all, "Jobs: 1");
    has(&all, "Dry run: false");
    has(&all, "Working directory alpha");
    has(&all, "Running: echo ran> migrated.txt");
    lacks(&all, "Working directory gamma");
    has(&all, "Summary: 2 done, 0 failed, 1 skipped");
    assert_eq!(read(&f, "alpha", "migrated.txt").as_deref(), Some("ran"));
    assert_eq!(read(&f, "beta", "migrated.txt").as_deref(), Some("ran"));
    assert_eq!(read(&f, "gamma", "migrated.txt"), None);
}

#[cfg(unix)]
#[test]
fn shell_syntax_works() {
    let f = Fixture::new();
    migrate_config(
        &f,
        r#"alpha = 'echo "hello world" > a.txt && echo more >> a.txt'
beta = "sh -c 'echo one; echo two' > out.txt""#,
    );
    expect(&f, &["migrate"], 0);
    assert_eq!(
        read(&f, "alpha", "a.txt").as_deref(),
        Some("hello world\nmore")
    );
    assert_eq!(read(&f, "beta", "out.txt").as_deref(), Some("one\ntwo"));
}

#[cfg(unix)]
#[test]
fn commands_get_the_repository_name_and_run_inside_it() {
    let f = Fixture::new();
    migrate_config(&f, r#"gamma = 'echo "$JEF_REPO" > name.txt'"#);
    expect(&f, &["migrate"], 0);
    assert_eq!(read(&f, "gamma", "name.txt").as_deref(), Some("gamma"));
}

#[test]
fn unknown_repository_names_are_warnings() {
    let f = Fixture::new();
    migrate_config(
        &f,
        "alpha = \"echo ran> m.txt\"\nnosuch = \"echo x\"\nskipme = \"echo ran> m.txt\"\nplain = \"echo x\"",
    );
    let all = expect(&f, &["migrate"], 0);
    for name in ["nosuch", "skipme", "plain"] {
        has(&all, &format!("Warning: [migrate] names '{name}', which is not a git repository in the target directory (or is listed in skip_dirs). ignoring..."));
    }
    has(&all, "Summary: 1 done, 0 failed, 2 skipped");
    assert_eq!(read(&f, "skipme", "m.txt"), None);
}

#[test]
fn missing_or_empty_table_exits_1_with_a_hint() {
    let f = Fixture::new();
    let all = expect(&f, &["migrate"], 1);
    has(
        &all,
        &format!("no [migrate] table in {}", f.config.display()),
    );
    has(&all, "[migrate]\norder-service = ");
    lacks(&all, "Target directory");
    migrate_config(&f, "");
    let all = expect(&f, &["migrate"], 1);
    has(&all, "no [migrate] table in");
}

#[test]
fn an_empty_command_exits_2_and_runs_nothing() {
    let f = Fixture::new();
    for entries in ["alpha = \"\"", "alpha = \"   \"\nbeta = \"echo x> m.txt\""] {
        migrate_config(&f, entries);
        let all = expect(&f, &["migrate"], 2);
        has(&all, "Invalid [migrate] entry for 'alpha'");
        assert_eq!(read(&f, "beta", "m.txt"), None);
    }
}

#[test]
fn a_duplicate_key_is_a_toml_error_exit_1() {
    let f = Fixture::new();
    migrate_config(&f, "alpha = \"echo a> m.txt\"\nalpha = \"echo b> m.txt\"");
    expect(&f, &["migrate"], 1);
    assert_eq!(read(&f, "alpha", "m.txt"), None);
}

#[test]
fn a_value_of_the_wrong_type_is_a_config_error() {
    let f = Fixture::new();
    migrate_config(&f, "alpha = 3");
    expect(&f, &["migrate"], 1);
}

#[cfg(unix)]
#[test]
fn a_failing_command_is_reported_and_later_repositories_still_run() {
    let f = Fixture::new();
    migrate_config(
        &f,
        "alpha = \"exit 7\"\nbeta = \"echo ran > m.txt\"\ngamma = \"echo ran > m.txt\"",
    );
    let all = expect(&f, &["migrate"], 3);
    has(&all, "Migration failed in alpha (exit 7)");
    has(&all, "Summary: 2 done, 1 failed, 0 skipped");
    assert!(read(&f, "beta", "m.txt").is_some());
    assert!(read(&f, "gamma", "m.txt").is_some());
}

#[test]
fn dry_run_prints_and_runs_nothing() {
    let f = Fixture::new();
    migrate_config(
        &f,
        "alpha = \"echo ran> m.txt\"\nbeta = \"echo ran> m.txt\"",
    );
    for flag in ["-n", "--dry-run"] {
        let all = expect(&f, &["migrate", flag], 0);
        has(&all, "Dry run: true");
        has(&all, "Would run: echo ran> m.txt");
        lacks(&all, "Running:");
        has(&all, "Summary: 2 done, 0 failed, 1 skipped");
        assert_eq!(read(&f, "alpha", "m.txt"), None);
    }
}

#[test]
fn branch_filter_runs_only_repositories_on_that_branch() {
    let f = Fixture::new();
    migrate_config(
        &f,
        "alpha = \"echo ran> m.txt\"\nbeta = \"echo ran> m.txt\"",
    );
    f.git_in("beta", &["checkout", "-q", "-b", "feat"]);
    let all = expect(&f, &["migrate", "-b", "main"], 0);
    has(&all, "Branch filter: main");
    has(&all, "on feat, not main. skipping...");
    has(&all, "Summary: 1 done, 0 failed, 2 skipped");
    assert!(read(&f, "alpha", "m.txt").is_some());
    assert_eq!(read(&f, "beta", "m.txt"), None);
    let all = expect(&f, &["migrate", "--branch=feat"], 0);
    has(&all, "on main, not feat. skipping...");
    assert!(read(&f, "beta", "m.txt").is_some());
}

#[test]
fn branch_filter_on_a_detached_head() {
    let f = Fixture::new();
    migrate_config(&f, "alpha = \"echo ran> m.txt\"");
    f.git_in("alpha", &["checkout", "-q", "--detach"]);
    let all = expect(&f, &["migrate", "-b", "main"], 0);
    has(&all, "on a detached HEAD, not main. skipping...");
}

#[test]
fn an_invalid_branch_filter_exits_2() {
    let f = Fixture::new();
    migrate_config(&f, "alpha = \"echo x\"");
    let all = expect(&f, &["migrate", "--branch=-x"], 2);
    has(&all, "not a valid branch name");
}

#[test]
fn takes_no_arguments_and_needs_valid_jobs() {
    let f = Fixture::new();
    migrate_config(&f, "alpha = \"echo x\"");
    expect(&f, &["migrate", "extra"], 2);
    for bad in ["0", "abc", ""] {
        expect(&f, &["migrate", "-j", bad], 2);
    }
}

#[cfg(unix)]
#[test]
fn parallel_jobs_give_the_same_output_and_outcome() {
    let f = Fixture::new();
    migrate_config(
        &f,
        "alpha = \"sleep 1 && echo ran > m.txt\"\nbeta = \"echo ran > m.txt\"\ngamma = \"exit 4\"",
    );
    let (code1, one, _) = run(&f, &["migrate"]);
    std::fs::remove_file(f.repo("alpha").join("m.txt")).unwrap();
    let (code2, many, _) = run(&f, &["-j", "2", "migrate"]);
    assert_eq!((code1, code2), (3, 3));
    common::assert_same_output(&one.replace("Jobs: 1", "Jobs: 2"), &many);
    has(&many, "Summary: 2 done, 1 failed, 0 skipped");
    assert!(read(&f, "alpha", "m.txt").is_some());
}

#[cfg(unix)]
#[test]
fn commands_never_read_input() {
    let f = Fixture::new();
    migrate_config(&f, r#"alpha = 'read -r line && echo "got:$line" > in.txt'"#);
    for jobs in ["1", "2"] {
        let out = f
            .jef(&["migrate", "-j", jobs])
            .write_stdin("hello\n")
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(3));
        has(&stdout_of(&out), "Migration failed in alpha (exit 1)");
        assert_eq!(read(&f, "alpha", "in.txt"), None);
    }
}

#[cfg(unix)]
#[test]
fn docker_exec_entries_reach_docker_with_their_arguments_and_no_input() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let bin = f.root.join("fakebin");
    std::fs::create_dir(&bin).unwrap();
    let docker = bin.join("docker");
    std::fs::write(
        &docker,
        "#!/bin/sh\nprintf '%s|' \"$@\" > \"$PWD/docker-args.txt\"\nif [ -t 0 ] || read -r line; then echo \"has input\" > \"$PWD/docker-stdin.txt\"; fi\n[ \"$2\" = down-app ] && exit 1\nexit 0\n",
    )
    .unwrap();
    std::fs::set_permissions(&docker, std::fs::Permissions::from_mode(0o755)).unwrap();
    migrate_config(
        &f,
        r#"alpha = 'docker exec alpha-app sh -c "php artisan migrate --force; php artisan db:seed"'
beta = "docker exec down-app true""#,
    );
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = f
        .jef(&["migrate"])
        .env("PATH", path)
        .write_stdin("hello\n")
        .output()
        .unwrap();
    let all = stdout_of(&out);
    assert_eq!(out.status.code(), Some(3), "{all}");
    assert_eq!(
        read(&f, "alpha", "docker-args.txt").as_deref(),
        Some("exec|alpha-app|sh|-c|php artisan migrate --force; php artisan db:seed|")
    );
    assert_eq!(read(&f, "alpha", "docker-stdin.txt"), None);
    has(&all, "Migration failed in beta (exit 1)");
    has(&all, "Summary: 1 done, 1 failed, 1 skipped");
}

#[test]
fn repo_filter_does_not_warn_about_left_out_repositories() {
    let f = Fixture::new();
    migrate_config(
        &f,
        "alpha = \"echo ran> migrated.txt\"\nbeta = \"echo ran> migrated.txt\"\nnosuch = \"echo x\"",
    );
    let all = expect(&f, &["migrate", "-m", "alpha"], 0);
    lacks(&all, "names 'beta'");
    has(&all, "names 'nosuch'");
    assert_eq!(read(&f, "alpha", "migrated.txt").as_deref(), Some("ran"));
    assert_eq!(read(&f, "beta", "migrated.txt"), None);
}
