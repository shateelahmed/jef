//! `jef pull <branch>: fetch everywhere, then check out and pull the branch in each
//! repository whose origin has it. Repositories without the remote branch are skipped silently.

use crate::cli::BranchArg;
use crate::context::Context;
use crate::error::Result;
use crate::git::{check_branch_name, Git};
use crate::out::Out;
use crate::parallel::{Counts, Outcome};
use crate::repos::Repo;
use crate::ui::report;

/// Run `jef pull`.
pub fn run(ctx: &Context, args: &BranchArg) -> Result<()> {
    let branch = args.branch.as_str();
    check_branch_name(branch)?;
    let workspace = ctx.workspace()?;
    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Branch to pull", branch);

    let outcomes = ctx
        .parallel()
        .run(&workspace.repos, |repo, out| pull_repo(repo, branch, out));
    let counts: Counts = outcomes.into_iter().collect();
    report::finish(&counts)
}

fn pull_repo(repo: &Repo, branch: &str, out: &mut Out) -> Outcome {
    let git = Git::new(&repo.path);
    // Fetch once with the output held back, then look at the remote-tracking ref.
    let (fetched, fetch_text) = match git.output(["fetch", "--all", "--prune"]) {
        Ok(output) => (output.success, output.combined()),
        Err(e) => (false, e.to_string()),
    };
    let fetch_text = fetch_text.trim_end_matches(['\n', '\r']);
    if !fetched {
        report::repo_header(out, &repo.name);
        out.line(fetch_text);
        return Outcome::Failed;
    }
    if !git.ref_exists(&format!("refs/remotes/origin/{branch}")) {
        return Outcome::Skipped;
    }

    report::repo_header(out, &repo.name);
    if !fetch_text.is_empty() {
        out.line(fetch_text);
    }
    if git.current_branch().as_deref() != Some(branch) {
        let _ = git.run(["checkout", branch, "--"], out);
    }
    if git.current_branch().as_deref() != Some(branch) {
        out.line(format!("Could not checkout to {branch}. skipping..."));
        return Outcome::Failed;
    }
    match git.run(["pull"], out) {
        Ok(true) => Outcome::Done,
        _ => Outcome::Failed,
    }
}
