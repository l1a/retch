// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live refresh loop (`-w` / `--watch`) with clean terminal restoration on interrupt.

use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);

/// Minimum allowed `--watch` refresh interval in seconds.
pub const MIN_WATCH_SECS: f64 = 0.5;

/// Validate `--watch <SECS>` and convert it to a [`Duration`].
pub fn validate_interval(secs: f64) -> anyhow::Result<Duration> {
    let invalid = || {
        anyhow::anyhow!(
            "watch interval must be a finite number >= {MIN_WATCH_SECS} seconds within supported range (got {secs})"
        )
    };
    if !(secs.is_finite() && secs >= MIN_WATCH_SECS) {
        return Err(invalid());
    }
    Duration::try_from_secs_f64(secs).map_err(|_| invalid())
}

/// RAII guard that enters the alternate terminal screen and hides the cursor while active,
/// always restoring both on drop.
struct WatchScreenGuard {
    active: bool,
}

impl WatchScreenGuard {
    fn enter(is_tty: bool, use_alt_screen: bool) -> Self {
        let active = is_tty && use_alt_screen;
        if active {
            let mut out = std::io::stdout();
            let _ = out.write_all(b"\x1b[?1049h\x1b[?25l");
            let _ = out.flush();
        }
        Self { active }
    }
}

/// Wraps a rendered frame for flicker-free TTY updates inside `--watch`.
///
/// Brackets the frame in DEC Mode 2026 synchronized output (`\x1b[?2026h`...`\x1b[?2026l`).
/// Text/Markdown frames home the cursor (`\x1b[H`), erase line tails with `\x1b[K` before each
/// newline, and clear remaining lines with `\x1b[J` so the screen never flashes blank between
/// ticks. Graphical frames delete prior Kitty placements when `is_kitty` is `true` and clear
/// the canvas before writing image escapes.
pub fn format_tty_watch_frame(frame_bytes: &[u8], is_graphical: bool, is_kitty: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(frame_bytes.len() + 64);
    out.extend_from_slice(b"\x1b[?2026h");
    if is_graphical {
        if is_kitty {
            out.extend_from_slice(b"\x1b_Ga=d,d=A\x1b\\");
        }
        out.extend_from_slice(b"\x1b[H\x1b[2J");
        out.extend_from_slice(frame_bytes);
    } else {
        out.extend_from_slice(b"\x1b[H");
        let mut start = 0usize;
        for (idx, &byte) in frame_bytes.iter().enumerate() {
            if byte == b'\n' {
                out.extend_from_slice(&frame_bytes[start..idx]);
                out.extend_from_slice(b"\x1b[K\n");
                start = idx + 1;
            }
        }
        if start < frame_bytes.len() {
            out.extend_from_slice(&frame_bytes[start..]);
            out.extend_from_slice(b"\x1b[K");
        }
        out.extend_from_slice(b"\x1b[J");
    }
    out.extend_from_slice(b"\x1b[?2026l");
    out
}

impl Drop for WatchScreenGuard {
    fn drop(&mut self) {
        if self.active {
            let mut out = std::io::stdout();
            let _ = out.write_all(b"\x1b[?25h\x1b[?1049l");
            let _ = out.flush();
        }
    }
}

#[cfg(unix)]
extern "C" fn handle_unix_signal(_sig: libc::c_int) {
    STOP_REQUESTED.store(true, Ordering::Relaxed);
}

#[cfg(windows)]
extern "system" fn handle_windows_ctrl(_ctrl_type: u32) -> i32 {
    STOP_REQUESTED.store(true, Ordering::Relaxed);
    1 // Handled cleanly so Drop runs and restores the console.
}

#[cfg(windows)]
extern "system" {
    fn SetConsoleCtrlHandler(
        handler_routine: Option<unsafe extern "system" fn(u32) -> i32>,
        add: i32,
    ) -> i32;
}

fn install_stop_handler() {
    STOP_REQUESTED.store(false, Ordering::Relaxed);
    #[cfg(unix)]
    {
        // SAFETY: `handle_unix_signal` only performs an atomic store (`Ordering::Relaxed`),
        // which is async-signal-safe per POSIX, and `SIGINT`/`SIGTERM` are standard signals.
        unsafe {
            libc::signal(
                libc::SIGINT,
                handle_unix_signal as *const () as libc::sighandler_t,
            );
            libc::signal(
                libc::SIGTERM,
                handle_unix_signal as *const () as libc::sighandler_t,
            );
        }
    }
    #[cfg(windows)]
    {
        // SAFETY: `handle_windows_ctrl` matches Win32's `PHANDLER_ROUTINE` ABI, uses only an
        // atomic store, and `add = 1` registers it for the duration of the watch loop.
        unsafe {
            SetConsoleCtrlHandler(Some(handle_windows_ctrl), 1);
        }
    }
}

