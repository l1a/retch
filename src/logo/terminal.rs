// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminal capability probes (Kitty, iTerm2, Sixel, Rio, and Zellij DA1/APC queries).

/// Returns true when the running terminal is Rio.
///
/// Checks `TERM` as well as `TERM_PROGRAM`. `TERM_PROGRAM` alone is not sufficient: it is not
/// in sudo's default `env_keep` list, so `sudo retch` lost Rio's graphics support entirely and
/// silently fell all the way back to Chafa. `TERM` **is** preserved by sudo (`xterm-rio` here),
/// and the same gap affects any launcher that starts retch with a trimmed environment.
pub(super) fn is_rio_terminal() -> bool {
    if let Ok(term) = std::env::var("TERM") {
        if term == "rio" || term.starts_with("xterm-rio") {
            return true;
        }
    }
    std::env::var("TERM_PROGRAM")
        .map(|t| t == "rio")
        .unwrap_or(false)
}

/// Returns true when `ZELLIJ_DESKTOP_TERMINAL` explicitly advertises Zellij's native terminal.
pub(super) fn is_zellij_desktop_env() -> bool {
    std::env::var("ZELLIJ_DESKTOP_TERMINAL")
        .map(|v| !v.is_empty() && v != "0")
        .unwrap_or(false)
}

/// Returns true when running inside a Zellij multiplexer or `zellij terminal` pane.
///
/// `zellij terminal` spawns `zellij --server` with `TERM=xterm-256color`, `ZELLIJ=0`,
/// `ZELLIJ_SESSION_NAME=<name>`, and `ZELLIJ_PANE_ID=<id>` in child panes, while sending
/// `KittyGraphicsSupport` over its internal client-to-server IPC rather than exporting a
/// terminal-specific environment variable into child shells.
pub(super) fn in_zellij_session() -> bool {
    ["ZELLIJ", "ZELLIJ_SESSION_NAME", "ZELLIJ_PANE_ID"]
        .iter()
        .any(|var| std::env::var(var).map(|v| !v.is_empty()).unwrap_or(false))
}

