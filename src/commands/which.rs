//! `jef which`: the checked out branch of each repository, as a borderless table.
//!
//! This is the reference example of a command built on the core: resolve the workspace first
//! (so target and `-m` errors come before any output), print the banner, run a job per
//! repository with the parallel runner, then print the result.

use crate::context::Context;
use crate::error::Result;
use crate::git::Git;
use crate::ui::color::GREEN;
use crate::ui::report;
use crate::ui::table::{Cell, Table};

/// Run `jef which`.
pub fn run(ctx: &Context) -> Result<()> {
    let workspace = ctx.workspace()?;
    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());

    let branches = ctx.parallel().run(&workspace.repos, |repo, _out| {
        Git::new(&repo.path).branch_label()
    });

    let mut table = Table::new(&["Repository", "Branch"]);
    for (repo, branch) in workspace.repos.iter().zip(branches) {
        table.push(vec![Cell::plain(&repo.name), Cell::styled(branch, GREEN)]);
    }
    println!();
    print!("{}", table.render());
    Ok(())
}
