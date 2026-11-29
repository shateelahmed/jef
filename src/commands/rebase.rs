//! `jef rebase`: rebase one branch onto another in every repository that has both, after a
//! read-only plan and a confirmation; optionally force-push the result.

use crate::cli::RebaseArgs;
use crate::context::Context;
use crate::error::Result;
use crate::git::{check_branch_name, Git};
use crate::out::Out;
use crate::parallel::Outcome;
use crate::repos::Repo;
use crate::ui::color;
use crate::ui::confirm::confirm;
use crate::ui::report;

use super::merge::{counted, require_branches_somewhere, switch_to};

/// What rebasing means for one repository (found in the plan phase, read-only).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plan {
    /// Either branch is missing locally.
    Missing,
    /// `onto` is already in the branch.
    UpToDate,
    /// This many commits will be replayed.
    Replay(usize),
}

/// Run `jef rebase`.
pub fn run(ctx: &Context, args: &RebaseArgs) -> Result<()> {
    let workspace = ctx.workspace()?;
    let (branch, onto) = (args.branch.as_str(), args.onto.as_str());
    check_branch_name(branch)?;
    check_branch_name(onto)?;

    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Branch", branch);
    report::banner("Onto", onto);
    report::banner("Push", args.push);
    report::banner("Dry run", args.dry_run);

    require_branches_somewhere(&workspace.repos, &[branch, onto])?;

    let plans = ctx
        .parallel()
        .run(&workspace.repos, |repo, _out| plan_repo(repo, branch, onto));
    let replays = plans
        .iter()
        .filter(|p| matches!(p, Plan::Replay(_)))
        .count();

    // A dry run never asks; with nothing to rebase there is nothing to ask about.
    if !args.dry_run && replays > 0 {
        println!();
        if args.push {
            println!("Will rebase '{branch}' onto '{onto}' and force-push it to origin (--force-with-lease):");
        } else {
            println!("Will rebase '{branch}' onto '{onto}':");
        }
        for (repo, plan) in workspace.repos.iter().zip(&plans) {
            match plan {
                Plan::Replay(n) => {
                    println!("  {}: {}", repo.name, counted(*n, "commit", "commits"))
                }
                Plan::UpToDate => println!("  {}: already up to date", repo.name),
                Plan::Missing => {}
            }
        }
        println!();
        let noun = if replays == 1 {
            "repository"
        } else {
            "repositories"
        };
        confirm(
            &format!("Rebase '{branch}' onto '{onto}' in {replays} {noun}?"),
            "rebase",
            "rebased",
            args.yes,
        )?;
    }

    let items: Vec<(&Repo, Plan)> = workspace.repos.iter().zip(plans).collect();
    let outcomes = ctx.parallel().run(&items, |(repo, plan), out| {
        rebase_repo(repo, *plan, args, out)
    });
    report::finish(&outcomes.into_iter().collect())
}

fn plan_repo(repo: &Repo, branch: &str, onto: &str) -> Plan {
    let git = Git::new(&repo.path);
    if !git.local_branch_exists(branch) || !git.local_branch_exists(onto) {
        return Plan::Missing;
    }
    if git.ok(["merge-base", "--is-ancestor", onto, branch]) {
        return Plan::UpToDate;
    }
    let count = git
        .stdout(["rev-list", "--count", &format!("{onto}..{branch}")])
        .and_then(|n| n.trim().parse().ok())
        .unwrap_or(0);
    Plan::Replay(count)
}

fn rebase_repo(repo: &Repo, plan: Plan, args: &RebaseArgs, out: &mut Out) -> Outcome {
    let (branch, onto) = (args.branch.as_str(), args.onto.as_str());
    let count = match plan {
        Plan::Missing => return Outcome::Skipped,
        Plan::UpToDate => {
            report::repo_header(out, &repo.name);
            out.line(format!("{branch} is already up to date with {onto}"));
            return Outcome::Skipped;
        }
        Plan::Replay(n) => n,
    };
    report::repo_header(out, &repo.name);

    if args.dry_run {
        out.line(format!(
            "Would rebase {branch} onto {onto} ({})",
            counted(count, "commit", "commits")
        ));
        if args.push {
            out.line(format!("Would force-push {branch} to origin"));
        }
        return Outcome::Done;
    }

    let git = Git::new(&repo.path);
    if !switch_to(&git, branch, out) {
        out.line(format!("Could not checkout to {branch}. skipping..."));
        return Outcome::Failed;
    }
    if !git.run(["rebase", onto], out).unwrap_or(false) {
        if git.rebase_in_progress() {
            let _ = git.run(["rebase", "--abort"], out);
        }
        out.line(color::red(format!(
            "Rebase of {branch} onto {onto} failed in {}; aborted, nothing changed",
            repo.name
        )));
        return Outcome::Failed;
    }
    if args.push
        && !git
            .run(["push", "--force-with-lease", "origin", branch], out)
            .unwrap_or(false)
    {
        out.line(color::red(format!(
            "Could not force-push {branch} to origin in {}",
            repo.name
        )));
        return Outcome::Failed;
    }
    Outcome::Done
}
