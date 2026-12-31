//! `jef push <branch>: push a local branch to origin in every repository that has it,
//! but only when there is something to push. Up-to-date and behind branches are skipped.

use crate::cli::PushArgs;
use crate::context::Context;
use crate::error::Result;
use crate::git::{check_branch_name, Git};
use crate::out::Out;
use crate::parallel::{Counts, Outcome};
use crate::repos::Repo;
use crate::ui::report;

/// Run `jef push`.
pub fn run(ctx: &Context, args: &PushArgs) -> Result<()> {
    let branch = args.branch.as_str();
    check_branch_name(branch)?;
    let workspace = ctx.workspace()?;
    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Branch to push", branch);
    report::banner("Dry run", args.dry_run);

    let outcomes = ctx.parallel().run(&workspace.repos, |repo, out| {
        push_repo(repo, branch, args.dry_run, out)
    });
    let counts: Counts = outcomes.into_iter().collect();
    report::finish(&counts, ctx.elapsed())
}

fn push_repo(repo: &Repo, branch: &str, dry_run: bool, out: &mut Out) -> Outcome {
    let git = Git::new(&repo.path);
    if !git.local_branch_exists(branch) {
        return Outcome::Skipped;
    }
    report::repo_header(out, &repo.name);

    let local_ref = format!("refs/heads/{branch}");
    let local_sha = git
        .stdout(["rev-parse", local_ref.as_str()])
        .unwrap_or_default();
    let remote_output = match git.output(["ls-remote", "origin", local_ref.as_str()]) {
        Ok(output) if output.success => output.stdout,
        _ => {
            out.line("Could not reach origin");
            return Outcome::Failed;
        }
    };
    let remote_sha = remote_output
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_string();

    let mut count = None;
    if !remote_sha.is_empty() {
        if remote_sha == local_sha {
            out.line("Nothing to push");
            if !dry_run {
                set_upstream_if_missing(&git, branch);
            }
            return Outcome::Skipped;
        }
        // An unknown remote tip (not fetched yet) goes to git, which decides.
        let known = format!("{remote_sha}^{{commit}}");
        if git.ok(["cat-file", "-e", known.as_str()]) {
            if git.ok([
                "merge-base",
                "--is-ancestor",
                remote_sha.as_str(),
                local_sha.as_str(),
            ]) {
                let range = format!("{remote_sha}..{local_sha}");
                count = git
                    .stdout(["rev-list", "--count", range.as_str()])
                    .and_then(|n| n.trim().parse::<usize>().ok());
            } else if git.ok([
                "merge-base",
                "--is-ancestor",
                local_sha.as_str(),
                remote_sha.as_str(),
            ]) {
                out.line("Nothing to push (behind origin)");
                return Outcome::Skipped;
            }
        }
    }
    let count_text = count.map(|n| {
        if n == 1 {
            "1 commit".to_string()
        } else {
            format!("{n} commits")
        }
    });

    if dry_run {
        out.line(format!("Would push {branch} to origin"));
        if let Some(text) = &count_text {
            out.line(format!("Would push {text}"));
        }
        return Outcome::Done;
    }
    if let Some(text) = &count_text {
        out.line(format!("Pushing {text}"));
    }

    if git.current_branch().as_deref() != Some(branch) {
        let _ = git.run(["checkout", branch, "--"], out);
    }
    if git.current_branch().as_deref() != Some(branch) {
        out.line(format!("Could not checkout to {branch}. skipping..."));
        return Outcome::Failed;
    }
    match git.run(["push", "-u", "origin", branch], out) {
        Ok(true) => Outcome::Done,
        _ => Outcome::Failed,
    }
}

/// Keep the effect of `push -u` when nothing needs pushing: track origin/<branch> if unset.
fn set_upstream_if_missing(git: &Git, branch: &str) {
    let key = format!("branch.{branch}.remote");
    let configured = git.stdout(["config", key.as_str()]).unwrap_or_default();
    if configured.is_empty() && git.remote_branch_exists(branch) {
        let upstream = format!("--set-upstream-to=origin/{branch}");
        git.ok(["branch", upstream.as_str(), branch]);
    }
}
