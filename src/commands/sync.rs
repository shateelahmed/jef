//! `jef sync`: pull the default branch, then bring it into every other local branch (merge, or
//! rebase with `-r`) and push the branches that are on origin, in every repository.
//!
//! The plan reads local refs only; after the confirmation each repository is synced by its own
//! job (in parallel), which prints nothing and records one note per branch. The result tree is
//! printed at the end.

use crate::cli::SyncArgs;
use crate::context::Context;
use crate::error::{Error, Result};
use crate::git::Git;
use crate::parallel::{Counts, Outcome};
use crate::repos::Repo;
use crate::ui::color::{self, DIM, GREEN, RED, YELLOW};
use crate::ui::confirm::confirm;
use crate::ui::report;
use crate::ui::tree::{Group, Item, Node};

/// The read-only plan of one repository.
#[derive(Debug, Clone)]
enum Plan {
    /// No local default branch: skipped.
    NoDefault,
    /// The local branches other than the default one, alphabetical.
    Ready(Vec<String>),
}

/// The outcome of one branch, for the result tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    /// Synced (pulled, merged or rebased, pushed).
    Ok,
    /// Synced locally only (not on origin).
    Local,
    UpToDate,
    Fail,
    /// Not attempted after an earlier failure.
    NotAttempted,
    /// A line of git output under the failed branch.
    Detail,
    /// A warning line (could not return to the starting branch).
    Warn,
}

#[derive(Debug, Clone)]
struct Note {
    status: Status,
    branch: String,
    text: String,
}

/// What the job of one repository reports.
#[derive(Debug, Clone, Default)]
struct Notes(Vec<Note>);

impl Notes {
    fn add(&mut self, status: Status, branch: &str, text: impl Into<String>) {
        self.0.push(Note {
            status,
            branch: branch.to_string(),
            text: text.into(),
        });
    }

    /// A failure of `branch` with the relevant lines of git's output beneath it.
    fn failure(&mut self, branch: &str, text: impl Into<String>, detail: &[String]) {
        self.add(Status::Fail, branch, text);
        for line in detail {
            self.add(Status::Detail, "-", line.clone());
        }
    }

    fn not_attempted(&mut self, branches: &[String]) {
        for b in branches {
            self.add(Status::NotAttempted, b, "not attempted");
        }
    }
}

