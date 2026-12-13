// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! ASCII and graphical logo definitions and rendering.
//!
//! Contains embedded distro logos and logic for rendering them
//! as text or images (e.g., Sixel, Kitty, iTerm).

// Exact Fastfetch ASCII logos (intact, unmodified)
// Source: https://github.com/fastfetch-cli/fastfetch/src/logo/ascii/

// Embedded distro logos (PNG)
// Place real logos in assets/logos/<distro>.png
// Example: assets/logos/arch.png, assets/logos/fedora.png, assets/logos/tux.png

/// Every distro logo retch ships, as `(id, display name)`, in the order `--print-logos` and
/// `--list-distros` show them. Any other id falls back to Tux.
///
/// Both flags read this one list. Until v0.20.11 each kept its own copy, and
/// `--list-distros` still lacked the five logos added after it was written. A test ties
/// this list to `assets/logos/*.txt`, so adding a logo without an entry here fails.
pub const KNOWN_LOGOS: &[(&str, &str)] = &[
    ("alma", "AlmaLinux"),
    ("alpine", "Alpine Linux"),
    ("arch", "Arch Linux"),
    ("bazzite", "Bazzite"),
    ("cachyos", "CachyOS"),
    ("debian", "Debian"),
    ("endeavouros", "EndeavourOS"),
    ("fedora", "Fedora"),
    ("freebsd", "FreeBSD"),
    ("garuda", "Garuda Linux"),
    ("gentoo", "Gentoo"),
    ("kali", "Kali Linux"),
    ("kinoite", "Fedora Kinoite"),
    ("linuxmint", "Linux Mint"),
    ("manjaro", "Manjaro"),
    ("mx", "MX Linux"),
    ("nixos", "NixOS"),
    ("opensuse", "openSUSE"),
    ("pop", "Pop!_OS"),
    ("retch", "retch"),
    ("rocky", "Rocky Linux"),
    ("silverblue", "Fedora Silverblue"),
    ("steamos", "SteamOS"),
    ("ubuntu", "Ubuntu"),
    ("void", "Void Linux"),
    ("zorin", "Zorin OS"),
    ("macos", "macOS"),
    ("windows", "Windows"),
];

/// Canonical built-in logo IDs and aliases mapped to the asset stem in `assets/logos/`.
///
/// Returns `None` for any distribution not embedded in `retch`.
pub fn canonical_builtin_id(distro: &str) -> Option<&'static str> {
    let d = distro.trim().to_ascii_lowercase();
    match d.as_str() {
        "alma" | "almalinux" => Some("alma"),
        "alpine" => Some("alpine"),
        "arch" => Some("arch"),
        "bazzite" => Some("bazzite"),
        "cachyos" => Some("cachyos"),
        "debian" => Some("debian"),
        "endeavouros" => Some("endeavouros"),
        "fedora" => Some("fedora"),
        "freebsd" => Some("freebsd"),
        "garuda" => Some("garuda"),
        "gentoo" => Some("gentoo"),
        "kali" => Some("kali"),
        "kinoite" | "fedora-kinoite" => Some("kinoite"),
        "linuxmint" => Some("linuxmint"),
        "macos" => Some("macos"),
        "manjaro" => Some("manjaro"),
        "mx" => Some("mx"),
        "nixos" => Some("nixos"),
        "opensuse" | "opensuse-leap" | "opensuse-tumbleweed" => Some("opensuse"),
        "pop" => Some("pop"),
        "retch" => Some("retch"),
        "rocky" | "rockylinux" => Some("rocky"),
        "silverblue" | "fedora-silverblue" => Some("silverblue"),
        "steamos" => Some("steamos"),
        "ubuntu" => Some("ubuntu"),
        "void" | "voidlinux" => Some("void"),
        "windows" => Some("windows"),
        "zorin" => Some("zorin"),
        _ => None,
    }
}

/// Returns `true` when `id` is a safe single-component logo filename stem.
///
/// Allows lowercase ASCII alphanumerics, `-`, `_`, and `.` (up to 64 bytes), while
/// rejecting empty strings, leading dots, `..` sequences, path separators, and control or
/// whitespace characters so distro IDs from `/etc/os-release` or `--logo` cannot escape
/// logo directories.
pub fn is_valid_logo_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && !id.starts_with('.')
        && !id.contains("..")
        && id.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.')
        })
}

/// Returns the raw PNG bytes for an embedded distro logo.
///
/// If the distro is not recognized, it falls back to the Tux (Linux) logo.
/// Only available when the `graphics` feature is enabled.
#[cfg(feature = "graphics")]
pub fn get_embedded_logo(distro: Option<&str>) -> Option<&'static [u8]> {
    match distro.and_then(canonical_builtin_id) {
        Some("alma") => Some(include_bytes!("../assets/logos/alma.png")),
        Some("alpine") => Some(include_bytes!("../assets/logos/alpine.png")),
        Some("arch") => Some(include_bytes!("../assets/logos/arch.png")),
        Some("bazzite") => Some(include_bytes!("../assets/logos/bazzite.png")),
        Some("cachyos") => Some(include_bytes!("../assets/logos/cachyos.png")),
        Some("debian") => Some(include_bytes!("../assets/logos/debian.png")),
        Some("fedora") => Some(include_bytes!("../assets/logos/fedora.png")),
        Some("freebsd") => Some(include_bytes!("../assets/logos/freebsd.png")),
        Some("gentoo") => Some(include_bytes!("../assets/logos/gentoo.png")),
        Some("nixos") => Some(include_bytes!("../assets/logos/nixos.png")),
        Some("ubuntu") => Some(include_bytes!("../assets/logos/ubuntu.png")),
        Some("pop") => Some(include_bytes!("../assets/logos/pop.png")),
        Some("manjaro") => Some(include_bytes!("../assets/logos/manjaro.png")),
        Some("endeavouros") => Some(include_bytes!("../assets/logos/endeavouros.png")),
        Some("opensuse") => Some(include_bytes!("../assets/logos/opensuse.png")),
        Some("mx") => Some(include_bytes!("../assets/logos/mx.png")),
        Some("linuxmint") => Some(include_bytes!("../assets/logos/linuxmint.png")),
        Some("kali") => Some(include_bytes!("../assets/logos/kali.png")),
        Some("kinoite") => Some(include_bytes!("../assets/logos/kinoite.png")),
        Some("retch") => Some(include_bytes!("../assets/logos/retch.png")),
        Some("rocky") => Some(include_bytes!("../assets/logos/rocky.png")),
        Some("silverblue") => Some(include_bytes!("../assets/logos/silverblue.png")),
        Some("steamos") => Some(include_bytes!("../assets/logos/steamos.png")),
        Some("void") => Some(include_bytes!("../assets/logos/void.png")),
        Some("zorin") => Some(include_bytes!("../assets/logos/zorin.png")),
        Some("garuda") => Some(include_bytes!("../assets/logos/garuda.png")),
        Some("macos") => Some(include_bytes!("../assets/logos/macos.png")),
        Some("windows") => Some(include_bytes!("../assets/logos/windows.png")),
        _ => Some(include_bytes!("../assets/logos/tux.png")),
    }
}

/// Fallback for non-graphics build to provide Tux bytes for Chafa if needed.
#[cfg(not(feature = "graphics"))]
pub fn get_embedded_logo(_distro: Option<&str>) -> Option<&'static [u8]> {
    Some(include_bytes!("../assets/logos/tux.png"))
}

#[cfg(any(
    not(any(target_os = "macos", target_os = "windows", target_os = "freebsd")),
    test
))]
fn parse_os_release_id_and_variant(content: &str) -> (Option<String>, Option<String>) {
    let mut id: Option<String> = None;
    let mut variant_id: Option<String> = None;
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(val) = trimmed.strip_prefix("ID=") {
            id = Some(
                val.trim_matches('"')
                    .trim_matches('\'')
                    .trim()
                    .to_ascii_lowercase(),
            );
        } else if let Some(val) = trimmed.strip_prefix("VARIANT_ID=") {
            variant_id = Some(
                val.trim_matches('"')
                    .trim_matches('\'')
                    .trim()
                    .to_ascii_lowercase(),
            );
        }
    }
    (id, variant_id)
}

/// Parse `/etc/os-release` content into ordered, deduplicated logo ID candidates.
///
/// Honors `VARIANT_ID` before the base `ID` (emitting `<id>-<variant_id>` then `<variant_id>`
/// when both are valid single-component IDs) so users can drop variant logos in XDG logo
/// directories without hardcoding every variant in `retch`.
#[cfg(any(
    not(any(target_os = "macos", target_os = "windows", target_os = "freebsd")),
    test
))]
pub(crate) fn parse_os_release_candidates(content: &str) -> Vec<String> {
    let (id, variant_id) = parse_os_release_id_and_variant(content);

    let mut out = Vec::new();
    let push_unique = |out: &mut Vec<String>, candidate: String| {
        if is_valid_logo_id(&candidate) && !out.contains(&candidate) {
            out.push(candidate);
        }
    };

    if let (Some(base), Some(var)) = (id.as_deref(), variant_id.as_deref()) {
        if is_valid_logo_id(base) && is_valid_logo_id(var) {
            if !var.starts_with(&format!("{base}-")) {
                push_unique(&mut out, format!("{base}-{var}"));
            }
            push_unique(&mut out, var.to_string());
        } else if is_valid_logo_id(var) {
            push_unique(&mut out, var.to_string());
        }
    } else if let Some(var) = variant_id.as_deref() {
        push_unique(&mut out, var.to_string());
    }

    if let Some(base) = id {
        push_unique(&mut out, base);
    }

    out
}

/// Parse `/etc/os-release` content into a normalized distribution logo ID.
///
/// Honors `VARIANT_ID` for atomic Fedora variants (`silverblue` and `kinoite`), and
/// normalizes `ID=` to lowercase without surrounding quotes.
#[cfg(any(
    not(any(target_os = "macos", target_os = "windows", target_os = "freebsd")),
    test
))]
pub(crate) fn parse_os_release_distro(content: &str) -> Option<String> {
    let (id, variant_id) = parse_os_release_id_and_variant(content);
    if id.as_deref() == Some("fedora") {
        if let Some(variant @ ("silverblue" | "kinoite")) = variant_id.as_deref() {
            return Some(variant.to_string());
        }
    }
    id
}

/// Attempts to detect ordered distribution logo ID candidates for the current OS.
///
/// Returns most-specific candidates first (e.g. `["fedora-silverblue", "silverblue", "fedora"]`
/// on Fedora Silverblue) so XDG overrides can match either a variant or the base distro.
pub fn detect_distro_candidates() -> Vec<String> {
    #[cfg(target_os = "macos")]
    {
        vec!["macos".to_string()]
    }
    #[cfg(target_os = "windows")]
    {
        vec!["windows".to_string()]
    }
    #[cfg(target_os = "freebsd")]
    {
        vec!["freebsd".to_string()]
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "freebsd")))]
    {
        std::fs::read_to_string("/etc/os-release")
            .ok()
            .map(|content| parse_os_release_candidates(&content))
            .unwrap_or_default()
    }
}

/// Attempts to detect the current operating system distribution.
pub fn detect_distro() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        Some("macos".to_string())
    }
    #[cfg(target_os = "windows")]
    {
        Some("windows".to_string())
    }
    #[cfg(target_os = "freebsd")]
    {
        Some("freebsd".to_string())
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "freebsd")))]
    {
        std::fs::read_to_string("/etc/os-release")
            .ok()
            .and_then(|content| parse_os_release_distro(&content))
    }
}

/// Returns a list of strings representing the ASCII art for a given distro with color placeholders.
///
/// All ASCII logos are sourced from or compatible with Fastfetch.
pub fn get_ascii_logo(distro: Option<&str>) -> Vec<String> {
    let raw = match distro.and_then(canonical_builtin_id) {
        Some("alma") => include_str!("../assets/logos/alma.txt"),
        Some("alpine") => include_str!("../assets/logos/alpine.txt"),
        Some("arch") => include_str!("../assets/logos/arch.txt"),
        Some("bazzite") => include_str!("../assets/logos/bazzite.txt"),
        Some("cachyos") => include_str!("../assets/logos/cachyos.txt"),
        Some("debian") => include_str!("../assets/logos/debian.txt"),
        Some("fedora") => include_str!("../assets/logos/fedora.txt"),
        Some("freebsd") => include_str!("../assets/logos/freebsd.txt"),
        Some("gentoo") => include_str!("../assets/logos/gentoo.txt"),
        Some("nixos") => include_str!("../assets/logos/nixos.txt"),
        Some("ubuntu") => include_str!("../assets/logos/ubuntu.txt"),
        Some("pop") => include_str!("../assets/logos/pop.txt"),
        Some("manjaro") => include_str!("../assets/logos/manjaro.txt"),
        Some("endeavouros") => include_str!("../assets/logos/endeavouros.txt"),
        Some("opensuse") => include_str!("../assets/logos/opensuse.txt"),
        Some("mx") => include_str!("../assets/logos/mx.txt"),
        Some("linuxmint") => include_str!("../assets/logos/linuxmint.txt"),
        Some("kali") => include_str!("../assets/logos/kali.txt"),
        Some("kinoite") => include_str!("../assets/logos/kinoite.txt"),
        Some("retch") => include_str!("../assets/logos/retch.txt"),
        Some("rocky") => include_str!("../assets/logos/rocky.txt"),
        Some("silverblue") => include_str!("../assets/logos/silverblue.txt"),
        Some("steamos") => include_str!("../assets/logos/steamos.txt"),
        Some("void") => include_str!("../assets/logos/void.txt"),
        Some("zorin") => include_str!("../assets/logos/zorin.txt"),
        Some("garuda") => include_str!("../assets/logos/garuda.txt"),
        Some("macos") => include_str!("../assets/logos/macos.txt"),
        Some("windows") => include_str!("../assets/logos/windows.txt"),
        _ => include_str!("../assets/logos/tux.txt"),
    };

    raw.lines().map(str::to_string).collect()
}

/// Returns dynamic ANSI color arrays for a given distribution.
pub fn get_distro_colors(distro: Option<&str>) -> Vec<&'static str> {
    match distro.and_then(canonical_builtin_id) {
        Some("alma") => {
            vec!["\x1b[31m", "\x1b[36m", "\x1b[33m", "\x1b[34m", "\x1b[32m"]
        }
        Some("alpine") => vec!["\x1b[34m", "\x1b[37m"],
        Some("arch") => vec!["\x1b[36m", "\x1b[37m"],
        Some("bazzite") => vec!["\x1b[35m", "\x1b[36m"],
        Some("cachyos") => vec!["\x1b[36m", "\x1b[32m"],
        Some("debian") => vec!["\x1b[31m", "\x1b[37m"],
        Some("fedora") => vec!["\x1b[34m", "\x1b[37m"],
        Some("freebsd") => vec!["\x1b[31m", "\x1b[37m"],
        Some("gentoo") => vec!["\x1b[35m", "\x1b[37m"],
        Some("nixos") => vec![
            "\x1b[34m", "\x1b[36m", "\x1b[34m", "\x1b[36m", "\x1b[34m", "\x1b[36m",
        ],
        Some("ubuntu") => vec!["\x1b[33m", "\x1b[31m"],
        Some("pop") => vec!["\x1b[36m", "\x1b[37m"],
        Some("manjaro") => vec!["\x1b[32m"],
        Some("endeavouros") => vec!["\x1b[35m", "\x1b[31m", "\x1b[34m"],
        Some("opensuse") => {
            vec!["\x1b[32m", "\x1b[37m"]
        }
        Some("mx") => vec!["\x1b[34m", "\x1b[37m"],
        Some("linuxmint") => vec!["\x1b[32m", "\x1b[37m"],
        Some("kali") => vec!["\x1b[34m", "\x1b[37m"],
        Some("kinoite") => vec!["\x1b[36m", "\x1b[34m"],
        Some("retch") => vec!["\x1b[38;5;208m", "\x1b[36m", "\x1b[33m"],
        Some("rocky") => vec!["\x1b[32m", "\x1b[37m"],
        Some("silverblue") => {
            vec!["\x1b[36m", "\x1b[37m", "\x1b[34m"]
        }
        Some("steamos") => vec!["\x1b[34m", "\x1b[37m"],
        Some("void") => vec!["\x1b[32m", "\x1b[37m"],
        Some("zorin") => vec!["\x1b[36m", "\x1b[37m"],
        Some("garuda") => vec!["\x1b[35m", "\x1b[36m"],
        // Grayscale (silver) ramp, matching the modern monochrome Apple logo rather than the
        // legacy rainbow. 256-colour greys (light→medium) read on light and dark terminals.
        Some("macos") => vec![
            "\x1b[38;5;252m",
            "\x1b[38;5;250m",
            "\x1b[38;5;248m",
            "\x1b[38;5;246m",
            "\x1b[38;5;244m",
        ],
        Some("windows") => vec!["\x1b[36m"],
        _ => vec!["\x1b[30m", "\x1b[37m", "\x1b[33m"], // Tux
    }
}

