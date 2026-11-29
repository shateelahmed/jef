//! `jef find <branch>`: whether the branch exists locally and on origin in each
//! repository, as a bordered table. The progress line on stderr comes from the parallel runner.

use crate::cli::BranchArg;
use crate::context::Context;
use crate::error::Result;
use crate::git::{check_branch_name, Git};
use crate::ui::color::{self, GREEN, RED};
use crate::ui::report;

const LOCAL_WIDTH: usize = 5;
const REMOTE_WIDTH: usize = 6;

/// Run `jef find`.
pub fn run(ctx: &Context, args: &BranchArg) -> Result<()> {
    let branch = args.branch.as_str();
    check_branch_name(branch)?;
    let workspace = ctx.workspace()?;
    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Branch to find", branch);

    let found = ctx
        .parallel()
        .with_progress(true)
        .run(&workspace.repos, |repo, _out| {
            let git = Git::new(&repo.path);
            let local = git.local_branch_exists(branch);
            let remote = git.ok(["ls-remote", "--exit-code", "--heads", "origin", branch]);
            (local, remote)
        });
    let rows: Vec<(&str, (bool, bool))> = workspace
        .repos
        .iter()
        .map(|repo| repo.name.as_str())
        .zip(found)
        .collect();
    print!("\n{}", render(&rows));
    Ok(())
}

/// The bordered table: "Directory | Local | Remote", a green ✔ or red ✘ per cell.
fn render(rows: &[(&str, (bool, bool))]) -> String {
    let name_width = rows
        .iter()
        .map(|(name, _)| name.chars().count())
        .chain([DIRECTORY.len()])
        .max()
        .unwrap_or(DIRECTORY.len());
    let border = format!(
        "+{}+{}+{}+\n",
        "-".repeat(name_width + 2),
        "-".repeat(LOCAL_WIDTH + 2),
        "-".repeat(REMOTE_WIDTH + 2)
    );
    let mut text = border.clone();
    text += &format!(
        "| {DIRECTORY:<name_width$} | {LOCAL:<LOCAL_WIDTH$} | {REMOTE:<REMOTE_WIDTH$} |\n"
    );
    text += &border;
    for (name, (local, remote)) in rows {
        let local_cell = mark(*local, if *local { "  ✔  " } else { "  ✘  " });
        let remote_cell = mark(*remote, if *remote { "  ✔   " } else { "  ✘   " });
        text += &format!("| {name:<name_width$} | {local_cell} | {remote_cell} |\n");
    }
    text + &border
}

const DIRECTORY: &str = "Directory";
const LOCAL: &str = "Local";
const REMOTE: &str = "Remote";

fn mark(exists: bool, cell: &str) -> String {
    color::paint(if exists { GREEN } else { RED }, cell)
}