/// Run `jef sync`.
pub fn run(ctx: &Context, args: &SyncArgs) -> Result<()> {
    let default = ctx
        .config
        .default_branch
        .as_deref()
        .filter(|b| !b.is_empty())
        .ok_or_else(|| {
            Error::config(format!(
                "default_branch is not set in {}",
                ctx.config_path.display()
            ))
        })?;
    let workspace = ctx.workspace()?;
    let repos = &workspace.repos;
    let mode = if args.rebase { "rebase" } else { "merge" };
    report::banner("Target directory", workspace.target.display());
    report::banner("Default branch", default);
    report::banner("Mode", mode);
    report::banner("Repositories", ctx.selection_label());
    report::banner("Jobs", ctx.jobs);
    report::banner("Dry run", args.dry_run);

    let plans: Vec<Plan> = repos.iter().map(|r| plan_repo(r, default)).collect();
    let ready: Vec<usize> = plans
        .iter()
        .filter_map(|p| match p {
            Plan::Ready(b) => Some(b.len()),
            Plan::NoDefault => None,
        })
        .collect();
    let ready_repos = ready.len();
    let ready_branches: usize = ready.iter().sum();

    let title = if args.rebase {
        format!("rebase onto {default}, then force-push where on origin")
    } else {
        format!("merge {default} into each, then push where on origin")
    };

    if args.dry_run {
        println!("\nWould sync these branches ({title}):");
        print_plan("  ", repos, &plans, default);
        let counts: Counts = plans
            .iter()
            .map(|p| match p {
                Plan::NoDefault => Outcome::Skipped,
                Plan::Ready(_) => Outcome::Done,
            })
            .collect();
        return report::finish(&counts);
    }

    if ready_repos > 0 {
        println!("\nWill sync these branches ({title}):");
        print_plan("  ", repos, &plans, default);
        println!();
        let what = format!(
            "{} in {}",
            plural(ready_branches, "branch", "branches"),
            plural(ready_repos, "repository", "repositories")
        );
        let question = if args.rebase {
            format!("Sync {what} by rebasing onto {default} and force-pushing them (--force-with-lease)?")
        } else {
            format!("Sync {what} by merging {default}?")
        };
        confirm(&question, "sync", "synced", args.yes)?;
    }

    let items: Vec<(&Repo, &Plan)> = repos.iter().zip(&plans).collect();
    let results = ctx
        .parallel()
        .with_progress(true)
        .run(&items, |(repo, plan), _out| match plan {
            Plan::NoDefault => (Outcome::Skipped, Notes::default()),
            Plan::Ready(branches) => sync_repo(repo, default, branches, args.rebase),
        });

    let (mut synced, mut uptodate, mut failed, mut skipped) = (0, 0, 0, 0);
    for (_, notes) in &results {
        for n in &notes.0 {
            match n.status {
                Status::Ok | Status::Local if n.branch != default => synced += 1,
                Status::UpToDate if n.branch != default => uptodate += 1,
                Status::Fail => failed += 1,
                Status::NotAttempted => skipped += 1,
                _ => {}
            }
        }
    }
    // the plan ends with a blank line, which a question (or the plan without one) leaves in place
    if !(ready_repos > 0 && args.yes) {
        println!();
    }
    println!("Synced branches:");
    println!(
        "  Total: {synced} synced, {uptodate} up to date, {failed} failed, {skipped} not attempted in {}",
        plural(ready_repos, "repository", "repositories")
    );
    for ((repo, plan), (_, notes)) in repos.iter().zip(&plans).zip(&results) {
        println!();
        if let Plan::NoDefault = plan {
            println!("  {}", color::green(&repo.name));
            println!("    {}", color::yellow(format!("no {default}, skipped")));
            continue;
        }
        let lines = notes
            .0
            .iter()
            .filter(|n| !matches!(n.status, Status::Detail | Status::Warn))
            .count();
        println!("  {}", color::green(format!("{} ({lines})", repo.name)));
        for n in &notes.0 {
            let style = match n.status {
                Status::Ok => GREEN,
                Status::UpToDate | Status::Local | Status::Warn => YELLOW,
                Status::Fail => RED,
                Status::NotAttempted | Status::Detail => DIM,
            };
            match n.status {
                Status::Detail => println!("        {}", n.text),
                Status::Warn => println!("    {}", color::yellow(&n.text)),
                _ => println!(
                    "    - {} ({})",
                    color::cyan(&n.branch),
                    color::paint(style, &n.text)
                ),
            }
        }
    }

    let counts: Counts = results.iter().map(|(o, _)| *o).collect();
    report::finish(&counts)
}

/// Read-only: does the local default branch exist, and which other local branches are there.
fn plan_repo(repo: &Repo, default: &str) -> Plan {
    let git = Git::new(&repo.path);
    if !git.local_branch_exists(default) {
        return Plan::NoDefault;
    }
    let mut branches: Vec<String> = git
        .stdout(["for-each-ref", "--format=%(refname)", "refs/heads"])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.strip_prefix("refs/heads/"))
        .filter(|n| !n.is_empty() && *n != default)
        .map(str::to_string)
        .collect();
    branches.sort_by(|a, b| a.as_bytes().cmp(b.as_bytes()));
    Plan::Ready(branches)
}

/// "1 branch", "4 branches".
fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The plan tree: a Total line, then one block per repository after a blank line.
fn print_plan(indent: &str, repos: &[Repo], plans: &[Plan], default: &str) {
    let with_branches: Vec<usize> = plans
        .iter()
        .filter_map(|p| match p {
            Plan::Ready(b) if !b.is_empty() => Some(b.len()),
            _ => None,
        })
        .collect();
    println!(
        "{indent}Total: {} in {}",
        plural(with_branches.iter().sum(), "branch", "branches"),
        plural(with_branches.len(), "repository", "repositories")
    );
    for (repo, plan) in repos.iter().zip(plans) {
        println!();
        match plan {
            Plan::NoDefault => {
                println!("{indent}{}", color::green(&repo.name));
                println!(
                    "{indent}  {}",
                    color::yellow(format!("no {default}, skipped"))
                );
            }
            Plan::Ready(b) if b.is_empty() => {
                println!("{indent}{}", color::green(&repo.name));
                println!("{indent}  {}", color::yellow("no other branches"));
            }
            Plan::Ready(b) => {
                let node = Node {
                    name: repo.name.clone(),
                    count: Some(b.len()),
                    groups: vec![Group {
                        label: None,
                        items: b.iter().map(Item::new).collect(),
                    }],
                };
                print!("{}", node.render(indent));
            }
        }
    }
}

