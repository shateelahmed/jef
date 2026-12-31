//! `jef fetch`: `git fetch --all --prune` in every repository.

use crate::context::Context;
use crate::error::Result;
use crate::git::Git;
use crate::parallel::{Counts, Outcome};
use crate::ui::report;

/// Run `jef fetch`.
pub fn run(ctx: &Context) -> Result<()> {
    let workspace = ctx.workspace()?;
    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());

    let outcomes = ctx.parallel().run(&workspace.repos, |repo, out| {
        report::repo_header_with(out, ":", &repo.name);
        match Git::new(&repo.path).run(["fetch", "--all", "--prune"], out) {
            Ok(true) => Outcome::Done,
            Ok(false) => Outcome::Failed,
            Err(e) => {
                out.line(format!("error: {e}"));
                Outcome::Failed
            }
        }
    });
    let counts: Counts = outcomes.into_iter().collect();
    report::finish(&counts, ctx.elapsed())
}
