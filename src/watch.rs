// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live refresh loop (`-w` / `--watch`) with clean terminal restoration on interrupt.

use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);
#[cfg(unix)]
static SUSPEND_REQUESTED: AtomicBool = AtomicBool::new(false);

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

#[cfg(unix)]
extern "C" fn handle_unix_tstp(_sig: libc::c_int) {
    SUSPEND_REQUESTED.store(true, Ordering::Relaxed);
}

#[cfg(unix)]
fn install_unix_signal_if_not_ignored(sig: libc::c_int, handler: libc::sighandler_t) {
    // SAFETY: `handler` is an async-signal-safe `extern "C"` function storing only to an atomic
    // flag, and if the parent process explicitly ignored `sig` (`SIG_IGN`) we preserve that mask.
    unsafe {
        let prev = libc::signal(sig, handler);
        if prev == libc::SIG_IGN {
            libc::signal(sig, libc::SIG_IGN);
        }
    }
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
    fn GetStdHandle(n_std_handle: u32) -> *mut core::ffi::c_void;
    fn GetConsoleMode(h_console_handle: *mut core::ffi::c_void, lp_mode: *mut u32) -> i32;
    fn WaitForSingleObject(h_handle: *mut core::ffi::c_void, dw_milliseconds: u32) -> u32;
    fn GetNumberOfConsoleInputEvents(
        h_console_input: *mut core::ffi::c_void,
        lpc_number_of_events: *mut u32,
    ) -> i32;
    fn ReadConsoleInputW(
        h_console_input: *mut core::ffi::c_void,
        lp_buffer: *mut InputRecord,
        n_length: u32,
        lp_number_of_events_read: *mut u32,
    ) -> i32;
}

/// Stateful escape-sequence scanner for Unix `--watch` quit key detection (`q`, `Q`, or `Ctrl+C`
/// / `0x03`).
///
/// Tracks incomplete SS3 (`ESC O`) and CSI (`ESC [ ...`) sequences across separate `read()` calls
/// and 64-byte buffer boundaries so a split F2 (`\x1bOQ`) or `\x1b[1;2Q` keystroke never leaks a
/// trailing `Q` as a quit command.
#[cfg(any(unix, test))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum EscState {
    #[default]
    Ground,
    Esc,
    Ss3,
    Csi,
}

#[cfg(any(unix, test))]
#[derive(Debug, Default)]
pub(crate) struct QuitKeyParser {
    state: EscState,
}

#[cfg(any(unix, test))]
impl QuitKeyParser {
    pub(crate) fn reset(&mut self) {
        self.state = EscState::Ground;
    }

    pub(crate) fn feed(&mut self, bytes: &[u8]) -> bool {
        for &b in bytes {
            match self.state {
                EscState::Ground => match b {
                    0x1b => self.state = EscState::Esc,
                    b'q' | b'Q' | 0x03 => return true,
                    _ => {}
                },
                EscState::Esc => match b {
                    b'[' => self.state = EscState::Csi,
                    b'O' => self.state = EscState::Ss3,
                    0x1b => self.state = EscState::Esc,
                    0x03 => {
                        self.state = EscState::Ground;
                        return true;
                    }
                    _ => self.state = EscState::Ground,
                },
                EscState::Ss3 => match b {
                    0x1b => self.state = EscState::Esc,
                    0x03 => {
                        self.state = EscState::Ground;
                        return true;
                    }
                    _ => self.state = EscState::Ground,
                },
                EscState::Csi => match b {
                    0x20..=0x3f => {}
                    0x40..=0x7e => self.state = EscState::Ground,
                    0x1b => self.state = EscState::Esc,
                    0x03 => {
                        self.state = EscState::Ground;
                        return true;
                    }
                    _ => self.state = EscState::Ground,
                },
            }
        }
        false
    }
}

/// Returns `true` when raw terminal input `bytes` contain an unescaped quit key (`q`, `Q`, or
/// `Ctrl+C` / `0x03`).
///
/// Escape sequences (such as SS3 `\x1bOQ` for F2 or CSI `\x1b[1;2Q`) are skipped so function keys
/// ending in `Q` do not quit watch mode, while a subsequent `q`/`Q` in the same read still does.
#[cfg(test)]
pub(crate) fn is_quit_key_bytes(bytes: &[u8]) -> bool {
    QuitKeyParser::default().feed(bytes)
}

