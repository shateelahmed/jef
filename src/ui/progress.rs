//! The progress line on stderr: a spinner, a bar, "N/M" and the repositories being worked on,
//! for example `⠹ [██████░░░░░░░░░░░░░░] 3/10 api, web`.
//!
//! It is drawn only while [`Parallel::run`](crate::parallel::Parallel::run) works through the
//! repositories, only when stderr is a terminal, and not with `--no-progress` or `TERM=dumb`.
//! Everything jef prints to stdout meanwhile goes through [`write_stdout`], which clears the
//! line first and draws it again after, so the two never mix. A child process that writes to
//! the terminal itself (streamed git, `exec`, `migrate`) runs inside [`suspend`], and so do
//! questions; the line is hidden until it ends.

use std::io::{self, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::Duration;

use crossterm::{cursor, queue, style, terminal};

const SPINNER: [char; 10] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'];
const BAR_WIDTH: usize = 20;
const TICK: Duration = Duration::from_millis(80);

static DISABLED: AtomicBool = AtomicBool::new(false);
static STATE: Mutex<Option<State>> = Mutex::new(None);

/// Never draw the progress line (`--no-progress`).
pub fn disable() {
    DISABLED.store(true, Ordering::SeqCst);
}

/// What the line shows.
#[derive(Debug, Default)]
struct State {
    total: usize,
    finished: usize,
    running: Vec<String>,
    frame: usize,
    /// Nesting depth of [`suspend`]; nothing is drawn while above 0.
    paused: usize,
    /// Whether the line is on the screen now.
    drawn: bool,
    /// Whether the last text written to stdout ended a line. The progress line is drawn only
    /// then: clearing it would also wipe the start of an unfinished line.
    mid_line: bool,
}

/// The progress line while it is shown; dropping it removes the line.
#[must_use]
pub struct Progress {
    stop: Arc<AtomicBool>,
    ticker: Option<JoinHandle<()>>,
}

/// Show the progress line for `total` repositories, when stderr is a terminal and progress is
/// not turned off. `None` when nothing is shown (also when a line is already up).
pub fn start(total: usize) -> Option<Progress> {
    if DISABLED.load(Ordering::SeqCst)
        || total == 0
        || !io::stderr().is_terminal()
        || std::env::var_os("TERM").is_some_and(|t| t == "dumb")
    {
        return None;
    }
    {
        let mut state = lock();
        if state.is_some() {
            return None;
        }
        *state = Some(State {
            total,
            ..State::default()
        });
        redraw(&mut state);
    }
    let stop = Arc::new(AtomicBool::new(false));
    let ticker = {
        let stop = Arc::clone(&stop);
        std::thread::spawn(move || {
            while !stop.load(Ordering::SeqCst) {
                std::thread::sleep(TICK);
                let mut state = lock();
                if let Some(s) = state.as_mut() {
                    s.frame = s.frame.wrapping_add(1);
                }
                redraw(&mut state);
            }
        })
    };
    Some(Progress {
        stop,
        ticker: Some(ticker),
    })
}

impl Drop for Progress {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(ticker) = self.ticker.take() {
            let _ = ticker.join();
        }
        let mut state = lock();
        clear(&mut state);
        *state = None;
    }
}

/// Work on `name` started.
pub fn started(name: &str) {
    let mut state = lock();
    if let Some(s) = state.as_mut() {
        s.running.push(name.to_string());
    }
    redraw(&mut state);
}

/// Work on `name` finished.
pub fn finished(name: &str) {
    let mut state = lock();
    if let Some(s) = state.as_mut() {
        if let Some(i) = s.running.iter().position(|n| n == name) {
            s.running.remove(i);
        }
        s.finished = (s.finished + 1).min(s.total);
    }
    redraw(&mut state);
}

/// Write `bytes` to stdout without mixing them into the progress line. A closed stdout (e.g.
/// piped into head) is ignored.
pub fn write_stdout(bytes: &[u8]) {
    let mut state = lock();
    clear(&mut state);
    let mut stdout = io::stdout().lock();
    let _ = stdout.write_all(bytes).and_then(|()| stdout.flush());
    drop(stdout);
    if let (Some(s), Some(last)) = (state.as_mut(), bytes.last()) {
        s.mid_line = *last != b'\n';
    }
    redraw(&mut state);
}