/// Up to 5 relevant lines of a failed step's output: its CONFLICT lines, or else its last lines.
fn detail_lines(output: &str) -> Vec<String> {
    let conflicts: Vec<String> = output
        .lines()
        .filter(|l| l.starts_with("CONFLICT"))
        .take(5)
        .map(str::to_string)
        .collect();
    if !conflicts.is_empty() {
        return conflicts;
    }
    let lines: Vec<&str> = output.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(5)..]
        .iter()
        .map(|l| l.to_string())
        .collect()
}

/// git in one repository, quietly: the step's success and its combined output.
struct Quiet<'a>(&'a Git);

impl Quiet<'_> {
    fn run(&self, args: &[&str]) -> (bool, String) {
        match self.0.output(args) {
            Ok(o) => (o.success, o.combined()),
            Err(e) => (false, format!("{e:#}")),
        }
    }

    fn rev(&self, rev: &str) -> String {
        self.0.stdout(["rev-parse", rev]).unwrap_or_default()
    }

    /// Abort whatever merge or rebase is in progress; which one, if any.
    fn abort_in_progress(&self) -> Option<&'static str> {
        let mut aborted = None;
        if self.0.rebase_in_progress() {
            let _ = self.0.ok(["rebase", "--abort"]);
            aborted = Some("rebase");
        }
        if self.0.merge_in_progress() {
            if !self.0.ok(["merge", "--abort"]) {
                let _ = self.0.ok(["reset", "--merge"]);
            }
            aborted = Some("merge");
        }
        aborted
    }
}

fn stop_text(aborted: Option<&str>) -> String {
    match aborted {
        Some(what) => format!("; {what} aborted, stopped"),
        None => "; stopped".to_string(),
    }
}

/// A failed branch: the note text and the relevant git output.
struct Failure {
    text: String,
    detail: Vec<String>,
}

/// Sync one branch: pull it from origin when it is there, bring the default branch in, push it.
fn sync_branch(
    q: &Quiet,
    default: &str,
    branch: &str,
    rebase: bool,
) -> std::result::Result<(Status, String), Failure> {
    let fail = |text: String, output: &str| Failure {
        text,
        detail: detail_lines(output),
    };
    let (ok, output) = q.run(&["checkout", "-q", branch, "--"]);
    if !ok {
        return Err(fail("could not check out; stopped".into(), &output));
    }
    let on_origin = q.0.remote_branch_exists(branch);
    let before = q.rev("HEAD");
    let mut pulled = false;
    if on_origin {
        let (ok, output) = if rebase {
            q.run(&["pull", "--rebase", "origin", branch])
        } else {
            q.run(&["pull", "--no-rebase", "--no-edit", "origin", branch])
        };
        if !ok {
            let aborted = q.abort_in_progress();
            let what = if aborted.is_some() {
                "conflict while pulling"
            } else {
                "could not pull"
            };
            return Err(fail(
                format!("{what} origin/{branch}{}", stop_text(aborted)),
                &output,
            ));
        }
        pulled = q.rev("HEAD") != before;
    }

    let mut count = 0;
    if !q.0.ok(["merge-base", "--is-ancestor", default, "HEAD"]) {
        count =
            q.0.stdout(["rev-list", "--count", &format!("HEAD..{default}")])
                .and_then(|c| c.trim().parse::<usize>().ok())
                .unwrap_or(0);
        let (ok, output) = if rebase {
            q.run(&["rebase", default])
        } else {
            q.run(&["merge", "--no-edit", default])
        };
        if !ok {
            let aborted = q.abort_in_progress();
            let what = if rebase {
                format!("conflict while rebasing onto {default}")
            } else {
                format!("conflict while merging {default}")
            };
            return Err(fail(format!("{what}{}", stop_text(aborted)), &output));
        }
    }

    let mut pushed = false;
    if on_origin && q.rev("HEAD") != q.rev(&format!("refs/remotes/origin/{branch}")) {
        let (ok, output) = if rebase {
            q.run(&["push", "--force-with-lease", "origin", branch])
        } else {
            q.run(&["push", "origin", branch])
        };
        if !ok {
            return Err(fail("could not push to origin; stopped".into(), &output));
        }
        pushed = true;
    }

    let mut text = if count > 0 {
        if rebase {
            format!(
                "rebased onto {default} ({})",
                plural(count, "new commit", "new commits")
            )
        } else {
            format!(
                "merged {} from {default}",
                plural(count, "commit", "commits")
            )
        }
    } else if pulled {
        "pulled".to_string()
    } else {
        String::new()
    };
    if !on_origin {
        return Ok(if text.is_empty() {
            (Status::UpToDate, "local only, up to date".into())
        } else {
            (Status::Local, format!("local only, {text}"))
        });
    }
    if text.is_empty() && !pushed {
        return Ok((Status::UpToDate, "up to date".into()));
    }
    if pushed {
        text = if text.is_empty() {
            "pushed".into()
        } else {
            format!("{text}, pushed")
        };
    }
    Ok((Status::Ok, text))
}

