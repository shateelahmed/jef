//! Run a job for every repository with up to N workers (`std::thread::scope`).
//!
//! With more than one worker each job writes into a buffered [`Out`]; buffers are printed in
//! repository order as soon as every earlier repository has finished. With one worker the jobs
//! run inline on a streaming [`Out`], so output appears as it happens. A progress line
//! ("N/M repositories") is drawn on stderr only when asked for and stderr is a terminal.

use std::io::{self, IsTerminal, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use crate::out::Out;

/// What happened in one repository, for the summary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The operation succeeded (with `--dry-run`: would be performed).
    Done,
    /// A git command failed or the repository could not be prepared.
    Failed,
    /// The operation does not apply to this repository.
    Skipped,
}

/// Runs jobs over a list of items.
#[derive(Debug, Clone, Copy)]
pub struct Parallel {
    jobs: usize,
    progress: bool,
}

impl Parallel {
    /// A runner with `jobs` workers (at least 1).
    pub fn new(jobs: usize) -> Self {
        Parallel {
            jobs: jobs.max(1),
            progress: false,
        }
    }

    /// Draw a progress line on stderr while buffered jobs run (only when stderr is a terminal).
    pub fn with_progress(mut self, on: bool) -> Self {
        self.progress = on;
        self
    }

    /// The number of workers.
    pub fn jobs(&self) -> usize {
        self.jobs
    }

    /// Run `job` for every item and return the results in item order. Output written to the
    /// job's [`Out`] reaches stdout in item order (streamed when there is one worker).
    pub fn run<T, R, F>(&self, items: &[T], job: F) -> Vec<R>
    where
        T: Sync,
        R: Send,
        F: Fn(&T, &mut Out) -> R + Sync,
    {
        if self.jobs == 1 || items.len() <= 1 {
            return items
                .iter()
                .map(|item| job(item, &mut Out::streaming()))
                .collect();
        }
        let progress = Progress::new(self.progress && io::stderr().is_terminal(), items.len());
        self.run_buffered(items, &job, |text| progress.print(text), || progress.tick())
    }

    /// The worker pool: `emit` gets each item's output in order, `tick` each completion.
    fn run_buffered<T, R, F>(
        &self,
        items: &[T],
        job: &F,
        mut emit: impl FnMut(&str),
        mut tick: impl FnMut(),
    ) -> Vec<R>
    where
        T: Sync,
        R: Send,
        F: Fn(&T, &mut Out) -> R + Sync,
    {
        let next = AtomicUsize::new(0);
        let (tx, rx) = mpsc::channel::<(usize, R, String)>();
        let mut results: Vec<Option<R>> = items.iter().map(|_| None).collect();
        let mut pending: Vec<Option<String>> = items.iter().map(|_| None).collect();
        std::thread::scope(|scope| {
            for _ in 0..self.jobs.min(items.len()) {
                let tx = tx.clone();
                let next = &next;
                scope.spawn(move || loop {
                    let i = next.fetch_add(1, Ordering::SeqCst);
                    let Some(item) = items.get(i) else { break };
                    let mut out = Out::buffered();
                    let result = job(item, &mut out);
                    if tx.send((i, result, out.into_string())).is_err() {
                        break;
                    }
                });
            }
            drop(tx);
            let mut printed = 0;
            for (i, result, text) in rx {
                results[i] = Some(result);
                pending[i] = Some(text);
                tick();
                while let Some(text) = pending.get_mut(printed).and_then(Option::take) {
                    emit(&text);
                    printed += 1;
                }
            }
        });
        results
            .into_iter()
            .map(|r| r.expect("every job reports a result"))
            .collect()
    }
}

/// The optional "N/M repositories" line on stderr.
struct Progress {
    enabled: bool,
    total: usize,
    finished: std::cell::Cell<usize>,
}

impl Progress {
    fn new(enabled: bool, total: usize) -> Self {
        let p = Progress {
            enabled,
            total,
            finished: std::cell::Cell::new(0),
        };
        p.draw();
        p
    }

    fn draw(&self) {
        if self.enabled {
            let _ = write!(
                io::stderr(),
                "\r\x1b[2K{}/{} repositories",
                self.finished.get(),
                self.total
            );
            let _ = io::stderr().flush();
        }
    }

    fn clear(&self) {
        if self.enabled {
            let _ = write!(io::stderr(), "\r\x1b[2K");
            let _ = io::stderr().flush();
        }
    }

    fn tick(&self) {
        self.finished.set(self.finished.get() + 1);
        self.draw();
    }

    /// Print a block on stdout without mixing it into the progress line.
    fn print(&self, text: &str) {
        if text.is_empty() {
            return;
        }
        self.clear();
        let mut stdout = io::stdout().lock();
        let _ = stdout
            .write_all(text.as_bytes())
            .and_then(|()| stdout.flush());
        self.draw();
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        self.clear();
    }
}

/// Done / failed / skipped counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub done: usize,
    pub failed: usize,
    pub skipped: usize,
}

impl Counts {
    /// Count one outcome.
    pub fn add(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Done => self.done += 1,
            Outcome::Failed => self.failed += 1,
            Outcome::Skipped => self.skipped += 1,
        }
    }
}

impl FromIterator<Outcome> for Counts {
    fn from_iter<I: IntoIterator<Item = Outcome>>(iter: I) -> Self {
        let mut counts = Counts::default();
        iter.into_iter().for_each(|o| counts.add(o));
        counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::Duration;

    #[test]
    fn results_in_order_with_many_workers() {
        let items: Vec<u64> = (0..20).collect();
        let emitted = Mutex::new(Vec::new());
        let results = Parallel::new(4).run_buffered(
            &items,
            &|n: &u64, out: &mut Out| {
                std::thread::sleep(Duration::from_millis((20 - n) % 7));
                out.line(n);
                n * 2
            },
            |text| emitted.lock().unwrap().push(text.to_string()),
            || {},
        );
        assert_eq!(results, items.iter().map(|n| n * 2).collect::<Vec<_>>());
        let expected: Vec<String> = items.iter().map(|n| format!("{n}\n")).collect();
        assert_eq!(*emitted.lock().unwrap(), expected);
    }

    #[test]
    fn output_is_printed_before_later_jobs_finish() {
        // item 0 finishes at once, item 1 waits until item 0's output was emitted
        let emitted = Mutex::new(Vec::<String>::new());
        let first_out = std::sync::Barrier::new(2);
        let items = [0, 1];
        Parallel::new(2).run_buffered(
            &items,
            &|n: &i32, out: &mut Out| {
                if *n == 1 {
                    first_out.wait();
                }
                out.print(n);
            },
            |text| {
                emitted.lock().unwrap().push(text.to_string());
                if text == "0" {
                    first_out.wait();
                }
            },
            || {},
        );
        assert_eq!(*emitted.lock().unwrap(), ["0", "1"]);
    }

    #[test]
    fn one_worker_runs_inline() {
        let main = std::thread::current().id();
        let items = [1, 2, 3];
        let ids = Parallel::new(1).run(&items, |_, out| {
            assert!(out.is_streaming());
            std::thread::current().id()
        });
        assert!(ids.iter().all(|id| *id == main));
    }

    #[test]
    fn counts() {
        let c: Counts = [
            Outcome::Done,
            Outcome::Failed,
            Outcome::Done,
            Outcome::Skipped,
        ]
        .into_iter()
        .collect();
        assert_eq!(
            c,
            Counts {
                done: 2,
                failed: 1,
                skipped: 1
            }
        );
        assert_eq!(Parallel::new(0).jobs(), 1);
    }
}
