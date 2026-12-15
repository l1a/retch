// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live refresh loop (`-w` / `--watch`) with clean terminal restoration on interrupt.

use std::collections::{HashMap, VecDeque};
use std::io::{IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Number of recent `--watch` ticks retained per series for sparklines.
pub const SPARKLINE_LEN: usize = 8;

const SPARK_BLOCKS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];

static STOP_REQUESTED: AtomicBool = AtomicBool::new(false);
#[cfg(unix)]
static SUSPEND_REQUESTED: AtomicBool = AtomicBool::new(false);
#[cfg(unix)]
static RESIZE_REQUESTED: AtomicBool = AtomicBool::new(false);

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
extern "C" fn handle_unix_winch(_sig: libc::c_int) {
    RESIZE_REQUESTED.store(true, Ordering::Relaxed);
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

/// Scroll actions recognized during interactive `--watch` sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollAction {
    /// Scroll up by one row (`↑`, `k`).
    Up,
    /// Scroll down by one row (`↓`, `j`).
    Down,
    /// Scroll up by one viewport page (`PgUp`, `b`, `u`).
    PageUp,
    /// Scroll down by one viewport page (`PgDn`, `Space`, `d`).
    PageDown,
    /// Jump to the first row (`Home`, `g`).
    Top,
    /// Jump to the last row (`End`, `G`).
    Bottom,
}

/// Interactive key commands recognized during `--watch` sessions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchKey {
    /// `q`, `Q`, or `Ctrl+C` (`0x03`): exit watch mode.
    Quit,
    /// `p` or `P`: pause or resume automatic tick refreshes.
    TogglePause,
    /// `r` or `R`: invalidate cached static fields and immediately re-collect.
    ForceRefresh,
    /// `m` or `M`: cycle active display mode/field view.
    CycleMode,
    /// Arrow/page/home/end/vi navigation keys: scroll the viewport.
    Scroll(ScrollAction),
}

/// Event delivered to the `--watch` frame callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchEvent {
    /// Scheduled interval tick (or initial frame).
    Tick,
    /// User pressed `r`/`R`: invalidate cached static fields and re-collect immediately.
    ForceRefresh,
    /// User pressed `p`/`P`: pause state toggled (`true` = paused, `false` = resumed).
    PauseChanged(bool),
    /// User pressed `m`/`M`: cycle active display mode/field view.
    CycleMode,
    /// User pressed a viewport scroll key.
    Scroll(ScrollAction),
    /// Terminal dimensions changed (`SIGWINCH`): re-render cached data for the new size.
    Resize,
    /// Terminal resumed after suspend (`Ctrl+Z` / `SIGCONT`): redraw immediately.
    Redraw,
}

/// Format `interval` concisely for the `--watch` footer (e.g. `2s`, `0.5s`, `1.25s`).
pub fn format_watch_interval(interval: Duration) -> String {
    let millis = interval.as_millis();
    if millis.is_multiple_of(1000) {
        return format!("{}s", millis / 1000);
    }
    let formatted = format!("{:.3}", interval.as_secs_f64());
    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
    format!("{trimmed}s")
}

/// Format the single-line interactive status footer rendered below `--watch` TTY frames.
pub fn format_watch_footer(interval: Duration, mode_label: &str, paused: bool) -> String {
    format_watch_footer_with_scroll(interval, mode_label, paused, None)
}

/// Format the single-line `--watch` status footer with an optional `(first, last, total)`
/// viewport scroll indicator when output exceeds the terminal height.
pub fn format_watch_footer_with_scroll(
    interval: Duration,
    mode_label: &str,
    paused: bool,
    scroll_window: Option<(usize, usize, usize)>,
) -> String {
    let iv = format_watch_interval(interval);
    let pause_hint = if paused { "[p]resume" } else { "[p]ause" };
    let mut parts = vec![format!("watch {iv}"), mode_label.to_string()];
    if paused {
        parts.push("PAUSED".to_string());
    }
    if let Some((first, last, total)) = scroll_window {
        parts.push(format!("lines {first}-{last}/{total}"));
    }
    let controls = if scroll_window.is_some() {
        format!("↑/↓/j/k scroll {pause_hint} [r]efresh [m]ode [q]uit")
    } else {
        format!("{pause_hint} [r]efresh [m]ode [q]uit")
    };
    parts.push(controls);
    parts.join(" · ")
}

/// Stateful escape-sequence scanner for Unix `--watch` key detection (`q`/`Q`/`Ctrl+C`, `p`/`P`,
/// `r`/`R`, `m`/`M`, and scroll keys).
///
/// Tracks incomplete SS3 (`ESC O`) and CSI (`ESC [ ...`) sequences across separate `read()` calls
/// and 64-byte buffer boundaries so function keys (`\x1bOP`, `\x1bOQ`, `\x1bOR`) and mouse/CSI
/// sequences (`\x1b[1;2P`, `\x1b[1;2Q`, `\x1b[<64;10;20M`) never trigger commands spuriously.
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
pub(crate) struct WatchKeyParser {
    state: EscState,
    csi_buf: [u8; 16],
    csi_len: usize,
    csi_overflow: bool,
    pending: VecDeque<WatchKey>,
}

#[cfg(any(unix, test))]
impl WatchKeyParser {
    pub(crate) fn reset(&mut self) {
        self.state = EscState::Ground;
        self.csi_len = 0;
        self.csi_overflow = false;
        self.pending.clear();
    }

    pub(crate) fn pop_pending(&mut self) -> Option<WatchKey> {
        self.pending.pop_front()
    }

    fn decode_csi(&self, final_byte: u8) -> Option<WatchKey> {
        if self.csi_overflow {
            return None;
        }
        match (&self.csi_buf[..self.csi_len], final_byte) {
            (b"", b'A') => Some(WatchKey::Scroll(ScrollAction::Up)),
            (b"", b'B') => Some(WatchKey::Scroll(ScrollAction::Down)),
            (b"", b'H') | (b"1", b'~') | (b"7", b'~') => Some(WatchKey::Scroll(ScrollAction::Top)),
            (b"", b'F') | (b"4", b'~') | (b"8", b'~') => {
                Some(WatchKey::Scroll(ScrollAction::Bottom))
            }
            (b"5", b'~') => Some(WatchKey::Scroll(ScrollAction::PageUp)),
            (b"6", b'~') => Some(WatchKey::Scroll(ScrollAction::PageDown)),
            _ => None,
        }
    }