#[cfg(any(windows, test))]
#[repr(C)]
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(crate) struct KeyEventRecord {
    pub b_key_down: i32,
    pub w_repeat_count: u16,
    pub w_virtual_key_code: u16,
    pub w_virtual_scan_code: u16,
    pub unicode_char: u16,
    pub dw_control_key_state: u32,
}

#[cfg(any(windows, test))]
#[repr(C)]
#[derive(Clone, Copy)]
#[allow(dead_code)]
pub(crate) struct InputRecord {
    pub event_type: u16,
    pub _pad: u16,
    pub key_event: KeyEventRecord,
}

#[cfg(any(windows, test))]
pub(crate) fn is_windows_quit_key_event(rec: &InputRecord) -> bool {
    const KEY_EVENT: u16 = 0x0001;
    // RIGHT_ALT_PRESSED | LEFT_ALT_PRESSED | RIGHT_CTRL_PRESSED | LEFT_CTRL_PRESSED
    const CTRL_OR_ALT_MASK: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0008;

    if rec.event_type != KEY_EVENT || rec.key_event.b_key_down == 0 {
        return false;
    }
    if rec.key_event.unicode_char == 0x0003 {
        return true;
    }
    (rec.key_event.unicode_char == u16::from(b'q') || rec.key_event.unicode_char == u16::from(b'Q'))
        && (rec.key_event.dw_control_key_state & CTRL_OR_ALT_MASK) == 0
}

#[cfg(unix)]
fn is_foreground_tty(fd: libc::c_int) -> bool {
    // SAFETY: `tcgetpgrp` and `getpgrp` operate on an open fd / no memory pointers.
    unsafe {
        let fg_pgid = libc::tcgetpgrp(fd);
        fg_pgid > 0 && fg_pgid == libc::getpgrp()
    }
}

/// RAII guard for non-blocking interactive quit-key polling (`q`/`Q`) on stdin during `--watch`.
#[cfg(unix)]
struct WatchInputGuard {
    fd: libc::c_int,
    orig: Option<libc::termios>,
    active: bool,
    stdin_is_tty: bool,
    eof_or_err: bool,
    parser: QuitKeyParser,
}

#[cfg(unix)]
impl WatchInputGuard {
    fn enter() -> Self {
        let mut guard = Self {
            fd: libc::STDIN_FILENO,
            orig: None,
            active: false,
            stdin_is_tty: std::io::stdin().is_terminal(),
            eof_or_err: false,
            parser: QuitKeyParser::default(),
        };
        guard.try_activate();
        guard
    }

    fn try_activate(&mut self) -> bool {
        if self.active {
            return true;
        }
        // Only configure termios when stdin belongs to the foreground process group, otherwise
        // `tcsetattr` / `read` would raise SIGTTOU / SIGTTIN and stop the process. If resumed later
        // in the background (`Ctrl+Z`, `bg`, then `fg`), `poll_quit` retries activation on `fg`.
        if !self.stdin_is_tty || self.eof_or_err || !is_foreground_tty(self.fd) {
            return false;
        }

        // SAFETY: `orig` is zeroed and initialized by `tcgetattr` before any field access.
        let mut orig: libc::termios = unsafe { std::mem::MaybeUninit::zeroed().assume_init() };
        // SAFETY: `self.fd` is stdin and `orig` points to valid `termios` storage.
        if unsafe { libc::tcgetattr(self.fd, &mut orig) } != 0 {
            return false;
        }

        let mut raw = orig;
        // Preserve `ISIG` (so Ctrl+C still sends SIGINT) and `c_oflag` (newline processing).
        raw.c_lflag &= !(libc::ICANON | libc::ECHO);
        raw.c_cc[libc::VMIN] = 0;
        raw.c_cc[libc::VTIME] = 0;
        // SAFETY: `self.fd` is valid and `raw` derives from `tcgetattr`.
        if unsafe { libc::tcsetattr(self.fd, libc::TCSANOW, &raw) } != 0 {
            return false;
        }

        self.orig = Some(orig);
        self.active = true;
        self.parser.reset();
        true
    }

