//! Colours. They are used only when stdout is a terminal, `NO_COLOR` is unset or empty,
//! `TERM` is not `dumb` and `--no-color` was not given; otherwise every helper returns plain text.

use std::fmt::Display;
use std::io::IsTerminal;
use std::sync::atomic::{AtomicBool, Ordering};

pub use anstyle::Style;
use anstyle::{AnsiColor, Effects};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub const GREEN: Style = AnsiColor::Green.on_default();
pub const YELLOW: Style = AnsiColor::Yellow.on_default();
pub const RED: Style = AnsiColor::Red.on_default();
pub const MAGENTA: Style = AnsiColor::Magenta.on_default();
pub const CYAN: Style = AnsiColor::Cyan.on_default();
pub const DIM: Style = Style::new().effects(Effects::DIMMED);
pub const BOLD: Style = Style::new().effects(Effects::BOLD);

/// Decide once, at startup, whether to colour (see the module docs).
pub fn init(no_color_flag: bool) {
    let env_no_color = std::env::var_os("NO_COLOR").is_some_and(|v| !v.is_empty());
    let dumb = std::env::var("TERM").is_ok_and(|t| t == "dumb");
    let on = decide(
        std::io::stdout().is_terminal(),
        no_color_flag,
        env_no_color,
        dumb,
    );
    // On Windows this switches the console to ANSI mode; elsewhere it reports None.
    let ansi_ok = !on || anstyle_query::windows::enable_ansi_colors().unwrap_or(true);
    set_enabled(on && ansi_ok);
}

/// The colour decision as a pure function.
pub fn decide(
    stdout_is_terminal: bool,
    no_color_flag: bool,
    no_color_env: bool,
    dumb_term: bool,
) -> bool {
    stdout_is_terminal && !no_color_flag && !no_color_env && !dumb_term
}

/// Turn colour on or off.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// Whether colour is on.
pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// `text` in `style` when colour is on, else plain.
pub fn paint(style: Style, text: impl Display) -> String {
    paint_if(enabled(), style, text)
}

/// `text` in `style` when `color` is true, else plain. Empty text stays empty.
pub fn paint_if(color: bool, style: Style, text: impl Display) -> String {
    let text = text.to_string();
    if !color || text.is_empty() || style == Style::new() {
        return text;
    }
    format!("{}{text}{}", style.render(), style.render_reset())
}

pub fn green(text: impl Display) -> String {
    paint(GREEN, text)
}
pub fn yellow(text: impl Display) -> String {
    paint(YELLOW, text)
}
pub fn red(text: impl Display) -> String {
    paint(RED, text)
}
pub fn magenta(text: impl Display) -> String {
    paint(MAGENTA, text)
}
pub fn cyan(text: impl Display) -> String {
    paint(CYAN, text)
}
pub fn dim(text: impl Display) -> String {
    paint(DIM, text)
}
pub fn bold(text: impl Display) -> String {
    paint(BOLD, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decision() {
        assert!(decide(true, false, false, false));
        assert!(!decide(false, false, false, false));
        assert!(!decide(true, true, false, false));
        assert!(!decide(true, false, true, false));
        assert!(!decide(true, false, false, true));
    }

    #[test]
    fn painting() {
        assert_eq!(paint_if(false, GREEN, "x"), "x");
        assert_eq!(paint_if(true, GREEN, "x"), "\x1b[32mx\x1b[0m");
        assert_eq!(paint_if(true, GREEN, ""), "");
    }
}
