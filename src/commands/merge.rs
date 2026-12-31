//! `jef merge`: merge one branch into another in every repository that has both, or abort the
//! merges in progress (`--abort`).
//!
//! Also holds small helpers shared by the branch commands (merge, rebase, checkout): the
//! "does not exist in any repository" check, switching branches and counted nouns.

use crate::cli::MergeArgs;
use crate::context::Context;
use crate::error::{Error, Result};
use crate::git::{check_branch_name, Git};
use crate::out::Out;
use crate::parallel::Outcome;
use crate::repos::Repo;
use crate::ui::color;
use crate::ui::report;

/// Run `jef merge`.
pub fn run(ctx: &Context, args: &MergeArgs) -> Result<()> {
    if args.abort {
        return abort(ctx, args.dry_run);
    }
    let (Some(source), Some(target)) = (args.source.as_deref(), args.target.as_deref()) else {
        return Err(Error::usage(
            "merge needs <SOURCE> and <TARGET> branches (or --abort)",
        ));
    };
    let workspace = ctx.workspace()?;
    check_branch_name(source)?;
    check_branch_name(target)?;

    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Source branch", source);
    report::banner("Target branch", target);
    report::banner("Dry run", args.dry_run);

    require_branches_somewhere(&workspace.repos, &[source, target])?;

    let outcomes = ctx.parallel().run(&workspace.repos, |repo, out| {
        merge_repo(repo, source, target, args.dry_run, out)
    });
    report::finish(&outcomes.into_iter().collect(), ctx.elapsed())
}

fn merge_repo(repo: &Repo, source: &str, target: &str, dry_run: bool, out: &mut Out) -> Outcome {
    let git = Git::new(&repo.path);
    if !git.local_branch_exists(source) || !git.local_branch_exists(target) {
        return Outcome::Skipped; // either branch is missing here: no output
    }
    report::repo_header(out, &repo.name);
    if dry_run {
        out.line(format!("Would merge {source} into {target}"));
        return Outcome::Done;
    }
    if !switch_to(&git, target, out) {
        out.line(format!("Could not checkout to {target}. skipping..."));
        return Outcome::Failed;
    }
    outcome_of(git.run(["merge", source], out))
}

/// `jef merge --abort [-n]`.
fn abort(ctx: &Context, dry_run: bool) -> Result<()> {
    let workspace = ctx.workspace()?;
    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Action", "abort");
    report::banner("Dry run", dry_run);

    let merging = ctx.parallel().run(&workspace.repos, |repo, _out| {
        Git::new(&repo.path).merge_in_progress()
    });
    if !merging.iter().any(|m| *m) {
        println!("\nNo merge in progress");
        return Ok(());
    }
    let items: Vec<(&Repo, bool)> = workspace.repos.iter().zip(merging).collect();
    let outcomes = ctx.parallel().run(&items, |(repo, merging), out| {
        if !merging {
            return Outcome::Skipped;
        }
        report::repo_header(out, &repo.name);
        if dry_run {
            out.line("Would abort the merge");
            return Outcome::Done;
        }
        if Git::new(&repo.path)
            .run(["merge", "--abort"], out)
            .unwrap_or(false)
        {
            out.line("Aborted the merge");
            Outcome::Done
        } else {
            out.line(color::red("Could not abort the merge"));
            Outcome::Failed
        }
    });
    report::finish(&outcomes.into_iter().collect(), ctx.elapsed())
}

/// Exit 2 with "Branch '<name>' does not exist in any repository" (one line per name) when a
/// name is a local branch in none of `repos`.
pub(crate) fn require_branches_somewhere(repos: &[Repo], names: &[&str]) -> Result<()> {
    let missing: Vec<String> = names
        .iter()
        .filter(|name| {
            !repos
                .iter()
                .any(|repo| Git::new(&repo.path).local_branch_exists(name))
        })
        .map(|name| format!("Branch '{name}' does not exist in any repository"))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        // Error::Usage prints "error: " before the message: give every line its prefix.
        Err(Error::usage(missing.join("\nerror: ")))
    }
}

/// Check out `branch` unless it is checked out already (git's output goes to `out`); true
/// when it is checked out afterwards.
pub(crate) fn switch_to(git: &Git, branch: &str, out: &mut Out) -> bool {
    if git.current_branch().as_deref() != Some(branch) {
        let _ = git.run(["checkout", branch, "--"], out);
    }
    git.current_branch().as_deref() == Some(branch)
}

/// Done when git ran and succeeded, else failed.
pub(crate) fn outcome_of(ran: Result<bool>) -> Outcome {
    match ran {
        Ok(true) => Outcome::Done,
        _ => Outcome::Failed,
    }
}

/// "1 <one>" or "N <many>".
pub(crate) fn counted(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counted_nouns() {
        assert_eq!(counted(1, "commit", "commits"), "1 commit");
        assert_eq!(counted(0, "commit", "commits"), "0 commits");
        assert_eq!(counted(3, "stash", "stashes"), "3 stashes");
    }

    #[test]
    fn outcomes() {
        assert_eq!(outcome_of(Ok(true)), Outcome::Done);
        assert_eq!(outcome_of(Ok(false)), Outcome::Failed);
        assert_eq!(
            outcome_of(Err(Error::Other(anyhow::anyhow!("x")))),
            Outcome::Failed
        );
    }
}