    fn poll_quit(&mut self, timeout: Duration) -> bool {
        if !self.active && !self.try_activate() {
            if !timeout.is_zero() {
                std::thread::sleep(timeout);
            }
            return false;
        }
        if !is_foreground_tty(self.fd) {
            if !timeout.is_zero() {
                std::thread::sleep(timeout);
            }
            return false;
        }

        let timeout_ms = if timeout.is_zero() {
            0
        } else {
            (timeout.as_millis().min(libc::c_int::MAX as u128) as libc::c_int).max(1)
        };
        let mut pfd = libc::pollfd {
            fd: self.fd,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: `pfd` is a valid single-element stack struct referencing open `self.fd`.
        let ready = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if ready < 0 {
            if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
                self.eof_or_err = true;
                self.active = false;
            }
            return false;
        }
        if ready == 0 {
            // Standalone `Esc` without a quick follow-up byte clears partial escape state so a
            // stray Esc tap does not swallow the next `q`.
            if timeout >= Duration::from_millis(25) {
                self.parser.reset();
            }
            return false;
        }
        if (pfd.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL)) != 0
            && (pfd.revents & libc::POLLIN) == 0
        {
            self.eof_or_err = true;
            self.active = false;
            return false;
        }
        if (pfd.revents & libc::POLLIN) != 0 {
            let mut buf = [0u8; 64];
            // SAFETY: `buf` is valid writable storage of `buf.len()` bytes.
            let n = unsafe { libc::read(self.fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n > 0 {
                return self.parser.feed(&buf[..n as usize]);
            }
            if n == 0 {
                self.eof_or_err = true;
                self.active = false;
                return false;
            }
            let err = std::io::Error::last_os_error();
            if !matches!(
                err.kind(),
                std::io::ErrorKind::Interrupted | std::io::ErrorKind::WouldBlock
            ) {
                self.eof_or_err = true;
                self.active = false;
            }
        }
        false
    }
}

#[cfg(unix)]
impl Drop for WatchInputGuard {
    fn drop(&mut self) {
        if let Some(orig) = self.orig.take() {
            if is_foreground_tty(self.fd) {
                // SAFETY: `self.fd` is stdin in the foreground process group and `orig` was
                // populated by `tcgetattr` on `self.fd`.
                unsafe {
                    let _ = libc::tcsetattr(self.fd, libc::TCSANOW, &orig);
                }
            }
        }
    }
}

#[cfg(windows)]
struct WatchInputGuard {
    handle: *mut core::ffi::c_void,
    active: bool,
}

#[cfg(windows)]
impl WatchInputGuard {
    fn enter() -> Self {
        const STD_INPUT_HANDLE: u32 = (-10i32) as u32;
        if !std::io::stdin().is_terminal() {
            return Self {
                handle: std::ptr::null_mut(),
                active: false,
            };
        }
        // SAFETY: `GetStdHandle` takes a standard Win32 handle selector.
        let handle = unsafe { GetStdHandle(STD_INPUT_HANDLE) };
        let invalid = (-1isize) as *mut core::ffi::c_void;
        if handle.is_null() || handle == invalid {
            return Self {
                handle: std::ptr::null_mut(),
                active: false,
            };
        }
        let mut mode: u32 = 0;
        // SAFETY: `handle` is validated non-null/non-invalid and `mode` points to writable `u32`.
        let is_console = unsafe { GetConsoleMode(handle, &mut mode) } != 0;
        Self {
            handle,
            active: is_console,
        }
    }

