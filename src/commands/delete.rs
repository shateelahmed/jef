//! `jef delete`: delete a branch locally (and with `-r` on origin) in every repository, after a
//! read-only plan and a confirmation.
//!
//! The plan phase is the only place that queries the repositories (each origin once); the dry
//! run and the deletion reuse its result, so they cannot disagree.

use crate::cli::DeleteArgs;
use crate::context::Context;
use crate::error::{Error, Result};
use crate::git::{check_branch_name, Git};
use crate::out::Out;
use crate::parallel::Outcome;
use crate::repos::Repo;
use crate::ui::color;
use crate::ui::confirm::confirm;
use crate::ui::report;

/// The read-only prediction of what deleting the branch does in one repository.
#[derive(Debug, Clone, Default)]
struct Plan {
    /// The local branch will be deleted.
    local: bool,
    /// The branch is checked out: switch to the default branch first.
    switch: bool,
    /// The remote branch will be deleted.
    remote: bool,
    /// The branch exists locally or (with `-r`) on origin.
    exists: bool,
    /// The repository will fail.
    failed: bool,
    /// The branch is checked out but `default_branch` is not configured.
    needs_default: bool,
    /// Why the local deletion is refused (printed in the run).
    local_note: Option<String>,
    /// Why the remote deletion is refused (printed in the run).
    remote_note: Option<String>,
    /// Short wording of the refusals for the plan.
    local_reason: Option<&'static str>,
    remote_reason: Option<&'static str>,
}

impl Plan {
    /// Something to delete or a message to show.
    fn is_relevant(&self) -> bool {
        self.exists || self.local_note.is_some() || self.remote_note.is_some()
    }

    /// The plan line ("  alpha: local and remote (origin)"); `None` when not relevant.
    /// Also says whether something will be deleted.
    fn line(&self, name: &str) -> Option<(String, bool)> {
        if !self.is_relevant() {
            return None;
        }
        let what = match (self.local, self.remote) {
            (true, true) => "local and remote (origin)",
            (true, false) => "local",
            (false, true) => "remote (origin)",
            (false, false) => "",
        };
        let note = self.local_reason.or(self.remote_reason);
        let (text, deletable) = if !what.is_empty() {
            match note {
                Some(note) => (
                    color::yellow(format!("{what}; remote skipped: {note}")),
                    true,
                ),
                None => (color::green(what), true),
            }
        } else if self.failed {
            (
                color::red(format!("will fail: {}", note.unwrap_or(""))),
                false,
            )
        } else {
            (
                color::yellow(format!("skipped: {}", note.unwrap_or(""))),
                false,
            )
        };
        Some((format!("  {name}: {text}"), deletable))
    }
}

/// Run `jef delete`.
pub fn run(ctx: &Context, args: &DeleteArgs) -> Result<()> {
    let workspace = ctx.workspace()?;
    let branch = args.branch.as_str();
    check_branch_name(branch)?;

    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Branch to delete", branch);
    report::banner("Delete remote branch", args.remote);
    report::banner("Dry run", args.dry_run);

    let default = ctx.config.default_branch.as_deref();
    let plans = ctx.parallel().run(&workspace.repos, |repo, _out| {
        plan_repo(repo, branch, default, args.remote)
    });
    if plans.iter().any(|p| p.needs_default) {
        return Err(Error::config(format!(
            "default_branch is not set in {}",
            ctx.config_path.display()
        )));
    }

    let lines: Vec<(String, bool)> = workspace
        .repos
        .iter()
        .zip(&plans)
        .filter_map(|(repo, plan)| plan.line(&repo.name))
        .collect();
    let deletable = lines.iter().filter(|(_, d)| *d).count();

    // A dry run never asks; with nothing deletable the run below only prints messages.
    if !args.dry_run && deletable > 0 {
        println!();
        if args.remote {
            println!("Will delete branch '{branch}':");
        } else {
            println!(
                "Will delete branch '{branch}' (local only; add -r to also delete on origin):"
            );
        }
        for (line, _) in &lines {
            println!("{line}");
        }
        println!();
        let noun = if deletable == 1 {
            "repository"
        } else {
            "repositories"
        };
        confirm(
            &format!("Delete branch '{branch}' in {deletable} {noun}?"),
            "delete",
            "deleted",
            args.yes,
        )?;
    }

    let items: Vec<(&Repo, &Plan)> = workspace.repos.iter().zip(&plans).collect();
    let outcomes = ctx.parallel().run(&items, |(repo, plan), out| {
        delete_in_repo(repo, plan, args, default.unwrap_or(""), out)
    });
    if !plans.iter().any(|p| p.exists) {
        println!("Branch not found in any repository");
    }
    report::finish(&outcomes.into_iter().collect())
}

