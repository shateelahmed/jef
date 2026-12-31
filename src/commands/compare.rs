//! `jef compare <branch> [base]`: open the git host's page comparing `branch` against `base` in
//! every repository whose origin has both branches (`-n` prints the URLs instead). Without
//! `base`: `default_branch` from the config, else each repository's origin HEAD branch, else
//! `main` when origin has it, else `master`. One `git ls-remote` per repository; the lookups
//! run in parallel and the browser is opened afterwards, in repository order.

use std::collections::BTreeMap;

use crate::cli::CompareArgs;
use crate::context::Context;
use crate::error::Result;
use crate::forge;
use crate::git::{check_branch_name, Git};
use crate::origin::{self, Problem};
use crate::out::Out;
use crate::parallel::{Counts, Outcome};
use crate::repos::Repo;
use crate::ui::{browser, progress, report};

/// What one repository's lookup found.
enum Plan {
    /// Open this URL.
    Open(String),
    /// Nothing to open, and why.
    Skip(String),
    /// The lookup itself failed, and why.
    Fail(String),
}

/// Run `jef compare`.
pub fn run(ctx: &Context, args: &CompareArgs) -> Result<()> {
    let branch = args.branch.as_str();
    check_branch_name(branch)?;
    let base = args
        .base
        .clone()
        .or_else(|| ctx.config.default_branch.clone())
        .filter(|b| !b.is_empty());
    if let Some(base) = &base {
        check_branch_name(base)?;
    }
    let workspace = ctx.workspace()?;
    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Branch", branch);
    report::banner(
        "Compared against",
        base.as_deref()
            .unwrap_or("each repository's default branch"),
    );
    report::banner("Dry run", args.dry_run);

    let forges = &ctx.config.forges;
    let plans = ctx.parallel().run(&workspace.repos, |repo, _out| {
        plan(repo, branch, base.as_deref(), forges)
    });

    let mut counts = Counts::default();
    let to_open = plans.iter().filter(|p| matches!(p, Plan::Open(_))).count();
    let _progress = if args.dry_run {
        None
    } else {
        progress::start_counting(to_open, "tabs opened")
    };
    for (repo, plan) in workspace.repos.iter().zip(plans) {
        let mut out = Out::streaming();
        report::repo_header(&mut out, &repo.name);
        let outcome = match plan {
            Plan::Skip(reason) => {
                out.line(format!("Skipped: {reason}"));
                Outcome::Skipped
            }
            Plan::Fail(reason) => {
                out.line(reason);
                Outcome::Failed
            }
            Plan::Open(url) if args.dry_run => {
                out.line(format!("Would open {url}"));
                Outcome::Done
            }
            Plan::Open(url) => {
                progress::working(&repo.name);
                let opened = browser::open(&url);
                progress::idle(&repo.name);
                progress::step(1, usize::from(opened.is_ok()));
                match opened {
                    Ok(()) => {
                        out.line(format!("Opened {url}"));
                        Outcome::Done
                    }
                    Err(e) => {
                        out.line(format!("Could not open {url}: {e}"));
                        Outcome::Failed
                    }
                }
            }
        };
        counts.add(outcome);
    }
    report::finish(&counts, ctx.elapsed())
}

/// Find the base, check origin has both branches and build the URL.
fn plan(repo: &Repo, branch: &str, base: Option<&str>, forges: &BTreeMap<String, String>) -> Plan {
    let git = Git::new(&repo.path);
    let found = match origin::lookup(&git, branch, base, forges) {
        Ok(found) => found,
        Err(Problem::Skip(reason)) => return Plan::Skip(reason),
        Err(Problem::Fail(reason)) => return Plan::Fail(reason),
    };
    let Some(base) = found.base.clone() else {
        return Plan::Skip("origin has no default branch (no HEAD, main or master)".to_string());
    };
    if !found.has(branch) {
        return Plan::Skip(format!("{branch} is not on origin"));
    }
    if base == branch {
        return Plan::Skip(format!(
            "{branch} is the branch it would be compared against"
        ));
    }
    if !found.has(&base) {
        return Plan::Skip(format!("{base} is not on origin"));
    }
    Plan::Open(forge::compare_url(&found.web, found.kind, branch, &base))
}
