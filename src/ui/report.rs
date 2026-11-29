//! The shared pieces of a command's output: banner lines ("Target directory: …"), the per
//! repository header ("Working directory <name>") and the end-of-run summary.

use crate::error::{Error, Result};
use crate::out::Out;
use crate::parallel::Counts;
use crate::ui::color::{self, GREEN, RED, YELLOW};

/// "Label: value" with the value in green.
pub fn banner_line(label: &str, value: impl std::fmt::Display) -> String {
    format!("{label}: {}", color::green(value))
}

/// Print a banner line on stdout.
pub fn banner(label: &str, value: impl std::fmt::Display) {
    println!("{}", banner_line(label, value));
}

/// Write the blank line and "Working directory <name>" header (name bold green).
pub fn repo_header(out: &mut Out, name: &str) {
    repo_header_with(out, "", name);
}

/// The header with text after "Working directory" (fetch uses ":").
pub fn repo_header_with(out: &mut Out, suffix: &str, name: &str) {
    out.line(format!(
        "\nWorking directory{suffix} {}",
        color::paint(color::BOLD.fg_color(GREEN.get_fg_color()), name)
    ));
}

/// "Summary: X done, Y failed, Z skipped" (failed in red only when there were failures).
pub fn summary_line(counts: &Counts) -> String {
    let failed = format!("{} failed", counts.failed);
    let failed = if counts.failed > 0 {
        color::paint(RED, failed)
    } else {
        failed
    };
    format!(
        "Summary: {}, {failed}, {}",
        color::paint(GREEN, format!("{} done", counts.done)),
        color::paint(YELLOW, format!("{} skipped", counts.skipped)),
    )
}

/// Print a blank line and the summary; [`Error::RepoFailures`] (exit 3) when any failed.
pub fn finish(counts: &Counts) -> Result<()> {
    println!("\n{}", summary_line(counts));
    if counts.failed > 0 {
        return Err(Error::RepoFailures(counts.failed));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_text() {
        let counts = Counts {
            done: 1,
            failed: 0,
            skipped: 2,
        };
        // colour is off unless a test turns it on (none does)
        assert_eq!(
            summary_line(&counts),
            "Summary: 1 done, 0 failed, 2 skipped"
        );
    }

    #[test]
    fn header_and_banner() {
        let mut out = Out::buffered();
        repo_header(&mut out, "alpha");
        repo_header_with(&mut out, ":", "beta");
        assert_eq!(
            out.into_string(),
            "\nWorking directory alpha\n\nWorking directory: beta\n"
        );
        assert_eq!(banner_line("Repositories", "all"), "Repositories: all");
    }
}