/// Interpolates placeholders `${1}`...`${9}` or `$1`...`$9` with `colors` and appends `\x1b[0m`.
fn interpolate_ascii_color_lines(lines: Vec<String>, colors: &[&str]) -> Vec<String> {
    let default_color = colors.first().copied().unwrap_or("\x1b[0m");
    lines
        .into_iter()
        .map(|line| {
            let mut formatted = line;
            for i in 1..=9 {
                let color_val = colors.get(i - 1).copied().unwrap_or("\x1b[0m");
                let placeholder = format!("${{{}}}", i);
                formatted = formatted.replace(&placeholder, color_val);
                let placeholder_short = format!("${}", i);
                formatted = formatted.replace(&placeholder_short, color_val);
            }
            if !formatted.is_empty() {
                format!("{}{}\x1b[0m", default_color, formatted)
            } else {
                formatted
            }
        })
        .collect()
}

/// Interpolates placeholders `${1}`...`${9}` or `$1`...`$9` with dynamic ANSI colors and appends a reset at the end.
pub fn get_distro_logo_lines(distro: Option<&str>) -> Vec<String> {
    let raw_lines = get_ascii_logo(distro);
    let colors = get_distro_colors(distro);
    interpolate_ascii_color_lines(raw_lines, &colors)
}

