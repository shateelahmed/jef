//! Shared test fixture: a temporary workspace of git repositories, each cloned from its own
//! bare origin with one commit on `main`, plus a jef config file and an isolated HOME.
//!
//! Layout under the temp dir:
//!   ws/alpha ws/beta ws/gamma   clones of origins/<name>.git
//!   ws/skipme                   a clone listed in skip_dirs
//!   ws/plain                    a directory that is not a repository
//!   home/                       HOME for git and jef (with a .gitconfig)
//!   config.toml                 JEF_CONFIG

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command as StdCommand;

use assert_cmd::Command;
use tempfile::TempDir;

/// The standard repositories (`skipme` is created too, and skipped by the config).
pub const REPOS: [&str; 3] = ["alpha", "beta", "gamma"];

pub struct Fixture {
    _tmp: TempDir,
    pub root: PathBuf,
    pub ws: PathBuf,
    pub origins: PathBuf,
    pub home: PathBuf,
    pub config: PathBuf,
}

impl Fixture {
    /// The standard workspace with the default config (target_dir = ws, skip_dirs = ["skipme"],
    /// default_branch = "main").
    pub fn new() -> Self {
        let f = Fixture::empty();
        for name in REPOS.iter().chain(&["skipme"]) {
            f.make_repo(name);
        }
        fs::create_dir(f.ws.join("plain")).unwrap();
        fs::write(f.ws.join("plain").join("file.txt"), "not a repo\n").unwrap();
        fs::write(f.ws.join("loose-file.txt"), "not a directory\n").unwrap();
        f.write_default_config();
        f
    }