/// The whole sync of one repository; stops at the first failure and returns to the starting
/// branch. Done when something changed, Failed on a failure, else Skipped.
fn sync_repo(repo: &Repo, default: &str, branches: &[String], rebase: bool) -> (Outcome, Notes) {
    let git = Git::new(&repo.path);
    let q = Quiet(&git);
    let mut notes = Notes::default();

    // untracked files do not block a sync
    let dirty = git
        .stdout(["status", "--porcelain", "--untracked-files=no"])
        .unwrap_or_default();
    if !dirty.trim().is_empty() {
        notes.failure(
            default,
            "uncommitted changes; nothing was changed, stopped",
            &[],
        );
        notes.not_attempted(branches);
        return (Outcome::Failed, notes);
    }

    let original = git.current_branch();
    let original_sha = q.rev("HEAD");

    let (ok, output) = q.run(&["fetch", "--prune", "origin"]);
    if !ok {
        notes.failure(
            default,
            "could not fetch origin; stopped",
            &detail_lines(&output),
        );
        notes.not_attempted(branches);
        return (Outcome::Failed, notes);
    }

    let mut failed = false;
    let mut changed = false;
    let (ok, output) = q.run(&["checkout", "-q", default, "--"]);
    if !ok {
        notes.failure(
            default,
            "could not check out; stopped",
            &detail_lines(&output),
        );
        notes.not_attempted(branches);
        failed = true;
    } else {
        let before = q.rev("HEAD");
        if git.remote_branch_exists(default) {
            let (ok, output) = q.run(&["pull", "--ff-only", "origin", default]);
            if !ok {
                notes.failure(
                    default,
                    format!("diverged from origin/{default}; stopped"),
                    &detail_lines(&output),
                );
                notes.not_attempted(branches);
                failed = true;
            }
        }
        if !failed {
            if q.rev("HEAD") != before {
                changed = true;
                notes.add(Status::Ok, default, "pulled");
            } else {
                notes.add(Status::UpToDate, default, "up to date");
            }
            for (i, branch) in branches.iter().enumerate() {
                match sync_branch(&q, default, branch, rebase) {
                    Ok((status, text)) => {
                        changed |= matches!(status, Status::Ok | Status::Local);
                        notes.add(status, branch, text);
                    }
                    Err(f) => {
                        notes.failure(branch, f.text, &f.detail);
                        notes.not_attempted(&branches[i + 1..]);
                        failed = true;
                        break;
                    }
                }
            }
        }
    }

    // back to where the run started, whatever happened
    match &original {
        Some(b) => {
            if !q.run(&["checkout", "-q", b, "--"]).0 {
                notes.add(Status::Warn, "-", format!("could not return to {b}"));
            }
        }
        None => {
            if !q.run(&["checkout", "-q", "--detach", &original_sha]).0 {
                notes.add(Status::Warn, "-", "could not return to the detached HEAD");
            }
        }
    }

    let outcome = if failed {
        Outcome::Failed
    } else if changed {
        Outcome::Done
    } else {
        Outcome::Skipped
    };
    (outcome, notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detail_prefers_conflict_lines() {
        let out = "Auto-merging c.txt\nCONFLICT (add/add): Merge conflict in c.txt\nAutomatic merge failed\n";
        assert_eq!(
            detail_lines(out),
            ["CONFLICT (add/add): Merge conflict in c.txt"]
        );
    }

    #[test]
    fn detail_falls_back_to_the_last_lines() {
        let out = "1\n\n2\n3\n  \n4\n5\n6\n";
        assert_eq!(detail_lines(out), ["2", "3", "4", "5", "6"]);
        assert!(detail_lines("").is_empty());
    }

    #[test]
    fn stop_texts() {
        assert_eq!(stop_text(Some("merge")), "; merge aborted, stopped");
        assert_eq!(stop_text(None), "; stopped");
        assert_eq!(plural(1, "branch", "branches"), "1 branch");
        assert_eq!(plural(0, "branch", "branches"), "0 branches");
    }
}