/// Returns true when `buf` contains a complete Primary Device Attributes (`\x1b[?...c`) reply.
#[cfg(any(unix, test))]
pub(super) fn has_primary_da1(buf: &[u8]) -> bool {
    let mut i = 0;
    while i + 3 < buf.len() {
        if buf[i] == 0x1b && buf[i + 1] == b'[' && buf[i + 2] == b'?' {
            let mut j = i + 3;
            while j < buf.len() && (0x30..=0x3f).contains(&buf[j]) {
                j += 1;
            }
            while j < buf.len() && (0x20..=0x2f).contains(&buf[j]) {
                j += 1;
            }
            if j < buf.len() && buf[j] == b'c' {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Scans `buf` for a complete Kitty graphics APC reply carrying `i=31` (matching our
/// `KITTY_GRAPHICS_QUERY`) and returns `(is_ok, reply_end)` for the last matching reply.
///
/// If an unterminated APC sequence is still streaming in at the tail of `buf`, returns `None`
/// until its terminator (`ESC \`, `ST`, or `BEL`) arrives.
#[cfg(any(unix, test))]
pub(super) fn find_kitty_query_reply(buf: &[u8]) -> Option<(bool, usize)> {
    let mut found: Option<(bool, usize)> = None;
    let mut i = 0;
    while i + 2 < buf.len() {
        let apc_body_start =
            if i + 3 <= buf.len() && buf[i] == 0x1b && buf[i + 1] == b'_' && buf[i + 2] == b'G' {
                Some(i + 3)
            } else if buf[i] == 0x9f && buf[i + 1] == b'G' {
                Some(i + 2)
            } else {
                None
            };

        if let Some(start) = apc_body_start {
            let mut end = start;
            let mut term_len = 0usize;
            while end < buf.len() {
                if buf[end] == 0x1b && end + 1 < buf.len() && buf[end + 1] == b'\\' {
                    term_len = 2;
                    break;
                }
                if buf[end] == 0x9c || buf[end] == 0x07 {
                    term_len = 1;
                    break;
                }
                end += 1;
            }
            if term_len == 0 {
                return None;
            }
            let body = &buf[start..end];
            if let Some(semi) = body.iter().position(|&b| b == b';') {
                let has_our_id = body[..semi].split(|&b| b == b',').any(|kv| kv == b"i=31");
                if has_our_id {
                    let is_ok = &body[semi + 1..] == b"OK";
                    found = Some((is_ok, end + term_len));
                }
            }
            i = end + term_len;
        } else {
            i += 1;
        }
    }
    found
}

/// Evaluates accumulated bytes from a Kitty graphics query (`a=q,i=31`) followed by Primary DA1
/// (`\x1b[c`).
///
/// Returns `None` until the trailing Primary DA1 (`\x1b[?...c`) barrier has arrived *after* any
/// `i=31` Kitty APC reply, so the caller never stops reading early on an out-of-order/stale DA1
/// and never leaves unread reply bytes in the PTY input buffer.
#[cfg(any(unix, test))]
pub(super) fn parse_kitty_query_response(buf: &[u8]) -> Option<bool> {
    if let Some((is_ok, reply_end)) = find_kitty_query_reply(buf) {
        if has_primary_da1(&buf[reply_end..]) {
            Some(is_ok)
        } else {
            None
        }
    } else if has_primary_da1(buf) {
        Some(false)
    } else {
        None
    }
}

/// Outcome of a single non-blocking poll + read iteration on `/dev/tty`.
#[cfg(any(unix, test))]
#[derive(Debug)]
pub(super) enum TtyPollStep {
    Data(usize),
    TimedOut,
    Closed,
}

/// Collects terminal query reply bytes until Primary DA1 (`\x1b[?...c`) arrives or the timeout /
/// byte budget expires.
///
/// Uses `initial_timeout` while waiting for the first `ESC` (`0x1b`) byte so non-answering
/// terminals fail fast, then extends the deadline by `drain_timeout` from the moment `0x1b` is
/// observed so a Kitty `OK` arriving near `initial_timeout` still drains its trailing Primary DA1
/// response instead of leaving unread CSI bytes on the PTY. Returns `true` strictly when BOTH the
/// Kitty `OK` APC reply and the trailing Primary DA1 barrier were consumed.
#[cfg(any(unix, test))]
pub(super) fn collect_kitty_query_reply<E, S>(
    initial_timeout: std::time::Duration,
    drain_timeout: std::time::Duration,
    max_bytes: usize,
    mut elapsed: E,
    mut step: S,
) -> bool
where
    E: FnMut() -> std::time::Duration,
    S: FnMut(std::time::Duration, &mut [u8]) -> TtyPollStep,
{
    let mut drain_deadline: Option<std::time::Duration> = None;
    let mut buf = Vec::with_capacity(128);
    let mut chunk = [0u8; 128];

    while buf.len() < max_bytes {
        let now = elapsed();
        let active_deadline = drain_deadline.unwrap_or(initial_timeout);
        let Some(remaining) = active_deadline.checked_sub(now) else {
            break;
        };
        if remaining.is_zero() {
            break;
        }

        let max_read = chunk.len().min(max_bytes - buf.len());
        match step(remaining, &mut chunk[..max_read]) {
            TtyPollStep::Data(0) | TtyPollStep::TimedOut | TtyPollStep::Closed => break,
            TtyPollStep::Data(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if drain_deadline.is_none() && buf.contains(&0x1b) {
                    drain_deadline = Some(elapsed().saturating_add(drain_timeout));
                }
                if let Some(supported) = parse_kitty_query_response(&buf) {
                    return supported;
                }
            }
        }
    }

    parse_kitty_query_response(&buf).unwrap_or(false)
}

/// Outcome of waiting for readability on a Unix file descriptor.
#[cfg(unix)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TtyWaitOutcome {
    Ready,
    TimedOut,
    Unsupported,
    Closed,
}

#[cfg(unix)]
#[allow(clippy::unnecessary_cast)]
pub(super) const MAX_SELECT_FD: libc::c_int = libc::FD_SETSIZE as libc::c_int;

/// Waits up to `remaining` for `fd` to become readable via `poll(2)`.
#[cfg(unix)]
pub(super) fn wait_fd_readable_poll(
    fd: libc::c_int,
    remaining: std::time::Duration,
) -> TtyWaitOutcome {
    let deadline = std::time::Instant::now() + remaining;
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return TtyWaitOutcome::TimedOut;
        }
        let timeout_ms = (left.as_millis().min(libc::c_int::MAX as u128) as libc::c_int).max(1);
        let mut pfd = libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: `pfd` is a valid stack `pollfd` of length 1 referencing open `fd`.
        let ready = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if ready < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return TtyWaitOutcome::Closed;
        }
        if ready == 0 {
            return TtyWaitOutcome::TimedOut;
        }
        if (pfd.revents & libc::POLLIN) != 0 {
            return TtyWaitOutcome::Ready;
        }
        if (pfd.revents & libc::POLLNVAL) != 0 {
            return TtyWaitOutcome::Unsupported;
        }
        return TtyWaitOutcome::Closed;
    }
}

/// Waits up to `remaining` for `fd` to become readable via `select(2)`.
///
/// Used on macOS where `poll(2)` does not support the `/dev/tty` clone device and immediately
/// returns `POLLNVAL`, and as a fallback if `poll(2)` reports `POLLNVAL` on other Unixes.
#[cfg(unix)]
pub(super) fn wait_fd_readable_select(
    fd: libc::c_int,
    remaining: std::time::Duration,
) -> TtyWaitOutcome {
    if !(0..MAX_SELECT_FD).contains(&fd) {
        return TtyWaitOutcome::Closed;
    }
    let deadline = std::time::Instant::now() + remaining;
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return TtyWaitOutcome::TimedOut;
        }
        // SAFETY: `rfds` is zero-initialized and then reset via `FD_ZERO` before `FD_SET`;
        // `fd` was verified in `0..MAX_SELECT_FD`.
        let mut rfds: libc::fd_set = unsafe { std::mem::MaybeUninit::zeroed().assume_init() };
        // SAFETY: `rfds` points to valid `fd_set` storage and `0 <= fd < FD_SETSIZE`.
        unsafe {
            libc::FD_ZERO(&mut rfds);
            libc::FD_SET(fd, &mut rfds);
        }
        let secs = left.as_secs().min(libc::time_t::MAX as u64) as libc::time_t;
        let mut usecs = left.subsec_micros() as libc::suseconds_t;
        if secs == 0 && usecs == 0 {
            usecs = 1;
        }
        let mut tv = libc::timeval {
            tv_sec: secs,
            tv_usec: usecs,
        };
        // SAFETY: `fd + 1` matches the single monitored descriptor (`0 <= fd < FD_SETSIZE`),
        // `rfds` and `tv` are valid initialized stack structs, and null sets are ignored.
        let ready = unsafe {
            libc::select(
                fd + 1,
                &mut rfds,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                &mut tv,
            )
        };
        if ready < 0 {
            if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return TtyWaitOutcome::Closed;
        }
        if ready == 0 {
            return TtyWaitOutcome::TimedOut;
        }
        // SAFETY: `rfds` was initialized and populated by `select`, and `0 <= fd < FD_SETSIZE`.
        if unsafe { libc::FD_ISSET(fd, &rfds) } {
            return TtyWaitOutcome::Ready;
        }
        return TtyWaitOutcome::TimedOut;
    }
}

