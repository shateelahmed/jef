//! `jef config path|show|edit|init`.

mod common;

use std::fs;

use common::{stdout_of, Fixture};
use jef::config::{Config, TEMPLATE};
use predicates::prelude::*;

#[test]
fn path_prints_jef_config() {
    let f = Fixture::new();
    f.jef(&["config", "path"])
        .assert()
        .success()
        .stdout(format!("{}\n", f.config.display()));
}

#[test]
fn path_uses_xdg_config_home() {
    let f = Fixture::new();
    let xdg = f.root.join("xdg");
    let expected = xdg.join("jef").join("config.toml");
    f.jef(&["config", "path"])
        .env_remove("JEF_CONFIG")
        .env("XDG_CONFIG_HOME", &xdg)
        .assert()
        .success()
        .stdout(format!("{}\n", expected.display()));
}

#[cfg(not(windows))]
#[test]
fn path_defaults_to_dot_config() {
    let f = Fixture::new();
    let expected = f.home.join(".config").join("jef").join("config.toml");
    f.jef(&["config", "path"])
        .env_remove("JEF_CONFIG")
        .assert()
        .success()
        .stdout(format!("{}\n", expected.display()));
}

#[test]
fn path_works_with_an_invalid_config() {
    let f = Fixture::new();
    f.write_config("bogus = 1\n");
    f.jef(&["config", "path"]).assert().success();
}

#[test]
fn init_writes_the_template() {
    let f = Fixture::empty();
    let path = f.root.join("sub").join("config.toml");
    f.jef(&["config", "init"])
        .env("JEF_CONFIG", &path)
        .assert()
        .success()
        .stdout(predicate::str::contains("Wrote"));
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(text, TEMPLATE);
    assert_eq!(Config::parse(&text, &path).unwrap(), Config::default());
}

#[test]
fn init_refuses_to_overwrite_without_force() {
    let f = Fixture::new();
    let before = fs::read_to_string(&f.config).unwrap();
    f.jef(&["config", "init"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("already exists"))
        .stderr(predicate::str::contains("--force"));
    assert_eq!(fs::read_to_string(&f.config).unwrap(), before);
    f.jef(&["config", "init", "--force"]).assert().success();
    assert_eq!(fs::read_to_string(&f.config).unwrap(), TEMPLATE);
}

#[test]
fn init_imports_the_old_env_file() {
    let f = Fixture::empty();
    let jef_dir = f.home.join(".jef");
    fs::create_dir_all(&jef_dir).unwrap();
    fs::write(
        jef_dir.join(".env"),
        "# old settings\nTARGET_DIR=~/code\nDEFAULT_BRANCH=\"main\"\nPROTECTED_BRANCHES=dev, qa,release/*\nSKIP_DIRS='archived'\n\
         MIGRATE_CMDS=\"order-service:docker exec app sh -c 'a; b'; user-service: npm run migrate\"\nHTTPS_PROXY=x\n",
    )
    .unwrap();
    let out = f
        .jef(&["config", "init"])
        .assert()
        .success()
        .get_output()
        .clone();
    assert!(stdout_of(&out).contains("Imported"), "{}", stdout_of(&out));
    let config = Config::parse(&fs::read_to_string(&f.config).unwrap(), &f.config).unwrap();
    let home = f.home.to_string_lossy();
    assert_eq!(config.target_dir, Some(format!("{home}/code")));
    assert_eq!(config.default_branch.as_deref(), Some("main"));
    assert_eq!(config.protected_branches, ["dev", "qa", "release/*"]);
    assert_eq!(config.skip_dirs, ["archived"]);
    assert_eq!(config.migrate.len(), 2);
    assert_eq!(
        config.migrate["order-service"],
        "docker exec app sh -c 'a; b'"
    );
    assert_eq!(config.migrate["user-service"], "npm run migrate");
}

#[test]
fn init_rejects_a_space_separated_env_list() {
    let f = Fixture::empty();
    fs::create_dir_all(f.home.join(".jef")).unwrap();
    fs::write(f.home.join(".jef").join(".env"), "SKIP_DIRS=a b\n").unwrap();
    f.jef(&["config", "init"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(
            "Invalid SKIP_DIRS: 'a b' contains spaces",
        ));
    assert!(!f.config.exists());
}

#[test]
fn show_prints_the_effective_config() {
    let f = Fixture::new();
    let other = f.root.join("other");
    let out = f
        .jef(&["config", "show", "-d", other.to_str().unwrap()])
        .assert()
        .success()
        .get_output()
        .clone();
    let stdout = stdout_of(&out);
    let shown = Config::parse(&stdout, &f.config).unwrap();
    assert_eq!(shown.target_dir, Some(other.to_string_lossy().into_owned()));
    assert_eq!(shown.skip_dirs, ["skipme"]);
    assert!(
        stdout.starts_with(&format!("# {}\n", f.config.display())),
        "{stdout}"
    );
}

#[test]
fn show_with_an_invalid_config_exits_1() {
    let f = Fixture::new();
    f.write_config("[migrate]\nx = 1\n");
    f.jef(&["config", "show"]).assert().code(1);
}

#[cfg(unix)]
#[test]
fn edit_creates_the_file_and_runs_the_editor() {
    let f = Fixture::empty();
    let log = f.root.join("editor.log");
    let editor = format!("sh -c 'echo \"$0\" > {}'", log.display());
    f.jef(&["config", "edit"])
        .env("EDITOR", editor)
        .assert()
        .success();
    assert_eq!(fs::read_to_string(&f.config).unwrap(), TEMPLATE);
    assert_eq!(
        fs::read_to_string(&log).unwrap().trim(),
        f.config.to_string_lossy()
    );
}