/// Run `f` with the progress line hidden: for child processes that write to the terminal
/// themselves, and for questions.
pub fn suspend<R>(f: impl FnOnce() -> R) -> R {
    {
        let mut state = lock();
        clear(&mut state);
        if let Some(s) = state.as_mut() {
            s.paused += 1;
        }
    }
    let result = f();
    let mut state = lock();
    if let Some(s) = state.as_mut() {
        s.paused = s.paused.saturating_sub(1);
    }
    redraw(&mut state);
    result
}

fn lock() -> MutexGuard<'static, Option<State>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

fn clear(state: &mut Option<State>) {
    if let Some(s) = state.as_mut() {
        if s.drawn {
            let mut stderr = io::stderr().lock();
            let _ = queue!(
                stderr,
                cursor::MoveToColumn(0),
                terminal::Clear(terminal::ClearType::CurrentLine)
            );
            let _ = stderr.flush();
            s.drawn = false;
        }
    }
}

fn redraw(state: &mut Option<State>) {
    let Some(s) = state.as_mut() else { return };
    if s.paused > 0 || s.mid_line {
        return;
    }
    // some terminals (and pseudo-terminals) report no size
    let width = match terminal::size() {
        Ok((w, _)) if w >= 20 => usize::from(w),
        _ => 80,
    };
    let line = render(s, width);
    let mut stderr = io::stderr().lock();
    let _ = queue!(
        stderr,
        cursor::MoveToColumn(0),
        terminal::Clear(terminal::ClearType::CurrentLine),
        style::Print(line)
    );
    let _ = stderr.flush();
    s.drawn = true;
}

/// The line for a terminal `width` columns wide, cut so it never wraps.
fn render(s: &State, width: usize) -> String {
    let filled = (s.finished * BAR_WIDTH)
        .checked_div(s.total)
        .unwrap_or(0)
        .min(BAR_WIDTH);
    let mut line = format!(
        "{} [{}{}] {}/{}",
        SPINNER[s.frame % SPINNER.len()],
        "█".repeat(filled),
        "░".repeat(BAR_WIDTH - filled),
        s.finished,
        s.total
    );
    if !s.running.is_empty() {
        line.push(' ');
        line.push_str(&s.running.join(", "));
    }
    let max = width.saturating_sub(1);
    if line.chars().count() > max {
        line = line.chars().take(max.saturating_sub(1)).collect();
        line.push('…');
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(total: usize, finished: usize, running: &[&str]) -> State {
        State {
            total,
            finished,
            running: running.iter().map(|s| s.to_string()).collect(),
            ..State::default()
        }
    }

    #[test]
    fn line_shows_spinner_bar_count_and_running() {
        assert_eq!(
            render(&state(10, 5, &["api", "web"]), 80),
            "⠋ [██████████░░░░░░░░░░] 5/10 api, web"
        );
        assert_eq!(
            render(&state(4, 0, &[]), 80),
            "⠋ [░░░░░░░░░░░░░░░░░░░░] 0/4"
        );
        assert_eq!(
            render(&state(4, 4, &[]), 80),
            "⠋ [████████████████████] 4/4"
        );
    }

    #[test]
    fn line_never_wraps() {
        let line = render(
            &state(3, 1, &["a-very-long-repository-name", "another-one"]),
            40,
        );
        assert_eq!(line.chars().count(), 39);
        assert!(line.ends_with('…'));
    }

    #[test]
    fn spinner_turns() {
        let mut s = state(1, 0, &[]);
        s.frame = 1;
        assert!(render(&s, 80).starts_with('⠙'));
    }

    #[test]
    fn nothing_without_a_terminal() {
        // cargo test captures stderr, so it is not a terminal
        if !io::stderr().is_terminal() {
            assert!(start(3).is_none());
        }
    }
}