/// Probes the controlling terminal for Kitty graphics support via a non-displaying 1×1 query
/// (`a=q`) paired with Primary DA1 (`\x1b[c`).
///
/// Inside Zellij 0.45+ / `zellij terminal` 0.46+, `zellij-server` answers both sequences
/// synchronously from in-memory pane state (`\x1b_Gi=31;OK\x1b\` when backed by `zellij terminal`
/// or a Kitty-capable host terminal, `\x1b_Gi=31;ENOTSUPPORTED:...\x1b\` when backed by a
/// non-Kitty terminal, or DA1 alone when `support_kitty_graphics_protocol` is disabled).
pub(super) fn probe_kitty_graphics_tty() -> bool {
    #[cfg(unix)]
    {
        use std::io::{Read, Write};
        use std::mem::MaybeUninit;
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::OpenOptionsExt;
        use std::time::{Duration, Instant};

        const KITTY_GRAPHICS_QUERY: &[u8] = b"\x1b_Ga=q,i=31,s=1,v=1,t=d,f=24;AAAA\x1b\\\x1b[c";
        const QUERY_TIMEOUT: Duration = Duration::from_millis(100);
        const DRAIN_TIMEOUT: Duration = Duration::from_millis(150);
        const MAX_REPLY_BYTES: usize = 4096;

        struct TermiosGuard {
            fd: libc::c_int,
            orig: libc::termios,
        }

        impl Drop for TermiosGuard {
            fn drop(&mut self) {
                // SAFETY: `self.fd` remains open for the lifetime of `tty` below, and `self.orig`
                // was initialized by a successful `tcgetattr` on the same descriptor.
                unsafe {
                    let _ = libc::tcsetattr(self.fd, libc::TCSANOW, &self.orig);
                }
            }
        }

        let Ok(mut tty) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOCTTY | libc::O_CLOEXEC)
            .open("/dev/tty")
        else {
            return false;
        };

        let fd = tty.as_raw_fd();
        // On macOS (XNU), `poll(2)` does not support the `/dev/tty` clone device and immediately
        // returns `POLLNVAL` even when data is buffered; use `select(2)` there instead.
        let mut use_select = cfg!(target_os = "macos");
        if use_select && !(0..MAX_SELECT_FD).contains(&fd) {
            return false;
        }

        // Do not touch termios or read from `/dev/tty` when running in a background process
        // group; otherwise the kernel would stop the process with SIGTTOU / SIGTTIN.
        // SAFETY: `tcgetpgrp` and `getpgrp` take an open fd / no args and have no memory hazards.
        let is_foreground = unsafe {
            let fg_pgid = libc::tcgetpgrp(fd);
            fg_pgid > 0 && fg_pgid == libc::getpgrp()
        };
        if !is_foreground {
            return false;
        }

        // SAFETY: `orig` is zero-initialized and populated by `tcgetattr` before any read of its fields.
        let mut orig: libc::termios = unsafe { MaybeUninit::zeroed().assume_init() };
        // SAFETY: `fd` is a valid open TTY descriptor and `orig` points to writable `termios` storage.
        if unsafe { libc::tcgetattr(fd, &mut orig) } != 0 {
            return false;
        }

        let mut raw = orig;
        raw.c_lflag &= !(libc::ICANON | libc::ECHO);
        raw.c_cc[libc::VMIN] = 0;
        raw.c_cc[libc::VTIME] = 0;

        // SAFETY: `fd` is valid and `raw` is derived from `tcgetattr` on `fd`.
        if unsafe { libc::tcsetattr(fd, libc::TCSANOW, &raw) } != 0 {
            return false;
        }
        let _guard = TermiosGuard { fd, orig };

        // Discard any unread bytes (such as a leftover DA1 reply or typeahead from an earlier
        // command) sitting in the kernel TTY input queue before sending our own Kitty + DA1 query.
        // Use `TCSANOW` + `TCIFLUSH` rather than `TCSAFLUSH` so unread slave output never blocks.
        // SAFETY: `fd` is a valid open TTY descriptor.
        unsafe {
            let _ = libc::tcflush(fd, libc::TCIFLUSH);
        }

        if tty.write_all(KITTY_GRAPHICS_QUERY).is_err() || tty.flush().is_err() {
            return false;
        }

        let start = Instant::now();
        collect_kitty_query_reply(
            QUERY_TIMEOUT,
            DRAIN_TIMEOUT,
            MAX_REPLY_BYTES,
            || start.elapsed(),
            |remaining, dst| {
                let step_deadline = Instant::now() + remaining;
                loop {
                    let left = step_deadline.saturating_duration_since(Instant::now());
                    if left.is_zero() {
                        return TtyPollStep::TimedOut;
                    }
                    let outcome = if use_select {
                        wait_fd_readable_select(fd, left)
                    } else {
                        match wait_fd_readable_poll(fd, left) {
                            TtyWaitOutcome::Unsupported => {
                                use_select = true;
                                wait_fd_readable_select(fd, left)
                            }
                            other => other,
                        }
                    };
                    match outcome {
                        TtyWaitOutcome::Ready => match tty.read(dst) {
                            Ok(0) => return TtyPollStep::Closed,
                            Ok(n) => return TtyPollStep::Data(n),
                            Err(e)
                                if matches!(
                                    e.kind(),
                                    std::io::ErrorKind::Interrupted
                                        | std::io::ErrorKind::WouldBlock
                                ) =>
                            {
                                continue;
                            }
                            Err(_) => return TtyPollStep::Closed,
                        },
                        TtyWaitOutcome::TimedOut => return TtyPollStep::TimedOut,
                        TtyWaitOutcome::Closed | TtyWaitOutcome::Unsupported => {
                            return TtyPollStep::Closed;
                        }
                    }
                }
            },
        )
    }

    #[cfg(not(unix))]
    {
        false
    }
}