    pub(crate) fn feed(&mut self, bytes: &[u8]) -> Option<WatchKey> {
        for &b in bytes {
            match self.state {
                EscState::Ground => match b {
                    0x1b => self.state = EscState::Esc,
                    b'q' | b'Q' | 0x03 => {
                        self.pending.clear();
                        return Some(WatchKey::Quit);
                    }
                    b'p' | b'P' => {
                        self.pending.push_back(WatchKey::TogglePause);
                    }
                    b'r' | b'R' => {
                        self.pending.push_back(WatchKey::ForceRefresh);
                    }
                    b'm' | b'M' => {
                        self.pending.push_back(WatchKey::CycleMode);
                    }
                    b'k' => self.pending.push_back(WatchKey::Scroll(ScrollAction::Up)),
                    b'j' => self.pending.push_back(WatchKey::Scroll(ScrollAction::Down)),
                    b'b' | b'u' => self
                        .pending
                        .push_back(WatchKey::Scroll(ScrollAction::PageUp)),
                    b' ' | b'd' => self
                        .pending
                        .push_back(WatchKey::Scroll(ScrollAction::PageDown)),
                    b'g' => self.pending.push_back(WatchKey::Scroll(ScrollAction::Top)),
                    b'G' => self
                        .pending
                        .push_back(WatchKey::Scroll(ScrollAction::Bottom)),
                    _ => {}
                },
                EscState::Esc => match b {
                    b'[' => {
                        self.state = EscState::Csi;
                        self.csi_len = 0;
                        self.csi_overflow = false;
                    }
                    b'O' => self.state = EscState::Ss3,
                    0x1b => self.state = EscState::Esc,
                    0x03 => {
                        self.state = EscState::Ground;
                        self.pending.clear();
                        return Some(WatchKey::Quit);
                    }
                    _ => self.state = EscState::Ground,
                },
                EscState::Ss3 => match b {
                    b'A' => {
                        self.pending.push_back(WatchKey::Scroll(ScrollAction::Up));
                        self.state = EscState::Ground;
                    }
                    b'B' => {
                        self.pending.push_back(WatchKey::Scroll(ScrollAction::Down));
                        self.state = EscState::Ground;
                    }
                    b'H' => {
                        self.pending.push_back(WatchKey::Scroll(ScrollAction::Top));
                        self.state = EscState::Ground;
                    }
                    b'F' => {
                        self.pending
                            .push_back(WatchKey::Scroll(ScrollAction::Bottom));
                        self.state = EscState::Ground;
                    }
                    0x1b => self.state = EscState::Esc,
                    0x03 => {
                        self.state = EscState::Ground;
                        self.pending.clear();
                        return Some(WatchKey::Quit);
                    }
                    _ => self.state = EscState::Ground,
                },
                EscState::Csi => match b {
                    0x20..=0x3f => {
                        if self.csi_len < self.csi_buf.len() {
                            self.csi_buf[self.csi_len] = b;
                            self.csi_len += 1;
                        } else {
                            self.csi_overflow = true;
                        }
                    }
                    0x40..=0x7e => {
                        if let Some(key) = self.decode_csi(b) {
                            self.pending.push_back(key);
                        }
                        self.state = EscState::Ground;
                        self.csi_len = 0;
                        self.csi_overflow = false;
                    }
                    0x1b => {
                        self.state = EscState::Esc;
                        self.csi_len = 0;
                        self.csi_overflow = false;
                    }
                    0x03 => {
                        self.state = EscState::Ground;
                        self.csi_len = 0;
                        self.csi_overflow = false;
                        self.pending.clear();
                        return Some(WatchKey::Quit);
                    }
                    _ => {
                        self.state = EscState::Ground;
                        self.csi_len = 0;
                        self.csi_overflow = false;
                    }
                },
            }
        }
        self.pending.pop_front()
    }
}

