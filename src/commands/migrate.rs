//! `jef migrate`: run each repository's command from the `[migrate]` table of the configuration
//! (e.g. its database migration), non-interactively, from inside the repository.

use std::process::{Command, Stdio};

use crate::cli::MigrateArgs;
use crate::context::Context;
use crate::error::{Error, Result};
use crate::git::{check_branch_name, Git};
use crate::out::Out;
use crate::parallel::Outcome;
use crate::repos::Repo;
use crate::ui::color;
use crate::ui::report;

/// Run `jef migrate`.
pub fn run(ctx: &Context, args: &MigrateArgs) -> Result<()> {
    if let Some(branch) = &args.branch {
        check_branch_name(branch)?;
    }
    let table = &ctx.config.migrate;
    if table.is_empty() {
        return Err(Error::config(format!(
            "no [migrate] table in {}. Add one with a command per repository, e.g.\n\n[migrate]\norder-service = \"php artisan migrate --force\"",
            ctx.config_path.display()
        )));
    }
    if let Some((name, _)) = table.iter().find(|(_, command)| command.trim().is_empty()) {
        return Err(Error::usage(format!(
            "Invalid [migrate] entry for '{name}': the command is empty"
        )));
    }
    let workspace = ctx.workspace()?;

    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Branch filter", args.branch.as_deref().unwrap_or("any"));
    report::banner("Jobs", ctx.jobs);
    report::banner("Dry run", args.dry_run);

    // Entries naming no repository are reported, not fatal (the same config may be used with
    // different -d targets). Every repository counts here, not only those named with -m.
    for name in table.keys() {
        if !workspace.known.iter().any(|r| &r.name == name) {
            println!(
                "{}",
                color::yellow(format!(
                    "Warning: [migrate] names '{name}', which is not a git repository in the target directory (or is listed in skip_dirs). ignoring..."
                ))
            );
        }
    }

    let outcomes = ctx.parallel().run(&workspace.repos, |repo, out| {
        match table.get(&repo.name) {
            Some(command) => migrate_repo(repo, command.trim(), args, out),
            None => Outcome::Skipped, // no entry: silently skipped
        }
    });
    report::finish(&outcomes.into_iter().collect())
}

fn migrate_repo(repo: &Repo, command: &str, args: &MigrateArgs, out: &mut Out) -> Outcome {
    report::repo_header(out, &repo.name);
    if let Some(wanted) = &args.branch {
        let current = Git::new(&repo.path).current_branch();
        if current.as_deref() != Some(wanted.as_str()) {
            out.line(format!(
                "on {}, not {wanted}. skipping...",
                current.as_deref().unwrap_or("a detached HEAD")
            ));
            return Outcome::Skipped;
        }
    }
    if args.dry_run {
        out.line(format!("Would run: {command}"));
        return Outcome::Done;
    }
    out.line(format!("Running: {command}"));
    match run_shell(repo, command, out) {
        Ok(Some(0)) => Outcome::Done,
        Ok(code) => {
            let how =
                code.map_or_else(|| "killed by a signal".to_string(), |c| format!("exit {c}"));
            out.line(color::red(format!(
                "Migration failed in {} ({how})",
                repo.name
            )));
            Outcome::Failed
        }
        Err(e) => {
            out.line(color::red(format!(
                "Migration failed in {}: could not start the shell: {e}",
                repo.name
            )));
            Outcome::Failed
        }
    }
}

/// The shell that runs a command string: `sh -c` on Unix, `cmd /C` on Windows.
fn shell(command: &str) -> Command {
    let mut cmd = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.arg("/C");
        c
    } else {
        let mut c = Command::new("sh");
        c.arg("-c");
        c
    };
    cmd.arg(command);
    cmd
}

/// Run `command` through the shell in the repository with stdin from the null device and
/// `JEF_REPO` set; output streams or is collected into `out`. Returns the exit code
/// (`None` when killed by a signal).
fn run_shell(repo: &Repo, command: &str, out: &mut Out) -> std::io::Result<Option<i32>> {
    let mut cmd = shell(command);
    cmd.current_dir(&repo.path)
        .env("JEF_REPO", &repo.name)
        .stdin(Stdio::null());
    if out.is_streaming() {
        return Ok(cmd.status()?.code());
    }
    let output = cmd.output()?;
    out.print(String::from_utf8_lossy(&output.stdout));
    out.print(String::from_utf8_lossy(&output.stderr));
    Ok(output.status.code())
}
