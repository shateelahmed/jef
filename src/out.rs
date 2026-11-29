//! Where a per-repository job writes its output: straight to stdout (streaming, `-j 1`) or into
//! a buffer that the parallel runner prints in repository order.

use std::fmt::{self, Display, Write as _};
use std::io::{self, Write};

/// A job's output sink. Use [`Out::line`] / [`Out::print`], or `write!` through [`fmt::Write`].
#[derive(Debug)]
pub struct Out {
    buffer: Option<String>,
}

impl Out {
    /// Write straight to stdout.
    pub fn streaming() -> Self {
        Out { buffer: None }
    }

    /// Collect into a string (see [`Out::into_string`]).
    pub fn buffered() -> Self {
        Out {
            buffer: Some(String::new()),
        }
    }

    /// True when writes go straight to stdout (so child processes may inherit it).
    pub fn is_streaming(&self) -> bool {
        self.buffer.is_none()
    }

    /// Write text as is.
    pub fn print(&mut self, text: impl Display) {
        let _ = write!(self, "{text}");
    }

    /// Write text and a newline.
    pub fn line(&mut self, text: impl Display) {
        let _ = writeln!(self, "{text}");
    }

    /// What was collected (empty when streaming).
    pub fn into_string(self) -> String {
        self.buffer.unwrap_or_default()
    }
}

impl fmt::Write for Out {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        match &mut self.buffer {
            Some(buffer) => buffer.push_str(s),
            None => {
                let mut stdout = io::stdout().lock();
                // A closed stdout (e.g. piped into head) is not worth failing a git run for.
                let _ = stdout.write_all(s.as_bytes()).and_then(|()| stdout.flush());
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buffered_collects() {
        let mut out = Out::buffered();
        out.line("a");
        out.print(1);
        assert!(!out.is_streaming());
        assert_eq!(out.into_string(), "a\n1");
    }

    #[test]
    fn streaming_keeps_nothing() {
        let out = Out::streaming();
        assert!(out.is_streaming());
        assert_eq!(out.into_string(), "");
    }
}
