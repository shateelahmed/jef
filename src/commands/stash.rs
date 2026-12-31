//! `jef stash`: `stash [push]` stashes local changes in every repository; `stash pop`, `stash
//! clear` and `stash list` pop, clear (after a confirmation) or list the existing stashes.

use crate::cli::{StashArgs, StashClearArgs, StashCommand, StashPushArgs};
use crate::context::{Context, Workspace};
use crate::error::Result;
use crate::git::Git;
use crate::parallel::{Counts, Outcome};
use crate::repos::Repo;
use crate::ui::report;
use crate::ui::tree::{Group, Item, Node};

use super::merge::{counted, outcome_of};

/// Run `jef stash`.
pub fn run(ctx: &Context, args: &StashArgs) -> Result<()> {
    let action = args.action()?;
    let workspace = ctx.workspace()?;
    let name = match &action {
        StashCommand::Push(_) => "stash",
        StashCommand::Pop(_) => "pop",
        StashCommand::Clear(_) => "clear",
        StashCommand::List => "list",
    };
    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Action", name);
    match &action {
        StashCommand::Push(push_args) => {
            report::banner("Include untracked", push_args.include_untracked);
            report::banner("Dry run", push_args.dry_run);
            push(ctx, &workspace, push_args)
        }
        StashCommand::Pop(pop_args) => {
            report::banner("Dry run", pop_args.dry_run);
            pop(ctx, &workspace, pop_args.dry_run)
        }
        StashCommand::Clear(clear_args) => {
            report::banner("Dry run", clear_args.dry_run);
            clear(ctx, &workspace, clear_args)
        }
        StashCommand::List => list(ctx, &workspace),
    }
}

fn stashes(n: usize) -> String {
    counted(n, "stash", "stashes")
}

/// The number of stashes of every repository, in order.
fn stash_counts(ctx: &Context, workspace: &Workspace) -> Vec<usize> {
    ctx.parallel().run(&workspace.repos, |repo, _out| {
        Git::new(&repo.path).stash_count()
    })
}

/// `jef stash [push] [-u] [-n]`.
fn push(ctx: &Context, workspace: &Workspace, args: &StashPushArgs) -> Result<()> {
    let outcomes = ctx.parallel().run(&workspace.repos, |repo, out| {
        let git = Git::new(&repo.path);
        let status: &[&str] = if args.include_untracked {
            &["status", "--porcelain"]
        } else {
            &["status", "--porcelain", "--untracked-files=no"]
        };
        if git.stdout(status).unwrap_or_default().is_empty() {
            return Outcome::Skipped; // nothing to stash
        }
        report::repo_header(out, &repo.name);
        if args.dry_run {
            out.line("Would stash");
            return Outcome::Done;
        }
        let mut push = vec!["stash", "push"];
        if args.include_untracked {
            push.push("--include-untracked");
        }
        let outcome = outcome_of(git.run(&push, out));
        out.line(if outcome == Outcome::Done {
            "Stashed"
        } else {
            "Could not stash"
        });
        outcome
    });
    report::finish(&outcomes.into_iter().collect(), ctx.elapsed())
}

/// `jef stash pop [-n]`.
fn pop(ctx: &Context, workspace: &Workspace, dry_run: bool) -> Result<()> {
    let outcomes = ctx.parallel().run(&workspace.repos, |repo, out| {
        let git = Git::new(&repo.path);
        if git.stash_count() == 0 {
            return Outcome::Skipped; // nothing to pop
        }
        report::repo_header(out, &repo.name);
        let subject = git
            .stdout(["stash", "list", "-1", "--format=%gs"])
            .unwrap_or_default();
        if dry_run {
            out.line(format!("Would pop stash@{{0}}: {subject}"));
            return Outcome::Done;
        }
        if git.run(["stash", "pop"], out).unwrap_or(false) {
            out.line(format!("Popped stash@{{0}}: {subject}"));
            Outcome::Done
        } else {
            out.line("Could not pop (the stash is kept)");
            Outcome::Failed
        }
    });
    report::finish(&outcomes.into_iter().collect(), ctx.elapsed())
}

/// `jef stash clear [-n] [-y]`.
fn clear(ctx: &Context, workspace: &Workspace, args: &StashClearArgs) -> Result<()> {
    let counts = stash_counts(ctx, workspace);
    let with: Vec<(&Repo, usize)> = workspace
        .repos
        .iter()
        .zip(counts)
        .filter(|(_, n)| *n > 0)
        .collect();
    if with.is_empty() {
        println!("\nNo stashes to clear");
        return Ok(());
    }
    let skipped = workspace.repos.len() - with.len();

    println!();
    if args.dry_run {
        println!("Would clear these stashes:");
    } else {
        println!("Will clear these stashes:");
    }
    for (repo, n) in &with {
        println!("  {}: {}", repo.name, stashes(*n));
    }
    println!();

    if args.dry_run {
        return report::finish(
            &Counts {
                done: with.len(),
                failed: 0,
                skipped,
            },
            ctx.elapsed(),
        );
    }

    let total: usize = with.iter().map(|(_, n)| n).sum();
    let noun = if with.len() == 1 {
        "repository"
    } else {
        "repositories"
    };
    ctx.confirm(
        &format!("Clear {} in {} {noun}?", stashes(total), with.len()),
        "clear",
        "cleared",
        args.yes,
    )?;

    let outcomes = ctx.parallel().run(&with, |(repo, n), out| {
        report::repo_header(out, &repo.name);
        if Git::new(&repo.path)
            .run(["stash", "clear"], out)
            .unwrap_or(false)
        {
            out.line(format!("Cleared {}", stashes(*n)));
            Outcome::Done
        } else {
            out.line("Could not clear");
            Outcome::Failed
        }
    });
    let mut summary: Counts = outcomes.into_iter().collect();
    summary.skipped += skipped;
    report::finish(&summary, ctx.elapsed())
}

/// `jef stash list`: changes nothing, prints no summary.
fn list(ctx: &Context, workspace: &Workspace) -> Result<()> {
    let entries = ctx.parallel().run(&workspace.repos, |repo, _out| {
        Git::new(&repo.path)
            .stdout(["stash", "list", "--date=iso", "--format=%cd|%gs"])
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect::<Vec<String>>()
    });
    let with: Vec<(&Repo, Vec<String>)> = workspace
        .repos
        .iter()
        .zip(entries)
        .filter(|(_, e)| !e.is_empty())
        .collect();
    if with.is_empty() {
        println!("\nNo stashes");
        return Ok(());
    }
    let total: usize = with.iter().map(|(_, e)| e.len()).sum();
    let noun = if with.len() == 1 {
        "repository"
    } else {
        "repositories"
    };
    println!("\nTotal: {} in {} {noun}", stashes(total), with.len());
    for (repo, lines) in &with {
        let items = lines
            .iter()
            .enumerate()
            .map(|(i, line)| {
                let (when, subject) = line.split_once('|').unwrap_or((line.as_str(), ""));
                let when: String = when.chars().take(16).collect();
                Item::new(format!("stash@{{{i}}}")).note(format!(" ({when}) {subject}"))
            })
            .collect();
        let node = Node::counted(
            &repo.name,
            vec![Group {
                label: None,
                items,
                count: None,
            }],
        );
        print!("\n{}", node.render(""));
    }
    Ok(())
}