    fn poll_quit(&mut self, timeout: Duration) -> bool {
        const WAIT_OBJECT_0: u32 = 0;
        if !self.active {
            if !timeout.is_zero() {
                std::thread::sleep(timeout);
            }
            return false;
        }
        let timeout_ms = if timeout.is_zero() {
            0
        } else {
            (timeout.as_millis().min(u32::MAX as u128) as u32).max(1)
        };
        // SAFETY: `self.handle` is a valid console input handle confirmed by `GetConsoleMode`.
        if unsafe { WaitForSingleObject(self.handle, timeout_ms) } != WAIT_OBJECT_0 {
            return false;
        }

        for _ in 0..64 {
            let mut count: u32 = 0;
            // SAFETY: `self.handle` is a valid console input handle and `count` is writable.
            if unsafe { GetNumberOfConsoleInputEvents(self.handle, &mut count) } == 0 || count == 0
            {
                break;
            }
            let mut rec = InputRecord {
                event_type: 0,
                _pad: 0,
                key_event: KeyEventRecord {
                    b_key_down: 0,
                    w_repeat_count: 0,
                    w_virtual_key_code: 0,
                    w_virtual_scan_code: 0,
                    unicode_char: 0,
                    dw_control_key_state: 0,
                },
            };
            let mut read: u32 = 0;
            // SAFETY: `rec` and `read` are valid stack destinations for one `InputRecord`.
            if unsafe { ReadConsoleInputW(self.handle, &mut rec, 1, &mut read) } == 0 || read == 0 {
                break;
            }
            if is_windows_quit_key_event(&rec) {
                return true;
            }
        }
        false
    }
}

#[cfg(not(any(unix, windows)))]
struct WatchInputGuard;

#[cfg(not(any(unix, windows)))]
impl WatchInputGuard {
    fn enter() -> Self {
        Self
    }

