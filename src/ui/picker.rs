//! The checkbox picker for choosing repositories (ported from lib/select.sh).
//!
//! Nothing is ticked at first and the cursor starts on the first available row. Up/Down or k/j
//! move, Space toggles the current row, `a` ticks every available row (or unticks them all when
//! all are ticked), Enter confirms and `q` or Esc cancels. A disabled row is drawn dimmed with
//! its reason and cannot be ticked.
//!
//! [`PickerState::apply_key`] is the pure state machine; [`pick`] does the terminal I/O
//! (crossterm raw mode, drawing on stdout).

use std::io::{self, Write};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use crossterm::{cursor, execute, queue, terminal};

use crate::error::Result;
use crate::ui::color;

/// One row of the picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    /// Why the row cannot be ticked; `None` when it can.
    pub disabled: Option<String>,
}

impl Choice {
    /// A row that can be ticked.
    pub fn available(label: impl Into<String>) -> Self {
        Choice {
            label: label.into(),
            disabled: None,
        }
    }

    /// A row that cannot be ticked, with the reason.
    pub fn disabled(label: impl Into<String>, reason: impl Into<String>) -> Self {
        Choice {
            label: label.into(),
            disabled: Some(reason.into()),
        }
    }
}

/// A key, as the picker understands it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Toggle,
    ToggleAll,
    Confirm,
    Cancel,
    Other,
}

impl Key {
    /// Map a terminal key event.
    pub fn from_event(event: &KeyEvent) -> Key {
        match event.code {
            KeyCode::Char('c') if event.modifiers.contains(KeyModifiers::CONTROL) => Key::Cancel,
            KeyCode::Up | KeyCode::Char('k') => Key::Up,
            KeyCode::Down | KeyCode::Char('j') => Key::Down,
            KeyCode::Char(' ') => Key::Toggle,
            KeyCode::Char('a') => Key::ToggleAll,
            KeyCode::Enter => Key::Confirm,
            KeyCode::Char('q') | KeyCode::Esc => Key::Cancel,
            _ => Key::Other,
        }
    }
}

/// What the picker does after a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Keep going (redraw).
    Continue,
    /// Done: the ticked rows' indexes in order (empty when cancelled or nothing was ticked).
    Finish(Vec<usize>),
}

/// The picker's state: rows, ticks and cursor.
#[derive(Debug, Clone)]
pub struct PickerState {
    choices: Vec<Choice>,
    ticked: Vec<bool>,
    cursor: usize,
}