fn plan_repo(repo: &Repo, branch: &str, default: Option<&str>, remote: bool) -> Plan {
    let git = Git::new(&repo.path);
    let mut plan = Plan::default();
    let mut local_blocked = false;

    if git.local_branch_exists(branch) {
        plan.exists = true;
        plan.local = true;
        if git.current_branch().as_deref() == Some(branch) {
            match default {
                None => {
                    plan.needs_default = true;
                    plan.local = false;
                    local_blocked = true;
                }
                Some(d) if d != branch && git.local_branch_exists(d) => plan.switch = true,
                Some(_) => {
                    plan.local = false;
                    local_blocked = true;
                    plan.failed = true;
                    plan.local_note = Some(format!(
                        "Could not checkout to default branch in {}. skipping...",
                        repo.path.display()
                    ));
                    plan.local_reason = Some("cannot leave the branch");
                }
            }
        }
    }

    if remote && !local_blocked {
        let code = git
            .output(["ls-remote", "--exit-code", "--heads", "origin", branch])
            .ok()
            .and_then(|o| o.code);
        match code {
            Some(0) => {
                plan.exists = true;
                if remote_default_branch(&git).as_deref() == Some(branch) {
                    plan.remote_note = Some(format!(
                        "{branch} is the default branch in {}. It cannot be deleted.",
                        repo.path.display()
                    ));
                    plan.remote_reason = Some("is the remote default branch");
                } else {
                    plan.remote = true;
                }
            }
            Some(2) => {} // origin does not have it
            _ => {
                plan.remote_note =
                    Some(format!("Could not query origin in {}", repo.path.display()));
                plan.remote_reason = Some("could not query origin");
                plan.failed = true;
            }
        }
    }
    plan
}

/// origin's default branch: the local origin/HEAD ref (no network), else asked from the remote.
fn remote_default_branch(git: &Git) -> Option<String> {
    let local = git
        .stdout([
            "symbolic-ref",
            "--quiet",
            "--short",
            "refs/remotes/origin/HEAD",
        ])
        .map(|r| r.strip_prefix("origin/").unwrap_or(&r).to_string())
        .filter(|r| !r.is_empty());
    local.or_else(|| {
        git.stdout(["remote", "show", "origin"])?
            .lines()
            .find_map(|l| l.trim().strip_prefix("HEAD branch: ").map(str::to_string))
    })
}

fn delete_in_repo(
    repo: &Repo,
    plan: &Plan,
    args: &DeleteArgs,
    default: &str,
    out: &mut Out,
) -> Outcome {
    if !plan.is_relevant() {
        return Outcome::Skipped; // branch absent: nothing to do and nothing to say
    }
    report::repo_header(out, &repo.name);
    let git = Git::new(&repo.path);
    let branch = args.branch.as_str();
    let mut deleted: Vec<&str> = Vec::new();
    let mut local_failed = false;
    let mut failed = plan.failed;

    if let Some(note) = &plan.local_note {
        out.line(note);
        local_failed = true;
    } else if plan.local {
        if args.dry_run {
            if plan.switch {
                out.line(format!("Would switch to {default}"));
            }
            out.line(format!("Would delete local branch {branch}"));
            deleted.push("local");
        } else {
            if plan.switch {
                git.ok(["checkout", default, "--"]);
            }
            if git.current_branch().as_deref() == Some(branch) {
                out.line(format!(
                    "Could not checkout to default branch in {}. skipping...",
                    repo.path.display()
                ));
                local_failed = true;
            } else if git
                .run(["branch", "-D", "--", branch], out)
                .unwrap_or(false)
            {
                deleted.push("local");
            } else {
                local_failed = true;
            }
        }
        failed |= local_failed;
    }

    if !local_failed {
        if let Some(note) = &plan.remote_note {
            out.line(note);
        } else if plan.remote {
            if args.dry_run {
                out.line(format!("Would delete remote branch {branch}"));
                deleted.push("remote");
            } else if git
                .run(["push", "origin", "--delete", branch], out)
                .unwrap_or(false)
            {
                deleted.push("remote");
            } else {
                failed = true;
            }
        }
    }

    if !deleted.is_empty() && !args.dry_run {
        out.line(format!(
            "{} deleted: {}",
            deleted.join(" & "),
            color::green(&repo.name)
        ));
    }

    if failed {
        Outcome::Failed
    } else if !deleted.is_empty() {
        Outcome::Done
    } else {
        Outcome::Skipped
    }
}