/// Returns `true` when raw terminal input `bytes` contain an unescaped quit key (`q`, `Q`, or
/// `Ctrl+C` / `0x03`).
///
/// Escape sequences (such as SS3 `\x1bOQ` for F2 or CSI `\x1b[1;2Q`) are skipped so function keys
/// ending in `Q` do not quit watch mode, while a subsequent `q`/`Q` in the same read still does.
#[cfg(test)]
pub(crate) fn is_quit_key_bytes(bytes: &[u8]) -> bool {
    WatchKeyParser::default().feed(bytes) == Some(WatchKey::Quit)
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
pub(crate) fn windows_watch_key_event(rec: &InputRecord) -> Option<WatchKey> {
    const KEY_EVENT: u16 = 0x0001;
    // RIGHT_ALT_PRESSED | LEFT_ALT_PRESSED | RIGHT_CTRL_PRESSED | LEFT_CTRL_PRESSED
    const CTRL_OR_ALT_MASK: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0008;

    if rec.event_type != KEY_EVENT || rec.key_event.b_key_down == 0 {
        return None;
    }
    if rec.key_event.unicode_char == 0x0003 {
        return Some(WatchKey::Quit);
    }
    if (rec.key_event.dw_control_key_state & CTRL_OR_ALT_MASK) != 0 {
        return None;
    }
    match rec.key_event.w_virtual_key_code {
        0x26 => return Some(WatchKey::Scroll(ScrollAction::Up)), // VK_UP
        0x28 => return Some(WatchKey::Scroll(ScrollAction::Down)), // VK_DOWN
        0x21 => return Some(WatchKey::Scroll(ScrollAction::PageUp)), // VK_PRIOR
        0x22 => return Some(WatchKey::Scroll(ScrollAction::PageDown)), // VK_NEXT
        0x24 => return Some(WatchKey::Scroll(ScrollAction::Top)), // VK_HOME
        0x23 => return Some(WatchKey::Scroll(ScrollAction::Bottom)), // VK_END
        _ => {}
    }
    match rec.key_event.unicode_char {
        ch if ch == u16::from(b'q') || ch == u16::from(b'Q') => Some(WatchKey::Quit),
        ch if ch == u16::from(b'p') || ch == u16::from(b'P') => Some(WatchKey::TogglePause),
        ch if ch == u16::from(b'r') || ch == u16::from(b'R') => Some(WatchKey::ForceRefresh),
        ch if ch == u16::from(b'm') || ch == u16::from(b'M') => Some(WatchKey::CycleMode),
        ch if ch == u16::from(b'k') => Some(WatchKey::Scroll(ScrollAction::Up)),
        ch if ch == u16::from(b'j') => Some(WatchKey::Scroll(ScrollAction::Down)),
        ch if ch == u16::from(b'b') || ch == u16::from(b'u') => {
            Some(WatchKey::Scroll(ScrollAction::PageUp))
        }
        ch if ch == u16::from(b' ') || ch == u16::from(b'd') => {
            Some(WatchKey::Scroll(ScrollAction::PageDown))
        }
        ch if ch == u16::from(b'g') => Some(WatchKey::Scroll(ScrollAction::Top)),
        ch if ch == u16::from(b'G') => Some(WatchKey::Scroll(ScrollAction::Bottom)),
        _ => None,
    }
}

#[cfg(test)]
pub(crate) fn is_windows_quit_key_event(rec: &InputRecord) -> bool {
    windows_watch_key_event(rec) == Some(WatchKey::Quit)
}

#[cfg(unix)]
fn is_foreground_tty(fd: libc::c_int) -> bool {
    // SAFETY: `tcgetpgrp` and `getpgrp` operate on an open fd / no memory pointers.
    unsafe {
        let fg_pgid = libc::tcgetpgrp(fd);
        fg_pgid > 0 && fg_pgid == libc::getpgrp()
    }
}

/// RAII guard for non-blocking interactive key polling on stdin during `--watch`.
#[cfg(unix)]
struct WatchInputGuard {
    fd: libc::c_int,
    orig: Option<libc::termios>,
    active: bool,
    stdin_is_tty: bool,
    eof_or_err: bool,
    parser: WatchKeyParser,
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
            parser: WatchKeyParser::default(),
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

    fn poll_key(&mut self, timeout: Duration) -> Option<WatchKey> {
        if !self.active && !self.try_activate() {
            if !timeout.is_zero() {
                std::thread::sleep(timeout);
            }
            return None;
        }
        if !is_foreground_tty(self.fd) {
            if !timeout.is_zero() {
                std::thread::sleep(timeout);
            }
            return None;
        }
        if let Some(key) = self.parser.pop_pending() {
            return Some(key);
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
            return None;
        }
        if ready == 0 {
            // Standalone `Esc` without a quick follow-up byte clears partial escape state so a
            // stray Esc tap does not swallow the next command key.
            if timeout >= Duration::from_millis(25) {
                self.parser.reset();
            }
            return None;
        }
        if (pfd.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLNVAL)) != 0
            && (pfd.revents & libc::POLLIN) == 0
        {
            self.eof_or_err = true;
            self.active = false;
            return None;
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
                return None;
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
        None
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

    fn poll_key(&mut self, timeout: Duration) -> Option<WatchKey> {
        const WAIT_OBJECT_0: u32 = 0;
        if !self.active {
            if !timeout.is_zero() {
                std::thread::sleep(timeout);
            }
            return None;
        }
        let timeout_ms = if timeout.is_zero() {
            0
        } else {
            (timeout.as_millis().min(u32::MAX as u128) as u32).max(1)
        };
        // SAFETY: `self.handle` is a valid console input handle confirmed by `GetConsoleMode`.
        if unsafe { WaitForSingleObject(self.handle, timeout_ms) } != WAIT_OBJECT_0 {
            return None;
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
            if let Some(key) = windows_watch_key_event(&rec) {
                return Some(key);
            }
        }
        None
    }
}

#[cfg(not(any(unix, windows)))]
struct WatchInputGuard;

#[cfg(not(any(unix, windows)))]
impl WatchInputGuard {
    fn enter() -> Self {
        Self
    }

    fn poll_key(&mut self, timeout: Duration) -> Option<WatchKey> {
        if !timeout.is_zero() {
            std::thread::sleep(timeout);
        }
        None
    }
}

fn install_stop_handler() {
    STOP_REQUESTED.store(false, Ordering::Relaxed);
    #[cfg(unix)]
    {
        SUSPEND_REQUESTED.store(false, Ordering::Relaxed);
        RESIZE_REQUESTED.store(false, Ordering::Relaxed);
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
        install_unix_signal_if_not_ignored(
            libc::SIGWINCH,
            handle_unix_winch as *const () as libc::sighandler_t,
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
    #[cfg_attr(not(any(unix, test)), allow(dead_code))]
    Resize,
    Key(WatchKey),
}

#[cfg(any(unix, test))]
fn take_resize_action(flag: &AtomicBool, stdout_is_tty: bool, use_alt_screen: bool) -> bool {
    flag.swap(false, Ordering::Relaxed) && stdout_is_tty && use_alt_screen
}

fn run_watch_loop_interactive_inner(
    interval: Duration,
    max_ticks: Option<usize>,
    stop: &AtomicBool,
    on_event: &mut dyn FnMut(WatchEvent) -> anyhow::Result<()>,
    wait: &mut dyn FnMut(Duration) -> WaitAction,
) -> anyhow::Result<()> {
    const SLEEP_SLICE: Duration = Duration::from_millis(50);
    let mut count = 0usize;
    let mut paused = false;
    let mut next_event = WatchEvent::Tick;
    let mut next_tick_at = Instant::now() + interval;

    while !stop.load(Ordering::Relaxed) {
        if matches!(next_event, WatchEvent::Tick) && max_ticks.is_some_and(|max| count >= max) {
            break;
        }
        on_event(next_event)?;
        if matches!(next_event, WatchEvent::Tick) {
            count += 1;
        }
        if matches!(
            next_event,
            WatchEvent::Tick
                | WatchEvent::ForceRefresh
                | WatchEvent::CycleMode
                | WatchEvent::PauseChanged(false)
        ) || (matches!(next_event, WatchEvent::Redraw) && !paused)
        {
            next_tick_at = Instant::now() + interval;
        }

        if max_ticks.is_some_and(|max| count >= max) || stop.load(Ordering::Relaxed) {
            break;
        }
        if !paused && Instant::now() >= next_tick_at {
            next_event = WatchEvent::Tick;
            continue;
        }
        match wait(Duration::ZERO) {
            WaitAction::Key(WatchKey::Quit) => return Ok(()),
            WaitAction::Key(WatchKey::TogglePause) => {
                paused = !paused;
                next_event = WatchEvent::PauseChanged(paused);
                continue;
            }
            WaitAction::Key(WatchKey::ForceRefresh) => {
                next_event = WatchEvent::ForceRefresh;
                continue;
            }
            WaitAction::Key(WatchKey::CycleMode) => {
                next_event = WatchEvent::CycleMode;
                continue;
            }
            WaitAction::Key(WatchKey::Scroll(action)) => {
                next_event = WatchEvent::Scroll(action);
                continue;
            }
            WaitAction::Resize => {
                next_event = WatchEvent::Resize;
                continue;
            }
            WaitAction::Redraw => {
                next_event = WatchEvent::Redraw;
                continue;
            }
            WaitAction::Continue => {}
        }

        while !stop.load(Ordering::Relaxed) {
            let slice = if paused {
                SLEEP_SLICE
            } else {
                let now = Instant::now();
                if now >= next_tick_at {
                    next_event = WatchEvent::Tick;
                    break;
                }
                next_tick_at.saturating_duration_since(now).min(SLEEP_SLICE)
            };
            match wait(slice) {
                WaitAction::Key(WatchKey::Quit) => return Ok(()),
                WaitAction::Key(WatchKey::TogglePause) => {
                    paused = !paused;
                    next_event = WatchEvent::PauseChanged(paused);
                    break;
                }
                WaitAction::Key(WatchKey::ForceRefresh) => {
                    next_event = WatchEvent::ForceRefresh;
                    break;
                }
                WaitAction::Key(WatchKey::CycleMode) => {
                    next_event = WatchEvent::CycleMode;
                    break;
                }
                WaitAction::Key(WatchKey::Scroll(action)) => {
                    next_event = WatchEvent::Scroll(action);
                    break;
                }
                WaitAction::Resize => {
                    next_event = WatchEvent::Resize;
                    break;
                }
                WaitAction::Redraw => {
                    next_event = WatchEvent::Redraw;
                    break;
                }
                WaitAction::Continue => {}
            }
        }
    }
    Ok(())
}

fn run_watch_loop_inner(
    interval: Duration,
    max_ticks: Option<usize>,
    stop: &AtomicBool,
    tick: &mut dyn FnMut() -> anyhow::Result<()>,
    wait: &mut dyn FnMut(Duration) -> WaitAction,
) -> anyhow::Result<()> {
    run_watch_loop_interactive_inner(
        interval,
        max_ticks,
        stop,
        &mut |event| match event {
            WatchEvent::Tick | WatchEvent::Redraw | WatchEvent::Resize => tick(),
            WatchEvent::ForceRefresh
            | WatchEvent::PauseChanged(_)
            | WatchEvent::CycleMode
            | WatchEvent::Scroll(_) => Ok(()),
        },
        wait,
    )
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
            WaitAction::Key(WatchKey::Quit)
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

/// Write `bytes` to `writer` and flush, returning `Ok(false)` on [`std::io::ErrorKind::BrokenPipe`]
/// so piped callers (e.g. `retch --watch --format jsonl | head -n 1`) exit cleanly without an
/// `EPIPE` error message while all other I/O errors still propagate.
pub fn write_frame_checked(writer: &mut impl Write, bytes: &[u8]) -> std::io::Result<bool> {
    match writer.write_all(bytes).and_then(|()| writer.flush()) {
        Ok(()) => Ok(true),
        Err(err) if err.kind() == std::io::ErrorKind::BrokenPipe => Ok(false),
        Err(err) => Err(err),
    }
}

#[cfg(unix)]
fn is_fifo_fd(fd: libc::c_int) -> bool {
    // SAFETY: `st` is zeroed before `fstat` writes into it for open descriptor `fd`.
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    // SAFETY: `st` points to valid writable `libc::stat` storage.
    if unsafe { libc::fstat(fd, &mut st) } != 0 {
        return false;
    }
    (st.st_mode & libc::S_IFMT) == libc::S_IFIFO
}

#[cfg(unix)]
fn is_pipe_write_end_closed(fd: libc::c_int) -> bool {
    let mut pfd = libc::pollfd {
        fd,
        events: libc::POLLOUT,
        revents: 0,
    };
    // SAFETY: `pfd` is a valid single-element stack struct referencing open `fd`.
    let ready = unsafe { libc::poll(&mut pfd, 1, 0) };
    // Check only POLLHUP | POLLERR (never POLLNVAL, which macOS reports for `/dev/null`).
    ready > 0 && (pfd.revents & (libc::POLLHUP | libc::POLLERR)) != 0
}

/// Run `next_frame` on every [`WatchEvent`] until interrupted (`q`/`Q`, `Ctrl+C`, `SIGTERM`,
/// or `SIGQUIT`; supports `Ctrl+Z` suspend/resume cleanly on Unix).
///
/// When `interactive_controls` is `true`, `p`/`P` (pause/resume), `r`/`R` (force refresh), and
/// `m`/`M` (cycle display mode) are dispatched alongside `q`/`Q`/`Ctrl+C`; otherwise only quit
/// keys are honored. Renders each complete frame into memory *before* writing to stdout,
/// eliminating pre-probe blank flashes.
pub fn run_watch_interactive(
    interval: Duration,
    use_alt_screen: bool,
    interactive_controls: bool,
    mut next_frame: impl FnMut(WatchEvent) -> anyhow::Result<Option<(Vec<u8>, bool, bool)>>,
) -> anyhow::Result<()> {
    let stdout_is_tty = std::io::stdout().is_terminal();
    #[cfg(unix)]
    let stdout_is_pipe = !stdout_is_tty && is_fifo_fd(libc::STDOUT_FILENO);
    install_stop_handler();
    // Defer entering the alt screen and configuring input until tick 1 finishes so slow initial
    // probes and terminal queries (e.g. Zellij Kitty `/dev/tty`) run undisturbed first.
    // Declared so `input_guard` drops before `screen_guard` when unwinding/returning.
    let screen_guard: std::cell::RefCell<Option<WatchScreenGuard>> = std::cell::RefCell::new(None);
    let input_guard: std::cell::RefCell<Option<WatchInputGuard>> = std::cell::RefCell::new(None);
    let mut prev_was_graphical = false;
    let mut prev_had_kitty = false;

    run_watch_loop_interactive_inner(
        interval,
        None,
        &STOP_REQUESTED,
        &mut |event| {
            let Some((frame_bytes, is_graphical, is_kitty)) = next_frame(event)? else {
                return Ok(());
            };
            if screen_guard.borrow().is_none() {
                if STOP_REQUESTED.load(Ordering::Relaxed) {
                    return Ok(());
                }
                *screen_guard.borrow_mut() =
                    Some(WatchScreenGuard::enter(stdout_is_tty, use_alt_screen));
                *input_guard.borrow_mut() = Some(WatchInputGuard::enter());
            }
            let mut out = std::io::stdout().lock();
            let written = if stdout_is_tty && use_alt_screen {
                // Clear prior graphics (and delete Kitty placements) when scrolling off a
                // graphical logo into text mode.
                let clear_prior_graphics = prev_was_graphical && !is_graphical;
                let delete_kitty = is_kitty || (prev_had_kitty && !is_graphical);
                let wrapped = format_tty_watch_frame(
                    &frame_bytes,
                    is_graphical || clear_prior_graphics,
                    delete_kitty,
                );
                let ok = write_frame_checked(&mut out, &wrapped)?;
                if ok {
                    prev_was_graphical = is_graphical;
                    prev_had_kitty = is_kitty;
                }
                ok
            } else {
                write_frame_checked(&mut out, &frame_bytes)?
            };
            if !written {
                STOP_REQUESTED.store(true, Ordering::Relaxed);
            }
            Ok(())
        },
        &mut |wait| {
            #[cfg(unix)]
            if stdout_is_pipe && is_pipe_write_end_closed(libc::STDOUT_FILENO) {
                return WaitAction::Key(WatchKey::Quit);
            }
            #[cfg(unix)]
            if handle_pending_suspend(&screen_guard, &input_guard) {
                return WaitAction::Redraw;
            }
            #[cfg(unix)]
            if take_resize_action(&RESIZE_REQUESTED, stdout_is_tty, use_alt_screen) {
                return WaitAction::Resize;
            }
            let key = if let Some(ref mut guard) = *input_guard.borrow_mut() {
                guard.poll_key(wait)
            } else {
                if !wait.is_zero() {
                    std::thread::sleep(wait);
                }
                None
            };
            #[cfg(unix)]
            if stdout_is_pipe && is_pipe_write_end_closed(libc::STDOUT_FILENO) {
                return WaitAction::Key(WatchKey::Quit);
            }
            #[cfg(unix)]
            if handle_pending_suspend(&screen_guard, &input_guard) {
                return WaitAction::Redraw;
            }
            #[cfg(unix)]
            if key.is_none() && take_resize_action(&RESIZE_REQUESTED, stdout_is_tty, use_alt_screen)
            {
                return WaitAction::Resize;
            }
            match key {
                Some(WatchKey::Quit) => WaitAction::Key(WatchKey::Quit),
                Some(other) if interactive_controls => WaitAction::Key(other),
                _ => WaitAction::Continue,
            }
        },
    )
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
    run_watch_interactive(interval, use_alt_screen, false, |event| match event {
        WatchEvent::Tick | WatchEvent::Redraw | WatchEvent::Resize => Ok(Some(next_frame()?)),
        WatchEvent::ForceRefresh
        | WatchEvent::PauseChanged(_)
        | WatchEvent::CycleMode
        | WatchEvent::Scroll(_) => Ok(None),
    })
}

/// Stable per-mount sparkline key for `disk` entries across `--watch` mode switches.
pub(crate) fn disk_series_key(clean_value: &str, idx: usize) -> String {
    if let Some((mount_fs, _)) = clean_value.rsplit_once("): ") {
        format!("disk:{mount_fs})")
    } else {
        format!("disk:{idx}")
    }
}

/// Parse `"<device> R: <rate> W: <rate>"` or `"<iface> RX: <rate> TX: <rate>"` into
/// `(device, combined_bytes_per_sec)`.
pub fn parse_io_total_rate(line: &str) -> Option<(String, f64)> {
    for (read_tag, write_tag) in [(" RX: ", " TX: "), (" R: ", " W: ")] {
        let Some((before_write, write_str)) = line.rsplit_once(write_tag) else {
            continue;
        };
        let Some((device, read_str)) = before_write.rsplit_once(read_tag) else {
            continue;
        };
        let device = device.trim();
        if device.is_empty() {
            continue;
        }
        let read_bps = parse_rate_bps(read_str.trim())?;
        let write_bps = parse_rate_bps(write_str.trim())?;
        return Some((device.to_string(), read_bps + write_bps));
    }
    None
}

fn parse_rate_bps(s: &str) -> Option<f64> {
    let mut parts = s.split_whitespace();
    let num_str = parts.next()?;
    let unit_str = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let val: f64 = num_str.parse().ok()?;
    if !val.is_finite() || val < 0.0 {
        return None;
    }
    let mult = match unit_str {
        "B/s" => 1.0,
        "KB/s" | "KiB/s" => 1024.0,
        "MB/s" | "MiB/s" => 1024.0 * 1024.0,
        "GB/s" | "GiB/s" => 1024.0 * 1024.0 * 1024.0,
        "TB/s" | "TiB/s" => 1024.0 * 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some(val * mult)
}

/// Rolling sample buffer for Unicode sparklines (`▁▂▃▄▅▆▇█`) rendered beside `--bars` in `--watch`.
#[derive(Debug, Default, Clone)]
pub struct WatchHistory {
    series: HashMap<String, VecDeque<f64>>,
}

impl WatchHistory {
    /// Push a finite sample onto `key`, retaining at most [`SPARKLINE_LEN`] recent values.
    pub fn push(&mut self, key: &str, value: f64) {
        if !value.is_finite() {
            return;
        }
        let entry = self
            .series
            .entry(key.to_string())
            .or_insert_with(|| VecDeque::with_capacity(SPARKLINE_LEN));
        if entry.len() == SPARKLINE_LEN {
            entry.pop_front();
        }
        entry.push_back(value);
    }

    /// Extract and append current telemetry samples from `info` for `--watch` sparklines.
    pub fn record_snapshot(&mut self, info: &crate::fetch::SystemInfo) {
        if let Some(usage) = &info.cpu_usage {
            let clean = crate::display::sanitize_terminal_text(usage);
            if let Some((_, pct)) = crate::display::extract_bar_percentage("CPU Usage", &clean) {
                self.push("cpu-usage", pct);
            }
        }
        for (idx, usage) in info.gpu_usage.iter().enumerate() {
            let clean = crate::display::sanitize_terminal_text(usage);
            if let Some((_, pct)) = crate::display::extract_bar_percentage("GPU Usage", &clean) {
                self.push(&format!("gpu-usage:{idx}"), pct);
            }
        }
        for (idx, usage) in info.npu_usage.iter().enumerate() {
            let clean = crate::display::sanitize_terminal_text(usage);
            if let Some((_, pct)) = crate::display::extract_bar_percentage("NPU Usage", &clean) {
                self.push(&format!("npu-usage:{idx}"), pct);
            }
        }
        let mem_clean = crate::display::sanitize_terminal_text(&info.memory);
        if let Some((_, pct)) = crate::display::extract_bar_percentage("Memory Usage", &mem_clean) {
            self.push("memory", pct);
        }
        let swap_clean = crate::display::sanitize_terminal_text(&info.swap);
        if let Some((_, pct)) = crate::display::extract_bar_percentage("Swap", &swap_clean) {
            self.push("swap", pct);
        }
        for (idx, disk) in info.disks.iter().enumerate() {
            let clean = crate::display::sanitize_terminal_text(disk);
            if let Some((_, pct)) = crate::display::extract_bar_percentage("Disk", &clean) {
                self.push(&disk_series_key(&clean, idx), pct);
            }
        }
        if let Some(bat) = &info.battery {
            let clean = crate::display::sanitize_terminal_text(bat);
            if let Some((_, pct)) = crate::display::extract_bar_percentage("Battery", &clean) {
                self.push("battery", pct);
            }
        }
        for line in &info.disk_io {
            let clean = crate::display::strip_sgr(&crate::display::sanitize_terminal_text(line));
            if let Some((dev, total)) = parse_io_total_rate(&clean) {
                self.push(&format!("disk-io:{dev}"), total);
            }
        }
        for line in &info.net_io {
            let clean = crate::display::strip_sgr(&crate::display::sanitize_terminal_text(line));
            if let Some((iface, total)) = parse_io_total_rate(&clean) {
                self.push(&format!("net-io:{iface}"), total);
            }
        }
    }

    /// Render a fixed `0..=100%` sparkline for `key`, or `None` if fewer than 2 samples exist.
    pub fn render_fixed(&self, key: &str) -> Option<String> {
        let q = self.series.get(key)?;
        if q.len() < 2 {
            return None;
        }
        Some(
            q.iter()
                .map(|&v| {
                    let norm = (v.clamp(0.0, 100.0)) / 100.0;
                    let idx = (norm * 7.0).round() as usize;
                    SPARK_BLOCKS[idx.min(7)]
                })
                .collect(),
        )
    }

    /// Render a window-scaled sparkline relative to the series maximum (minimum 2 samples).
    pub fn render_auto(&self, key: &str) -> Option<String> {
        let q = self.series.get(key)?;
        if q.len() < 2 {
            return None;
        }
        let max = q.iter().copied().fold(0.0_f64, f64::max);
        if max <= 0.0 {
            return Some("▁".repeat(q.len()));
        }
        Some(
            q.iter()
                .map(|&v| {
                    let norm = (v.max(0.0) / max).clamp(0.0, 1.0);
                    let idx = (norm * 7.0).round() as usize;
                    SPARK_BLOCKS[idx.min(7)]
                })
                .collect(),
        )
    }

    /// Clear all stored sparkline samples.
    pub fn clear(&mut self) {
        self.series.clear();
    }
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
                    WaitAction::Key(WatchKey::Quit)
                }
            },
        )
        .unwrap();
        assert_eq!(ticks, 2);
        assert!(t0.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn quit_key_parser_handles_split_escape_sequences_and_reset() {
        let mut parser = WatchKeyParser::default();
        // Split SS3 F2 (\x1b O Q) across three reads must not quit.
        assert_eq!(parser.feed(b"\x1b"), None);
        assert_eq!(parser.feed(b"O"), None);
        assert_eq!(parser.feed(b"Q"), None);
        assert_eq!(parser.feed(b"q"), Some(WatchKey::Quit));

        let mut csi = WatchKeyParser::default();
        // Split CSI (\x1b[1;2Q) across two reads must not quit.
        assert_eq!(csi.feed(b"\x1b[1;"), None);
        assert_eq!(csi.feed(b"2Q"), None);
        // Function/CSI sequences ending in P/R/M must not trigger pause/refresh/mode.
        assert_eq!(
            csi.feed(b"\x1bOP\x1bOR\x1b[1;2P\x1b[1;2R\x1b[<64;10;20M"),
            None
        );
        // Back-to-back ESC + SS3 across reads must not quit.
        assert_eq!(csi.feed(b"\x1b"), None);
        assert_eq!(csi.feed(b"\x1bOQ"), None);
        // Standalone ESC cleared by reset allows a following `q` to quit.
        assert_eq!(csi.feed(b"\x1b"), None);
        csi.reset();
        assert_eq!(csi.feed(b"q"), Some(WatchKey::Quit));

        // Ctrl+C quits even immediately after ESC or mid-CSI.
        let mut ctrl = WatchKeyParser::default();
        assert_eq!(ctrl.feed(b"\x1b"), None);
        assert_eq!(ctrl.feed(b"\x03"), Some(WatchKey::Quit));
        assert_eq!(ctrl.feed(b"\x1b[1"), None);
        assert_eq!(ctrl.feed(b"\x03"), Some(WatchKey::Quit));
    }

    #[test]
    fn watch_key_parser_distinguishes_interactive_commands() {
        let mut parser = WatchKeyParser::default();
        assert_eq!(parser.feed(b"p"), Some(WatchKey::TogglePause));
        assert_eq!(parser.feed(b"P"), Some(WatchKey::TogglePause));
        assert_eq!(parser.feed(b"r"), Some(WatchKey::ForceRefresh));
        assert_eq!(parser.feed(b"R"), Some(WatchKey::ForceRefresh));
        assert_eq!(parser.feed(b"m"), Some(WatchKey::CycleMode));
        assert_eq!(parser.feed(b"M"), Some(WatchKey::CycleMode));
        // Quit takes precedence if bundled in the same read after another command.
        assert_eq!(parser.feed(b"pq"), Some(WatchKey::Quit));
        assert_eq!(parser.pop_pending(), None);

        // Multiple non-quit commands in one read remain queued in FIFO order.
        assert_eq!(parser.feed(b"prm"), Some(WatchKey::TogglePause));
        assert_eq!(parser.pop_pending(), Some(WatchKey::ForceRefresh));
        assert_eq!(parser.pop_pending(), Some(WatchKey::CycleMode));
        assert_eq!(parser.pop_pending(), None);

        let mk_key = |ch: u16, state: u32| InputRecord {
            event_type: 0x0001,
            _pad: 0,
            key_event: KeyEventRecord {
                b_key_down: 1,
                w_repeat_count: 1,
                w_virtual_key_code: 0,
                w_virtual_scan_code: 0,
                unicode_char: ch,
                dw_control_key_state: state,
            },
        };
        assert_eq!(
            windows_watch_key_event(&mk_key(b'p' as u16, 0)),
            Some(WatchKey::TogglePause)
        );
        assert_eq!(
            windows_watch_key_event(&mk_key(b'R' as u16, 0)),
            Some(WatchKey::ForceRefresh)
        );
        assert_eq!(
            windows_watch_key_event(&mk_key(b'm' as u16, 0)),
            Some(WatchKey::CycleMode)
        );
        assert_eq!(windows_watch_key_event(&mk_key(b'p' as u16, 0x0008)), None);
    }

    #[test]
    fn interactive_watch_loop_handles_pause_refresh_mode_and_quit() {
        let stop = AtomicBool::new(false);
        let mut events = Vec::new();
        let mut wait_step = 0usize;
        run_watch_loop_interactive_inner(
            Duration::from_secs(60),
            None,
            &stop,
            &mut |ev| {
                events.push(ev);
                Ok(())
            },
            &mut |wait| {
                wait_step += 1;
                match wait_step {
                    1 => {
                        assert_eq!(wait, Duration::ZERO);
                        WaitAction::Continue
                    }
                    2 => WaitAction::Key(WatchKey::TogglePause),
                    3 => {
                        assert_eq!(wait, Duration::ZERO);
                        WaitAction::Continue
                    }
                    // While paused, timed polls use SLEEP_SLICE and do not advance interval ticks.
                    4 => {
                        assert_eq!(wait, Duration::from_millis(50));
                        WaitAction::Key(WatchKey::ForceRefresh)
                    }
                    5 => WaitAction::Key(WatchKey::CycleMode),
                    6 => WaitAction::Key(WatchKey::TogglePause),
                    7 => WaitAction::Key(WatchKey::Quit),
                    _ => WaitAction::Key(WatchKey::Quit),
                }
            },
        )
        .unwrap();
        assert_eq!(
            events,
            vec![
                WatchEvent::Tick,
                WatchEvent::PauseChanged(true),
                WatchEvent::ForceRefresh,
                WatchEvent::CycleMode,
                WatchEvent::PauseChanged(false),
            ]
        );
    }

    #[test]
    fn watch_footer_and_interval_formatting() {
        assert_eq!(format_watch_interval(Duration::from_secs(2)), "2s");
        assert_eq!(format_watch_interval(Duration::from_millis(500)), "0.5s");
        assert_eq!(format_watch_interval(Duration::from_millis(1250)), "1.25s");
        assert_eq!(
            format_watch_footer(Duration::from_secs(2), "telemetry", false),
            "watch 2s · telemetry · [p]ause [r]efresh [m]ode [q]uit"
        );
        assert_eq!(
            format_watch_footer(Duration::from_millis(500), "long", true),
            "watch 0.5s · long · PAUSED · [p]resume [r]efresh [m]ode [q]uit"
        );
    }

    #[test]
    fn watch_history_sparklines_and_io_rate_parsing() {
        let (dev, bps) = parse_io_total_rate("nvme0n1 R: 1.0 MB/s W: 512 B/s").unwrap();
        assert_eq!(dev, "nvme0n1");
        assert!((bps - (1024.0 * 1024.0 + 512.0)).abs() < 1e-6);

        let (iface, net_bps) =
            parse_io_total_rate("Local Area Connection* 1 RX: 2.0 KB/s TX: 0 B/s").unwrap();
        assert_eq!(iface, "Local Area Connection* 1");
        assert!((net_bps - 2048.0).abs() < 1e-6);
        assert!(parse_io_total_rate("malformed line").is_none());

        let mut hist = WatchHistory::default();
        hist.push("cpu-usage", 0.0);
        // Single sample stays hidden so tick 1 never emits a 1-char stub.
        assert_eq!(hist.render_fixed("cpu-usage"), None);
        assert_eq!(hist.render_auto("disk-io:nvme0n1"), None);

        hist.push("cpu-usage", 100.0);
        assert_eq!(hist.render_fixed("cpu-usage").as_deref(), Some("▁█"));

        for v in [10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0] {
            hist.push("mem", v);
        }
        // Window is capped at SPARKLINE_LEN (8), dropping initial 0/10.
        assert_eq!(
            hist.render_fixed("mem").unwrap().chars().count(),
            SPARKLINE_LEN
        );

        hist.push("io", 0.0);
        hist.push("io", 0.0);
        assert_eq!(hist.render_auto("io").as_deref(), Some("▁▁"));
        hist.push("io", 1000.0);
        assert_eq!(hist.render_auto("io").as_deref(), Some("▁▁█"));

        hist.clear();
        assert_eq!(hist.render_fixed("cpu-usage"), None);
    }

    #[test]
    fn watch_key_parser_decodes_scroll_keys_and_ignores_invalid_csi() {
        let mut parser = WatchKeyParser::default();
        assert_eq!(
            parser.feed(b"\x1b[A"),
            Some(WatchKey::Scroll(ScrollAction::Up))
        );
        assert_eq!(
            parser.feed(b"\x1b[B"),
            Some(WatchKey::Scroll(ScrollAction::Down))
        );
        assert_eq!(
            parser.feed(b"\x1bOA"),
            Some(WatchKey::Scroll(ScrollAction::Up))
        );
        assert_eq!(
            parser.feed(b"\x1bOB"),
            Some(WatchKey::Scroll(ScrollAction::Down))
        );
        assert_eq!(
            parser.feed(b"\x1b[5~"),
            Some(WatchKey::Scroll(ScrollAction::PageUp))
        );
        assert_eq!(
            parser.feed(b"\x1b[6~"),
            Some(WatchKey::Scroll(ScrollAction::PageDown))
        );
        assert_eq!(
            parser.feed(b"\x1b[H"),
            Some(WatchKey::Scroll(ScrollAction::Top))
        );
        assert_eq!(
            parser.feed(b"\x1bOH"),
            Some(WatchKey::Scroll(ScrollAction::Top))
        );
        assert_eq!(
            parser.feed(b"\x1b[1~"),
            Some(WatchKey::Scroll(ScrollAction::Top))
        );
        assert_eq!(
            parser.feed(b"\x1b[7~"),
            Some(WatchKey::Scroll(ScrollAction::Top))
        );
        assert_eq!(
            parser.feed(b"\x1b[F"),
            Some(WatchKey::Scroll(ScrollAction::Bottom))
        );
        assert_eq!(
            parser.feed(b"\x1bOF"),
            Some(WatchKey::Scroll(ScrollAction::Bottom))
        );
        assert_eq!(
            parser.feed(b"\x1b[4~"),
            Some(WatchKey::Scroll(ScrollAction::Bottom))
        );
        assert_eq!(
            parser.feed(b"\x1b[8~"),
            Some(WatchKey::Scroll(ScrollAction::Bottom))
        );

        // Split arrow and PageDown sequences across reads.
        assert_eq!(parser.feed(b"\x1b["), None);
        assert_eq!(parser.feed(b"A"), Some(WatchKey::Scroll(ScrollAction::Up)));
        assert_eq!(parser.feed(b"\x1b[6"), None);
        assert_eq!(
            parser.feed(b"~"),
            Some(WatchKey::Scroll(ScrollAction::PageDown))
        );

        // Vi/pager navigation keys.
        assert_eq!(parser.feed(b"k"), Some(WatchKey::Scroll(ScrollAction::Up)));
        assert_eq!(
            parser.feed(b"j"),
            Some(WatchKey::Scroll(ScrollAction::Down))
        );
        assert_eq!(
            parser.feed(b"b"),
            Some(WatchKey::Scroll(ScrollAction::PageUp))
        );
        assert_eq!(
            parser.feed(b"u"),
            Some(WatchKey::Scroll(ScrollAction::PageUp))
        );
        assert_eq!(
            parser.feed(b" "),
            Some(WatchKey::Scroll(ScrollAction::PageDown))
        );
        assert_eq!(
            parser.feed(b"d"),
            Some(WatchKey::Scroll(ScrollAction::PageDown))
        );
        assert_eq!(parser.feed(b"g"), Some(WatchKey::Scroll(ScrollAction::Top)));
        assert_eq!(
            parser.feed(b"G"),
            Some(WatchKey::Scroll(ScrollAction::Bottom))
        );

        // Function keys, modified CSI, SGR mouse, and oversized CSI params stay ignored.
        assert_eq!(
            parser.feed(b"\x1bOP\x1bOQ\x1bOR\x1bOS\x1b[1;2Q\x1b[<64;10;20M"),
            None
        );
        assert_eq!(parser.feed(b"\x1b[12345678901234567A"), None);

        let mk_vk = |vk: u16, ch: u16, state: u32| InputRecord {
            event_type: 0x0001,
            _pad: 0,
            key_event: KeyEventRecord {
                b_key_down: 1,
                w_repeat_count: 1,
                w_virtual_key_code: vk,
                w_virtual_scan_code: 0,
                unicode_char: ch,
                dw_control_key_state: state,
            },
        };
        assert_eq!(
            windows_watch_key_event(&mk_vk(0x26, 0, 0)),
            Some(WatchKey::Scroll(ScrollAction::Up))
        );
        assert_eq!(
            windows_watch_key_event(&mk_vk(0x28, 0, 0)),
            Some(WatchKey::Scroll(ScrollAction::Down))
        );
        assert_eq!(
            windows_watch_key_event(&mk_vk(0x21, 0, 0)),
            Some(WatchKey::Scroll(ScrollAction::PageUp))
        );
        assert_eq!(
            windows_watch_key_event(&mk_vk(0x22, 0, 0)),
            Some(WatchKey::Scroll(ScrollAction::PageDown))
        );
        assert_eq!(
            windows_watch_key_event(&mk_vk(0x24, 0, 0)),
            Some(WatchKey::Scroll(ScrollAction::Top))
        );
        assert_eq!(
            windows_watch_key_event(&mk_vk(0x23, 0, 0)),
            Some(WatchKey::Scroll(ScrollAction::Bottom))
        );
        assert_eq!(
            windows_watch_key_event(&mk_vk(0, b'j' as u16, 0)),
            Some(WatchKey::Scroll(ScrollAction::Down))
        );
        assert_eq!(windows_watch_key_event(&mk_vk(0x26, 0, 0x0008)), None);
    }

    #[test]
    fn format_watch_footer_with_scroll_and_npu_history() {
        assert_eq!(
            format_watch_footer_with_scroll(
                Duration::from_secs(2),
                "telemetry",
                false,
                Some((1, 10, 40)),
            ),
            "watch 2s · telemetry · lines 1-10/40 · ↑/↓/j/k scroll [p]ause [r]efresh [m]ode [q]uit"
        );
        assert_eq!(
            format_watch_footer_with_scroll(
                Duration::from_secs(2),
                "detailed",
                true,
                Some((11, 20, 40)),
            ),
            "watch 2s · detailed · PAUSED · lines 11-20/40 · ↑/↓/j/k scroll [p]resume [r]efresh [m]ode [q]uit"
        );

        let mut info1 = crate::json::tests::sample_system_info();
        info1.npu_usage = vec!["0%".into()];
        let mut info2 = info1.clone();
        info2.npu_usage = vec!["100%".into()];
        let mut hist = WatchHistory::default();
        hist.record_snapshot(&info1);
        assert_eq!(hist.render_fixed("npu-usage:0"), None);
        hist.record_snapshot(&info2);
        assert_eq!(hist.render_fixed("npu-usage:0").as_deref(), Some("▁█"));
    }

    #[test]
    fn interactive_watch_loop_dispatches_scroll_and_resize() {
        let stop = AtomicBool::new(false);
        let mut events = Vec::new();
        let mut step = 0usize;
        run_watch_loop_interactive_inner(
            Duration::from_secs(60),
            None,
            &stop,
            &mut |ev| {
                events.push(ev);
                Ok(())
            },
            &mut |_| {
                step += 1;
                match step {
                    1 => WaitAction::Key(WatchKey::Scroll(ScrollAction::Down)),
                    2 => WaitAction::Resize,
                    _ => WaitAction::Key(WatchKey::Quit),
                }
            },
        )
        .unwrap();
        assert_eq!(
            events,
            vec![
                WatchEvent::Tick,
                WatchEvent::Scroll(ScrollAction::Down),
                WatchEvent::Resize,
            ]
        );
    }

    #[test]
    fn take_resize_action_clears_flag_and_requires_tty_alt_screen() {
        let flag = AtomicBool::new(true);
        assert!(take_resize_action(&flag, true, true));
        assert!(!flag.load(Ordering::Relaxed));

        // Second check sees cleared flag.
        assert!(!take_resize_action(&flag, true, true));

        // Piped or non-alt-screen sessions (e.g. JSONL) suppress Resize AND clear the flag.
        flag.store(true, Ordering::Relaxed);
        assert!(!take_resize_action(&flag, false, true));
        assert!(!flag.load(Ordering::Relaxed));

        flag.store(true, Ordering::Relaxed);
        assert!(!take_resize_action(&flag, true, false));
        assert!(!flag.load(Ordering::Relaxed));

        flag.store(true, Ordering::Relaxed);
        assert!(!take_resize_action(&flag, false, false));
        assert!(!flag.load(Ordering::Relaxed));
    }

    #[test]
    fn interactive_watch_loop_does_not_starve_ticks_during_scroll_and_resize() {
        let stop = AtomicBool::new(false);
        let mut events = Vec::new();
        let mut wait_calls = 0usize;
        run_watch_loop_interactive_inner(
            Duration::from_millis(60),
            Some(2),
            &stop,
            &mut |ev| {
                events.push(ev);
                Ok(())
            },
            &mut |_| {
                wait_calls += 1;
                if wait_calls > 80 {
                    return WaitAction::Key(WatchKey::Quit);
                }
                // Deliver the first scroll and resize immediately so a loaded CI VM cannot
                // overshoot the interval before both event kinds are observed.
                if wait_calls > 2 {
                    std::thread::sleep(Duration::from_millis(5));
                }
                if wait_calls % 2 == 1 {
                    WaitAction::Key(WatchKey::Scroll(ScrollAction::Down))
                } else {
                    WaitAction::Resize
                }
            },
        )
        .unwrap();

        let ticks = events.iter().filter(|e| **e == WatchEvent::Tick).count();
        let scrolls = events
            .iter()
            .filter(|e| matches!(e, WatchEvent::Scroll(_)))
            .count();
        let resizes = events.iter().filter(|e| **e == WatchEvent::Resize).count();
        assert_eq!(ticks, 2, "expected 2 ticks without starvation: {events:?}");
        assert!(scrolls >= 1, "expected scroll event: {events:?}");
        assert!(resizes >= 1, "expected resize event: {events:?}");
    }

    #[test]
    fn write_frame_checked_ignores_broken_pipe_and_propagates_other_errors() {
        struct MockWriter {
            buf: Vec<u8>,
            write_err: Option<std::io::ErrorKind>,
            flush_err: Option<std::io::ErrorKind>,
        }

        impl Write for MockWriter {
            fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
                if let Some(kind) = self.write_err {
                    return Err(std::io::Error::new(kind, "mock write error"));
                }
                self.buf.extend_from_slice(data);
                Ok(data.len())
            }

            fn flush(&mut self) -> std::io::Result<()> {
                if let Some(kind) = self.flush_err {
                    return Err(std::io::Error::new(kind, "mock flush error"));
                }
                Ok(())
            }
        }

        let mut ok_writer = MockWriter {
            buf: Vec::new(),
            write_err: None,
            flush_err: None,
        };
        assert!(write_frame_checked(&mut ok_writer, b"hello\n").unwrap());
        assert_eq!(ok_writer.buf, b"hello\n");

        let mut pipe_write = MockWriter {
            buf: Vec::new(),
            write_err: Some(std::io::ErrorKind::BrokenPipe),
            flush_err: None,
        };
        assert!(!write_frame_checked(&mut pipe_write, b"hello\n").unwrap());

        let mut pipe_flush = MockWriter {
            buf: Vec::new(),
            write_err: None,
            flush_err: Some(std::io::ErrorKind::BrokenPipe),
        };
        assert!(!write_frame_checked(&mut pipe_flush, b"hello\n").unwrap());

        let mut perm_err = MockWriter {
            buf: Vec::new(),
            write_err: Some(std::io::ErrorKind::PermissionDenied),
            flush_err: None,
        };
        let err = write_frame_checked(&mut perm_err, b"hello\n").unwrap_err();
        assert_eq!(err.kind(), std::io::ErrorKind::PermissionDenied);
    }

    #[cfg(unix)]
    #[test]
    fn unix_pipe_closure_detection_tracks_reader_fd() {
        let mut fds = [0 as libc::c_int; 2];
        // SAFETY: `fds` is a valid two-element buffer for `pipe`.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let [read_fd, write_fd] = fds;

        assert!(is_fifo_fd(write_fd));
        assert!(!is_pipe_write_end_closed(write_fd));

        // SAFETY: `read_fd` is an open pipe descriptor owned by this test.
        unsafe { libc::close(read_fd) };
        assert!(is_pipe_write_end_closed(write_fd));
        // SAFETY: `write_fd` is an open pipe descriptor owned by this test.
        unsafe { libc::close(write_fd) };

        let tmp_path =
            std::env::temp_dir().join(format!("retch-fifo-check-{}", std::process::id()));
        let file = std::fs::File::create(&tmp_path).expect("create temp regular file");
        use std::os::unix::io::AsRawFd;
        assert!(!is_fifo_fd(file.as_raw_fd()));
        drop(file);
        let _ = std::fs::remove_file(&tmp_path);
    }
}