impl PickerState {
    /// Nothing ticked, cursor on the first available row (or the first row).
    pub fn new(choices: Vec<Choice>) -> Self {
        let cursor = choices
            .iter()
            .position(|c| c.disabled.is_none())
            .unwrap_or(0);
        PickerState {
            ticked: vec![false; choices.len()],
            choices,
            cursor,
        }
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// The ticked rows' indexes in order.
    pub fn ticked(&self) -> Vec<usize> {
        (0..self.choices.len())
            .filter(|&i| self.ticked[i])
            .collect()
    }

    fn available(&self, i: usize) -> bool {
        self.choices.get(i).is_some_and(|c| c.disabled.is_none())
    }

    /// Apply one key.
    pub fn apply_key(&mut self, key: Key) -> Step {
        match key {
            Key::Up => self.cursor = self.cursor.saturating_sub(1),
            Key::Down => {
                if self.cursor + 1 < self.choices.len() {
                    self.cursor += 1;
                }
            }
            Key::Toggle => {
                if self.available(self.cursor) {
                    self.ticked[self.cursor] = !self.ticked[self.cursor];
                }
            }
            Key::ToggleAll => {
                let any_unticked =
                    (0..self.choices.len()).any(|i| self.available(i) && !self.ticked[i]);
                for i in 0..self.choices.len() {
                    if self.available(i) {
                        self.ticked[i] = any_unticked;
                    }
                }
            }
            Key::Confirm => return Step::Finish(self.ticked()),
            Key::Cancel => return Step::Finish(Vec::new()),
            Key::Other => {}
        }
        Step::Continue
    }

    /// The frame: title, key help, one line per row (colour when `color`).
    pub fn render_lines(&self, title: &str, color: bool) -> Vec<String> {
        let mut lines = vec![
            title.to_string(),
            "  Up/Down or k/j: move, Space: tick, a: all, Enter: confirm, q: cancel".to_string(),
        ];
        for (i, choice) in self.choices.iter().enumerate() {
            let pointer = if i == self.cursor { "> " } else { "  " };
            let line = match &choice.disabled {
                Some(reason) => color::paint_if(
                    color,
                    color::DIM,
                    format!("{pointer}[-] {} ({reason})", choice.label),
                ),
                None => {
                    let mark = if self.ticked[i] { 'x' } else { ' ' };
                    format!("{pointer}[{mark}] {}", choice.label)
                }
            };
            lines.push(line);
        }
        lines
    }
}

/// Show the picker on the terminal and return the ticked rows' indexes (empty when cancelled
/// or nothing was ticked). The caller checks that stdin and stdout are terminals first.
pub fn pick(title: &str, choices: Vec<Choice>) -> Result<Vec<usize>> {
    crate::ui::progress::suspend(|| pick_on_terminal(title, choices))
}

fn pick_on_terminal(title: &str, choices: Vec<Choice>) -> Result<Vec<usize>> {
    let mut state = PickerState::new(choices);
    let mut stdout = io::stdout();
    let _guard = RawMode::enter()?;
    let mut drawn = 0u16;
    loop {
        let lines = state.render_lines(title, color::enabled());
        if drawn > 0 {
            queue!(stdout, cursor::MoveUp(drawn))?;
        }
        for line in &lines {
            queue!(stdout, terminal::Clear(terminal::ClearType::CurrentLine))?;
            write!(stdout, "\r{line}\r\n")?;
        }
        stdout.flush()?;
        drawn = u16::try_from(lines.len()).unwrap_or(u16::MAX);
        let key = match event::read()? {
            Event::Key(k) if k.kind != KeyEventKind::Release => Key::from_event(&k),
            _ => continue,
        };
        if let Step::Finish(ticked) = state.apply_key(key) {
            return Ok(ticked);
        }
    }
}

/// Raw mode with a hidden cursor, undone on drop (also on errors and panics).
struct RawMode;

impl RawMode {
    fn enter() -> Result<RawMode> {
        terminal::enable_raw_mode()?;
        execute!(io::stdout(), cursor::Hide)?;
        Ok(RawMode)
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        let _ = execute!(io::stdout(), cursor::Show);
        let _ = terminal::disable_raw_mode();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> PickerState {
        PickerState::new(vec![
            Choice::disabled("alpha", "already has feat"),
            Choice::available("beta"),
            Choice::available("gamma"),
        ])
    }

    #[test]
    fn cursor_starts_on_first_available() {
        assert_eq!(state().cursor(), 1);
        let all_disabled = PickerState::new(vec![Choice::disabled("a", "x")]);
        assert_eq!(all_disabled.cursor(), 0);
    }

    #[test]
    fn move_and_tick() {
        let mut s = state();
        assert_eq!(s.apply_key(Key::Down), Step::Continue);
        assert_eq!(s.apply_key(Key::Down), Step::Continue); // stays on the last row
        assert_eq!(s.cursor(), 2);
        s.apply_key(Key::Toggle);
        assert_eq!(s.apply_key(Key::Confirm), Step::Finish(vec![2]));
    }

    #[test]
    fn disabled_rows_cannot_be_ticked() {
        let mut s = state();
        s.apply_key(Key::Up);
        s.apply_key(Key::Up);
        assert_eq!(s.cursor(), 0);
        s.apply_key(Key::Toggle);
        assert!(s.ticked().is_empty());
    }

    #[test]
    fn toggle_all_available() {
        let mut s = state();
        s.apply_key(Key::Toggle); // beta
        s.apply_key(Key::ToggleAll); // gamma unticked -> tick all available
        assert_eq!(s.ticked(), [1, 2]);
        s.apply_key(Key::ToggleAll); // all ticked -> untick all
        assert!(s.ticked().is_empty());
    }

    #[test]
    fn cancel_and_empty_confirm_return_nothing() {
        let mut s = state();
        s.apply_key(Key::Toggle);
        assert_eq!(s.clone().apply_key(Key::Cancel), Step::Finish(vec![]));
        let mut fresh = state();
        assert_eq!(fresh.apply_key(Key::Confirm), Step::Finish(vec![]));
        assert_eq!(s.apply_key(Key::Other), Step::Continue);
    }

    #[test]
    fn keys_map_like_the_bash_picker() {
        let k = |code| Key::from_event(&KeyEvent::new(code, KeyModifiers::NONE));
        assert_eq!(k(KeyCode::Char('k')), Key::Up);
        assert_eq!(k(KeyCode::Up), Key::Up);
        assert_eq!(k(KeyCode::Char('j')), Key::Down);
        assert_eq!(k(KeyCode::Down), Key::Down);
        assert_eq!(k(KeyCode::Char(' ')), Key::Toggle);
        assert_eq!(k(KeyCode::Char('a')), Key::ToggleAll);
        assert_eq!(k(KeyCode::Enter), Key::Confirm);
        assert_eq!(k(KeyCode::Char('q')), Key::Cancel);
        assert_eq!(k(KeyCode::Esc), Key::Cancel);
        assert_eq!(k(KeyCode::Char('x')), Key::Other);
        let ctrl_c = KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(Key::from_event(&ctrl_c), Key::Cancel);
    }

    #[test]
    fn frame() {
        let mut s = state();
        s.apply_key(Key::Toggle);
        assert_eq!(
            s.render_lines("Select repositories", false),
            [
                "Select repositories",
                "  Up/Down or k/j: move, Space: tick, a: all, Enter: confirm, q: cancel",
                "  [-] alpha (already has feat)",
                "> [x] beta",
                "  [ ] gamma",
            ]
        );
    }
}
