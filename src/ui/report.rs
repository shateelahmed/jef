//! The shared pieces of a command's output: banner lines ("Target directory: …"), the per
//! repository header ("Working directory <name>") and the end-of-run summary.

use std::time::Duration;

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

/// How long a run took, rounded to what is useful to read: "0.4s", "1.2s", "12s",
/// "2m 05s", "1h 02m 03s".
pub fn format_duration(elapsed: Duration) -> String {
    let millis = elapsed.as_millis();
    // Under ten seconds tenths are shown (0.4s, 1.2s); from ten seconds on, whole seconds
    // are enough (12s). Rounding can carry into the next unit: 9.96s is 10s.
    let tenths = (millis + 50) / 100;
    if tenths < 100 {
        return format!("{}.{}s", tenths / 10, tenths % 10);
    }
    let seconds = (millis + 500) / 1000;
    if seconds < 60 {
        format!("{seconds}s")
    } else if seconds < 3600 {
        format!("{}m {:02}s", seconds / 60, seconds % 60)
    } else {
        format!(
            "{}h {:02}m {:02}s",
            seconds / 3600,
            (seconds % 3600) / 60,
            seconds % 60
        )
    }
}

/// "Summary: X done, Y failed, Z skipped in 1.2s" (failed in red only when there were failures).
pub fn summary_line(counts: &Counts, elapsed: Duration) -> String {
    let failed = format!("{} failed", counts.failed);
    let failed = if counts.failed > 0 {
        color::paint(RED, failed)
    } else {
        failed
    };
    format!(
        "Summary: {}, {failed}, {} in {}",
        color::paint(GREEN, format!("{} done", counts.done)),
        color::paint(YELLOW, format!("{} skipped", counts.skipped)),
        format_duration(elapsed),
    )
}

/// Print a blank line and the summary; [`Error::RepoFailures`] (exit 3) when any failed.
pub fn finish(counts: &Counts, elapsed: Duration) -> Result<()> {
    println!("\n{}", summary_line(counts, elapsed));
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
            summary_line(&counts, Duration::from_millis(400)),
            "Summary: 1 done, 0 failed, 2 skipped in 0.4s"
        );
    }

    #[test]
    fn summary_keeps_the_counts_prefix() {
        let counts = Counts {
            done: 2,
            ..Counts::default()
        };
        let line = summary_line(&counts, Duration::from_secs(12));
        // Existing checks look for the counts text with `contains`.
        assert!(line.starts_with("Summary: 2 done, 0 failed, 0 skipped"));
        assert_eq!(line, "Summary: 2 done, 0 failed, 0 skipped in 12s");
    }

    #[test]
    fn duration_under_ten_seconds_shows_tenths() {
        assert_eq!(format_duration(Duration::ZERO), "0.0s");
        assert_eq!(format_duration(Duration::from_millis(400)), "0.4s");
        assert_eq!(format_duration(Duration::from_millis(1_200)), "1.2s");
        assert_eq!(format_duration(Duration::from_millis(9_949)), "9.9s");
        // Rounding can carry into the whole-seconds range.
        assert_eq!(format_duration(Duration::from_millis(9_960)), "10s");
    }

    #[test]
    fn duration_seconds_are_whole_numbers() {
        assert_eq!(format_duration(Duration::from_secs(10)), "10s");
        assert_eq!(format_duration(Duration::from_secs(12)), "12s");
        assert_eq!(format_duration(Duration::from_millis(12_499)), "12s");
        assert_eq!(format_duration(Duration::from_millis(59_500)), "1m 00s");
    }

    #[test]
    fn duration_minutes_and_hours() {
        assert_eq!(format_duration(Duration::from_secs(60)), "1m 00s");
        assert_eq!(format_duration(Duration::from_secs(125)), "2m 05s");
        assert_eq!(format_duration(Duration::from_secs(3_599)), "59m 59s");
        assert_eq!(
            format_duration(Duration::from_millis(3_599_500)),
            "1h 00m 00s"
        );
        assert_eq!(format_duration(Duration::from_secs(3_723)), "1h 02m 03s");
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
