//! `jef checkout`: check out a local branch in every repository that has it, or with `-b` create
//! a new branch from a base in the repositories picked in a checkbox list (or named with `-m`).

use std::io::{self, IsTerminal};

use crate::cli::CheckoutArgs;
use crate::context::{Context, Workspace};
use crate::error::{Error, Result};
use crate::git::{check_branch_name, Git};
use crate::out::Out;
use crate::parallel::Outcome;
use crate::repos::Repo;
use crate::ui::picker::{self, Choice};
use crate::ui::report;

use super::merge::switch_to;

/// Run `jef checkout`.
pub fn run(ctx: &Context, args: &CheckoutArgs) -> Result<()> {
    let workspace = ctx.workspace()?;
    match &args.new {
        Some(new_branch) => create(ctx, &workspace, new_branch, &args.branch),
        None => checkout(ctx, &workspace, &args.branch),
    }
}

/// `jef checkout <branch>`.
fn checkout(ctx: &Context, workspace: &Workspace, branch: &str) -> Result<()> {
    check_branch_name(branch)?;
    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Branch to checkout", branch);

    let outcomes = ctx.parallel().run(&workspace.repos, |repo, out| {
        let git = Git::new(&repo.path);
        if !git.local_branch_exists(branch) {
            return Outcome::Skipped; // no local branch: no output
        }
        report::repo_header(out, &repo.name);
        if switch_to(&git, branch, out) {
            out.line("Checked out");
            Outcome::Done
        } else {
            out.line("Could not checkout");
            Outcome::Failed
        }
    });
    report::finish(&outcomes.into_iter().collect(), ctx.elapsed())
}

/// Whether a repository can get the new branch, and from which ref.
#[derive(Debug, Clone)]
struct Candidate {
    /// Why it cannot (`None` when it can).
    reason: Option<String>,
    /// What to branch from: the base, or `origin/<base>` when only that resolves.
    from: String,
}

/// `jef checkout -b <new_branch> <base>`.
fn create(ctx: &Context, workspace: &Workspace, new_branch: &str, base: &str) -> Result<()> {
    check_branch_name(new_branch)?;
    if !Git::new(&workspace.target).ok(["check-ref-format", "--branch", new_branch]) {
        return Err(Error::usage(format!(
            "'{new_branch}' is not a valid branch name"
        )));
    }
    if base.is_empty() || base.starts_with('-') {
        return Err(Error::usage(format!("'{base}' is not a valid base")));
    }

    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("New branch", new_branch);
    report::banner("Base", base);

    let candidates = ctx.parallel().run(&workspace.repos, |repo, _out| {
        examine(repo, new_branch, base)
    });

    let chosen: Vec<usize> = if !ctx.global.repo.is_empty() {
        // -m: every named repository, no picker; unavailable ones are reported and skipped
        (0..workspace.repos.len()).collect()
    } else if io::stdin().is_terminal() && io::stdout().is_terminal() {
        if candidates.iter().all(|c| c.reason.is_some()) {
            let mut out = Out::streaming();
            for (repo, candidate) in workspace.repos.iter().zip(&candidates) {
                report::repo_header(&mut out, &repo.name);
                out.line(format!(
                    "Skipped: {}",
                    candidate.reason.as_deref().unwrap_or("")
                ));
            }
            return Err(Error::Declined(format!(
                "\nNo repository can get {new_branch}. Nothing was created."
            )));
        }
        let choices = workspace
            .repos
            .iter()
            .zip(&candidates)
            .map(|(repo, c)| match &c.reason {
                Some(reason) => Choice::disabled(&repo.name, reason),
                None => Choice::available(&repo.name),
            })
            .collect();
        println!();
        let ticked = ctx.exclude_wait(|| {
            picker::pick(
                &format!("Select repositories to create {new_branch} in:"),
                choices,
            )
        })?;
        if ticked.is_empty() {
            return Err(Error::Declined("Aborted. Nothing was created.".into()));
        }
        ticked
    } else {
        return Err(Error::NoTerminal(
            "Not running in a terminal. Re-run with --repo to choose repositories. Nothing was created."
                .into(),
        ));
    };

    let items: Vec<(&Repo, &Candidate)> = chosen
        .iter()
        .map(|&i| (&workspace.repos[i], &candidates[i]))
        .collect();
    let outcomes = ctx.parallel().run(&items, |(repo, candidate), out| {
        report::repo_header(out, &repo.name);
        if let Some(reason) = &candidate.reason {
            out.line(format!("Skipped: {reason}"));
            return Outcome::Skipped;
        }
        let from_text = if candidate.from == base {
            String::new()
        } else {
            format!(" from {}", candidate.from) // the origin/<base> fallback
        };
        // --no-track: never track the base (origin/main as upstream would send pushes to main)
        let created = Git::new(&repo.path)
            .run(
                [
                    "checkout",
                    "--no-track",
                    "-b",
                    new_branch,
                    &candidate.from,
                    "--",
                ],
                out,
            )
            .unwrap_or(false);
        if created {
            out.line(format!("Created{from_text} and checked out"));
            Outcome::Done
        } else {
            out.line("Could not create");
            Outcome::Failed
        }
    });
    report::finish(&outcomes.into_iter().collect(), ctx.elapsed())
}

fn examine(repo: &Repo, new_branch: &str, base: &str) -> Candidate {
    let git = Git::new(&repo.path);
    let resolves = |rev: &str| {
        git.ok([
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{rev}^{{commit}}"),
        ])
    };
    let mut candidate = Candidate {
        reason: None,
        from: base.to_string(),
    };
    if git.local_branch_exists(new_branch) {
        candidate.reason = Some("branch exists".into());
    } else if !resolves(base) {
        if resolves(&format!("origin/{base}")) {
            candidate.from = format!("origin/{base}");
        } else {
            candidate.reason = Some(format!("no {base}"));
        }
    }
    candidate
}
