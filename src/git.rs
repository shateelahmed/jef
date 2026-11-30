//! A thin wrapper over the git CLI. git always runs as `git -C <repo> <args>` with an argument
//! vector, never through a shell; results come back typed.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::Context as _;

use crate::error::{Error, Result};
use crate::out::Out;

/// The captured result of a git command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitOutput {
    /// Whether git exited 0.
    pub success: bool,
    /// git's exit code (`None` when killed by a signal).
    pub code: Option<i32>,
    /// Everything git printed on stdout (lossy UTF-8).
    pub stdout: String,
    /// Everything git printed on stderr (lossy UTF-8).
    pub stderr: String,
}

/// git in one repository.
#[derive(Debug, Clone)]
pub struct Git {
    dir: PathBuf,
}

impl Git {
    /// git for the repository at `dir`.
    pub fn new(dir: impl AsRef<Path>) -> Self {
        Git {
            dir: dir.as_ref().to_path_buf(),
        }
    }

    /// The repository directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// `git -C <dir> <args>`, not yet started (for callers that need extra env or stdio).
    pub fn command<I, S>(&self, args: I) -> Command
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let mut cmd = Command::new("git");
        cmd.arg("-C").arg(&self.dir).args(args);
        cmd
    }

    /// Run git with stdin closed and capture its output.
    pub fn output<I, S>(&self, args: I) -> Result<GitOutput>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let out = self
            .command(args)
            .stdin(Stdio::null())
            .output()
            .context("failed to run git")?;
        Ok(GitOutput {
            success: out.status.success(),
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }

    /// git's stdout with trailing newlines removed, or `None` when git failed.
    pub fn stdout<I, S>(&self, args: I) -> Option<String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let out = self.output(args).ok().filter(|o| o.success)?;
        Some(out.stdout.trim_end_matches(['\n', '\r']).to_string())
    }

    /// Run git with stdin closed; whether it exited 0, and its stdout and stderr as one text in
    /// the order git wrote them.
    pub fn output_combined<I, S>(&self, args: I) -> Result<(bool, String)>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        let (status, text) = crate::out::capture(self.command(args).stdin(Stdio::null()))
            .context("failed to run git")?;
        Ok((status.success(), text))
    }

    /// True when git exits 0. All output is discarded.
    pub fn ok<I, S>(&self, args: I) -> bool
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.command(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }

    /// Run git with its output going to `out`: inherited stdio when `out` streams, else
    /// captured into the buffer with stdout and stderr in the order git wrote them. Returns
    /// whether git exited 0.
    pub fn run<I, S>(&self, args: I, out: &mut Out) -> Result<bool>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        if out.is_streaming() {
            let status = crate::ui::progress::suspend(|| self.command(args).status())
                .context("failed to run git")?;
            return Ok(status.success());
        }
        let (status, text) = crate::out::capture(self.command(args).stdin(Stdio::null()))
            .context("failed to run git")?;
        out.print(text);
        Ok(status.success())
    }

    /// True when the full ref (e.g. `refs/heads/main`) exists.
    pub fn ref_exists(&self, full_ref: &str) -> bool {
        self.ok(["show-ref", "--verify", "--quiet", full_ref])
    }

    /// True when the local branch exists (exactly `refs/heads/<branch>`).
    pub fn local_branch_exists(&self, branch: &str) -> bool {
        self.ref_exists(&format!("refs/heads/{branch}"))
    }

    /// True when `origin/<branch>` exists locally (as last fetched).
    pub fn remote_branch_exists(&self, branch: &str) -> bool {
        self.ref_exists(&format!("refs/remotes/origin/{branch}"))
    }

    /// The checked out branch, or `None` on a detached HEAD.
    pub fn current_branch(&self) -> Option<String> {
        self.stdout(["symbolic-ref", "-q", "--short", "HEAD"])
            .filter(|b| !b.is_empty())
    }

    /// The abbreviated commit of HEAD.
    pub fn head_short(&self) -> Option<String> {
        self.stdout(["rev-parse", "--short", "HEAD"])
    }

    /// The branch for display: its name, or `(detached <sha>)`.
    pub fn branch_label(&self) -> String {
        self.current_branch().unwrap_or_else(|| {
            format!(
                "(detached {})",
                self.head_short().unwrap_or_else(|| "?".into())
            )
        })
    }

    /// Commits only in `left` and only in `right` (`rev-list --left-right --count`).
    pub fn ahead_behind(&self, left: &str, right: &str) -> Option<(usize, usize)> {
        let text = self.stdout([
            "rev-list",
            "--left-right",
            "--count",
            &format!("{left}...{right}"),
        ])?;
        let mut parts = text.split_whitespace().map(str::parse::<usize>);
        match (parts.next(), parts.next()) {
            (Some(Ok(ahead)), Some(Ok(behind))) => Some((ahead, behind)),
            _ => None,
        }
    }

    /// True when a merge is in progress (MERGE_HEAD exists).
    pub fn merge_in_progress(&self) -> bool {
        self.ok(["rev-parse", "-q", "--verify", "MERGE_HEAD"])
    }

    /// True when a rebase is in progress (rebase-merge or rebase-apply exists).
    pub fn rebase_in_progress(&self) -> bool {
        ["rebase-merge", "rebase-apply"].iter().any(|name| {
            self.stdout(["rev-parse", "--git-path", name])
                .is_some_and(|p| self.dir.join(p).is_dir())
        })
    }

    /// The number of stash entries.
    pub fn stash_count(&self) -> usize {
        self.stdout(["stash", "list"])
            .map_or(0, |s| s.lines().filter(|l| !l.is_empty()).count())
    }
}

/// Reject a branch name that is empty or starts with `-` (exit 2): git would read it as an option.
pub fn check_branch_name(name: &str) -> Result<()> {
    if name.is_empty() || name.starts_with('-') {
        return Err(Error::usage(format!("'{name}' is not a valid branch name")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_names() {
        assert!(check_branch_name("feature/x").is_ok());
        assert_eq!(check_branch_name("-x").unwrap_err().exit_code(), 2);
        assert!(check_branch_name("").is_err());
    }
}
