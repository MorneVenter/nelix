//! Measures the `nlx` binary the way a person feels it: the harness starts it in a
//! pseudo-terminal, sends keys and times the frames that come back.
//!
//! Recorded results and the targets are in `docs/performance.md`.

use crate::{DynError, path::project_root};
use rustix::{
    event::{PollFd, PollFlags, Timespec, poll},
    fs::OFlags,
    pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt},
    termios::{Winsize, tcsetwinsize},
};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

/// Nelix ends every frame with this once the terminal says that it supports it.
const END_OF_FRAME: &[u8] = b"\x1b[?2026l";
const DEVICE_ATTRIBUTES_QUERY: &[u8] = b"\x1b[c";
/// Says that synchronized output is supported, then answers the device attributes query.
const TERMINAL_REPLY: &[u8] = b"\x1b[?2026;2$y\x1b[?62c";

const TIMEOUT: Duration = Duration::from_secs(60);
/// When to stop repeating a slow key press.
const TIME_LIMIT: Duration = Duration::from_secs(4);
/// How long the editor has to be silent before the next key is sent.
const QUIET: Duration = Duration::from_millis(20);

/// How long the editor has to be silent before it counts as done with the first screen.
const SETTLED: Duration = Duration::from_millis(500);

/// A result has to be slower than the baseline by both of these to count as a regression, so
/// that noise in a very fast measurement doesn't.
const REGRESSION_FACTOR: f64 = 1.5;
const REGRESSION_MARGIN: f64 = 3.0;
/// How often to measure at most when something looks slower. A few key presses decide some results,
/// so noise can affect several rounds in a row.
const ROUNDS: usize = 6;

struct Measurement {
    name: &'static str,
    unit: &'static str,
    value: f64,
}

/// An editor running in a pseudo-terminal.
struct Session {
    child: Child,
    terminal: File,
    started: Instant,
    /// When output last arrived, so that searching it doesn't count towards a result.
    last_read: Instant,
    /// Output that hasn't been searched yet.
    pending: Vec<u8>,
}

impl Session {
    fn start(nlx: &Path, home: &Path, file: &Path) -> Result<Self, DynError> {
        let terminal = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY)?;
        grantpt(&terminal)?;
        unlockpt(&terminal)?;
        let name = ptsname(&terminal, Vec::new())?;
        tcsetwinsize(
            &terminal,
            Winsize {
                ws_row: 50,
                ws_col: 160,
                ws_xpixel: 0,
                ws_ypixel: 0,
            },
        )?;
        let tty = OpenOptions::new()
            .read(true)
            .write(true)
            .open(name.to_str()?)?;

        let started = Instant::now();
        let child = Command::new(nlx)
            .arg("--config")
            .arg(home.join("config.toml"))
            .arg(file)
            .env("HOME", home)
            .env("XDG_CONFIG_HOME", home.join("config"))
            .env("XDG_CACHE_HOME", home.join("cache"))
            .env("XDG_DATA_HOME", home.join("data"))
            .env("NELIX_RUNTIME", project_root().join("runtime"))
            .env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor")
            .env_remove("CARGO_MANIFEST_DIR")
            .env_remove("TMUX")
            .stdin(tty.try_clone()?)
            .stdout(tty)
            .stderr(Stdio::null())
            .spawn()?;
        let flags = rustix::fs::fcntl_getfl(&terminal)?;
        rustix::fs::fcntl_setfl(&terminal, flags | OFlags::NONBLOCK)?;