pub(super) static ZELLIJ_KITTY_SUPPORTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Cached Kitty graphics capability check for the active Zellij session.
pub(super) fn zellij_supports_kitty() -> bool {
    *ZELLIJ_KITTY_SUPPORTED.get_or_init(probe_kitty_graphics_tty)
}

/// Returns true when `$TERM` is `"dumb"` (ASCII case-insensitive).
///
/// Dumb terminals (e.g. Emacs `M-x shell` / `eshell` or non-ANSI automation harnesses)
/// do not interpret cursor positioning, inline graphics protocols, or `/dev/tty` DA1 queries.
pub fn is_dumb_term(term: Option<&std::ffi::OsStr>) -> bool {
    term.and_then(|t| t.to_str())
        .map(|t| t.eq_ignore_ascii_case("dumb"))
        .unwrap_or(false)
}

/// Checks if the terminal supports the Kitty inline image protocol.
pub fn supports_kitty() -> bool {
    if is_dumb_term(std::env::var_os("TERM").as_deref()) {
        return false;
    }

    if std::env::var("TERM")
        .map(|t| t == "xterm-kitty")
        .unwrap_or(false)
        || std::env::var("TERMINAL_EMULATOR")
            .map(|t| t == "iterm-kitty" || t == "iTerm.app")
            .unwrap_or(false)
        || is_rio_terminal()
        || is_zellij_desktop_env()
    {
        return true;
    }

    in_zellij_session()
        && std::io::IsTerminal::is_terminal(&std::io::stdout())
        && zellij_supports_kitty()
}

/// Checks if the terminal supports the iTerm2 inline image protocol.
pub fn supports_iterm2() -> bool {
    if is_dumb_term(std::env::var_os("TERM").as_deref()) {
        return false;
    }

    if let Ok(prog) = std::env::var("TERM_PROGRAM") {
        if prog == "iTerm.app" || prog == "WezTerm" {
            return true;
        }
    }
    is_rio_terminal()
}

/// Checks if the terminal supports Sixel graphics (heuristic based on environment).
pub fn supports_sixel() -> bool {
    if is_dumb_term(std::env::var_os("TERM").as_deref()) {
        return false;
    }

    if let Ok(term) = std::env::var("TERM") {
        let term = term.to_lowercase();
        if term.contains("sixel") || term.contains("foot") || term.contains("mlterm") {
            return true;
        }
    }

    if let Ok(prog) = std::env::var("TERM_PROGRAM") {
        if prog == "WezTerm" || prog == "iTerm.app" {
            return true;
        }
    }

    if std::env::var("WT_SESSION").is_ok() {
        return true;
    }

    is_rio_terminal()
}
