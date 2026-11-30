//! The confirmation prompt for commands that change or delete things (ported from
//! lib/confirm.sh): "<question> [y/N]", only y/Y/yes (any case) is a yes.

use std::io::{self, BufRead, IsTerminal, Write};

use crate::error::{Error, Result};

/// Ask `question [y/N]` on the terminal and return only on a yes. `assume_yes` (`--yes`)
/// returns at once. Without a terminal on stdin: [`Error::NoTerminal`] (exit 2,
/// "Not running in a terminal. Re-run with --yes to <verb>. Nothing was <past>."); any other
/// answer: [`Error::Declined`] (exit 1, "Aborted. Nothing was <past>.").
pub fn confirm(question: &str, verb: &str, past: &str, assume_yes: bool) -> Result<()> {
    let stdin = io::stdin();
    let is_tty = stdin.is_terminal();
    crate::ui::progress::suspend(|| {
        confirm_with(
            question,
            verb,
            past,
            assume_yes,
            is_tty,
            &mut stdin.lock(),
            &mut io::stdout(),
        )
    })
}

/// [`confirm`] with explicit input, output and terminal check (for tests).
pub fn confirm_with(
    question: &str,
    verb: &str,
    past: &str,
    assume_yes: bool,
    is_terminal: bool,
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> Result<()> {
    if assume_yes {
        return Ok(());
    }
    if !is_terminal {
        return Err(Error::NoTerminal(format!(
            "Not running in a terminal. Re-run with --yes to {verb}. Nothing was {past}."
        )));
    }
    write!(output, "{question} [y/N] ")?;
    output.flush()?;
    let mut answer = String::new();
    input.read_line(&mut answer)?;
    if is_yes(&answer) {
        Ok(())
    } else {
        Err(Error::Declined(format!("Aborted. Nothing was {past}.")))
    }
}

/// y, Y or yes in any case (surrounding whitespace ignored, as `read` did).
pub fn is_yes(answer: &str) -> bool {
    let answer = answer.trim();
    answer == "y" || answer == "Y" || answer.eq_ignore_ascii_case("yes")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(answer: &str, tty: bool, yes: bool) -> (Result<()>, String) {
        let mut out = Vec::new();
        let r = confirm_with(
            "Delete?",
            "delete",
            "deleted",
            yes,
            tty,
            &mut answer.as_bytes(),
            &mut out,
        );
        (r, String::from_utf8(out).unwrap())
    }

    #[test]
    fn yes_answers() {
        for a in ["y\n", "Y\n", "yes\n", "YeS\r\n", "y", " y \n"] {
            let (r, out) = ask(a, true, false);
            assert!(r.is_ok(), "{a:?}");
            assert_eq!(out, "Delete? [y/N] ");
        }
    }

    #[test]
    fn anything_else_declines() {
        for a in ["n\n", "\n", "", "y y\n", "yess\n"] {
            let e = ask(a, true, false).0.unwrap_err();
            assert_eq!(e.exit_code(), 1);
            assert_eq!(e.to_string(), "Aborted. Nothing was deleted.");
        }
    }

    #[test]
    fn no_terminal() {
        let (r, out) = ask("y\n", false, false);
        let e = r.unwrap_err();
        assert_eq!(e.exit_code(), 2);
        assert_eq!(
            e.to_string(),
            "Not running in a terminal. Re-run with --yes to delete. Nothing was deleted."
        );
        assert!(out.is_empty());
    }

    #[test]
    fn assume_yes_skips_the_question() {
        let (r, out) = ask("", false, true);
        assert!(r.is_ok());
        assert!(out.is_empty());
    }
}
