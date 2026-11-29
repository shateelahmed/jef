//! `jef completions <shell>`: print a completion script for the shell.

use clap::CommandFactory;

use crate::cli::{Cli, CompletionsArgs};
use crate::error::Result;

/// Run `jef completions`.
pub fn run(args: &CompletionsArgs) -> Result<()> {
    clap_complete::generate(
        args.shell,
        &mut Cli::command(),
        "jef",
        &mut std::io::stdout(),
    );
    Ok(())
}
