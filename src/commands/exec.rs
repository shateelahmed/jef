//! `jef exec <command...>: run a command in every repository. One argument runs as a
//! shell string (`sh -c` on Unix, `cmd /C` on Windows); several run as given.

use std::process::{Command as Process, Stdio};

use crate::cli::ExecArgs;
use crate::context::Context;
use crate::error::Result;
use crate::git::{check_branch_name, Git};
use crate::out::Out;
use crate::parallel::{Counts, Outcome};
use crate::repos::Repo;
use crate::ui::color;
use crate::ui::report;

/// Run `jef exec`.
pub fn run(ctx: &Context, args: &ExecArgs) -> Result<()> {
    if let Some(branch) = &args.branch {
        check_branch_name(branch)?;
    }
    let workspace = ctx.workspace()?;
    let display = command_display(&args.command);
    report::banner("Target directory", workspace.target.display());
    report::banner("Repositories", ctx.selection_label());
    report::banner("Command", &display);
    report::banner("Branch filter", args.branch.as_deref().unwrap_or("any"));
    report::banner("Jobs", ctx.jobs);
    report::banner("Dry run", args.dry_run);

    let outcomes = ctx.parallel().run(&workspace.repos, |repo, out| {
        exec_repo(repo, args, &display, out)
    });
    let counts: Counts = outcomes.into_iter().collect();
    report::finish(&counts)
}

fn exec_repo(repo: &Repo, args: &ExecArgs, display: &str, out: &mut Out) -> Outcome {
    report::repo_header(out, &repo.name);
    if let Some(wanted) = &args.branch {
        let current = Git::new(&repo.path).current_branch();
        if current.as_deref() != Some(wanted.as_str()) {
            let shown = current.as_deref().unwrap_or("a detached HEAD");
            out.line(format!("on {shown}, not {wanted}. skipping..."));
            return Outcome::Skipped;
        }
    }
    if args.dry_run {
        out.line(format!("Would run: {display}"));
        return Outcome::Done;
    }
    match run_command(repo, &args.command, out) {
        0 => Outcome::Done,
        code => {
            out.line(color::red(format!("Exited with status {code}")));
            Outcome::Failed
        }
    }
}

/// Run the command inside the repository and return its exit status (127 when it cannot start).
/// Output goes straight to stdout when `out` streams, else into `out`.
fn run_command(repo: &Repo, command: &[String], out: &mut Out) -> i32 {
    let mut process = shell_command(command);
    process
        .current_dir(&repo.path)
        .env("JEF_REPO", &repo.name)
        .stdin(Stdio::null());
    if out.is_streaming() {
        return match process.status() {
            Ok(status) => exit_code(status),
            Err(e) => {
                out.line(format!("{}: {e}", command[0]));
                127
            }
        };
    }
    match process.output() {
        Ok(output) => {
            out.print(String::from_utf8_lossy(&output.stdout));
            out.print(String::from_utf8_lossy(&output.stderr));
            exit_code(output.status)
        }
        Err(e) => {
            out.line(format!("{}: {e}", command[0]));
            127
        }
    }
}

/// The process for the command: one argument through the shell, several as program and arguments.
fn shell_command(command: &[String]) -> Process {
    match command {
        [single] => shell_string(single),
        [program, args @ ..] => {
            let mut process = Process::new(program);
            process.args(args);
            process
        }
        [] => Process::new(""),
    }
}

#[cfg(not(windows))]
fn shell_string(text: &str) -> Process {
    let mut process = Process::new("sh");
    // -- so a command that starts with a dash is not read as an option of sh
    process.arg("-c").arg("--").arg(text);
    process
}

#[cfg(windows)]
fn shell_string(text: &str) -> Process {
    use std::os::windows::process::CommandExt;
    let mut process = Process::new("cmd");
    process.arg("/C").raw_arg(format!("\"{text}\""));
    process
}

/// The command as shown in the banner and "Would run:". One argument is shown as it is; several are
/// shown joined by spaces, each quoted where it holds spaces or shell characters.
fn command_display(command: &[String]) -> String {
    match command {
        [single] => single.clone(),
        _ => command
            .iter()
            .map(|arg| display_arg(arg))
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn display_arg(arg: &str) -> String {
    const SHELL_CHARS: &str = "'\"$`\\|&;<>()*?[]{}~#!";
    if arg.is_empty()
        || arg
            .chars()
            .any(|c| c.is_whitespace() || SHELL_CHARS.contains(c))
    {
        format!("'{}'", arg.replace('\'', "'\\''"))
    } else {
        arg.to_string()
    }
}

/// The exit status as a shell reports it: the code, or 128 + the signal number when the
/// command was killed by a signal (Unix), or 1 when neither is known.
fn exit_code(status: std::process::ExitStatus) -> i32 {
    if let Some(code) = status.code() {
        return code;
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return 128 + signal;
        }
    }
    1
}