    /// An empty workspace and home, no config file.
    pub fn empty() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        // canonical, so paths printed by jef match on macOS (/var -> /private/var); not on
        // Windows, where canonicalize adds a \\?\ prefix
        let root = if cfg!(windows) {
            tmp.path().to_path_buf()
        } else {
            tmp.path().canonicalize().unwrap()
        };
        let f = Fixture {
            ws: root.join("ws"),
            origins: root.join("origins"),
            home: root.join("home"),
            config: root.join("config.toml"),
            root,
            _tmp: tmp,
        };
        for dir in [&f.ws, &f.origins, &f.home] {
            fs::create_dir_all(dir).unwrap();
        }
        fs::write(
            f.home.join(".gitconfig"),
            "[user]\n\tname = Jef Test\n\temail = jef-test@example.invalid\n[init]\n\tdefaultBranch = main\n[pull]\n\trebase = false\n[protocol \"file\"]\n\tallow = always\n[core]\n\tautocrlf = false\n",
        )
        .unwrap();
        f
    }

    /// The default config for this workspace.
    pub fn write_default_config(&self) {
        self.write_config(&format!(
            "target_dir = {}\nskip_dirs = [\"skipme\"]\ndefault_branch = \"main\"\n",
            toml_string(&self.ws)
        ));
    }

    /// Replace the config file.
    pub fn write_config(&self, text: &str) {
        fs::write(&self.config, text).unwrap();
    }

    /// The path of repository `name` in the workspace.
    pub fn repo(&self, name: &str) -> PathBuf {
        self.ws.join(name)
    }

    /// The path of repository `name`'s bare origin.
    pub fn origin(&self, name: &str) -> PathBuf {
        self.origins.join(format!("{name}.git"))
    }

    /// Create origins/<name>.git and clone it to ws/<name> with one commit on main, pushed.
    pub fn make_repo(&self, name: &str) {
        let origin = self.origin(name);
        self.git(
            &self.origins,
            &["init", "--bare", "-q", "-b", "main", path_str(&origin)],
        );
        self.git(&self.ws, &["clone", "-q", path_str(&origin), name]);
        let repo = self.repo(name);
        fs::write(repo.join("README.md"), format!("{name}\n")).unwrap();
        self.git(&repo, &["checkout", "-q", "-B", "main"]);
        self.git(&repo, &["add", "README.md"]);
        self.git(&repo, &["commit", "-q", "-m", "initial"]);
        self.git(&repo, &["push", "-q", "-u", "origin", "main"]);
    }

    /// A git command for tests, in `dir`, with the isolated environment.
    pub fn git_command(&self, dir: &Path, args: &[&str]) -> StdCommand {
        let mut cmd = StdCommand::new("git");
        cmd.current_dir(dir).args(args);
        self.isolate(&mut cmd);
        cmd
    }

    /// Run git in `dir`; panics on failure; returns trimmed stdout.
    pub fn git(&self, dir: &Path, args: &[&str]) -> String {
        let out = self.git_command(dir, args).output().unwrap();
        assert!(
            out.status.success(),
            "git {args:?} in {} failed: {}",
            dir.display(),
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    /// Run git in repository `repo`.
    pub fn git_in(&self, repo: &str, args: &[&str]) -> String {
        self.git(&self.repo(repo), args)
    }

    /// Create a local branch at HEAD without checking it out.
    pub fn add_local_branch(&self, repo: &str, branch: &str) {
        self.git_in(repo, &["branch", branch]);
    }

    /// Create `branch` on origin only (the clone sees origin/<branch> but has no local branch).
    pub fn remote_only_branch(&self, repo: &str, branch: &str) {
        self.git_in(repo, &["branch", branch]);
        self.git_in(repo, &["push", "-q", "origin", branch]);
        self.git_in(repo, &["branch", "-q", "-D", branch]);
    }

    /// Add a commit touching `file` on `branch` (created from HEAD if missing) and return to
    /// the branch that was checked out before.
    pub fn commit_on(&self, repo: &str, branch: &str, file: &str) {
        let previous = self.current_branch(repo);
        self.checkout_or_create(repo, branch);
        fs::write(self.repo(repo).join(file), format!("{file} on {branch}\n")).unwrap();
        self.git_in(repo, &["add", file]);
        self.git_in(
            repo,
            &["commit", "-q", "-m", &format!("{file} on {branch}")],
        );
        self.checkout(repo, &previous);
    }

    /// Add a commit to origin's `branch` that the clone has not fetched (via a scratch clone).
    pub fn remote_commit(&self, repo: &str, branch: &str, file: &str) {
        let scratch = self.root.join(format!("scratch-{repo}"));
        let _ = fs::remove_dir_all(&scratch);
        self.git(
            &self.root,
            &[
                "clone",
                "-q",
                path_str(&self.origin(repo)),
                path_str(&scratch),
            ],
        );
        self.git(&scratch, &["checkout", "-q", branch]);
        fs::write(scratch.join(file), format!("{file} on origin/{branch}\n")).unwrap();
        self.git(&scratch, &["add", file]);
        self.git(
            &scratch,
            &["commit", "-q", "-m", &format!("{file} on origin/{branch}")],
        );
        self.git(&scratch, &["push", "-q", "origin", branch]);
        fs::remove_dir_all(&scratch).unwrap();
    }

    /// Check out an existing branch.
    pub fn checkout(&self, repo: &str, branch: &str) {
        self.git_in(repo, &["checkout", "-q", branch]);
    }

    fn checkout_or_create(&self, repo: &str, branch: &str) {
        let exists = self
            .git_command(
                &self.repo(repo),
                &[
                    "show-ref",
                    "--verify",
                    "--quiet",
                    &format!("refs/heads/{branch}"),
                ],
            )
            .status()
            .unwrap()
            .success();
        if exists {
            self.checkout(repo, branch);
        } else {
            self.git_in(repo, &["checkout", "-q", "-b", branch]);
        }
    }

    /// The checked out branch of `repo`.
    pub fn current_branch(&self, repo: &str) -> String {
        self.git_in(repo, &["branch", "--show-current"])
    }

    /// The jef binary with the fixture's config, NO_COLOR=1, isolated HOME and git identity.
    pub fn jef(&self, args: &[&str]) -> Command {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_jef"));
        cmd.args(args).current_dir(&self.root);
        self.isolate_assert(&mut cmd);
        cmd.env("JEF_CONFIG", &self.config).env("NO_COLOR", "1");
        cmd
    }

    fn isolate(&self, cmd: &mut StdCommand) {
        for (k, v) in self.env() {
            cmd.env(k, v);
        }
        for k in REMOVED_ENV {
            cmd.env_remove(k);
        }
    }

    fn isolate_assert(&self, cmd: &mut Command) {
        for (k, v) in self.env() {
            cmd.env(k, v);
        }
        for k in REMOVED_ENV {
            cmd.env_remove(k);
        }
    }

    fn env(&self) -> Vec<(&'static str, String)> {
        let home = self.home.to_string_lossy().into_owned();
        vec![
            ("HOME", home.clone()),
            ("USERPROFILE", home),
            ("GIT_CONFIG_NOSYSTEM", "1".into()),
            ("GIT_AUTHOR_NAME", "Jef Test".into()),
            ("GIT_AUTHOR_EMAIL", "jef-test@example.invalid".into()),
            ("GIT_COMMITTER_NAME", "Jef Test".into()),
            ("GIT_COMMITTER_EMAIL", "jef-test@example.invalid".into()),
            ("GIT_TERMINAL_PROMPT", "0".into()),
            ("TERM", "dumb".into()),
        ]
    }
}

/// Variables that must not leak in from the developer's environment.
const REMOVED_ENV: [&str; 8] = [
    "JEF_TARGET_DIR",
    "XDG_CONFIG_HOME",
    "VISUAL",
    "EDITOR",
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_CONFIG_GLOBAL",
    "GIT_INDEX_FILE",
];

/// A path as a TOML basic string (backslashes escaped for Windows).
pub fn toml_string(path: &Path) -> String {
    format!("\"{}\"", path.to_string_lossy().replace('\\', "\\\\"))
}

fn path_str(path: &Path) -> &str {
    path.to_str().expect("test paths are UTF-8")
}

/// stdout of an assert_cmd output as a string.
pub fn stdout_of(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// stderr of an assert_cmd output as a string.
pub fn stderr_of(output: &std::process::Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}