        Ok(Self {
            child,
            terminal: File::from(terminal),
            started,
            last_read: started,
            pending: Vec::new(),
        })
    }

    /// Waits up to `timeout` for output. Returns false if there was none.
    fn read(&mut self, timeout: Duration) -> Result<bool, DynError> {
        let mut fds = [PollFd::new(&self.terminal, PollFlags::IN)];
        let ready = poll(&mut fds, Some(&Timespec::try_from(timeout)?))?;
        if ready == 0 {
            return Ok(false);
        }
        let mut buffer = [0; 64 * 1024];
        let len = self.terminal.read(&mut buffer)?;
        self.last_read = Instant::now();
        self.pending.extend_from_slice(&buffer[..len]);
        Ok(true)
    }

    /// Waits for output that ends with `needle`, and returns it.
    fn wait_for(&mut self, needle: &[u8]) -> Result<Vec<u8>, DynError> {
        let deadline = Instant::now() + TIMEOUT;
        loop {
            if let Some(start) = find(&self.pending, needle) {
                return Ok(self.pending.drain(..start + needle.len()).collect());
            }
            let now = Instant::now();
            if now >= deadline || !self.read(deadline - now)? {
                return Err("the editor didn't draw in time".into());
            }
        }
    }

    /// Discards output until the editor stops drawing.
    fn settle(&mut self) -> Result<(), DynError> {
        while self.read(QUIET)? {}
        self.pending.clear();
        Ok(())
    }

    /// Waits for the first frame and returns the time since the process started.
    fn first_frame(&mut self) -> Result<f64, DynError> {
        self.wait_for(DEVICE_ATTRIBUTES_QUERY)?;
        self.terminal.write_all(TERMINAL_REPLY)?;
        self.wait_for(END_OF_FRAME)?;
        Ok(milliseconds(self.last_read - self.started))
    }

    /// Waits for the first screen to be complete, including its colors, and returns the time since
    /// the process started.
    fn highlighted_frame(&mut self) -> Result<f64, DynError> {
        let mut complete = self.first_frame()?;
        self.pending.clear();
        while self.read(SETTLED)? {
            // A frame that only moves the cursor is much smaller.
            if self.pending.len() > 1000 {
                complete = milliseconds(self.last_read - self.started);
            }
            self.pending.clear();
        }
        Ok(complete)
    }

    /// Sends one key and returns the time until its frame is complete.
    fn press(&mut self, key: &[u8]) -> Result<f64, DynError> {
        self.settle()?;
        let start = Instant::now();
        self.terminal.write_all(key)?;
        self.wait_for(END_OF_FRAME)?;
        Ok(milliseconds(self.last_read - start))
    }

    /// Types a letter and presses Enter as soon as the letter is drawn, while the new syntax tree
    /// isn't finished. Returns the time until the frame with the new line is complete.
    fn press_enter_after_letter(&mut self) -> Result<f64, DynError> {
        self.settle()?;
        self.terminal.write_all(b"x")?;
        let typed = cursor_position(&self.wait_for(END_OF_FRAME)?);
        let start = Instant::now();
        self.terminal.write_all(b"\r")?;
        // The finished tree is drawn too, but doesn't move the cursor.
        while cursor_position(&self.wait_for(END_OF_FRAME)?) == typed {}
        Ok(milliseconds(self.last_read - start))
    }

    /// Sends each key `count` times, or fewer if that takes long, and returns the 99th
    /// percentile.
    fn press_repeatedly(&mut self, keys: &[&[u8]], count: usize) -> Result<f64, DynError> {
        let mut times = Vec::with_capacity(keys.len() * count);
        for key in keys {
            let start = Instant::now();
            for _ in 0..count {
                if start.elapsed() > TIME_LIMIT {
                    break;
                }
                times.push(self.press(key)?);
            }
        }
        Ok(percentile_99(times))
    }

    /// The most memory the process has used, in megabytes.
    fn peak_memory(&self) -> Result<f64, DynError> {
        let status = fs::read_to_string(format!("/proc/{}/status", self.child.id()))?;
        let kilobytes: f64 = status
            .lines()
            .find_map(|line| line.strip_prefix("VmHWM:"))
            .and_then(|value| value.split_whitespace().next())
            .ok_or("no memory use in /proc")?
            .parse()?;
        Ok(kilobytes / 1024.0)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// The last move of the cursor in a frame, which is where Nelix leaves it.
fn cursor_position(frame: &[u8]) -> Option<Vec<u8>> {
    let end = frame.iter().rposition(|byte| *byte == b'H')?;
    let start = frame[..end].iter().rposition(|byte| *byte == b'\x1b')?;
    Some(frame[start..end].to_vec())
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

fn percentile_99(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    values[(values.len() * 99).div_ceil(100) - 1]
}

/// The files that the measurements open.
struct Samples {
    dir: tempfile::TempDir,
    source: PathBuf,
    large: PathBuf,
    long_line: PathBuf,
}

impl Samples {
    fn create() -> Result<Self, DynError> {
        let dir = tempfile::tempdir()?;
        // Whichever language servers are installed must not affect the results.
        fs::write(
            dir.path().join("config.toml"),
            "[editor.lsp]\nenable = false\n",
        )?;
        let source = dir.path().join("source.rs");
        fs::write(&source, "fn add(left: usize, right: usize) -> usize {\n    // Add them.\n    left + right\n}\n\n".repeat(2_000))?;

        let large = dir.path().join("large.txt");
        let line = "2026-12-24T10:00:00Z INFO request handled in 12 ms by worker 7, status 200, path /index\n";
        fs::write(&large, line.repeat(200_000_000 / line.len()))?;

        let long_line = dir.path().join("minified.js");
        fs::write(
            &long_line,
            "function a(b,c){return b+c*2};".repeat(1_000_000 / 30),
        )?;

        Ok(Self {
            source,
            large,
            long_line,
            dir,
        })
    }
}

fn measure(nlx: &Path, samples: &Samples) -> Result<Vec<Measurement>, DynError> {
    let mut results = Vec::new();
    let mut record = |name, unit, value| results.push(Measurement { name, unit, value });
    let home = samples.dir.path();
    let start = |file: &Path| Session::start(nlx, home, file);

    let mut startup = Vec::new();
    for _ in 0..15 {
        startup.push(start(&samples.source)?.first_frame()?);
    }
    record("Startup", "ms", median(startup));

    let mut highlighted = Vec::new();
    for _ in 0..5 {
        highlighted.push(start(&samples.source)?.highlighted_frame()?);
    }
    record("Startup, until highlighted", "ms", median(highlighted));

    let mut session = start(&samples.source)?;
    session.first_frame()?;
    record(
        "Scrolling, by line",
        "ms",
        session.press_repeatedly(&[b"j"], 150)?,
    );
    record(
        "Scrolling, by half page",
        "ms",
        session.press_repeatedly(&[b"\x04", b"\x15"], 75)?,
    );
    session.press(b"o")?;
    record("Typing", "ms", session.press_repeatedly(&[b"x"], 150)?);
    let enter: Result<_, _> = (0..100)
        .map(|_| session.press_enter_after_letter())
        .collect();
    record("Enter", "ms", percentile_99(enter?));
    record("Memory", "MB", session.peak_memory()?);
    drop(session);

    let mut session = start(&samples.source)?;
    session.highlighted_frame()?;
    session.press(b"zF")?;
    record(
        "2,000 folds, scrolling by line",
        "ms",
        session.press_repeatedly(&[b"j"], 150)?,
    );
    record(
        "2,000 folds, scrolling by half page",
        "ms",
        session.press_repeatedly(&[b"\x04", b"\x15"], 75)?,
    );
    session.press(b"O")?;
    record(
        "2,000 folds, typing",
        "ms",
        session.press_repeatedly(&[b"x"], 100)?,
    );
    drop(session);

    let mut session = start(&samples.large)?;
    record("200 MB file, opening", "ms", session.first_frame()?);
    record(
        "200 MB file, scrolling",
        "ms",
        session.press_repeatedly(&[b"\x04"], 100)?,
    );
    session.press(b"o")?;
    record(
        "200 MB file, typing",
        "ms",
        session.press_repeatedly(&[b"x"], 100)?,
    );
    record("200 MB file, memory", "MB", session.peak_memory()?);
    drop(session);

    let mut session = start(&samples.long_line)?;
    record("1 MB line, opening", "ms", session.first_frame()?);
    session.press(b"l")?;
    record(
        "1 MB line, moving at its start",
        "ms",
        session.press_repeatedly(&[b"l"], 50)?,
    );
    session.press(b"i")?;
    record(
        "1 MB line, typing at its start",
        "ms",
        session.press_repeatedly(&[b"x"], 30)?,
    );
    session.press(b"\x1b")?;
    session.press(b"gl")?;
    record(
        "1 MB line, moving at its end",
        "ms",
        session.press_repeatedly(&[b"h"], 30)?,
    );
    session.press(b"i")?;
    record(
        "1 MB line, typing at its end",
        "ms",
        session.press_repeatedly(&[b"x"], 30)?,
    );

    Ok(results)
}

/// Measures `nlx`. With a baseline binary, measures that too and fails if `nlx` is much slower.
pub fn run(mut args: impl Iterator<Item = String>) -> Result<(), DynError> {
    let nlx = args
        .next()
        .ok_or("usage: cargo xtask bench <nlx> [<baseline nlx>]")?;
    let nlx = fs::canonicalize(nlx)?;
    let baseline = args.next().map(fs::canonicalize).transpose()?;
    let samples = Samples::create()?;

    let results = measure(&nlx, &samples)?;
    let Some(baseline) = baseline else {
        println!("| Measurement | Result |\n| --- | ---: |");
        for result in &results {
            println!("| {} | {:.1} {} |", result.name, result.value, result.unit);
        }
        return Ok(());
    };

    let mut results = results;
    let mut baselines = measure(&baseline, &samples)?;
    // Other programs can slow down a single run several times over, so a result only counts as
    // slower if it stays that way.
    for _ in 1..ROUNDS {
        if !results.iter().zip(&baselines).any(is_regression) {
            break;
        }
        keep_best(&mut results, measure(&nlx, &samples)?);
        keep_best(&mut baselines, measure(&baseline, &samples)?);
    }

    println!("| Measurement | Baseline | Result |\n| --- | ---: | ---: |");
    for (new, old) in results.iter().zip(&baselines) {
        println!(
            "| {} | {:.1} {} | {:.1} {} |",
            new.name, old.value, old.unit, new.value, new.unit
        );
    }
    let regressions: Vec<_> = results
        .iter()
        .zip(&baselines)
        .filter(|pair| is_regression(*pair))
        .map(|(new, _)| new.name)
        .collect();
    if regressions.is_empty() {
        Ok(())
    } else {
        Err(format!("much slower than the baseline: {}", regressions.join(", ")).into())
    }
}

fn is_regression((new, old): (&Measurement, &Measurement)) -> bool {
    new.value > old.value * REGRESSION_FACTOR && new.value > old.value + REGRESSION_MARGIN
}

fn keep_best(best: &mut [Measurement], again: Vec<Measurement>) {
    for (best, again) in best.iter_mut().zip(again) {
        best.value = best.value.min(again.value);
    }
}