    fn poll_quit(&mut self, timeout: Duration) -> bool {
        if !timeout.is_zero() {
            std::thread::sleep(timeout);
        }
        false
    }
}

fn install_stop_handler() {
    STOP_REQUESTED.store(false, Ordering::Relaxed);
    #[cfg(unix)]
    {
        SUSPEND_REQUESTED.store(false, Ordering::Relaxed);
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
        install_unix_signal_if_not_ignored(
            libc::SIGQUIT,
            handle_unix_signal as *const () as libc::sighandler_t,
        );
        install_unix_signal_if_not_ignored(
            libc::SIGTSTP,
            handle_unix_tstp as *const () as libc::sighandler_t,
        );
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

#[cfg(unix)]
fn handle_pending_suspend(
    screen_guard: &std::cell::RefCell<Option<WatchScreenGuard>>,
    input_guard: &std::cell::RefCell<Option<WatchInputGuard>>,
) -> bool {
    if !SUSPEND_REQUESTED.swap(false, Ordering::Relaxed) {
        return false;
    }
    // Restore terminal input attributes before leaving the alternate screen and restoring cursor.
    *input_guard.borrow_mut() = None;
    *screen_guard.borrow_mut() = None;
    // SAFETY: Resetting SIGTSTP to the default disposition and raising it delivers the stop to
    // this process cleanly; after SIGCONT, reinstalling our async-signal-safe handler resumes watch.
    unsafe {
        libc::signal(libc::SIGTSTP, libc::SIG_DFL);
        libc::raise(libc::SIGTSTP);
    }
    install_unix_signal_if_not_ignored(
        libc::SIGTSTP,
        handle_unix_tstp as *const () as libc::sighandler_t,
    );
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WaitAction {
    Continue,
    #[cfg_attr(not(any(unix, test)), allow(dead_code))]
    Redraw,
    Quit,
}

fn run_watch_loop_inner(
    interval: Duration,
    max_ticks: Option<usize>,
    stop: &AtomicBool,
    tick: &mut dyn FnMut() -> anyhow::Result<()>,
    wait: &mut dyn FnMut(Duration) -> WaitAction,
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
        if stop.load(Ordering::Relaxed) {
            break;
        }
        match wait(Duration::ZERO) {
            WaitAction::Quit => break,
            WaitAction::Redraw => continue,
            WaitAction::Continue => {}
        }

        while !stop.load(Ordering::Relaxed) {
            let elapsed = started.elapsed();
            if elapsed >= interval {
                break;
            }
            match wait((interval - elapsed).min(SLEEP_SLICE)) {
                WaitAction::Quit => return Ok(()),
                WaitAction::Redraw => break,
                WaitAction::Continue => {}
            }
        }
    }
    Ok(())
}

/// Core watch loop, parameterized over `max_ticks`, `stop`, and an interruptible waiter
/// (`wait_or_quit`) that returns `true` when the caller requests exit (e.g. pressing `q`).
pub fn run_watch_loop_with_wait(
    interval: Duration,
    max_ticks: Option<usize>,
    stop: &AtomicBool,
    tick: &mut dyn FnMut() -> anyhow::Result<()>,
    wait_or_quit: &mut dyn FnMut(Duration) -> bool,
) -> anyhow::Result<()> {
    run_watch_loop_inner(interval, max_ticks, stop, tick, &mut |wait| {
        if wait_or_quit(wait) {
            WaitAction::Quit
        } else {
            WaitAction::Continue
        }
    })
}

/// Core watch loop, parameterized over `max_ticks` and `stop` for unit testing.
pub fn run_watch_loop(
    interval: Duration,
    max_ticks: Option<usize>,
    stop: &AtomicBool,
    tick: &mut dyn FnMut() -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    run_watch_loop_with_wait(interval, max_ticks, stop, tick, &mut |wait| {
        if !wait.is_zero() {
            std::thread::sleep(wait);
        }
        false
    })
}

/// Run `next_frame` repeatedly every `interval` until interrupted (`q`/`Q`, `Ctrl+C`, `SIGTERM`,
/// or `SIGQUIT`; supports `Ctrl+Z` suspend/resume cleanly on Unix).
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
    // Defer entering the alt screen and configuring input until tick 1 finishes so slow initial
    // probes and terminal queries (e.g. Zellij Kitty `/dev/tty`) run undisturbed first.
    // Declared so `input_guard` drops before `screen_guard` when unwinding/returning.
    let screen_guard: std::cell::RefCell<Option<WatchScreenGuard>> = std::cell::RefCell::new(None);
    let input_guard: std::cell::RefCell<Option<WatchInputGuard>> = std::cell::RefCell::new(None);

    run_watch_loop_inner(
        interval,
        None,
        &STOP_REQUESTED,
        &mut || {
            let (frame_bytes, is_graphical, is_kitty) = next_frame()?;
            if screen_guard.borrow().is_none() {
                if STOP_REQUESTED.load(Ordering::Relaxed) {
                    return Ok(());
                }
                *screen_guard.borrow_mut() =
                    Some(WatchScreenGuard::enter(stdout_is_tty, use_alt_screen));
                *input_guard.borrow_mut() = Some(WatchInputGuard::enter());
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
        },
        &mut |wait| {
            #[cfg(unix)]
            if handle_pending_suspend(&screen_guard, &input_guard) {
                return WaitAction::Redraw;
            }
            if let Some(ref mut guard) = *input_guard.borrow_mut() {
                if guard.poll_quit(wait) {
                    return WaitAction::Quit;
                }
            } else if !wait.is_zero() {
                std::thread::sleep(wait);
            }
            #[cfg(unix)]
            if handle_pending_suspend(&screen_guard, &input_guard) {
                return WaitAction::Redraw;
            }
            WaitAction::Continue
        },
    )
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

    #[test]
    fn is_quit_key_bytes_matches_q_and_ignores_escape_sequences() {
        assert!(is_quit_key_bytes(b"q"));
        assert!(is_quit_key_bytes(b"Q"));
        assert!(is_quit_key_bytes(b"\x03"));
        assert!(is_quit_key_bytes(b"aq"));
        assert!(is_quit_key_bytes(b"\x1b[Aq"));

        assert!(!is_quit_key_bytes(b""));
        assert!(!is_quit_key_bytes(b"a"));
        assert!(!is_quit_key_bytes(b"\x1b"));
        assert!(!is_quit_key_bytes(b"\x1bOQ"));
        assert!(!is_quit_key_bytes(b"\x1b[A"));
        assert!(!is_quit_key_bytes(b"\x1b[1;2Q"));
        assert!(!is_quit_key_bytes(b"\x1b[<64;10;20M"));
    }

    #[test]
    fn windows_input_record_layout_and_quit_key_matching() {
        assert_eq!(std::mem::size_of::<KeyEventRecord>(), 16);
        assert_eq!(std::mem::size_of::<InputRecord>(), 20);
        assert_eq!(std::mem::offset_of!(InputRecord, event_type), 0);
        assert_eq!(std::mem::offset_of!(InputRecord, key_event), 4);
        assert_eq!(std::mem::offset_of!(KeyEventRecord, b_key_down), 0);
        assert_eq!(std::mem::offset_of!(KeyEventRecord, unicode_char), 10);
        assert_eq!(
            std::mem::offset_of!(KeyEventRecord, dw_control_key_state),
            12
        );

        let mk_key = |event_type: u16, down: i32, ch: u16, state: u32| InputRecord {
            event_type,
            _pad: 0,
            key_event: KeyEventRecord {
                b_key_down: down,
                w_repeat_count: 1,
                w_virtual_key_code: 0,
                w_virtual_scan_code: 0,
                unicode_char: ch,
                dw_control_key_state: state,
            },
        };

        assert!(is_windows_quit_key_event(&mk_key(
            0x0001,
            1,
            b'q' as u16,
            0
        )));
        assert!(is_windows_quit_key_event(&mk_key(
            0x0001,
            1,
            b'Q' as u16,
            0
        )));
        assert!(is_windows_quit_key_event(&mk_key(
            0x0001, 1, 0x0003, 0x0008
        )));

        assert!(!is_windows_quit_key_event(&mk_key(
            0x0001,
            0,
            b'q' as u16,
            0
        )));
        assert!(!is_windows_quit_key_event(&mk_key(
            0x0001,
            1,
            b'q' as u16,
            0x0008
        )));
        assert!(!is_windows_quit_key_event(&mk_key(
            0x0001,
            1,
            b'q' as u16,
            0x0002
        )));
        assert!(!is_windows_quit_key_event(&mk_key(
            0x0001,
            1,
            b'a' as u16,
            0
        )));
        assert!(!is_windows_quit_key_event(&mk_key(
            0x0002,
            1,
            b'q' as u16,
            0
        )));
    }

    #[test]
    fn run_watch_loop_with_wait_exits_immediately_on_quit_key() {
        let stop = AtomicBool::new(false);
        let mut ticks = 0usize;
        let t0 = Instant::now();
        run_watch_loop_with_wait(
            Duration::from_secs(10),
            None,
            &stop,
            &mut || {
                ticks += 1;
                Ok(())
            },
            &mut |wait| !wait.is_zero(),
        )
        .unwrap();
        assert_eq!(ticks, 1);
        assert!(t0.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn run_watch_loop_inner_redraws_immediately_after_resume() {
        let stop = AtomicBool::new(false);
        let mut ticks = 0usize;
        let mut wait_calls = 0usize;
        let t0 = Instant::now();
        run_watch_loop_inner(
            Duration::from_secs(10),
            None,
            &stop,
            &mut || {
                ticks += 1;
                Ok(())
            },
            &mut |wait| {
                wait_calls += 1;
                if wait_calls == 1 {
                    assert_eq!(wait, Duration::ZERO);
                    WaitAction::Continue
                } else if wait_calls == 2 {
                    assert!(wait > Duration::ZERO);
                    WaitAction::Redraw
                } else {
                    WaitAction::Quit
                }
            },
        )
        .unwrap();
        assert_eq!(ticks, 2);
        assert!(t0.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn quit_key_parser_handles_split_escape_sequences_and_reset() {
        let mut parser = QuitKeyParser::default();
        // Split SS3 F2 (\x1b O Q) across three reads must not quit.
        assert!(!parser.feed(b"\x1b"));
        assert!(!parser.feed(b"O"));
        assert!(!parser.feed(b"Q"));
        assert!(parser.feed(b"q"));

        let mut csi = QuitKeyParser::default();
        // Split CSI (\x1b[1;2Q) across two reads must not quit.
        assert!(!csi.feed(b"\x1b[1;"));
        assert!(!csi.feed(b"2Q"));
        // Back-to-back ESC + SS3 across reads must not quit.
        assert!(!csi.feed(b"\x1b"));
        assert!(!csi.feed(b"\x1bOQ"));
        // Standalone ESC cleared by reset allows a following `q` to quit.
        assert!(!csi.feed(b"\x1b"));
        csi.reset();
        assert!(csi.feed(b"q"));

        // Ctrl+C quits even immediately after ESC or mid-CSI.
        let mut ctrl = QuitKeyParser::default();
        assert!(!ctrl.feed(b"\x1b"));
        assert!(ctrl.feed(b"\x03"));
        assert!(!ctrl.feed(b"\x1b[1"));
        assert!(ctrl.feed(b"\x03"));
    }
}