/// Returns true when the running terminal is Rio.
///
/// Checks `TERM` as well as `TERM_PROGRAM`. `TERM_PROGRAM` alone is not sufficient: it is not
/// in sudo's default `env_keep` list, so `sudo retch` lost Rio's graphics support entirely and
/// silently fell all the way back to Chafa. `TERM` **is** preserved by sudo (`xterm-rio` here),
/// and the same gap affects any launcher that starts retch with a trimmed environment.
fn is_rio_terminal() -> bool {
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
fn is_zellij_desktop_env() -> bool {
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
fn in_zellij_session() -> bool {
    ["ZELLIJ", "ZELLIJ_SESSION_NAME", "ZELLIJ_PANE_ID"]
        .iter()
        .any(|var| std::env::var(var).map(|v| !v.is_empty()).unwrap_or(false))
}

/// Returns true when `buf` contains a complete Primary Device Attributes (`\x1b[?...c`) reply.
#[cfg(any(unix, test))]
fn has_primary_da1(buf: &[u8]) -> bool {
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
fn find_kitty_query_reply(buf: &[u8]) -> Option<(bool, usize)> {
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
fn parse_kitty_query_response(buf: &[u8]) -> Option<bool> {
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
enum TtyPollStep {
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
fn collect_kitty_query_reply<E, S>(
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
enum TtyWaitOutcome {
    Ready,
    TimedOut,
    Unsupported,
    Closed,
}

#[cfg(unix)]
#[allow(clippy::unnecessary_cast)]
const MAX_SELECT_FD: libc::c_int = libc::FD_SETSIZE as libc::c_int;

/// Waits up to `remaining` for `fd` to become readable via `poll(2)`.
#[cfg(unix)]
fn wait_fd_readable_poll(fd: libc::c_int, remaining: std::time::Duration) -> TtyWaitOutcome {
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
fn wait_fd_readable_select(fd: libc::c_int, remaining: std::time::Duration) -> TtyWaitOutcome {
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
fn probe_kitty_graphics_tty() -> bool {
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

static ZELLIJ_KITTY_SUPPORTED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Cached Kitty graphics capability check for the active Zellij session.
fn zellij_supports_kitty() -> bool {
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

/// Maximum width, in terminal columns, that a rendered logo may occupy.
///
/// Widened from 28 so that wide-aspect assets (the horizontal lockups — `fedora.png` is
/// 384×108, i.e. 3.56:1 — plus arch/nixos/ubuntu/tux) get enough rows to stay legible: a
/// logo is fitted *inside* this box preserving aspect, so a narrow box caps a wide image's
/// height long before [`LOGO_MAX_ROWS`] does. At 28 columns the Fedora logo collapsed to 4
/// rows of Chafa symbols and was unreadable.
pub const LOGO_MAX_COLS: usize = 45;

/// Maximum height, in terminal rows, that a rendered logo may occupy.
pub const LOGO_MAX_ROWS: usize = 10;

/// Fits an image into a cell box **preserving its aspect ratio**, returning a [`LogoFit`].
///
/// Both the image and the box are converted to pixels (via the terminal's cell dimensions)
/// so the terminal's non-square cells are accounted for — a 2:1 image in 1:2 cells is 4
/// columns per row, not 2. The result is the smallest cell rectangle that contains the
/// scaled image, clamped to `1..=max`.
///
/// This is the single source of truth for a graphical logo's footprint: the same values feed
/// the protocol escape (so the terminal does not stretch the image) and `plan_layout` (so the
/// text column is placed against the logo's real width). Previously the Kitty path hardcoded
/// `c=26,r=10` — which *forces* the image into that rectangle, ignoring aspect entirely, so
/// the 3.56:1 Fedora logo was squashed into a roughly 1:1 box and rendered ~3× too tall —
/// while the layout separately assumed a fixed 40-column width.
pub fn fit_logo_cells(
    img_w: u32,
    img_h: u32,
    cell_w: usize,
    cell_h: usize,
    max_cols: usize,
    max_rows: usize,
) -> LogoFit {
    let (max_cols, max_rows) = (max_cols.max(1), max_rows.max(1));

    // Degenerate inputs: fall back to the full box rather than dividing by zero.
    if img_w == 0 || img_h == 0 || cell_w == 0 || cell_h == 0 {
        return LogoFit {
            cols: max_cols,
            rows: max_rows,
            width_limited: true,
        };
    }

    let (img_w, img_h) = (u64::from(img_w), u64::from(img_h));
    let box_w = (max_cols * cell_w) as u64;
    let box_h = (max_rows * cell_h) as u64;

    // Compare box_w/img_w against box_h/img_h without floating point: whichever ratio is
    // smaller is the limiting dimension.
    let width_limited = box_w * img_h <= box_h * img_w;
    // `div_ceil` on the *pixel* division too, not just the cell division below. Truncating
    // here first could leave the reservation up to one pixel short of what the terminal
    // actually draws, because the truncated value can fall exactly on a cell boundary that
    // the true value sits just above: `mx.png` (256x232) scales to 220.69 px, truncated to
    // 220, which `div_ceil`s to 22 cells = 220 px — 0.69 px less than the image. Invisible
    // while the logo sat mid-screen with columns to spare; against the right margin it is
    // the difference between honouring the invariant below and merely nearly honouring it.
    let (disp_w, disp_h) = if width_limited {
        (box_w, (box_w * img_h).div_ceil(img_w)) // wide image: touches the sides first
    } else {
        ((box_h * img_w).div_ceil(img_h), box_h) // tall image: touches top and bottom first
    };

    LogoFit {
        // `div_ceil` so the reservation is never *smaller* than what gets drawn: an extra
        // blank row or column is harmless, an overlapping one corrupts the layout.
        cols: (disp_w as usize).div_ceil(cell_w).clamp(1, max_cols),
        rows: (disp_h as usize).div_ceil(cell_h).clamp(1, max_rows),
        width_limited,
    }
}

/// The cell footprint of a logo, plus which dimension of the box it touches first.
///
/// `width_limited` matters only to the Kitty emitter — see [`kitty_placement_spec`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogoFit {
    /// Width in terminal columns.
    pub cols: usize,
    /// Height in terminal rows.
    pub rows: usize,
    /// True when the image reaches the box's width before its height (a wide image).
    pub width_limited: bool,
}

/// Builds the Kitty graphics-protocol placement keys (`c=` / `r=`) for a fitted logo.
///
/// Deliberately emits **only the limiting dimension**. Kitty derives the other from the
/// image's real aspect ratio, whereas specifying both makes it scale each axis independently
/// to fill the rectangle exactly — and because cells are indivisible, the rounded rectangle is
/// never quite the image's aspect, so passing both leaves a residual stretch even when the
/// numbers are computed correctly (measured at 9% for the Fedora logo). Passing one leaves
/// none.
///
/// The reservation [`plan_layout`](crate::display) makes is `div_ceil`-rounded and therefore
/// always covers what Kitty then draws.
pub fn kitty_placement_spec(fit: LogoFit) -> String {
    if fit.width_limited {
        format!("c={}", fit.cols)
    } else {
        format!("r={}", fit.rows)
    }
}

/// Returns the terminal cell size in pixels as `(width, height)` via `TIOCGWINSZ`.
///
/// Falls back to a 10×20 cell — the conventional default — when the terminal does not report
/// pixel dimensions (tmux, many terminals, and any non-TTY stdout).
pub fn terminal_cell_size_px() -> (usize, usize) {
    #[cfg(unix)]
    {
        use std::mem::MaybeUninit;
        let mut ws: libc::winsize = unsafe { MaybeUninit::zeroed().assume_init() };
        // SAFETY: `ws` is a live, zeroed `winsize` and TIOCGWINSZ writes exactly that type.
        let ret = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) };
        if ret == 0 && ws.ws_row > 0 && ws.ws_col > 0 && ws.ws_xpixel > 0 && ws.ws_ypixel > 0 {
            return (
                ws.ws_xpixel as usize / ws.ws_col as usize,
                ws.ws_ypixel as usize / ws.ws_row as usize,
            );
        }
    }
    (10, 20)
}

/// Returns the cell footprint an image will occupy on the current terminal.
///
/// Thin wrapper pairing [`terminal_cell_size_px`] with the pure [`fit_logo_cells`].
pub fn logo_cells_for(img_w: u32, img_h: u32) -> LogoFit {
    let (cell_w, cell_h) = terminal_cell_size_px();
    fit_logo_cells(img_w, img_h, cell_w, cell_h, LOGO_MAX_COLS, LOGO_MAX_ROWS)
}

/// The `--size WxH` argument passed to `chafa`, derived from the shared logo cell box.
///
/// Chafa fits the image *inside* this box preserving aspect ratio, so this is a maximum in
/// both dimensions rather than a target — a wide logo comes back short, a tall one narrow.
pub fn chafa_size_arg() -> String {
    format!("{LOGO_MAX_COLS}x{LOGO_MAX_ROWS}")
}

static CHAFA_SUPPORTS_PROBE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Checks if the `chafa` command-line tool supports the `--probe` option.
pub fn chafa_supports_probe() -> bool {
    *CHAFA_SUPPORTS_PROBE.get_or_init(|| {
        std::process::Command::new("chafa")
            .args(["--probe", "off", "--version"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    })
}

/// Checks if the `chafa` command-line tool is available in the system path.
pub fn chafa_available() -> bool {
    std::process::Command::new("chafa")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Helper to build a `chafa` command with standard arguments.
fn build_chafa_command() -> std::process::Command {
    let mut cmd = std::process::Command::new("chafa");
    cmd.arg("--format")
        .arg("symbols")
        .arg("--size")
        .arg(chafa_size_arg());

    if chafa_supports_probe() {
        cmd.arg("--probe").arg("off");
    }
    cmd
}

/// Pipe raw image bytes to `chafa` over stdin and return its stdout if successful.
///
/// Piping bytes directly via stdin avoids creating predictable `/tmp/retch_logo_<pid>.png`
/// files in world-writable temporary directories (eliminating symlink/FIFO race conditions).
fn run_chafa_with_bytes(bytes: &[u8]) -> std::io::Result<std::process::Output> {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = build_chafa_command()
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    if let Some(mut stdin) = child.stdin.take() {
        // Ignore broken pipe errors here; wait_with_output() will report the exit status.
        let _ = stdin.write_all(bytes);
    }

    child.wait_with_output()
}

/// Attempts to render an image file using the `chafa` utility.
///
/// Chafa renders images using high-quality Unicode symbols, providing a
/// good graphical fallback for many terminal emulators.
pub fn print_with_chafa(path: &std::path::Path) -> bool {
    let output = build_chafa_command().arg(path).output();

    match output {
        Ok(out) if out.status.success() => {
            print!("{}", String::from_utf8_lossy(&out.stdout));
            true
        }
        Ok(out) => {
            eprintln!("warning: chafa failed with status: {}", out.status);
            false
        }
        Err(e) => {
            eprintln!("warning: failed to execute chafa: {}", e);
            false
        }
    }
}

/// Attempts to render in-memory image bytes using the `chafa` utility via stdin.
pub fn print_with_chafa_bytes(bytes: &[u8]) -> bool {
    match run_chafa_with_bytes(bytes) {
        Ok(out) if out.status.success() => {
            print!("{}", String::from_utf8_lossy(&out.stdout));
            true
        }
        Ok(out) => {
            eprintln!("warning: chafa failed with status: {}", out.status);
            false
        }
        Err(e) => {
            eprintln!("warning: failed to execute chafa: {}", e);
            false
        }
    }
}

/// Attempts to get Chafa output for an image file as a list of lines.
pub fn get_chafa_logo_lines(path: &std::path::Path) -> Option<Vec<String>> {
    let output = build_chafa_command().arg(path).output().ok()?;
    if output.status.success() {
        let content = String::from_utf8_lossy(&output.stdout);
        Some(content.lines().map(|s| s.to_string()).collect())
    } else {
        None
    }
}

/// Attempts to get Chafa output for in-memory image bytes as a list of lines via stdin.
pub fn get_chafa_logo_lines_from_bytes(bytes: &[u8]) -> Option<Vec<String>> {
    let output = run_chafa_with_bytes(bytes).ok()?;
    if output.status.success() {
        let content = String::from_utf8_lossy(&output.stdout);
        Some(content.lines().map(|s| s.to_string()).collect())
    } else {
        None
    }
}

/// Print logo for a distro following the strict priority:
/// 1. Real graphic logo (if terminal supports it and XDG/embedded image exists)
/// 2. Chafa high-quality symbols (if chafa is available and XDG/embedded image exists)
/// 3. XDG ASCII override or Fastfetch ASCII logo (always available)
pub fn print_distro_logo(distro: Option<&str>) {
    print_distro_logo_with_ascii(distro, false, false);
}

fn print_ascii_lines(lines: &[String]) {
    for line in lines {
        println!("{}", line);
    }
}

/// Renders the distribution logo with options to force ASCII or Chafa mode.
///
/// This is the primary entry point for logo rendering, handling the entire
/// priority chain from XDG overrides and high-res graphics down to text-based ASCII.
/// - `ascii_only`: skip all graphical protocols and render the ASCII art directly.
/// - `chafa_only`: skip Kitty/iTerm2/Sixel and go straight to Chafa (falls back
///   to ASCII if Chafa is unavailable). `ascii_only` takes precedence.
pub fn print_distro_logo_with_ascii(distro: Option<&str>, ascii_only: bool, chafa_only: bool) {
    let candidates: Vec<String> = distro.map(|d| vec![d.to_string()]).unwrap_or_default();

    if ascii_only {
        if let ResolvedLogo::Ascii(art) = resolve_distro_logo(&candidates, true, false) {
            print_ascii_lines(&art);
        }
        return;
    }

    #[cfg(feature = "graphics")]
    let (supports_kitty, supports_iterm2, supports_sixel) = if chafa_only {
        (false, false, false)
    } else {
        let kitty = supports_kitty();
        let iterm2 = !kitty && supports_iterm2();
        let sixel = !kitty && !iterm2 && supports_sixel();
        (kitty, iterm2, sixel)
    };
    #[cfg(feature = "graphics")]
    let has_native = supports_kitty || supports_iterm2 || supports_sixel;
    #[cfg(not(feature = "graphics"))]
    let has_native = false;

    let has_chafa = if chafa_only || !has_native {
        chafa_available()
    } else {
        false
    };
    let allow_images = has_native || has_chafa;

    match resolve_distro_logo(&candidates, false, allow_images) {
        ResolvedLogo::Ascii(art) => print_ascii_lines(&art),
        ResolvedLogo::Image(bytes) => {
            #[cfg(feature = "graphics")]
            if !chafa_only && !bytes.is_empty() {
                if supports_kitty {
                    print_graphical_logo(&bytes);
                    return;
                }
                if supports_iterm2 {
                    print_iterm2_logo(&bytes);
                    return;
                }
                if supports_sixel {
                    print_sixel_logo(&bytes);
                    return;
                }
            }

            if has_chafa && bytes.len() > 100 && print_with_chafa_bytes(&bytes) {
                return;
            }

            if let ResolvedLogo::Ascii(art) = resolve_distro_logo(&candidates, true, false) {
                print_ascii_lines(&art);
            }
        }
    }
}

/// Renders a raw image buffer into `out` using the iTerm2 inline image protocol.
#[cfg(feature = "graphics")]
pub fn write_iterm2_logo(out: &mut impl std::io::Write, image_data: &[u8]) {
    use base64::Engine;

    let (width, height) = image::load_from_memory(image_data)
        .map(|img| (img.width(), img.height()))
        .unwrap_or((0, 0));

    let encoded = base64::engine::general_purpose::STANDARD.encode(image_data);

    // `width`/`height` are in character cells here; `preserveAspectRatio=1` makes them a
    // bounding box rather than a target, so the image is never distorted. Passing both (not
    // just `height`) keeps the drawn footprint inside the width `plan_layout` reserved.
    if width > 0 && height > 0 {
        let fit = logo_cells_for(width, height);
        let _ = write!(
            out,
            "\x1b]1337;File=inline=1;width={};height={};preserveAspectRatio=1:{}\x07",
            fit.cols, fit.rows, encoded
        );
    } else {
        let _ = write!(
            out,
            "\x1b]1337;File=inline=1;height={};preserveAspectRatio=1:{}\x07",
            LOGO_MAX_ROWS, encoded
        );
    }
    let _ = writeln!(out); // iTerm2 typically needs a newline after the logo
}

/// Renders a raw image buffer using the iTerm2 inline image protocol.
#[cfg(feature = "graphics")]
pub fn print_iterm2_logo(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_iterm2_logo(&mut stdout, image_data);
}

/// Loads an image from a file and prints it using the iTerm2 protocol.
#[cfg(feature = "graphics")]
pub fn print_iterm2_logo_from_path(path: &std::path::Path) {
    if let Ok(bytes) = std::fs::read(path) {
        print_iterm2_logo(&bytes);
    } else {
        println!("[Could not read logo for iTerm2 from {}]", path.display());
    }
}

/// Placeholder for iTerm2 logo rendering into `out` when the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
pub fn write_iterm2_logo(out: &mut impl std::io::Write, _image_data: &[u8]) {
    let _ = writeln!(out, "[iTerm2 logo support requires --features graphics]");
}

/// Placeholder for iTerm2 logo rendering when the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
pub fn print_iterm2_logo(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_iterm2_logo(&mut stdout, image_data);
}

/// Maximum base64 payload bytes per Kitty graphics protocol APC chunk.
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
const KITTY_MAX_CHUNK_BYTES: usize = 4096;

/// Formats a base64-encoded Kitty graphics payload into one or more ST-terminated APC chunks.
///
/// Payloads up to [`KITTY_MAX_CHUNK_BYTES`] are emitted in a single escape sequence; larger
/// payloads use `m=1` continuation chunks terminated by a final `m=0` chunk, matching the Kitty
/// graphics protocol specification and Zellij's `KittyCommandParser`.
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
fn format_kitty_escape_chunks(encoded: &str, params: &str) -> String {
    if encoded.len() <= KITTY_MAX_CHUNK_BYTES {
        return format!("\x1b_G{params};{encoded}\x1b\\");
    }

    let chunks: Vec<&[u8]> = encoded.as_bytes().chunks(KITTY_MAX_CHUNK_BYTES).collect();
    let last_idx = chunks.len() - 1;
    let mut out = String::with_capacity(encoded.len() + params.len() + chunks.len() * 14);

    for (idx, chunk) in chunks.into_iter().enumerate() {
        // Base64 is strictly ASCII, so splitting at any byte offset is a valid UTF-8 boundary.
        let part = std::str::from_utf8(chunk).unwrap_or("");
        if idx == 0 {
            out.push_str("\x1b_G");
            out.push_str(params);
            out.push_str(",m=1;");
        } else if idx == last_idx {
            out.push_str("\x1b_Gm=0;");
        } else {
            out.push_str("\x1b_Gm=1;");
        }
        out.push_str(part);
        out.push_str("\x1b\\");
    }
    out
}

/// Builds the Kitty graphics protocol sequence for `image_data`.
///
/// Always includes `q=2` (`quiet=2`) so terminals and multiplexers such as Zellij suppress
/// `\x1b_Gi=...;OK\x1b\` replies on the PTY. When `suppress_cursor_movement` is true (`C=1`),
/// the terminal leaves the cursor where it started instead of advancing across the placement.
#[cfg(feature = "graphics")]
fn encode_kitty_logo(image_data: &[u8], suppress_cursor_movement: bool) -> String {
    use base64::Engine;

    let (width, height) = image::load_from_memory(image_data)
        .map(|img| (img.width(), img.height()))
        .unwrap_or((0, 0));

    let encoded = base64::engine::general_purpose::STANDARD.encode(image_data);
    let cursor_flag = if suppress_cursor_movement { ",C=1" } else { "" };

    let params = if width > 0 && height > 0 {
        // Kitty *forces* the image into whatever placement rectangle it is given, so the
        // spec carries only the limiting dimension and lets Kitty derive the other from the
        // image's aspect ratio. The old hardcoded `c=26,r=10` is what squashed the 3.56:1
        // Fedora logo into a roughly 1:1 box.
        let spec = kitty_placement_spec(logo_cells_for(width, height));
        format!("f=100,q=2{cursor_flag},s={width},v={height},{spec},a=T")
    } else {
        format!("f=100,q=2{cursor_flag},a=T")
    };

    format_kitty_escape_chunks(&encoded, &params)
}

/// Renders a raw image buffer into `out` using the Kitty graphics protocol and advances to the next line.
#[cfg(feature = "graphics")]
pub fn write_graphical_logo(out: &mut impl std::io::Write, image_data: &[u8]) {
    let _ = writeln!(out, "{}", encode_kitty_logo(image_data, false));
}

/// Renders a raw image buffer using the Kitty graphics protocol and advances to the next line.
#[cfg(feature = "graphics")]
pub fn print_graphical_logo(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_graphical_logo(&mut stdout, image_data);
}

/// Renders a raw image buffer into `out` at the current cursor position using the Kitty graphics
/// protocol with cursor movement suppressed (`C=1`) and no trailing newline.
#[cfg(feature = "graphics")]
pub fn write_graphical_logo_at_cursor(out: &mut impl std::io::Write, image_data: &[u8]) {
    let _ = write!(out, "{}", encode_kitty_logo(image_data, true));
}

/// Renders a raw image buffer at the current cursor position using the Kitty graphics protocol
/// with cursor movement suppressed (`C=1`) and no trailing newline.
///
/// Used by side-by-side rendering inside `\x1b7`..`\x1b8` where the logo reaches the terminal's
/// right margin: without `C=1` and without suppressing `println!`, terminals such as Zellij
/// advance `rows + 1` lines and scroll the viewport by a row before `\x1b8` restores the cursor.
#[cfg(feature = "graphics")]
pub fn print_graphical_logo_at_cursor(image_data: &[u8]) {
    use std::io::Write;
    let mut stdout = std::io::stdout().lock();
    write_graphical_logo_at_cursor(&mut stdout, image_data);
    let _ = stdout.flush();
}

/// Renders a raw image buffer (e.g. PNG bytes) into `out` using the Sixel graphics protocol.
#[cfg(feature = "graphics")]
pub fn write_sixel_logo(out: &mut impl std::io::Write, image_data: &[u8]) {
    if let Ok(img) = image::load_from_memory(image_data) {
        // Size the sixel to the same cell box the layout reserved, in pixels. `resize` already
        // preserves aspect ratio (it fits within the box), so this only ever shrinks the image
        // to the footprint `plan_layout` was told about.
        let fit = logo_cells_for(img.width(), img.height());
        let (cell_w, cell_h) = terminal_cell_size_px();
        let resized = img.resize(
            (fit.cols * cell_w) as u32,
            (fit.rows * cell_h) as u32,
            image::imageops::FilterType::Triangle,
        );
        let rgba = resized.to_rgba8();
        let (width, height) = rgba.dimensions();
        write_sixel_rgba(out, rgba.as_raw(), width, height);
    }
}

/// Renders a raw image buffer (e.g. PNG bytes) using the Sixel graphics protocol.
#[cfg(feature = "graphics")]
pub fn print_sixel_logo(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_sixel_logo(&mut stdout, image_data);
}

/// Renders raw RGBA pixels into `out` using the Sixel graphics protocol.
#[cfg(feature = "graphics")]
pub fn write_sixel_rgba(out: &mut impl std::io::Write, rgba: &[u8], width: u32, height: u32) {
    use icy_sixel::SixelImage;

    match SixelImage::try_from_rgba(rgba.to_vec(), width as usize, height as usize) {
        Ok(sixel_img) => match sixel_img.encode() {
            Ok(sixel_str) => {
                let _ = write!(out, "{sixel_str}");
            }
            Err(e) => eprintln!("[Sixel Encoding Error: {}]", e),
        },
        Err(e) => eprintln!("[Sixel Creation Error: {}]", e),
    }
}

/// Renders raw RGBA pixels using the Sixel graphics protocol.
#[cfg(feature = "graphics")]
pub fn print_sixel_rgba(rgba: &[u8], width: u32, height: u32) {
    let mut stdout = std::io::stdout().lock();
    write_sixel_rgba(&mut stdout, rgba, width, height);
}

/// Placeholder for graphical logo rendering into `out` when the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
pub fn write_graphical_logo(out: &mut impl std::io::Write, _image_data: &[u8]) {
    let _ = writeln!(out, "[Graphical logo support requires --features graphics]");
}

/// Placeholder for graphical logo rendering when the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
pub fn print_graphical_logo(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_graphical_logo(&mut stdout, image_data);
}

/// Placeholder for cursor-preserving graphical logo rendering into `out` when `graphics` is disabled.
#[cfg(not(feature = "graphics"))]
pub fn write_graphical_logo_at_cursor(out: &mut impl std::io::Write, _image_data: &[u8]) {
    let _ = write!(out, "[Graphical logo support requires --features graphics]");
}

/// Placeholder for cursor-preserving graphical logo rendering when `graphics` is disabled.
#[cfg(not(feature = "graphics"))]
pub fn print_graphical_logo_at_cursor(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_graphical_logo_at_cursor(&mut stdout, image_data);
}

/// Placeholder for sixel logo rendering into `out` when the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
pub fn write_sixel_logo(out: &mut impl std::io::Write, _image_data: &[u8]) {
    let _ = writeln!(out, "[Sixel logo support requires --features graphics]");
}

/// Placeholder for sixel logo rendering when the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
pub fn print_sixel_logo(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_sixel_logo(&mut stdout, image_data);
}

/// Loads an image from a file, resizes it, and prints it using the graphics protocol.
#[cfg(feature = "graphics")]
pub fn print_graphical_logo_from_path(path: &std::path::Path) {
    use image::ImageFormat;
    match image::open(path) {
        Ok(img) => {
            let resized = img.resize(128, 128, image::imageops::FilterType::Lanczos3);
            let mut png_data = Vec::new();
            if resized
                .write_to(&mut std::io::Cursor::new(&mut png_data), ImageFormat::Png)
                .is_ok()
            {
                print_graphical_logo(&png_data);
            } else {
                println!("[Failed to encode logo as PNG]");
            }
        }
        Err(_) => {
            println!("[Could not load graphical logo from {}]", path.display());
        }
    }
}

/// Loads an image from a file, resizes it, and prints it using the Sixel protocol.
#[cfg(feature = "graphics")]
pub fn print_sixel_logo_from_path(path: &std::path::Path) {
    match image::open(path) {
        Ok(img) => {
            let resized = img.resize(128, 128, image::imageops::FilterType::Lanczos3);
            let rgba = resized.to_rgba8();
            let (width, height) = rgba.dimensions();
            print_sixel_rgba(rgba.as_raw(), width, height);
        }
        Err(_) => {
            println!("[Could not load logo for Sixel from {}]", path.display());
        }
    }
}

/// Maximum size in bytes for a user-supplied custom image logo (16 MiB).
pub const MAX_USER_IMAGE_LOGO_BYTES: u64 = 16 * 1024 * 1024;

/// Maximum size in bytes for a user-supplied custom ASCII logo (256 KiB).
pub const MAX_USER_ASCII_LOGO_BYTES: u64 = 256 * 1024;

/// Read a regular file up to `max_bytes`, failing if missing, non-regular, or oversized.
pub(crate) fn read_bounded_bytes(
    path: &std::path::Path,
    max_bytes: u64,
    kind: &str,
) -> anyhow::Result<Vec<u8>> {
    use anyhow::Context;
    use std::io::Read;

    let path_meta = std::fs::metadata(path)
        .with_context(|| format!("Failed to read {kind} {}", path.display()))?;
    anyhow::ensure!(
        path_meta.is_file(),
        "{kind} path {} is not a regular file",
        path.display()
    );
    anyhow::ensure!(
        path_meta.len() <= max_bytes,
        "{kind} {} exceeds maximum size ({max_bytes} bytes)",
        path.display()
    );
    let file = std::fs::File::open(path)
        .with_context(|| format!("Failed to open {kind} {}", path.display()))?;
    let meta = file
        .metadata()
        .with_context(|| format!("Failed to stat {kind} {}", path.display()))?;
    anyhow::ensure!(
        meta.is_file(),
        "{kind} path {} is not a regular file",
        path.display()
    );
    anyhow::ensure!(
        meta.len() <= max_bytes,
        "{kind} {} exceeds maximum size ({max_bytes} bytes)",
        path.display()
    );
    let mut buf = Vec::with_capacity(meta.len() as usize);
    file.take(max_bytes + 1)
        .read_to_end(&mut buf)
        .with_context(|| format!("Failed to read {kind} {}", path.display()))?;
    anyhow::ensure!(
        (buf.len() as u64) <= max_bytes,
        "{kind} {} exceeds maximum size ({max_bytes} bytes)",
        path.display()
    );
    Ok(buf)
}

/// Expand a leading `~/` or `~\` prefix using the current user's home directory.
pub fn expand_tilde(raw: &str) -> std::path::PathBuf {
    if raw == "~" {
        return dirs::home_dir().unwrap_or_else(|| std::path::PathBuf::from(raw));
    }
    if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        if let Some(home) = dirs::home_dir() {
            return home.join(rest);
        }
    }
    std::path::PathBuf::from(raw)
}

const ASCII_LOGO_EXTS: &[&str] = &["txt", "asc", "ansi"];
const IMAGE_LOGO_EXTS: &[&str] = &["png", "webp", "jpg", "jpeg", "gif", "bmp", "ico"];
const DEFAULT_CUSTOM_ASCII_COLORS: &[&str] = &[
    "\x1b[36m", "\x1b[37m", "\x1b[34m", "\x1b[32m", "\x1b[33m", "\x1b[35m", "\x1b[31m", "\x1b[96m",
    "\x1b[97m",
];

/// Returns `true` when `path` should be loaded as a plain/ANSI ASCII art logo file.
pub fn is_ascii_logo_path(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| ASCII_LOGO_EXTS.contains(&ext.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

fn read_ascii_logo_text(path: &std::path::Path) -> anyhow::Result<String> {
    use anyhow::Context;

    let bytes = read_bounded_bytes(path, MAX_USER_ASCII_LOGO_BYTES, "custom ASCII logo")?;
    String::from_utf8(bytes)
        .with_context(|| format!("Custom ASCII logo {} is not valid UTF-8", path.display()))
}

fn seal_sanitized_ansi_lines(lines: Vec<String>) -> Vec<String> {
    lines
        .into_iter()
        .map(|safe| {
            if safe.contains('\x1b') && !safe.ends_with("\x1b[0m") {
                format!("{safe}\x1b[0m")
            } else {
                safe
            }
        })
        .collect()
}

fn has_color_placeholders(line: &str) -> bool {
    let bytes = line.as_bytes();
    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'$' {
            if let Some(&next) = bytes.get(idx + 1) {
                if (b'1'..=b'9').contains(&next) {
                    return true;
                }
                if next == b'{'
                    && bytes
                        .get(idx + 2)
                        .is_some_and(|c| (b'1'..=b'9').contains(c))
                    && bytes.get(idx + 3) == Some(&b'}')
                {
                    return true;
                }
            }
        }
    }
    false
}

/// Sanitize and format an ASCII logo read from an XDG/platform data directory.
///
/// Sanitizes non-SGR escape sequences first. If the file contains no raw ESC escapes and
/// uses Fastfetch `${1}`..`${9}` / `$1`..`$9` color placeholders, interpolates them using
/// `distro`'s built-in palette (for built-in overrides) or a default palette (for custom distros).
pub(crate) fn format_external_ascii_logo(text: &str, distro: Option<&str>) -> Vec<String> {
    let sanitized: Vec<String> = text
        .lines()
        .map(crate::display::sanitize_terminal_text)
        .collect();
    let has_raw_ansi = sanitized.iter().any(|l| l.contains('\x1b'));
    if !has_raw_ansi && sanitized.iter().any(|l| has_color_placeholders(l)) {
        let colors: Vec<&'static str> = if distro.and_then(canonical_builtin_id).is_some() {
            get_distro_colors(distro)
        } else {
            DEFAULT_CUSTOM_ASCII_COLORS.to_vec()
        };
        return interpolate_ascii_color_lines(sanitized, &colors);
    }
    seal_sanitized_ansi_lines(sanitized)
}

/// Load a custom ASCII logo file, sanitizing non-SGR escape sequences and sealing open ANSI state.
pub fn load_custom_ascii_logo(path: &std::path::Path) -> anyhow::Result<Vec<String>> {
    let text = read_ascii_logo_text(path)?;
    let lines = seal_sanitized_ansi_lines(
        text.lines()
            .map(crate::display::sanitize_terminal_text)
            .collect(),
    );
    anyhow::ensure!(
        !lines.is_empty(),
        "Custom ASCII logo {} is empty",
        path.display()
    );
    Ok(lines)
}

/// Load an ASCII logo file from an XDG/platform logo directory, supporting raw ANSI and
/// Fastfetch `${1}`..`${9}` / `$1`..`$9` placeholders.
pub fn load_xdg_ascii_logo(
    path: &std::path::Path,
    distro: Option<&str>,
) -> anyhow::Result<Vec<String>> {
    let text = read_ascii_logo_text(path)?;
    let lines = format_external_ascii_logo(&text, distro);
    anyhow::ensure!(
        !lines.is_empty(),
        "Custom ASCII logo {} is empty",
        path.display()
    );
    Ok(lines)
}

/// Pure helper computing ordered logo search directories from environment/OS inputs.
pub(crate) fn logo_search_dirs_from(
    xdg_data_home: Option<&std::ffi::OsStr>,
    user_data_dir: Option<std::path::PathBuf>,
    xdg_data_dirs: Option<&std::ffi::OsStr>,
    default_system_dirs: &[&str],
    program_data: Option<&std::ffi::OsStr>,
) -> Vec<std::path::PathBuf> {
    let mut dirs = Vec::new();
    let push_unique_logos_dir = |dirs: &mut Vec<std::path::PathBuf>, base: std::path::PathBuf| {
        let candidate = base.join("retch").join("logos");
        if !dirs.contains(&candidate) {
            dirs.push(candidate);
        }
    };

    if let Some(home_val) = xdg_data_home.filter(|v| !v.is_empty()) {
        let p = std::path::PathBuf::from(home_val);
        if p.is_absolute() {
            push_unique_logos_dir(&mut dirs, p);
        }
    }
    if let Some(user_dir) = user_data_dir {
        push_unique_logos_dir(&mut dirs, user_dir);
    }

    let mut added_sys_dirs = false;
    if let Some(data_dirs_val) = xdg_data_dirs.filter(|v| !v.is_empty()) {
        for p in std::env::split_paths(data_dirs_val) {
            if !p.as_os_str().is_empty() && p.is_absolute() {
                push_unique_logos_dir(&mut dirs, p);
                added_sys_dirs = true;
            }
        }
    }
    if !added_sys_dirs {
        for &default_dir in default_system_dirs {
            push_unique_logos_dir(&mut dirs, std::path::PathBuf::from(default_dir));
        }
    }

    if let Some(prog_data) = program_data.filter(|v| !v.is_empty()) {
        let p = std::path::PathBuf::from(prog_data);
        if p.is_absolute() {
            push_unique_logos_dir(&mut dirs, p);
        }
    }

    dirs
}

/// Returns ordered data directories searched for external distro logos (`<distro>.png`,
/// `<distro>.txt`, etc.), highest priority first.
pub fn logo_search_dirs() -> Vec<std::path::PathBuf> {
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        logo_search_dirs_from(
            std::env::var_os("XDG_DATA_HOME").as_deref(),
            dirs::data_dir(),
            std::env::var_os("XDG_DATA_DIRS").as_deref(),
            &["/usr/local/share", "/usr/share"],
            None,
        )
    }
    #[cfg(target_os = "macos")]
    {
        logo_search_dirs_from(
            std::env::var_os("XDG_DATA_HOME").as_deref(),
            dirs::data_dir(),
            std::env::var_os("XDG_DATA_DIRS").as_deref(),
            &["/Library/Application Support"],
            None,
        )
    }
    #[cfg(target_os = "windows")]
    {
        logo_search_dirs_from(
            None,
            dirs::data_dir(),
            None,
            &[],
            std::env::var_os("PROGRAMDATA").as_deref(),
        )
    }
}

/// Result of resolving a distribution logo across data directories and built-in assets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolvedLogo {
    /// Pre-formatted ASCII/ANSI lines ready for terminal display.
    Ascii(Vec<String>),
    /// Raw PNG image bytes ready for Kitty, iTerm2, Sixel, or Chafa rendering.
    Image(Vec<u8>),
}

/// External logo file(s) discovered for a distro ID in XDG/platform data directories.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExternalLogoEntry {
    /// Highest-priority image file found for this distro ID, if any.
    pub image: Option<std::path::PathBuf>,
    /// Highest-priority ASCII file found for this distro ID, if any.
    pub ascii: Option<std::path::PathBuf>,
}

fn should_emit_logo_warning(
    seen: &mut std::collections::HashSet<std::path::PathBuf>,
    path: &std::path::Path,
) -> bool {
    seen.insert(path.to_path_buf())
}

fn warn_invalid_logo_once(path: &std::path::Path, err: &anyhow::Error) {
    static WARNED: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashSet<std::path::PathBuf>>,
    > = std::sync::OnceLock::new();
    let seen = WARNED.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()));
    let mut guard = seen.lock().unwrap_or_else(|e| e.into_inner());
    if should_emit_logo_warning(&mut guard, path) {
        eprintln!("warning: skipping invalid logo {}: {err}", path.display());
    }
}

fn probe_dir_for_stem(dir: &std::path::Path, stem: &str, try_images: bool) -> Option<ResolvedLogo> {
    if !is_valid_logo_id(stem) {
        return None;
    }

    if try_images {
        for &ext in IMAGE_LOGO_EXTS {
            let candidate = dir.join(format!("{stem}.{ext}"));
            if candidate.is_file() {
                match load_custom_image_logo(&candidate) {
                    Ok(bytes) => return Some(ResolvedLogo::Image(bytes)),
                    Err(e) => warn_invalid_logo_once(&candidate, &e),
                }
            }
        }
    }

    for &ext in ASCII_LOGO_EXTS {
        let candidate = dir.join(format!("{stem}.{ext}"));
        if candidate.is_file() {
            match load_xdg_ascii_logo(&candidate, Some(stem)) {
                Ok(lines) => return Some(ResolvedLogo::Ascii(lines)),
                Err(e) => warn_invalid_logo_once(&candidate, &e),
            }
        }
    }

    None
}

/// Non-intrusive summary of how logo selection resolves for the active config and CLI options.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct LogoResolution {
    /// Whether logo rendering is enabled under current format and `show_logo` / `--no-logo`.
    pub enabled: bool,
    /// Human-readable description of the selected logo source.
    pub source: String,
    /// Distro/explicit logo candidate IDs evaluated during resolution.
    pub candidates: Vec<String>,
    /// External data directories searched ahead of built-in embedded assets.
    pub search_dirs: Vec<std::path::PathBuf>,
}

fn ordered_logo_stems(candidates: &[String]) -> Vec<String> {
    let mut stems: Vec<String> = Vec::new();
    for raw in candidates {
        let id = raw.trim().to_ascii_lowercase();
        if is_valid_logo_id(&id) && !stems.contains(&id) {
            stems.push(id);
        }
    }
    for raw in candidates {
        let id = raw.trim().to_ascii_lowercase();
        if let Some(c) = canonical_builtin_id(&id) {
            if !stems.iter().any(|s| s == c) {
                stems.push(c.to_string());
            }
        }
    }
    stems
}

fn find_external_logo_path_for_stem(
    dir: &std::path::Path,
    stem: &str,
    try_images: bool,
) -> Option<(&'static str, std::path::PathBuf)> {
    if !is_valid_logo_id(stem) {
        return None;
    }
    if try_images {
        for &ext in IMAGE_LOGO_EXTS {
            let candidate = dir.join(format!("{stem}.{ext}"));
            if candidate.is_file() {
                return Some(("image", candidate));
            }
        }
    }
    for &ext in ASCII_LOGO_EXTS {
        let candidate = dir.join(format!("{stem}.{ext}"));
        if candidate.is_file() {
            return Some(("ascii", candidate));
        }
    }
    None
}

/// Resolves a distribution logo across `search_dirs` and built-in assets.
///
/// Checks external data directories across *all* distro candidates before falling back to any
/// built-in embedded logo, and resolves by specificity tier first so a user override is never
/// shadowed by a lower-priority built-in PNG or Tux fallback.
pub fn resolve_distro_logo_in(
    candidates: &[String],
    search_dirs: &[std::path::PathBuf],
    want_ascii: bool,
    allow_images: bool,
) -> ResolvedLogo {
    let try_images = !want_ascii && allow_images;
    let stems = ordered_logo_stems(candidates);

    for dir in search_dirs {
        for stem in &stems {
            if let Some(found) = probe_dir_for_stem(dir, stem, try_images) {
                return found;
            }
        }
    }

    for raw in candidates {
        let id = raw.trim().to_ascii_lowercase();
        if let Some(c) = canonical_builtin_id(&id) {
            if try_images {
                if let Some(bytes) = get_embedded_logo(Some(c)) {
                    if !bytes.is_empty() {
                        return ResolvedLogo::Image(bytes.to_vec());
                    }
                }
            }
            return ResolvedLogo::Ascii(get_distro_logo_lines(Some(c)));
        }
    }

    for dir in search_dirs {
        if let Some(found) = probe_dir_for_stem(dir, "tux", try_images) {
            return found;
        }
    }

    if try_images {
        if let Some(bytes) = get_embedded_logo(None) {
            if !bytes.is_empty() {
                return ResolvedLogo::Image(bytes.to_vec());
            }
        }
    }
    ResolvedLogo::Ascii(get_distro_logo_lines(None))
}

/// Resolves a distribution logo using [`logo_search_dirs`] and built-in assets.
pub fn resolve_distro_logo(
    candidates: &[String],
    want_ascii: bool,
    allow_images: bool,
) -> ResolvedLogo {
    resolve_distro_logo_in(candidates, &logo_search_dirs(), want_ascii, allow_images)
}

/// Returns `true` when `--logo-path` names an ASCII art file (`.txt`, `.asc`, `.ansi`).
pub(crate) fn explicit_ascii_logo_path(cli: &crate::cli::Cli) -> bool {
    cli.logo_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .is_some_and(|p| is_ascii_logo_path(std::path::Path::new(p)))
}

/// Evaluates whether logo display is enabled before applying stdout TTY gating.
///
/// Mirrors terminal layout visibility precedence: `--no-logo` always wins, `--ascii-logo` or an
/// ASCII `--logo-path` forces logo display even when `config.show_logo = false`, and otherwise
/// falls back to `config.show_logo` (default `true`).
pub fn effective_show_logo(config: &crate::config::Config, cli: &crate::cli::Cli) -> bool {
    if cli.no_logo {
        return false;
    }
    if cli.ascii_logo || explicit_ascii_logo_path(cli) {
        return true;
    }
    config.show_logo.unwrap_or(true)
}

/// Describes logo resolution using caller-supplied candidates, search dirs, and optional user override path.
///
/// Does not query `/dev/tty`, making it safe in headless pipes and diagnostic checks (`--print-config`).
pub fn describe_logo_resolution_in(
    config: &crate::config::Config,
    cli: &crate::cli::Cli,
    output_format: crate::cli::OutputFormat,
    detected_candidates: &[String],
    search_dirs: &[std::path::PathBuf],
    user_logo_override: Option<&std::path::Path>,
) -> LogoResolution {
    let candidates: Vec<String> = if let Some(forced) = config
        .logo
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        vec![forced.to_string()]
    } else {
        detected_candidates.to_vec()
    };

    if output_format != crate::cli::OutputFormat::Text {
        return LogoResolution {
            enabled: false,
            source: "disabled (non-text format)".to_string(),
            candidates,
            search_dirs: search_dirs.to_vec(),
        };
    }

    if !effective_show_logo(config, cli) {
        let source = if cli.no_logo {
            "disabled (--no-logo)"
        } else {
            "disabled (show_logo = false)"
        };
        return LogoResolution {
            enabled: false,
            source: source.to_string(),
            candidates,
            search_dirs: search_dirs.to_vec(),
        };
    }

    let want_ascii = cli.ascii_logo || config.ascii_only.unwrap_or(false);

    if let Some(path) = config
        .logo_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .map(expand_tilde)
    {
        let is_ascii = is_ascii_logo_path(&path);
        // Image `logo_path` values are ignored when ASCII output is requested; real rendering
        // falls through to distro ASCII resolution.
        if is_ascii || !want_ascii {
            let kind = if is_ascii { "ascii" } else { "image" };
            let suffix = if path.is_file() { "" } else { " (missing)" };
            return LogoResolution {
                enabled: true,
                source: format!("custom {kind} path ({}){suffix}", path.display()),
                candidates,
                search_dirs: search_dirs.to_vec(),
            };
        }
    }

    let try_images = !want_ascii;

    if try_images {
        if let Some(user_logo) = user_logo_override.filter(|p| p.is_file()) {
            return LogoResolution {
                enabled: true,
                source: format!("user logo override ({})", user_logo.display()),
                candidates,
                search_dirs: search_dirs.to_vec(),
            };
        }
    }

    let stems = ordered_logo_stems(&candidates);
    for dir in search_dirs {
        for stem in &stems {
            if let Some((kind, path)) = find_external_logo_path_for_stem(dir, stem, try_images) {
                return LogoResolution {
                    enabled: true,
                    source: format!("external {kind} override ({})", path.display()),
                    candidates,
                    search_dirs: search_dirs.to_vec(),
                };
            }
        }
    }

    for raw in &candidates {
        let id = raw.trim().to_ascii_lowercase();
        if let Some(c) = canonical_builtin_id(&id) {
            let source = if try_images && get_embedded_logo(Some(c)).is_some_and(|b| !b.is_empty())
            {
                format!("embedded {c} image/ascii")
            } else {
                format!("embedded {c} ascii")
            };
            return LogoResolution {
                enabled: true,
                source,
                candidates,
                search_dirs: search_dirs.to_vec(),
            };
        }
    }

    for dir in search_dirs {
        if let Some((kind, path)) = find_external_logo_path_for_stem(dir, "tux", try_images) {
            return LogoResolution {
                enabled: true,
                source: format!("external tux {kind} override ({})", path.display()),
                candidates,
                search_dirs: search_dirs.to_vec(),
            };
        }
    }

    LogoResolution {
        enabled: true,
        source: "embedded tux fallback".to_string(),
        candidates,
        search_dirs: search_dirs.to_vec(),
    }
}

/// Describes how logo resolution resolves on the current host.
pub fn describe_logo_resolution(
    config: &crate::config::Config,
    cli: &crate::cli::Cli,
    output_format: crate::cli::OutputFormat,
) -> LogoResolution {
    let user_logo = dirs::config_dir().map(|d| d.join("retch").join("logo.png"));
    describe_logo_resolution_in(
        config,
        cli,
        output_format,
        &detect_distro_candidates(),
        &logo_search_dirs(),
        user_logo.as_deref(),
    )
}

fn normalize_discovered_logo_name(
    stem_raw: &str,
    ext_raw: &str,
    has_exact_lowercase_entry: bool,
    lowercase_path_is_file: impl FnOnce(&str) -> bool,
) -> Option<(String, String)> {
    let stem = stem_raw.to_ascii_lowercase();
    let ext = ext_raw.to_ascii_lowercase();
    if !is_valid_logo_id(&stem) {
        return None;
    }
    if !IMAGE_LOGO_EXTS.contains(&ext.as_str()) && !ASCII_LOGO_EXTS.contains(&ext.as_str()) {
        return None;
    }
    if stem_raw != stem || ext_raw != ext {
        if has_exact_lowercase_entry {
            return None;
        }
        let lower_name = format!("{stem}.{ext}");
        if !lowercase_path_is_file(&lower_name) {
            return None;
        }
    }
    Some((stem, ext))
}

/// Discovers external image and ASCII logos across `search_dirs` (highest priority first).
///
/// Only intended for discovery commands (`--list-distros`, `--print-logos`); normal runs probe
/// target stems directly via [`resolve_distro_logo`].
pub fn discover_external_logos_in(
    search_dirs: &[std::path::PathBuf],
) -> std::collections::BTreeMap<String, ExternalLogoEntry> {
    use std::collections::{BTreeMap, HashMap};

    type RankedPath = (usize, usize, std::path::PathBuf);

    fn update_best(
        best: &mut HashMap<String, RankedPath>,
        stem: String,
        dir_idx: usize,
        ext_rank: usize,
        path: std::path::PathBuf,
    ) {
        match best.get(&stem) {
            Some((cur_dir, cur_ext, _)) if (*cur_dir, *cur_ext) <= (dir_idx, ext_rank) => {}
            _ => {
                best.insert(stem, (dir_idx, ext_rank, path));
            }
        }
    }

    let mut best_images: HashMap<String, RankedPath> = HashMap::new();
    let mut best_ascii: HashMap<String, RankedPath> = HashMap::new();

    for (dir_idx, dir) in search_dirs.iter().enumerate() {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        let mut paths: Vec<std::path::PathBuf> = entries
            .filter_map(|e| e.ok().map(|ent| ent.path()))
            .filter(|p| p.is_file())
            .collect();
        paths.sort();
        let entry_names: std::collections::HashSet<std::ffi::OsString> = paths
            .iter()
            .filter_map(|p| p.file_name().map(std::ffi::OsStr::to_os_string))
            .collect();

        for path in paths {
            let Some(stem_raw) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            let Some(ext_raw) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            let lower_name = format!(
                "{}.{}",
                stem_raw.to_ascii_lowercase(),
                ext_raw.to_ascii_lowercase()
            );
            let has_exact_lower = entry_names.contains(std::ffi::OsStr::new(&lower_name));
            let Some((stem, ext)) =
                normalize_discovered_logo_name(stem_raw, ext_raw, has_exact_lower, |name| {
                    dir.join(name).is_file()
                })
            else {
                continue;
            };

            if let Some(ext_rank) = IMAGE_LOGO_EXTS.iter().position(|&e| e == ext) {
                update_best(&mut best_images, stem, dir_idx, ext_rank, path);
            } else if let Some(ext_rank) = ASCII_LOGO_EXTS.iter().position(|&e| e == ext) {
                update_best(&mut best_ascii, stem, dir_idx, ext_rank, path);
            }
        }
    }

    let mut result: BTreeMap<String, ExternalLogoEntry> = BTreeMap::new();
    for (id, (_, _, path)) in best_images {
        result.entry(id).or_default().image = Some(path);
    }
    for (id, (_, _, path)) in best_ascii {
        result.entry(id).or_default().ascii = Some(path);
    }
    result
}

/// Discovers external image and ASCII logos across [`logo_search_dirs`].
pub fn discover_external_logos() -> std::collections::BTreeMap<String, ExternalLogoEntry> {
    discover_external_logos_in(&logo_search_dirs())
}

/// Load a custom image logo file (`<= 16 MiB`), validating image decoding and converting non-PNG
/// images to PNG bytes so Kitty (`f=100`), iTerm2, Sixel, and Chafa handle them uniformly.
pub fn load_custom_image_logo(path: &std::path::Path) -> anyhow::Result<Vec<u8>> {
    let bytes = read_bounded_bytes(path, MAX_USER_IMAGE_LOGO_BYTES, "custom image logo")?;
    anyhow::ensure!(
        !bytes.is_empty(),
        "Custom image logo {} is empty",
        path.display()
    );

    #[cfg(feature = "graphics")]
    {
        use anyhow::Context;
        let img = image::load_from_memory(&bytes)
            .with_context(|| format!("Failed to decode custom logo image {}", path.display()))?;
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Ok(bytes);
        }
        let mut png_data = Vec::new();
        img.write_to(
            &mut std::io::Cursor::new(&mut png_data),
            image::ImageFormat::Png,
        )
        .with_context(|| format!("Failed to encode custom logo {} as PNG", path.display()))?;
        Ok(png_data)
    }

    #[cfg(not(feature = "graphics"))]
    {
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_logos_match_the_shipped_logo_files() {
        // Every logo file (except the Tux fallback) must be listed, and every listed id must
        // have a file. `--list-distros` drifted from the files once; this pins both directions.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/logos");
        let mut shipped: Vec<String> = std::fs::read_dir(&dir)
            .expect("assets/logos exists")
            .filter_map(|e| {
                let name = e.ok()?.file_name().into_string().ok()?;
                name.strip_suffix(".txt").map(str::to_string)
            })
            .filter(|id| id != "tux")
            .collect();
        shipped.sort();
        let mut listed: Vec<String> = KNOWN_LOGOS.iter().map(|(id, _)| id.to_string()).collect();
        listed.sort();
        assert_eq!(listed, shipped, "KNOWN_LOGOS vs assets/logos/*.txt");
    }

    #[test]
    fn every_known_logo_renders_its_own_art_not_tux() {
        let tux = get_ascii_logo(None);
        for (id, _) in KNOWN_LOGOS {
            assert_ne!(get_ascii_logo(Some(id)), tux, "{id} falls back to Tux");
        }
    }

    #[test]
    fn test_get_ascii_logo_arch() {
        let logo = get_ascii_logo(Some("arch"));
        assert!(!logo.is_empty());
        assert!(logo[0].contains("`"));
    }

    #[test]
    fn test_get_ascii_logo_unknown() {
        let logo = get_ascii_logo(Some("unknown_distro"));
        assert!(!logo.is_empty());
        // Should fall back to Tux
        assert!(logo
            .iter()
            .any(|line| line.contains("o${2}_${3}o") || line.contains("o_o")));
    }

    #[test]
    fn test_get_ascii_logo_none() {
        let logo = get_ascii_logo(None);
        assert!(!logo.is_empty());
    }

    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    struct EnvGuard {
        _mutex_guard: std::sync::MutexGuard<'static, ()>,
        old_vars: std::collections::HashMap<&'static str, Option<String>>,
    }

    impl EnvGuard {
        fn new(vars_to_mock: &[&'static str]) -> Self {
            let guard = ENV_LOCK.lock().unwrap();
            let mut old_vars = std::collections::HashMap::new();
            for var in vars_to_mock {
                old_vars.insert(*var, std::env::var(var).ok());
            }
            EnvGuard {
                _mutex_guard: guard,
                old_vars,
            }
        }
    }

    impl Drop for EnvGuard {
        fn drop(&mut self) {
            for (var, value) in &self.old_vars {
                if let Some(val) = value {
                    std::env::set_var(var, val);
                } else {
                    std::env::remove_var(var);
                }
            }
        }
    }

    #[test]
    fn test_supports_kitty_heuristics() {
        // Guard and clear all Zellij session variables alongside TERM* so running `cargo test`
        // inside `zellij terminal` never leaks the host session or probes `/dev/tty`.
        let _guard = EnvGuard::new(&[
            "TERM",
            "TERMINAL_EMULATOR",
            "TERM_PROGRAM",
            "ZELLIJ",
            "ZELLIJ_SESSION_NAME",
            "ZELLIJ_PANE_ID",
            "ZELLIJ_DESKTOP_TERMINAL",
        ]);
        std::env::remove_var("ZELLIJ");
        std::env::remove_var("ZELLIJ_SESSION_NAME");
        std::env::remove_var("ZELLIJ_PANE_ID");
        std::env::remove_var("ZELLIJ_DESKTOP_TERMINAL");

        // Test TERM=xterm-kitty
        std::env::set_var("TERM", "xterm-kitty");
        std::env::remove_var("TERMINAL_EMULATOR");
        std::env::remove_var("TERM_PROGRAM");
        assert!(supports_kitty());

        // Test TERMINAL_EMULATOR=iterm-kitty
        std::env::remove_var("TERM");
        std::env::set_var("TERMINAL_EMULATOR", "iterm-kitty");
        assert!(supports_kitty());

        // Test TERMINAL_EMULATOR=iTerm.app
        std::env::set_var("TERMINAL_EMULATOR", "iTerm.app");
        assert!(supports_kitty());

        // Test TERM_PROGRAM=rio
        std::env::remove_var("TERMINAL_EMULATOR");
        std::env::set_var("TERM_PROGRAM", "rio");
        assert!(supports_kitty());

        // Test ZELLIJ_DESKTOP_TERMINAL=1 vs 0/empty
        std::env::remove_var("TERM_PROGRAM");
        std::env::set_var("ZELLIJ_DESKTOP_TERMINAL", "1");
        assert!(supports_kitty());
        std::env::set_var("ZELLIJ_DESKTOP_TERMINAL", "0");
        assert!(!supports_kitty());
        std::env::set_var("ZELLIJ_DESKTOP_TERMINAL", "");
        assert!(!supports_kitty());

        // Test clear env -> false
        std::env::remove_var("ZELLIJ_DESKTOP_TERMINAL");
        assert!(!supports_kitty());
    }

    #[test]
    fn test_in_zellij_session_env_detection() {
        let _guard = EnvGuard::new(&["ZELLIJ", "ZELLIJ_SESSION_NAME", "ZELLIJ_PANE_ID"]);
        std::env::remove_var("ZELLIJ");
        std::env::remove_var("ZELLIJ_SESSION_NAME");
        std::env::remove_var("ZELLIJ_PANE_ID");
        assert!(!in_zellij_session());

        // `zellij terminal` sets ZELLIJ_SESSION_NAME on server spawn and ZELLIJ=0 in panes.
        std::env::set_var("ZELLIJ", "0");
        assert!(in_zellij_session());

        std::env::remove_var("ZELLIJ");
        std::env::set_var("ZELLIJ_SESSION_NAME", "worthy-llama");
        assert!(in_zellij_session());

        std::env::remove_var("ZELLIJ_SESSION_NAME");
        std::env::set_var("ZELLIJ_PANE_ID", "0");
        assert!(in_zellij_session());
    }

    #[test]
    fn test_parse_kitty_query_response_waits_for_da1_barrier() {
        // Incomplete: Kitty OK arrived, but Primary DA1 `\x1b[?...c` has not yet arrived.
        // Returning `Some(true)` here would leak `62;4;52c` onto the shell prompt.
        let partial_ok = b"\x1b_Gi=31;OK\x1b\\";
        assert_eq!(parse_kitty_query_response(partial_ok), None);

        let partial_da1 = b"\x1b_Gi=31;OK\x1b\\\x1b[?62;4";
        assert_eq!(parse_kitty_query_response(partial_da1), None);

        // Complete: `zellij terminal` 0.46+ / Kitty-backed Zellij 0.45+ reply + DA1.
        let zellij_ok = b"\x1b_Gi=31;OK\x1b\\\x1b[?62;4;52c";
        assert_eq!(parse_kitty_query_response(zellij_ok), Some(true));

        // BEL-terminated APC reply + DA1.
        let bel_ok = b"\x1b_Gi=31;OK\x07\x1b[?62;52c";
        assert_eq!(parse_kitty_query_response(bel_ok), Some(true));

        // Zellij running inside a non-Kitty terminal (e.g. Foot / Alacritty).
        let not_supported =
            b"\x1b_Gi=31;ENOTSUPPORTED:kitty graphics not supported by host terminal\x1b\\\x1b[?62;4;52c";
        assert_eq!(parse_kitty_query_response(not_supported), Some(false));

        // Older Zellij or `support_kitty_graphics_protocol false`: APC ignored, DA1 answered.
        let da1_only = b"\x1b[?62;4c";
        assert_eq!(parse_kitty_query_response(da1_only), Some(false));

        // Foreign APC image id (`i=1;OK`) must not be mistaken for our `i=31` query reply.
        let foreign_apc = b"\x1b_Gi=1;OK\x1b\\\x1b[?62;4c";
        assert_eq!(parse_kitty_query_response(foreign_apc), Some(false));

        // A stale DA1 arriving *before* our `i=31;OK` reply must NOT satisfy the trailing barrier;
        // `parse_kitty_query_response` must keep waiting (`None`) until DA1 arrives *after* `i=31`.
        let stale_da1_then_ok = b"\x1b[?62;4c\x1b_Gi=31;OK\x1b\\";
        assert_eq!(parse_kitty_query_response(stale_da1_then_ok), None);
        let stale_da1_then_ok_and_real_da1 = b"\x1b[?62;4c\x1b_Gi=31;OK\x1b\\\x1b[?62;4;52c";
        assert_eq!(
            parse_kitty_query_response(stale_da1_then_ok_and_real_da1),
            Some(true)
        );
    }

    #[test]
    fn test_collect_kitty_query_reply_drains_da1_and_rejects_missing_barrier() {
        use std::cell::Cell;
        use std::time::Duration;

        let initial = Duration::from_millis(100);
        let drain = Duration::from_millis(150);

        // 1. Regression for `Timeout skips DA1 drain`: Kitty `OK` arrives at 98ms (right before
        // `initial` expires) and Primary DA1 arrives at 115ms. The collector must extend its
        // deadline by `drain` upon seeing `0x1b`, read through DA1, and return `true`.
        let clock = Cell::new(Duration::ZERO);
        let mut call = 0usize;
        let mut observed_timeouts = Vec::new();
        let ok_then_late_da1 = collect_kitty_query_reply(
            initial,
            drain,
            4096,
            || clock.get(),
            |remaining, dst| {
                observed_timeouts.push(remaining);
                call += 1;
                match call {
                    1 => {
                        clock.set(Duration::from_millis(98));
                        let bytes = b"\x1b_Gi=31;OK\x1b\\";
                        dst[..bytes.len()].copy_from_slice(bytes);
                        TtyPollStep::Data(bytes.len())
                    }
                    2 => {
                        clock.set(Duration::from_millis(115));
                        let bytes = b"\x1b[?62;4;52c";
                        dst[..bytes.len()].copy_from_slice(bytes);
                        TtyPollStep::Data(bytes.len())
                    }
                    _ => TtyPollStep::Closed,
                }
            },
        );
        assert!(ok_then_late_da1);
        assert_eq!(
            observed_timeouts,
            vec![Duration::from_millis(100), Duration::from_millis(150)]
        );

        // 2. If `OK` arrives without a trailing DA1 before timeout or EOF, the collector must
        // attempt to drain for the full `drain` window and still return `false`.
        let clock = Cell::new(Duration::ZERO);
        let mut call = 0usize;
        let mut drain_poll_seen = false;
        let ok_without_da1 = collect_kitty_query_reply(
            initial,
            drain,
            4096,
            || clock.get(),
            |remaining, dst| {
                call += 1;
                match call {
                    1 => {
                        clock.set(Duration::from_millis(40));
                        let bytes = b"\x1b_Gi=31;OK\x1b\\";
                        dst[..bytes.len()].copy_from_slice(bytes);
                        TtyPollStep::Data(bytes.len())
                    }
                    2 => {
                        drain_poll_seen = remaining == drain;
                        clock.set(Duration::from_millis(190));
                        TtyPollStep::TimedOut
                    }
                    _ => TtyPollStep::Closed,
                }
            },
        );
        assert!(drain_poll_seen, "expected extended drain poll after 0x1b");
        assert!(!ok_without_da1);

        // 3. Non-answering terminal (no `0x1b` received) stops after `initial` without extending.
        let clock = Cell::new(Duration::ZERO);
        let mut polls = 0usize;
        let silent = collect_kitty_query_reply(
            initial,
            drain,
            4096,
            || clock.get(),
            |remaining, _dst| {
                polls += 1;
                assert_eq!(remaining, initial);
                clock.set(initial);
                TtyPollStep::TimedOut
            },
        );
        assert!(!silent);
        assert_eq!(polls, 1);
    }

    #[cfg(unix)]
    #[test]
    fn test_wait_fd_readable_select_and_poll_on_pipe() {
        use std::time::Duration;

        struct PipeGuard {
            fds: [libc::c_int; 2],
        }

        impl Drop for PipeGuard {
            fn drop(&mut self) {
                // SAFETY: `self.fds` were opened by `libc::pipe` and have not been closed yet.
                unsafe {
                    let _ = libc::close(self.fds[0]);
                    let _ = libc::close(self.fds[1]);
                }
            }
        }

        let mut fds: [libc::c_int; 2] = [-1, -1];
        // SAFETY: `fds` is a valid 2-element array for `pipe(2)`.
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let pipe = PipeGuard { fds };

        assert_eq!(
            wait_fd_readable_select(pipe.fds[0], Duration::from_millis(15)),
            TtyWaitOutcome::TimedOut
        );
        assert_eq!(
            wait_fd_readable_poll(pipe.fds[0], Duration::from_millis(15)),
            TtyWaitOutcome::TimedOut
        );

        let byte = *b"x";
        // SAFETY: `pipe.fds[1]` is the open write end of `pipe` and `byte` points to 1 readable byte.
        let written = unsafe { libc::write(pipe.fds[1], byte.as_ptr().cast(), byte.len()) };
        assert_eq!(written, 1);

        assert_eq!(
            wait_fd_readable_select(pipe.fds[0], Duration::from_millis(50)),
            TtyWaitOutcome::Ready
        );
        assert_eq!(
            wait_fd_readable_poll(pipe.fds[0], Duration::from_millis(50)),
            TtyWaitOutcome::Ready
        );

        assert_eq!(
            wait_fd_readable_select(-1, Duration::from_millis(5)),
            TtyWaitOutcome::Closed
        );
        assert_eq!(
            wait_fd_readable_select(MAX_SELECT_FD, Duration::from_millis(5)),
            TtyWaitOutcome::Closed
        );
    }

    #[test]
    fn test_format_kitty_escape_chunks() {
        // Small payload (<= 4096 bytes): single chunk, no `m=` key.
        let single = format_kitty_escape_chunks("QUJDRA==", "f=100,q=2,C=1,c=45,a=T");
        assert_eq!(single, "\x1b_Gf=100,q=2,C=1,c=45,a=T;QUJDRA==\x1b\\");

        // Exact 4096-byte boundary: still a single chunk.
        let exact = "A".repeat(KITTY_MAX_CHUNK_BYTES);
        let exact_out = format_kitty_escape_chunks(&exact, "f=100,q=2,a=T");
        assert_eq!(exact_out, format!("\x1b_Gf=100,q=2,a=T;{exact}\x1b\\"));

        // Multi-chunk payload (> 4096 bytes): `m=1` on first and middle chunks, `m=0` on last.
        let payload = format!(
            "{}{}{}",
            "A".repeat(KITTY_MAX_CHUNK_BYTES),
            "B".repeat(KITTY_MAX_CHUNK_BYTES),
            "CCCC"
        );
        let chunked = format_kitty_escape_chunks(&payload, "f=100,q=2,C=1,s=384,v=108,c=45,a=T");
        let expected = format!(
            "\x1b_Gf=100,q=2,C=1,s=384,v=108,c=45,a=T,m=1;{}\x1b\\\x1b_Gm=1;{}\x1b\\\x1b_Gm=0;CCCC\x1b\\",
            "A".repeat(KITTY_MAX_CHUNK_BYTES),
            "B".repeat(KITTY_MAX_CHUNK_BYTES),
        );
        assert_eq!(chunked, expected);
    }

    #[test]
    fn test_supports_iterm2_heuristics() {
        // TERM must be guarded and cleared as well as TERM_PROGRAM: `supports_iterm2` consults
        // it via `is_rio_terminal`, so without this the *host's* TERM leaks in and the negative
        // assertions below fail on a Rio box while passing everywhere else.
        let _guard = EnvGuard::new(&["TERM", "TERM_PROGRAM"]);
        std::env::remove_var("TERM");

        // Test TERM_PROGRAM=iTerm.app
        std::env::set_var("TERM_PROGRAM", "iTerm.app");
        assert!(supports_iterm2());

        // Test TERM_PROGRAM=WezTerm
        std::env::set_var("TERM_PROGRAM", "WezTerm");
        assert!(supports_iterm2());

        // Test TERM_PROGRAM=rio
        std::env::set_var("TERM_PROGRAM", "rio");
        assert!(supports_iterm2());

        // Test TERM_PROGRAM=Apple_Terminal
        std::env::set_var("TERM_PROGRAM", "Apple_Terminal");
        assert!(!supports_iterm2());

        // Test clear env -> false
        std::env::remove_var("TERM_PROGRAM");
        assert!(!supports_iterm2());
    }

    #[test]
    fn test_supports_sixel_heuristics() {
        let _guard = EnvGuard::new(&["TERM", "TERM_PROGRAM", "WT_SESSION"]);

        // Clear all to start fresh
        std::env::remove_var("TERM");
        std::env::remove_var("TERM_PROGRAM");
        std::env::remove_var("WT_SESSION");
        assert!(!supports_sixel());

        // Test TERM=xterm-sixel
        std::env::set_var("TERM", "xterm-sixel");
        assert!(supports_sixel());

        // Test TERM=foot
        std::env::set_var("TERM", "foot");
        assert!(supports_sixel());

        // Test TERM=mlterm (case variations)
        std::env::set_var("TERM", "MLTerm");
        assert!(supports_sixel());

        // Reset TERM, test TERM_PROGRAM=WezTerm
        std::env::remove_var("TERM");
        std::env::set_var("TERM_PROGRAM", "WezTerm");
        assert!(supports_sixel());

        // Test TERM_PROGRAM=iTerm.app
        std::env::set_var("TERM_PROGRAM", "iTerm.app");
        assert!(supports_sixel());

        // Test TERM_PROGRAM=rio
        std::env::set_var("TERM_PROGRAM", "rio");
        assert!(supports_sixel());

        // Reset TERM_PROGRAM, test WT_SESSION
        std::env::remove_var("TERM_PROGRAM");
        std::env::set_var("WT_SESSION", "active");
        assert!(supports_sixel());
    }

    #[test]
    fn test_get_embedded_logo() {
        let logo = get_embedded_logo(Some("arch"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("pop"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("manjaro"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("endeavouros"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("opensuse"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("opensuse-leap"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("opensuse-tumbleweed"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("mx"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("linuxmint"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("kali"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("zorin"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("garuda"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("macos"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(Some("windows"));
        assert!(logo.is_some());
        let logo = get_embedded_logo(None);
        assert!(logo.is_some());
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn test_embedded_logos_decode_with_configured_image_features() {
        for (id, _) in KNOWN_LOGOS {
            let bytes = get_embedded_logo(Some(id)).expect("embedded logo bytes present");
            let img = image::load_from_memory(bytes)
                .unwrap_or_else(|e| panic!("failed to decode embedded logo for {id}: {e}"));
            assert!(img.width() > 0 && img.height() > 0, "{id} decoded to 0x0");
        }
        let tux = get_embedded_logo(None).expect("tux fallback bytes present");
        let img = image::load_from_memory(tux).expect("failed to decode tux fallback PNG");
        assert!(img.width() > 0 && img.height() > 0);
    }

    #[test]
    fn test_get_ascii_logo_new_distros() {
        let pop = get_ascii_logo(Some("pop"));
        assert!(!pop.is_empty());
        assert!(pop.iter().any(|line| line.contains("767")));

        let manjaro = get_ascii_logo(Some("manjaro"));
        assert!(!manjaro.is_empty());
        assert!(manjaro.iter().any(|line| line.contains("████████")));

        let endeavouros = get_ascii_logo(Some("endeavouros"));
        assert!(!endeavouros.is_empty());
        assert!(endeavouros.iter().any(|line| line.contains("ssso")));

        let opensuse = get_ascii_logo(Some("opensuse"));
        assert!(!opensuse.is_empty());
        assert!(opensuse.iter().any(|line| line.contains("O0000Ok")));

        let macos = get_ascii_logo(Some("macos"));
        assert!(!macos.is_empty());
        assert!(macos
            .iter()
            .any(|line| line.contains("cKMMMMMMMMMMNWMMMMMMMMMM0")));

        let windows = get_ascii_logo(Some("windows"));
        assert!(!windows.is_empty());
        assert!(windows
            .iter()
            .any(|line| line.contains("AEEEtttt::::ztF") || line.contains("tt:::tt333EE3")));

        let mx = get_ascii_logo(Some("mx"));
        assert!(!mx.is_empty());
        assert!(mx
            .iter()
            .any(|line| line.contains("MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMNMMMMMMMMM")));

        let linuxmint = get_ascii_logo(Some("linuxmint"));
        assert!(!linuxmint.is_empty());
        assert!(linuxmint.iter().any(|line| line.contains("oOOOOOOOOOOo")));

        let kali = get_ascii_logo(Some("kali"));
        assert!(!kali.is_empty());
        assert!(kali.iter().any(|line| line.contains(":ccc")));

        let zorin = get_ascii_logo(Some("zorin"));
        assert!(!zorin.is_empty());
        assert!(zorin
            .iter()
            .any(|line| line.contains("osssssssssssssssssssso")));

        let garuda = get_ascii_logo(Some("garuda"));
        assert!(!garuda.is_empty());
        assert!(garuda.iter().any(|line| line.contains("888:8898898")));
    }

    // ── Rio detection (TERM as well as TERM_PROGRAM) ──────────────────────────

    #[test]
    fn test_rio_detected_from_term_when_term_program_is_absent() {
        // The sudo case: `env_reset` keeps TERM but drops TERM_PROGRAM, which used to cost
        // Rio all graphics support and fall through to Chafa.
        let _guard = EnvGuard::new(&["TERM", "TERMINAL_EMULATOR", "TERM_PROGRAM"]);
        std::env::remove_var("TERM_PROGRAM");
        std::env::remove_var("TERMINAL_EMULATOR");
        std::env::set_var("TERM", "xterm-rio");

        assert!(is_rio_terminal());
        assert!(supports_kitty());
        assert!(supports_iterm2());
        assert!(supports_sixel());
    }

    #[test]
    fn test_rio_still_detected_from_term_program() {
        // The pre-existing path must keep working when TERM says nothing useful.
        let _guard = EnvGuard::new(&["TERM", "TERMINAL_EMULATOR", "TERM_PROGRAM"]);
        std::env::remove_var("TERMINAL_EMULATOR");
        std::env::set_var("TERM", "xterm-256color");
        std::env::set_var("TERM_PROGRAM", "rio");

        assert!(is_rio_terminal());
        assert!(supports_kitty());
    }

    #[test]
    fn test_non_rio_term_is_not_matched() {
        // Guard against a loose substring match: these must not be taken for Rio.
        let _guard = EnvGuard::new(&["TERM", "TERMINAL_EMULATOR", "TERM_PROGRAM"]);
        std::env::remove_var("TERM_PROGRAM");
        std::env::remove_var("TERMINAL_EMULATOR");
        for term in ["xterm-256color", "screen", "linux", "rioja"] {
            std::env::set_var("TERM", term);
            assert!(!is_rio_terminal(), "{term} should not be detected as Rio");
        }
    }

    // ── fit_logo_cells ────────────────────────────────────────────────────────

    #[test]
    fn test_fit_logo_cells_preserves_aspect_for_wide_image() {
        // fedora.png is 384x108 (3.56:1). In 10x20px cells a 45x10 box is 450x200px, so the
        // image is width-limited: 450px wide -> 450*108/384 = 126px tall -> 7 rows.
        // The old hardcoded c=26,r=10 forced it into 260x200px, a ~3x vertical stretch.
        let fit = fit_logo_cells(384, 108, 10, 20, 45, 10);
        assert_eq!(fit.cols, 45);
        assert_eq!(fit.rows, 7);
        assert!(fit.width_limited);
        // A wide image is pinned by width, so Kitty is told the width and derives the height.
        assert_eq!(kitty_placement_spec(fit), "c=45");
    }

    #[test]
    fn test_fit_logo_cells_preserves_aspect_for_tall_image() {
        // debian.png is 291x384 (0.76:1) — height-limited, so it must not claim the full width.
        let fit = fit_logo_cells(291, 384, 10, 20, 45, 10);
        assert_eq!(fit.rows, 10);
        assert!(
            fit.cols < 45,
            "tall image should not fill the width, got {}",
            fit.cols
        );
        assert!(!fit.width_limited);
        assert_eq!(kitty_placement_spec(fit), "r=10");
    }

    #[test]
    fn test_fit_logo_cells_accounts_for_non_square_cells() {
        // A square image in 1:2 cells must come back twice as wide as it is tall, otherwise
        // it renders visibly squashed. Same image, square cells, stays square.
        let fit = fit_logo_cells(256, 256, 10, 20, 45, 10);
        assert_eq!((fit.cols, fit.rows), (20, 10));
        let sq = fit_logo_cells(256, 256, 10, 10, 45, 10);
        assert_eq!((sq.cols, sq.rows), (10, 10));
    }

    #[test]
    fn test_fit_logo_cells_never_exceeds_the_box() {
        // Whatever the aspect, the result must fit the budget plan_layout was given.
        for (w, h) in [(384, 108), (291, 384), (256, 256), (4000, 3), (3, 4000)] {
            let fit = fit_logo_cells(w, h, 10, 20, 45, 10);
            assert!((1..=45).contains(&fit.cols), "{w}x{h} -> {} cols", fit.cols);
            assert!((1..=10).contains(&fit.rows), "{w}x{h} -> {} rows", fit.rows);
        }
    }

    /// Every logo asset shipped in `assets/logos/`, as `(width, height)` pixels.
    ///
    /// Hardcoded rather than read from disk so the test is a pure function of the numbers —
    /// the aspect ratios are what matter, and a fixture that reads PNGs would fail for
    /// filesystem reasons rather than arithmetic ones.
    const SHIPPED_ASSET_DIMENSIONS: &[(u32, u32)] = &[
        (384, 117), // arch
        (291, 384), // debian
        (384, 384), // endeavouros, manjaro, opensuse, pop, windows
        (384, 108), // fedora
        (256, 256), // garuda, linuxmint, silverblue
        (256, 150), // kali
        (210, 210), // kinoite
        (313, 384), // macos
        (256, 232), // mx      <- 220.69 px wide: the truncation case
        (384, 121), // nixos
        (384, 163), // tux
        (384, 135), // ubuntu
        (256, 222), // zorin   <- 230.63 px wide: the other truncation case
    ];

    #[test]
    fn test_fit_logo_cells_reservation_is_never_smaller_than_the_drawn_image() {
        // The invariant `fit_logo_cells` documents, asserted exactly (cross-multiplied, so
        // there is no floating point and no rounding of our own).
        //
        // Regression for a sub-pixel breach: the display size was computed with truncating
        // integer division *before* the cell count was `div_ceil`ed, so a true size sitting
        // just above a cell boundary truncated onto it and reserved one pixel too few.
        // `mx.png` and `zorin.png` both did this (0.07 cells over). It was invisible while the
        // logo sat mid-screen; right-anchored, the overflow is at the terminal's edge.
        for &(w, h) in SHIPPED_ASSET_DIMENSIONS {
            for (cell_w, cell_h) in [(10usize, 20usize), (7, 15), (22, 51), (9, 18)] {
                let fit = fit_logo_cells(w, h, cell_w, cell_h, LOGO_MAX_COLS, LOGO_MAX_ROWS);
                let (box_w, box_h) = (
                    (LOGO_MAX_COLS * cell_w) as u64,
                    (LOGO_MAX_ROWS * cell_h) as u64,
                );
                let (w, h) = (u64::from(w), u64::from(h));
                let (res_w, res_h) = ((fit.cols * cell_w) as u64, (fit.rows * cell_h) as u64);
                if fit.width_limited {
                    // Drawn size is box_w x (box_w * h / w). Assert res_h >= that, exactly.
                    assert!(
                        res_w >= box_w,
                        "{w}x{h} cells {cell_w}x{cell_h}: width short"
                    );
                    // Print the drawn size as a real number — reporting it with the same
                    // truncating division the bug is about would render the message
                    // self-contradicting ("reserved 220px < drawn 220px").
                    assert!(
                        res_h * w >= box_w * h,
                        "{w}x{h} cells {cell_w}x{cell_h}: reserved {res_h}px < drawn {:.2}px",
                        (box_w * h) as f64 / w as f64
                    );
                } else {
                    // Drawn size is (box_h * w / h) x box_h.
                    assert!(
                        res_h >= box_h,
                        "{w}x{h} cells {cell_w}x{cell_h}: height short"
                    );
                    assert!(
                        res_w * h >= box_h * w,
                        "{w}x{h} cells {cell_w}x{cell_h}: reserved {res_w}px < drawn {:.2}px",
                        (box_h * w) as f64 / h as f64
                    );
                }
            }
        }
    }

    #[test]
    fn test_fit_logo_cells_handles_degenerate_input() {
        // Unreadable image dimensions or a terminal reporting zero-size cells must not panic
        // or divide by zero.
        for fit in [
            fit_logo_cells(0, 0, 10, 20, 45, 10),
            fit_logo_cells(384, 108, 0, 20, 45, 10),
            fit_logo_cells(384, 108, 10, 0, 45, 10),
        ] {
            assert_eq!((fit.cols, fit.rows), (45, 10));
        }
    }

    #[test]
    fn test_chafa_size_arg_matches_the_shared_box() {
        // Chafa and the graphical protocols must budget the same footprint.
        assert_eq!(chafa_size_arg(), format!("{LOGO_MAX_COLS}x{LOGO_MAX_ROWS}"));
        assert_eq!(chafa_size_arg(), "45x10");
    }

    #[test]
    fn test_is_dumb_term() {
        use std::ffi::OsStr;
        assert!(is_dumb_term(Some(OsStr::new("dumb"))));
        assert!(is_dumb_term(Some(OsStr::new("DUMB"))));
        assert!(!is_dumb_term(Some(OsStr::new("xterm-256color"))));
        assert!(!is_dumb_term(Some(OsStr::new(""))));
        assert!(!is_dumb_term(None));
    }

    #[test]
    fn test_dumb_term_disables_graphics_protocols() {
        let _guard = EnvGuard::new(&[
            "TERM",
            "TERMINAL_EMULATOR",
            "TERM_PROGRAM",
            "WT_SESSION",
            "ZELLIJ",
            "ZELLIJ_SESSION_NAME",
            "ZELLIJ_PANE_ID",
            "ZELLIJ_DESKTOP_TERMINAL",
        ]);
        std::env::set_var("TERM", "dumb");
        std::env::set_var("TERM_PROGRAM", "rio");
        std::env::set_var("TERMINAL_EMULATOR", "iterm-kitty");
        std::env::set_var("WT_SESSION", "active");
        std::env::set_var("ZELLIJ_DESKTOP_TERMINAL", "1");

        assert!(!supports_kitty());
        assert!(!supports_iterm2());
        assert!(!supports_sixel());
    }

    #[test]
    fn test_parse_os_release_distro_and_aliases() {
        let sb = "NAME=\"Fedora Linux\"\nID=fedora\nVARIANT_ID=\"silverblue\"\n";
        assert_eq!(parse_os_release_distro(sb).as_deref(), Some("silverblue"));

        let kinoite = "NAME=\"Fedora Linux\"\nID=fedora\nVARIANT_ID=\"kinoite\"\n";
        assert_eq!(parse_os_release_distro(kinoite).as_deref(), Some("kinoite"));

        let workstation = "NAME=\"Fedora Linux\"\nID=fedora\nVARIANT_ID=workstation\n";
        assert_eq!(
            parse_os_release_distro(workstation).as_deref(),
            Some("fedora")
        );

        let alpine = "ID='alpine'\nVERSION_ID=3.21.0\n";
        assert_eq!(parse_os_release_distro(alpine).as_deref(), Some("alpine"));

        assert_eq!(parse_os_release_distro("# empty\n"), None);

        assert_eq!(
            get_ascii_logo(Some("almalinux")),
            get_ascii_logo(Some("alma"))
        );
        assert_eq!(
            get_ascii_logo(Some("rockylinux")),
            get_ascii_logo(Some("rocky"))
        );
        assert_eq!(
            get_ascii_logo(Some("fedora-silverblue")),
            get_ascii_logo(Some("silverblue"))
        );
        assert_eq!(
            get_ascii_logo(Some("fedora-kinoite")),
            get_ascii_logo(Some("kinoite"))
        );
        assert_eq!(
            get_distro_colors(Some("fedora-kinoite")),
            get_distro_colors(Some("kinoite"))
        );
        let kinoite_lines = get_distro_logo_lines(Some("kinoite"));
        assert!(
            kinoite_lines
                .last()
                .is_some_and(|line| line.contains("\x1b[34m''''")),
            "expected Kinoite trailing line to render in blue: {kinoite_lines:?}"
        );
        assert_eq!(
            get_ascii_logo(Some("voidlinux")),
            get_ascii_logo(Some("void"))
        );
        let retch_logo = get_ascii_logo(Some("retch"));
        assert!(!retch_logo.is_empty());
        assert_ne!(retch_logo, get_ascii_logo(None));

        for (id, _) in KNOWN_LOGOS {
            assert!(
                !get_distro_colors(Some(id)).is_empty(),
                "{id} has no distro colors"
            );
        }
    }

    #[cfg(feature = "graphics")]
    #[test]
    fn test_fedora_atomic_embedded_logos_match_official_marks() {
        let approx = |px: &[u8; 4], target: [u8; 3], tol: u8| -> bool {
            px[3] > 200
                && px[0].abs_diff(target[0]) <= tol
                && px[1].abs_diff(target[1]) <= tol
                && px[2].abs_diff(target[2]) <= tol
        };

        let tux_bytes = get_embedded_logo(None).expect("tux bytes");
        let fedora_bytes = get_embedded_logo(Some("fedora")).expect("fedora bytes");

        let sb_bytes = get_embedded_logo(Some("silverblue")).expect("silverblue bytes");
        assert!(sb_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(
            sb_bytes,
            get_embedded_logo(Some("fedora-silverblue")).expect("fedora-silverblue bytes")
        );
        assert_ne!(sb_bytes, tux_bytes);
        assert_ne!(sb_bytes, fedora_bytes);

        let sb_img = image::load_from_memory(sb_bytes).expect("decode silverblue PNG");
        assert_eq!((sb_img.width(), sb_img.height()), (256, 256));
        let sb_rgba = sb_img.to_rgba8();
        let sb_mid_blue = sb_rgba
            .pixels()
            .filter(|p| approx(&p.0, [72, 145, 195], 6))
            .count();
        let sb_light_blue = sb_rgba
            .pixels()
            .filter(|p| approx(&p.0, [102, 171, 218], 6))
            .count();
        let sb_fedora_blue = sb_rgba
            .pixels()
            .filter(|p| approx(&p.0, [81, 162, 218], 6))
            .count();
        let sb_bright_blue = sb_rgba
            .pixels()
            .filter(|p| approx(&p.0, [65, 156, 218], 6))
            .count();
        let sb_white = sb_rgba
            .pixels()
            .filter(|p| approx(&p.0, [255, 255, 255], 6))
            .count();
        let sb_old_slate = sb_rgba
            .pixels()
            .filter(|p| approx(&p.0, [141, 159, 180], 8))
            .count();
        let sb_old_uprongs = sb_rgba
            .pixels()
            .filter(|p| approx(&p.0, [45, 92, 165], 8))
            .count();
        assert!(
            sb_mid_blue > 12_000,
            "unexpected silverblue mid-blue count: {sb_mid_blue}"
        );
        assert!(
            sb_light_blue > 12_000,
            "unexpected silverblue light-blue count: {sb_light_blue}"
        );
        assert!(
            sb_fedora_blue > 5_000,
            "unexpected silverblue fedora-blue count: {sb_fedora_blue}"
        );
        assert!(
            sb_bright_blue > 4_000,
            "unexpected silverblue bright-blue count: {sb_bright_blue}"
        );
        assert!(
            sb_white > 8_000,
            "unexpected silverblue white count: {sb_white}"
        );
        assert_eq!(
            sb_old_slate, 0,
            "silverblue PNG still contains old 2018 slate pixels"
        );
        assert_eq!(
            sb_old_uprongs, 0,
            "silverblue PNG still contains old wrong U-prong pixels"
        );

        let kn_bytes = get_embedded_logo(Some("kinoite")).expect("kinoite bytes");
        assert!(kn_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(
            kn_bytes,
            get_embedded_logo(Some("fedora-kinoite")).expect("fedora-kinoite bytes")
        );
        assert_ne!(kn_bytes, tux_bytes);
        assert_ne!(kn_bytes, fedora_bytes);
        assert_ne!(kn_bytes, sb_bytes);

        let kn_img = image::load_from_memory(kn_bytes).expect("decode kinoite PNG");
        assert_eq!((kn_img.width(), kn_img.height()), (210, 210));
        let kn_rgba = kn_img.to_rgba8();
        let kn_light_blue = kn_rgba
            .pixels()
            .filter(|p| approx(&p.0, [75, 161, 203], 10))
            .count();
        let kn_blue = kn_rgba
            .pixels()
            .filter(|p| approx(&p.0, [60, 109, 179], 10))
            .count();
        assert!(
            kn_light_blue > 8_000,
            "unexpected kinoite light-blue count: {kn_light_blue}"
        );
        assert!(kn_blue > 14_000, "unexpected kinoite blue count: {kn_blue}");
    }

    #[test]
    fn test_custom_logo_helpers_and_loaders() {
        assert!(is_ascii_logo_path(std::path::Path::new("banner.TXT")));
        assert!(is_ascii_logo_path(std::path::Path::new("/tmp/logo.asc")));
        assert!(is_ascii_logo_path(std::path::Path::new("logo.ansi")));
        assert!(!is_ascii_logo_path(std::path::Path::new("logo.png")));
        assert!(!is_ascii_logo_path(std::path::Path::new("no_ext")));

        let expanded = expand_tilde("~/Pictures/logo.png");
        if let Some(home) = dirs::home_dir() {
            assert_eq!(expanded, home.join("Pictures/logo.png"));
        }
        assert_eq!(
            expand_tilde("/abs/path/logo.png"),
            std::path::PathBuf::from("/abs/path/logo.png")
        );

        let dir = std::env::temp_dir().join(format!("retch_custom_logo_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let txt_path = dir.join("custom.txt");
        std::fs::write(&txt_path, "\x1b[36mHello\x1b]0;title\x07\nWorld\n").unwrap();
        let lines = load_custom_ascii_logo(&txt_path).unwrap();
        assert_eq!(lines, vec!["\x1b[36mHello\x1b[0m", "World"]);

        let empty_txt = dir.join("empty.txt");
        std::fs::write(&empty_txt, "").unwrap();
        assert!(load_custom_ascii_logo(&empty_txt).is_err());

        let missing = dir.join("missing.png");
        assert!(load_custom_image_logo(&missing).is_err());

        let png_path = dir.join("tux.png");
        std::fs::write(&png_path, get_embedded_logo(None).unwrap()).unwrap();
        let loaded = load_custom_image_logo(&png_path).unwrap();
        assert!(loaded.starts_with(b"\x89PNG\r\n\x1a\n"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    struct TempLogoDir(std::path::PathBuf);
    impl TempLogoDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("{name}_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }
    impl Drop for TempLogoDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn test_canonical_builtin_id_covers_all_known_logos_and_aliases() {
        for (id, _) in KNOWN_LOGOS {
            assert_eq!(canonical_builtin_id(id), Some(*id));
            assert_eq!(canonical_builtin_id(&id.to_uppercase()), Some(*id));
        }
        for (alias, expected) in [
            ("almalinux", "alma"),
            ("fedora-kinoite", "kinoite"),
            ("fedora-silverblue", "silverblue"),
            ("opensuse-leap", "opensuse"),
            ("opensuse-tumbleweed", "opensuse"),
            ("rockylinux", "rocky"),
            ("voidlinux", "void"),
        ] {
            assert_eq!(canonical_builtin_id(alias), Some(expected));
        }
        assert_eq!(canonical_builtin_id("nobara"), None);
        assert_eq!(canonical_builtin_id("tux"), None);
    }

    #[test]
    fn test_is_valid_logo_id_accepts_safe_and_rejects_traversal() {
        for ok in [
            "arch",
            "nobara",
            "fedora-sway-atomic",
            "pop_os",
            "nixos-24.11",
            "a",
        ] {
            assert!(is_valid_logo_id(ok), "{ok:?} should be valid");
        }
        let too_long = "a".repeat(65);
        for bad in [
            "",
            ".hidden",
            "..",
            "../etc/passwd",
            "a..b",
            "a/b",
            "a\\b",
            "Fedora",
            "my distro",
            "bad:id",
            &too_long,
        ] {
            assert!(!is_valid_logo_id(bad), "{bad:?} must be rejected");
        }
    }

    #[test]
    fn test_parse_os_release_candidates_variants() {
        assert_eq!(
            parse_os_release_candidates("ID=fedora\nVARIANT_ID=\"silverblue\"\n"),
            vec!["fedora-silverblue", "silverblue", "fedora"]
        );
        assert_eq!(
            parse_os_release_candidates("ID=fedora\nVARIANT_ID=\"kinoite\"\n"),
            vec!["fedora-kinoite", "kinoite", "fedora"]
        );
        assert_eq!(
            parse_os_release_candidates("ID=fedora\nVARIANT_ID=sway-atomic\n"),
            vec!["fedora-sway-atomic", "sway-atomic", "fedora"]
        );
        assert_eq!(
            parse_os_release_candidates("ID=fedora\nVARIANT_ID=fedora-workstation\n"),
            vec!["fedora-workstation", "fedora"]
        );
        assert_eq!(parse_os_release_candidates("ID=nobara\n"), vec!["nobara"]);
        assert_eq!(
            parse_os_release_candidates("ID=\"../bad\"\nVARIANT_ID=\"ok-variant\"\n"),
            vec!["ok-variant"]
        );
    }

    #[test]
    fn test_logo_search_dirs_from_precedence_and_relative_rejection() {
        let abs = |name: &str| {
            if cfg!(windows) {
                std::path::PathBuf::from(format!("C:\\{name}"))
            } else {
                std::path::PathBuf::from(format!("/{name}"))
            }
        };

        let user_xdg = abs("xdg_home");
        let user_data = abs("user_data");
        let sys1 = abs("sys1");
        let sys2 = abs("sys2");
        let prog_data = abs("prog_data");
        let def_sys = abs("default_sys");
        let def_sys_str = def_sys.to_string_lossy().into_owned();

        let data_dirs_joined = std::env::join_paths([
            sys1.as_path(),
            std::path::Path::new("rel/ignored"),
            sys2.as_path(),
        ])
        .unwrap();

        let dirs = logo_search_dirs_from(
            Some(user_xdg.as_os_str()),
            Some(user_xdg.clone()),
            Some(data_dirs_joined.as_os_str()),
            &[&def_sys_str],
            Some(prog_data.as_os_str()),
        );
        assert_eq!(
            dirs,
            vec![
                user_xdg.join("retch").join("logos"),
                sys1.join("retch").join("logos"),
                sys2.join("retch").join("logos"),
                prog_data.join("retch").join("logos"),
            ]
        );

        // Relative XDG_DATA_HOME and empty XDG_DATA_DIRS fall back cleanly.
        let dirs_fallback = logo_search_dirs_from(
            Some(std::ffi::OsStr::new("relative/home")),
            Some(user_data.clone()),
            Some(std::ffi::OsStr::new("")),
            &[&def_sys_str],
            None,
        );
        assert_eq!(
            dirs_fallback,
            vec![
                user_data.join("retch").join("logos"),
                def_sys.join("retch").join("logos"),
            ]
        );
    }

    #[test]
    fn test_format_external_ascii_logo_raw_ansi_plain_and_placeholders() {
        // Plain text stays untouched.
        assert_eq!(
            format_external_ascii_logo("line1\nline2\n", Some("nobara")),
            vec!["line1", "line2"]
        );

        // Raw ANSI is sanitized (OSC stripped) and sealed without expanding `$1`.
        assert_eq!(
            format_external_ascii_logo("\x1b[36mPrice $1\x1b]0;spoof\x07\n", Some("fedora")),
            vec!["\x1b[36mPrice $1\x1b[0m"]
        );

        // Fastfetch placeholders on built-in override use built-in palette (fedora: blue, white).
        let fedora_ph = format_external_ascii_logo("${1}blue ${2}white\n", Some("fedora"));
        assert_eq!(fedora_ph, vec!["\x1b[34m\x1b[34mblue \x1b[37mwhite\x1b[0m"]);

        // Fastfetch placeholders on unknown distro use default custom palette.
        let nobara_ph = format_external_ascii_logo("$1one $2two\n", Some("nobara"));
        assert_eq!(nobara_ph, vec!["\x1b[36m\x1b[36mone \x1b[37mtwo\x1b[0m"]);
    }

    #[test]
    fn test_resolve_distro_logo_in_precedence_and_fallbacks() {
        let root = TempLogoDir::new("retch_xdg_resolve");
        let user_dir = root.0.join("user");
        let sys_dir = root.0.join("sys");
        std::fs::create_dir_all(&user_dir).unwrap();
        std::fs::create_dir_all(&sys_dir).unwrap();
        let search = vec![user_dir.clone(), sys_dir.clone()];

        // 1. User ASCII override beats built-in fedora.png even when allow_images == true.
        std::fs::write(user_dir.join("fedora.txt"), "USER_FEDORA_ASCII\n").unwrap();
        assert_eq!(
            resolve_distro_logo_in(&["fedora".to_string()], &search, false, true),
            ResolvedLogo::Ascii(vec!["USER_FEDORA_ASCII".to_string()])
        );

        // 2. Unlisted distro ASCII is NOT shadowed by built-in tux.png when allow_images == true.
        std::fs::write(user_dir.join("nobara.txt"), "NOBARA_ASCII\n").unwrap();
        assert_eq!(
            resolve_distro_logo_in(&["nobara".to_string()], &search, false, true),
            ResolvedLogo::Ascii(vec!["NOBARA_ASCII".to_string()])
        );

        // 3. User image beats user ASCII when allow_images == true, while want_ascii or
        //    !allow_images selects user ASCII.
        let valid_png = get_embedded_logo(None).unwrap();
        std::fs::write(user_dir.join("fedora.png"), valid_png).unwrap();
        assert_eq!(
            resolve_distro_logo_in(&["fedora".to_string()], &search, false, true),
            ResolvedLogo::Image(valid_png.to_vec())
        );
        assert_eq!(
            resolve_distro_logo_in(&["fedora".to_string()], &search, true, true),
            ResolvedLogo::Ascii(vec!["USER_FEDORA_ASCII".to_string()])
        );
        assert_eq!(
            resolve_distro_logo_in(&["fedora".to_string()], &search, false, false),
            ResolvedLogo::Ascii(vec!["USER_FEDORA_ASCII".to_string()])
        );

        // 4. User dir beats system dir; alias `--logo almalinux` finds `alma.txt`;
        //    exact alias `opensuse-tumbleweed.txt` beats `opensuse.txt`.
        std::fs::write(sys_dir.join("alma.txt"), "SYS_ALMA\n").unwrap();
        std::fs::write(user_dir.join("alma.txt"), "USER_ALMA\n").unwrap();
        assert_eq!(
            resolve_distro_logo_in(&["almalinux".to_string()], &search, true, false),
            ResolvedLogo::Ascii(vec!["USER_ALMA".to_string()])
        );
        std::fs::write(user_dir.join("opensuse.txt"), "USER_OPENSUSE\n").unwrap();
        std::fs::write(user_dir.join("opensuse-tumbleweed.txt"), "USER_TW\n").unwrap();
        assert_eq!(
            resolve_distro_logo_in(&["opensuse-tumbleweed".to_string()], &search, true, false),
            ResolvedLogo::Ascii(vec!["USER_TW".to_string()])
        );

        // 5. Corrupt PNG skips cleanly and falls back to ASCII in the same tier (with `graphics`).
        #[cfg(feature = "graphics")]
        {
            std::fs::write(user_dir.join("badpng.png"), b"not a valid png").unwrap();
            std::fs::write(user_dir.join("badpng.txt"), "BADPNG_ASCII\n").unwrap();
            assert_eq!(
                resolve_distro_logo_in(&["badpng".to_string()], &search, false, true),
                ResolvedLogo::Ascii(vec!["BADPNG_ASCII".to_string()])
            );
        }

        // 6. Traversal ID skips XDG completely and falls back to built-in Tux.
        assert_eq!(
            resolve_distro_logo_in(&["../user/nobara".to_string()], &search, true, false),
            ResolvedLogo::Ascii(get_distro_logo_lines(None))
        );

        // 7. XDG `tux.txt` overrides built-in Tux fallback.
        std::fs::write(sys_dir.join("tux.txt"), "SYS_TUX\n").unwrap();
        assert_eq!(
            resolve_distro_logo_in(&["unknown-distro".to_string()], &search, true, false),
            ResolvedLogo::Ascii(vec!["SYS_TUX".to_string()])
        );
    }

    #[test]
    fn test_discover_external_logos_in_priority_and_filtering() {
        let root = TempLogoDir::new("retch_xdg_discover");
        let user_dir = root.0.join("user");
        let sys_dir = root.0.join("sys");
        std::fs::create_dir_all(&user_dir).unwrap();
        std::fs::create_dir_all(&sys_dir).unwrap();
        std::fs::create_dir_all(user_dir.join("subdir.txt")).unwrap();

        let valid_png = get_embedded_logo(None).unwrap();
        std::fs::write(user_dir.join("nobara.txt"), "USER_TXT\n").unwrap();
        std::fs::write(user_dir.join("nobara.ansi"), "USER_ANSI\n").unwrap();
        std::fs::write(user_dir.join("nobara.webp"), valid_png).unwrap();
        std::fs::write(user_dir.join("nobara.png"), valid_png).unwrap();
        std::fs::write(sys_dir.join("nobara.asc"), "SYS_ASC\n").unwrap();
        std::fs::write(sys_dir.join("guix.asc"), "GUIX_ASC\n").unwrap();
        std::fs::write(user_dir.join("ignore.md"), "ignored").unwrap();
        std::fs::write(user_dir.join(".hidden.txt"), "ignored").unwrap();

        let found = discover_external_logos_in(&[user_dir.clone(), sys_dir.clone()]);
        assert_eq!(found.len(), 2);
        assert_eq!(
            found.get("nobara"),
            Some(&ExternalLogoEntry {
                image: Some(user_dir.join("nobara.png")),
                ascii: Some(user_dir.join("nobara.txt")),
            })
        );
        assert_eq!(
            found.get("guix"),
            Some(&ExternalLogoEntry {
                image: None,
                ascii: Some(sys_dir.join("guix.asc")),
            })
        );
    }

    #[test]
    fn test_resolve_distro_logo_in_checks_later_candidates_before_builtin() {
        let root = TempLogoDir::new("retch_xdg_later_candidates");
        let user_dir = root.0.join("user");
        std::fs::create_dir_all(&user_dir).unwrap();
        let search = vec![user_dir.clone()];

        // 1. With no external files, `fedora-silverblue` selects built-in Silverblue (not Fedora).
        let sb_candidates = vec![
            "fedora-silverblue".to_string(),
            "silverblue".to_string(),
            "fedora".to_string(),
        ];
        assert_eq!(
            resolve_distro_logo_in(&sb_candidates, &search, true, false),
            ResolvedLogo::Ascii(get_distro_logo_lines(Some("silverblue")))
        );

        // 2. A base `fedora.txt` override in `user_dir` must beat the earlier built-in alias
        //    `fedora-silverblue` -> `silverblue`.
        std::fs::write(user_dir.join("fedora.txt"), "BASE_FEDORA_OVERRIDE\n").unwrap();
        assert_eq!(
            resolve_distro_logo_in(&sb_candidates, &search, true, false),
            ResolvedLogo::Ascii(vec!["BASE_FEDORA_OVERRIDE".to_string()])
        );

        // 3. Variant-only `leap.txt` in `user_dir` must not be shadowed by earlier built-in alias
        //    `opensuse-leap` -> `opensuse`, even when `opensuse.txt` also exists in `user_dir`.
        std::fs::write(user_dir.join("leap.txt"), "VARIANT_LEAP_OVERRIDE\n").unwrap();
        std::fs::write(user_dir.join("opensuse.txt"), "BASE_OPENSUSE_OVERRIDE\n").unwrap();
        let leap_candidates = vec![
            "opensuse-leap".to_string(),
            "leap".to_string(),
            "opensuse".to_string(),
        ];
        assert_eq!(
            resolve_distro_logo_in(&leap_candidates, &search, true, false),
            ResolvedLogo::Ascii(vec!["VARIANT_LEAP_OVERRIDE".to_string()])
        );
    }

    #[test]
    fn test_should_emit_logo_warning_deduplicates_paths() {
        let mut seen = std::collections::HashSet::new();
        let path_a = std::path::Path::new("/tmp/retch/broken.png");
        let path_b = std::path::Path::new("/tmp/retch/other.txt");
        assert!(should_emit_logo_warning(&mut seen, path_a));
        assert!(!should_emit_logo_warning(&mut seen, path_a));
        assert!(should_emit_logo_warning(&mut seen, path_b));
        assert!(!should_emit_logo_warning(&mut seen, path_b));
    }

    #[test]
    fn test_normalize_discovered_logo_name_case_handling() {
        assert_eq!(
            normalize_discovered_logo_name("fedora", "txt", true, |_| {
                panic!("exact lowercase should not re-probe filesystem")
            }),
            Some(("fedora".to_string(), "txt".to_string()))
        );
        // Case-insensitive volumes (e.g. default macOS APFS or Windows NTFS): lowercase probe hits.
        assert_eq!(
            normalize_discovered_logo_name("Fedora", "TXT", false, |name| {
                assert_eq!(name, "fedora.txt");
                true
            }),
            Some(("fedora".to_string(), "txt".to_string()))
        );
        // Case-sensitive volumes (e.g. Linux ext4 or case-sensitive APFS): lowercase probe misses.
        assert_eq!(
            normalize_discovered_logo_name("Fedora", "txt", false, |_| false),
            None
        );
        // Mixed-case sibling alongside an exact lowercase file must not shadow/duplicate it.
        assert_eq!(
            normalize_discovered_logo_name("Fedora", "txt", true, |_| true),
            None
        );
        assert_eq!(
            normalize_discovered_logo_name("fedora", "md", false, |_| true),
            None
        );
        assert_eq!(
            normalize_discovered_logo_name(".hidden", "txt", false, |_| true),
            None
        );
    }

    #[test]
    fn test_describe_logo_resolution_in_variants() {
        use crate::cli::{Cli, OutputFormat};
        use crate::config::Config;
        use clap::Parser;

        let dir = std::env::temp_dir().join(format!("retch_logo_desc_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let search_dir = dir.join("logos");
        std::fs::create_dir_all(&search_dir).unwrap();

        let cli = Cli::try_parse_from(["retch"]).unwrap();
        let detected = vec!["fedora-kinoite".to_string(), "fedora".to_string()];

        let search_dirs = std::slice::from_ref(&search_dir);

        // Non-text format disables logo rendering.
        let json_res = describe_logo_resolution_in(
            &Config::default(),
            &cli,
            OutputFormat::Json,
            &detected,
            search_dirs,
            None,
        );
        assert!(!json_res.enabled);
        assert_eq!(json_res.source, "disabled (non-text format)");

        // `show_logo = false` disables logo rendering.
        let hidden_cfg = Config {
            show_logo: Some(false),
            ..Default::default()
        };
        let hidden_res = describe_logo_resolution_in(
            &hidden_cfg,
            &cli,
            OutputFormat::Text,
            &detected,
            search_dirs,
            None,
        );
        assert!(!hidden_res.enabled);
        assert_eq!(hidden_res.source, "disabled (show_logo = false)");

        // Custom logo path detects existing vs missing.
        let custom_txt = dir.join("custom.txt");
        std::fs::write(&custom_txt, "hi").unwrap();
        let custom_cfg = Config {
            logo_path: Some(custom_txt.to_string_lossy().into_owned()),
            ..Default::default()
        };
        let custom_res = describe_logo_resolution_in(
            &custom_cfg,
            &cli,
            OutputFormat::Text,
            &detected,
            search_dirs,
            None,
        );
        assert!(custom_res.enabled);
        assert!(custom_res.source.starts_with("custom ascii path ("));
        assert!(!custom_res.source.contains("(missing)"));

        let missing_cfg = Config {
            logo_path: Some(dir.join("absent.png").to_string_lossy().into_owned()),
            ..Default::default()
        };
        let missing_res = describe_logo_resolution_in(
            &missing_cfg,
            &cli,
            OutputFormat::Text,
            &detected,
            search_dirs,
            None,
        );
        assert!(missing_res.source.ends_with("(missing)"));

        // External override wins over embedded distro.
        let ext_txt = search_dir.join("fedora.txt");
        std::fs::write(&ext_txt, "fedora ascii").unwrap();
        let ext_res = describe_logo_resolution_in(
            &Config::default(),
            &cli,
            OutputFormat::Text,
            &detected,
            search_dirs,
            None,
        );
        assert_eq!(
            ext_res.source,
            format!("external ascii override ({})", ext_txt.display())
        );

        // Clean search dir uses embedded match, or tux fallback when unknown.
        let empty_dir = dir.join("empty");
        std::fs::create_dir_all(&empty_dir).unwrap();
        let empty_dirs = std::slice::from_ref(&empty_dir);
        let emb_res = describe_logo_resolution_in(
            &Config {
                ascii_only: Some(true),
                ..Default::default()
            },
            &cli,
            OutputFormat::Text,
            &detected,
            empty_dirs,
            None,
        );
        assert_eq!(emb_res.source, "embedded kinoite ascii");

        // `ascii_only = true` with an image `logo_path` ignores the image path and uses distro ASCII.
        let img_png = dir.join("custom.png");
        std::fs::write(&img_png, "not-read").unwrap();
        let ascii_over_img = describe_logo_resolution_in(
            &Config {
                ascii_only: Some(true),
                logo_path: Some(img_png.to_string_lossy().into_owned()),
                ..Default::default()
            },
            &cli,
            OutputFormat::Text,
            &detected,
            empty_dirs,
            None,
        );
        assert!(ascii_over_img.enabled);
        assert_eq!(ascii_over_img.source, "embedded kinoite ascii");

        // `show_logo = false` is overridden by `--ascii-logo` or an ASCII `--logo-path`.
        let cli_ascii = Cli::try_parse_from(["retch", "--ascii-logo"]).unwrap();
        let forced_ascii = describe_logo_resolution_in(
            &hidden_cfg,
            &cli_ascii,
            OutputFormat::Text,
            &detected,
            empty_dirs,
            None,
        );
        assert!(forced_ascii.enabled);
        assert_eq!(forced_ascii.source, "embedded kinoite ascii");

        let cli_ascii_path =
            Cli::try_parse_from(["retch", "--logo-path", custom_txt.to_str().unwrap()]).unwrap();
        let forced_path_cfg = hidden_cfg.merge_with_cli(&cli_ascii_path);
        let forced_path = describe_logo_resolution_in(
            &forced_path_cfg,
            &cli_ascii_path,
            OutputFormat::Text,
            &detected,
            empty_dirs,
            None,
        );
        assert!(forced_path.enabled);
        assert!(forced_path.source.starts_with("custom ascii path ("));

        // `--no-logo` wins even when `show_logo` wasn't set or `--ascii-logo` is off.
        let cli_no_logo = Cli::try_parse_from(["retch", "--no-logo"]).unwrap();
        let no_logo_res = describe_logo_resolution_in(
            &cli_no_logo_cfg(&hidden_cfg, &cli_no_logo),
            &cli_no_logo,
            OutputFormat::Text,
            &detected,
            empty_dirs,
            None,
        );
        assert!(!no_logo_res.enabled);
        assert_eq!(no_logo_res.source, "disabled (--no-logo)");

        fn cli_no_logo_cfg(cfg: &Config, cli: &Cli) -> Config {
            cfg.merge_with_cli(cli)
        }

        let tux_res = describe_logo_resolution_in(
            &Config::default(),
            &cli,
            OutputFormat::Text,
            &["unknown-distro".to_string()],
            empty_dirs,
            None,
        );
        assert_eq!(tux_res.source, "embedded tux fallback");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