/// Core watch loop, parameterized over `max_ticks` and `stop` for unit testing.
pub fn run_watch_loop(
    interval: Duration,
    max_ticks: Option<usize>,
    stop: &AtomicBool,
    tick: &mut dyn FnMut() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    const SLEEP_SLICE: Duration = Duration::from_millis(50);
    let mut count = 0usize;

    while !stop.load(Ordering::Relaxed) {
        if max_ticks.is_some_and(|max| count >= max) {
            break;
        }
        let started = Instant::now();
        tick()?;
        count += 1;

        if max_ticks.is_some_and(|max| count >= max) {
            break;
        }

        while !stop.load(Ordering::Relaxed) {
            let elapsed = started.elapsed();
            if elapsed >= interval {
                break;
            }
            std::thread::sleep((interval - elapsed).min(SLEEP_SLICE));
        }
    }
    Ok(())
}

/// Run `next_frame` repeatedly every `interval` until interrupted (`Ctrl+C` / `SIGTERM`).
///
/// Renders each complete frame into memory *before* writing to stdout, eliminating pre-probe
/// blank flashes in `--watch` mode.
pub fn run_watch(
    interval: Duration,
    use_alt_screen: bool,
    mut next_frame: impl FnMut() -> anyhow::Result<(Vec<u8>, bool, bool)>,
) -> anyhow::Result<()> {
    let stdout_is_tty = std::io::stdout().is_terminal();
    install_stop_handler();
    // Defer entering the alt screen until the first rendered frame is ready so slow initial
    // probes (`weather`, `public-ip`, hardware init) do not leave the user staring at a blank screen.
    let mut guard: Option<WatchScreenGuard> = None;

    run_watch_loop(interval, None, &STOP_REQUESTED, &mut || {
        let (frame_bytes, is_graphical, is_kitty) = next_frame()?;
        if guard.is_none() {
            if STOP_REQUESTED.load(Ordering::Relaxed) {
                return Ok(());
            }
            guard = Some(WatchScreenGuard::enter(stdout_is_tty, use_alt_screen));
        }
        let mut out = std::io::stdout().lock();
        if stdout_is_tty && use_alt_screen {
            let wrapped = format_tty_watch_frame(&frame_bytes, is_graphical, is_kitty);
            out.write_all(&wrapped)?;
        } else {
            out.write_all(&frame_bytes)?;
        }
        out.flush()?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validate_interval_accepts_valid_and_rejects_invalid_values() {
        assert_eq!(validate_interval(0.5).unwrap(), Duration::from_millis(500));
        assert_eq!(validate_interval(2.0).unwrap(), Duration::from_secs(2));
        assert!(validate_interval(0.49).is_err());
        assert!(validate_interval(0.0).is_err());
        assert!(validate_interval(-1.0).is_err());
        assert!(validate_interval(f64::NAN).is_err());
        assert!(validate_interval(f64::INFINITY).is_err());
        assert!(validate_interval(1e20).is_err());
        assert!(validate_interval(f64::MAX).is_err());
    }

    #[test]
    fn run_watch_loop_honors_max_ticks_and_stop_signal() {
        let stop = AtomicBool::new(false);
        let mut ticks = 0usize;
        run_watch_loop(Duration::from_millis(1), Some(3), &stop, &mut || {
            ticks += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(ticks, 3);

        // Pre-stopped loop runs zero ticks.
        let already_stopped = AtomicBool::new(true);
        let mut skipped = 0usize;
        run_watch_loop(Duration::from_secs(10), None, &already_stopped, &mut || {
            skipped += 1;
            Ok(())
        })
        .unwrap();
        assert_eq!(skipped, 0);

        // Stopping during a tick exits immediately without sleeping the full interval.
        let stop_mid = AtomicBool::new(false);
        let mut ran = 0usize;
        let t0 = Instant::now();
        run_watch_loop(Duration::from_secs(10), None, &stop_mid, &mut || {
            ran += 1;
            stop_mid.store(true, Ordering::Relaxed);
            Ok(())
        })
        .unwrap();
        assert_eq!(ran, 1);
        assert!(t0.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn format_tty_watch_frame_wraps_text_graphical_and_kitty_cleanly() {
        let text_wrapped = format_tty_watch_frame(b"OS: Fedora\nCPU: Ryzen\n", false, false);
        assert_eq!(
            text_wrapped,
            b"\x1b[?2026h\x1b[HOS: Fedora\x1b[K\nCPU: Ryzen\x1b[K\n\x1b[J\x1b[?2026l"
        );
        // Text frames must not emit whole-screen erase `\x1b[2J` (prevents blank flash).
        assert!(!text_wrapped.windows(4).any(|w| w == b"\x1b[2J"));

        let unterminated = format_tty_watch_frame(b"one line", false, false);
        assert_eq!(
            unterminated,
            b"\x1b[?2026h\x1b[Hone line\x1b[K\x1b[J\x1b[?2026l"
        );

        let sixel_wrapped = format_tty_watch_frame(b"IMG_BYTES", true, false);
        assert_eq!(
            sixel_wrapped,
            b"\x1b[?2026h\x1b[H\x1b[2JIMG_BYTES\x1b[?2026l"
        );

        let kitty_wrapped = format_tty_watch_frame(b"KITTY_BYTES", true, true);
        assert_eq!(
            kitty_wrapped,
            b"\x1b[?2026h\x1b_Ga=d,d=A\x1b\\\x1b[H\x1b[2JKITTY_BYTES\x1b[?2026l"
        );
    }
}
