// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Formatting and display logic for terminal output.
//!
//! Handles text rendering, layout, and image/ASCII logo rendering.

use crate::cli::{Cli, ColorChoice, LogoPosition};
use crate::config::Config;
use crate::fetch::SystemInfo;
use crate::fields::{self, Mode};
use crate::logo;
use crate::theme::{colorize_nested, Theme, ACTIVE_IFACE_PREFIX};
use retch_sysinfo::network::NetworkInterface;

/// Decide whether to render a logo at all.
///
/// In *auto* mode the logo is shown only when stdout is a TTY: the graphical and
/// Chafa heuristics (and the side-by-side layout) are meaningless when output is
/// piped or redirected, so we suppress the logo there. Two explicit overrides break
/// that rule:
/// - `no_logo` (from `--no-logo` or config) always wins → no logo.
/// - `ascii_logo` (from `--ascii-logo`) forces the logo on **even without a TTY**:
///   ASCII art is plain, pipe-safe text, so a caller (e.g. `retch --ascii-logo | cat`,
///   or CI's `full-test` dry run) or passes an ASCII `--logo-path` (`.txt`, `.asc`,
///   `.ansi`) explicitly should get it — mirroring how `--no-logo` is honored regardless
///   of TTY. `--chafa-logo`/graphical modes and image `--logo-path` files are
///   deliberately NOT forced here, since they emit terminal-specific control sequences
///   that are only meaningful on a real terminal.
fn should_show_logo(
    config_show_logo: Option<bool>,
    no_logo: bool,
    ascii_logo: bool,
    explicit_ascii_logo_path: bool,
    stdout_is_tty: bool,
) -> bool {
    if no_logo {
        return false; // explicit suppression always wins
    }
    if ascii_logo || explicit_ascii_logo_path {
        return true; // explicit ASCII flag/path forces the logo on even without a TTY
    }
    config_show_logo.unwrap_or(true) && stdout_is_tty // auto mode: default-on, but TTY-gated
}

/// Whether to draw the ASCII logo instead of an image or Chafa logo: the `--ascii-logo` flag
/// or `ascii_only = true` in the config. Until v0.20.12 only the flag was read here, so the
/// config key did nothing. (`should_show_logo` still keys on the flag alone: forcing a logo
/// into a pipe is for an explicit command-line request, not a standing config preference.)
fn wants_ascii_logo(cli_ascii_logo: bool, config_ascii_only: Option<bool>) -> bool {
    cli_ascii_logo || config_ascii_only.unwrap_or(false)
}

/// Decide whether to emit ANSI colour.
///
/// `always` and `never` (from `--color` or `config.toml`'s `color` key, with CLI taking
/// precedence) are final. Otherwise (`auto` or omitted), colour needs a terminal on stdout,
/// `$TERM` not equal to `dumb`, and `NO_COLOR` unset or empty — the no-color.org rule is
/// "present and not an empty string", so `NO_COLOR=` keeps colour on.
///
/// Before this existed retch coloured unconditionally, piped or not, which is why the
/// Homebrew formula's test had to strip escapes itself before matching `OS:`.
fn should_use_color(
    choice: Option<ColorChoice>,
    no_color: Option<&std::ffi::OsStr>,
    term: Option<&std::ffi::OsStr>,
    stdout_is_tty: bool,
) -> bool {
    match choice {
        Some(ColorChoice::Always) => true,
        Some(ColorChoice::Never) => false,
        Some(ColorChoice::Auto) | None => {
            stdout_is_tty
                && !logo::is_dumb_term(term)
                && no_color.map(|v| v.is_empty()).unwrap_or(true)
        }
    }
}

/// Remove every SGR (`ESC [ <params> m`) sequence from `s`, and nothing else.
///
/// This is how colour is turned off, rather than by teaching each colour source to stay
/// quiet, because one of those sources is outside this crate: `retch-sysinfo` builds the
/// green `Up` / red `Down` into the `Net` line itself. Stripping after the lines are
/// formatted also keeps the layout byte-for-byte: `print_line` right-aligns the *coloured*
/// label, so formatting plain labels instead would pad them differently.
///
/// SGR only, on purpose. Any other escape — a cursor move, or chafa's `\x1b[?25l` — is
/// copied through untouched, since dropping part of one would leave the terminal in a
/// state nobody asked for. A sequence whose parameters are not digits and `;` is not SGR
/// and is kept whole.
pub(crate) fn strip_sgr(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut copied_to = 0;
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == 0x1b && bytes[i + 1] == b'[' {
            let mut j = i + 2;
            while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b';') {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'm' {
                // Every byte of the sequence is ASCII, so these are char boundaries.
                out.push_str(&s[copied_to..i]);
                copied_to = j + 1;
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&s[copied_to..]);
    out
}

/// Sanitize a field value before terminal rendering while preserving valid SGR color codes.
///
/// Probed strings (Wi-Fi SSIDs, Bluetooth device names, USB peripheral names, media titles,
/// hostnames, DMI strings, etc.) originate from external hardware or untrusted local sources.
/// Allowing arbitrary escape sequences or control characters through to stdout enables
/// terminal injection (e.g. OSC 52 clipboard writes, window-title spoofing, cursor movement,
/// or line-overwrite via `\r`/`\x08`).
///
/// Only well-formed CSI SGR sequences (`ESC [` followed by digits/semicolons and ending in `m`,
/// such as `retch-sysinfo`'s `\x1b[32mUp\x1b[39m` network status) are retained; all other
/// CSI, OSC, and escape sequences as well as C0/C1 control characters are stripped.
pub(crate) fn sanitize_terminal_text(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;

    while i < bytes.len() {
        if bytes[i] == 0x1b {
            if i + 1 < bytes.len() && bytes[i + 1] == b'[' {
                // CSI sequence: check if it is a pure SGR sequence (`ESC [ <digits/;> m`).
                let mut j = i + 2;
                while j < bytes.len() && (bytes[j].is_ascii_digit() || bytes[j] == b';') {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'm' {
                    out.push_str(&s[i..=j]);
                    i = j + 1;
                    continue;
                }
                // Non-SGR CSI sequence: skip parameter (0x30..=0x3f), intermediate (0x20..=0x2f),
                // and final byte (0x40..=0x7e) so trailing command characters don't leak.
                let mut k = i + 2;
                while k < bytes.len() && (0x20..=0x3f).contains(&bytes[k]) {
                    k += 1;
                }
                if k < bytes.len() && (0x40..=0x7e).contains(&bytes[k]) {
                    k += 1;
                }
                i = k;
                continue;
            } else if i + 1 < bytes.len() && bytes[i + 1] == b']' {
                // OSC sequence (`ESC ] ... BEL` or `ESC ] ... ESC \`).
                let mut k = i + 2;
                while k < bytes.len() {
                    if bytes[k] == 0x07 {
                        k += 1;
                        break;
                    }
                    if bytes[k] == 0x1b && k + 1 < bytes.len() && bytes[k + 1] == b'\\' {
                        k += 2;
                        break;
                    }
                    k += 1;
                }
                i = k;
                continue;
            } else {
                // Other 2-byte ESC sequence or trailing bare ESC: skip ESC and next ASCII byte.
                i += 1;
                if i < bytes.len() && bytes[i].is_ascii() {
                    i += 1;
                }
                continue;
            }
        }

        // Safe UTF-8 slice from `i`: decode the next char and filter out C0/C1 control chars.
        if let Some(ch) = s[i..].chars().next() {
            if !ch.is_control() {
                out.push(ch);
            }
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    out
}

/// Wrap `s` in standard SGR green (`\x1b[32m...\x1b[39m`).
fn sgr_green(s: &str) -> String {
    format!("\x1b[32m{s}\x1b[39m")
}

/// Wrap `s` in standard SGR yellow (`\x1b[33m...\x1b[39m`).
fn sgr_yellow(s: &str) -> String {
    format!("\x1b[33m{s}\x1b[39m")
}

/// Wrap `s` in standard SGR red (`\x1b[31m...\x1b[39m`).
fn sgr_red(s: &str) -> String {
    format!("\x1b[31m{s}\x1b[39m")
}

/// Wrap `s` in standard SGR cyan (`\x1b[36m...\x1b[39m`).
fn sgr_cyan(s: &str) -> String {
    format!("\x1b[36m{s}\x1b[39m")
}

/// Semantic direction for percentage thresholds.
#[derive(Clone, Copy)]
pub(crate) enum PctKind {
    /// Resource utilization where lower is better (`< 50%` green, `50..80%` yellow, `>= 80%` red).
    Usage,
    /// Charge, health, or link quality where higher is better (`>= 50%` green, `20..50%` yellow, `< 20%` red).
    HealthOrSignal,
    /// Informational level (brightness, audio volume) rendered in green.
    Level,
}

impl PctKind {
    fn colorize(self, token: &str, val: f64) -> String {
        match self {
            PctKind::Usage => {
                if val < 50.0 {
                    sgr_green(token)
                } else if val < 80.0 {
                    sgr_yellow(token)
                } else {
                    sgr_red(token)
                }
            }
            PctKind::HealthOrSignal => {
                if val >= 50.0 {
                    sgr_green(token)
                } else if val >= 20.0 {
                    sgr_yellow(token)
                } else {
                    sgr_red(token)
                }
            }
            PctKind::Level => sgr_green(token),
        }
    }
}

/// Locate `<number>%` tokens in `s`, returning `(byte_start, byte_end, value)` tuples.
///
/// When `allow_top_level` is `false`, only percentages inside parentheses (`paren_depth > 0`)
/// are matched so arbitrary identifiers at top level (e.g. an SSID, Bluetooth device name, or
/// mount path before the parenthesized details) are never misinterpreted.
fn find_percentage_tokens(s: &str, allow_top_level: bool) -> Vec<(usize, usize, f64)> {
    let bytes = s.as_bytes();
    let mut tokens = Vec::new();
    let mut paren_depth: usize = 0;
    let mut i = 0;

    while i < bytes.len() {
        let b = bytes[i];
        if b == b'(' {
            paren_depth += 1;
            i += 1;
            continue;
        }
        if b == b')' {
            paren_depth = paren_depth.saturating_sub(1);
            i += 1;
            continue;
        }

        let valid_left = i == 0 || bytes[i - 1].is_ascii_whitespace() || bytes[i - 1] == b'(';
        if valid_left && b.is_ascii_digit() && (allow_top_level || paren_depth > 0) {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < bytes.len() && bytes[i] == b'%' {
                let end = i + 1;
                let valid_right = end == bytes.len()
                    || bytes[end].is_ascii_whitespace()
                    || matches!(bytes[end], b')' | b',' | b';');
                if valid_right {
                    if let Ok(val) = s[start..i].parse::<f64>() {
                        tokens.push((start, end, val));
                        i = end;
                        continue;
                    }
                }
            }
            continue;
        }

        i += 1;
    }

    tokens
}

/// Colorize `<number>%` tokens in `s` according to `kind`.
///
/// When `allow_top_level` is `false`, only percentages inside parentheses (`paren_depth > 0`)
/// are colored so arbitrary identifiers at top level (e.g. an SSID, Bluetooth device name, or
/// mount path before the parenthesized details) are never modified.
fn colorize_percentages(s: &str, kind: PctKind, allow_top_level: bool) -> String {
    let tokens = find_percentage_tokens(s, allow_top_level);
    if tokens.is_empty() {
        return s.to_string();
    }

    let mut out = String::with_capacity(s.len() + 16);
    let mut copied_to = 0;
    for (start, end, val) in tokens {
        out.push_str(&s[copied_to..start]);
        out.push_str(&kind.colorize(&s[start..end], val));
        copied_to = end;
    }
    out.push_str(&s[copied_to..]);
    out
}

/// Extract `(PctKind, percentage)` for fields that support `--bars` / `show_bars = true`.
pub(crate) fn extract_bar_percentage(label: &str, raw_value: &str) -> Option<(PctKind, f64)> {
    match label {
        "Memory Usage" | "Swap" | "Disk" => find_percentage_tokens(raw_value, false)
            .last()
            .map(|&(_, _, val)| (PctKind::Usage, val)),
        "CPU Usage" | "GPU Usage" => find_percentage_tokens(raw_value, true)
            .first()
            .map(|&(_, _, val)| (PctKind::Usage, val)),
        "Battery" => find_percentage_tokens(raw_value, true)
            .first()
            .map(|&(_, _, val)| (PctKind::HealthOrSignal, val)),
        _ => None,
    }
}

/// Render a 10-cell Unicode percentage bar (`[████░░░░░░]`) colored using `kind` thresholds.
///
/// Brackets and empty cells stay unstyled so they inherit the theme's value color cleanly and
/// never emit non-foreground SGR codes that would interfere with line wrapping.
fn render_progress_bar(percent: f64, kind: PctKind) -> String {
    const BAR_WIDTH: usize = 10;
    let clamped = if percent.is_finite() {
        percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let filled = ((clamped / 100.0) * BAR_WIDTH as f64).round() as usize;
    let filled = filled.min(BAR_WIDTH);
    let empty = BAR_WIDTH - filled;
    let filled_part = if filled > 0 {
        kind.colorize(&"█".repeat(filled), clamped)
    } else {
        String::new()
    };
    format!("[{filled_part}{}]", "░".repeat(empty))
}

/// Append a rendered percentage bar to `colored_value` when `label` supports bars.
fn append_progress_bar(label: &str, raw_value: &str, colored_value: String) -> String {
    match extract_bar_percentage(label, raw_value) {
        Some((kind, pct)) => format!("{colored_value} {}", render_progress_bar(pct, kind)),
        None => colored_value,
    }
}

/// Append a Unicode history sparkline to `rendered` when `--bars` is active during `--watch`.
fn append_sparkline(
    key: &str,
    line_idx: usize,
    label: &str,
    raw_value: &str,
    rendered: String,
    history: &crate::watch::WatchHistory,
) -> String {
    match key {
        "cpu-usage" | "memory" | "swap" | "battery" => {
            let Some((kind, pct)) = extract_bar_percentage(label, raw_value) else {
                return rendered;
            };
            let Some(spark) = history.render_fixed(key) else {
                return rendered;
            };
            format!("{rendered} {}", kind.colorize(&spark, pct))
        }
        "gpu-usage" => {
            let Some((kind, pct)) = extract_bar_percentage(label, raw_value) else {
                return rendered;
            };
            let series_key = format!("gpu-usage:{line_idx}");
            let Some(spark) = history.render_fixed(&series_key) else {
                return rendered;
            };
            format!("{rendered} {}", kind.colorize(&spark, pct))
        }
        "disk" => {
            let Some((kind, pct)) = extract_bar_percentage(label, raw_value) else {
                return rendered;
            };
            let series_key = crate::watch::disk_series_key(raw_value, line_idx);
            let Some(spark) = history.render_fixed(&series_key) else {
                return rendered;
            };
            format!("{rendered} {}", kind.colorize(&spark, pct))
        }
        "disk-io" | "net-io" => {
            let clean = strip_sgr(raw_value);
            let Some((dev, _)) = crate::watch::parse_io_total_rate(&clean) else {
                return rendered;
            };
            let series_key = format!("{key}:{dev}");
            let Some(spark) = history.render_auto(&series_key) else {
                return rendered;
            };
            format!("{rendered} {}", sgr_cyan(&spark))
        }
        _ => rendered,
    }
}

/// Parse `"<val>°C"` or `"<val>°F"`, returning `(raw_val, celsius_equiv, unit_suffix)`.
fn parse_sensor_temp(trimmed: &str) -> Option<(f32, f32, &'static str)> {
    if let Some(num_str) = trimmed.strip_suffix("°C") {
        num_str.trim().parse::<f32>().ok().map(|v| (v, v, "°C"))
    } else if let Some(num_str) = trimmed.strip_suffix("°F") {
        num_str
            .trim()
            .parse::<f32>()
            .ok()
            .map(|v| (v, (v - 32.0) * 5.0 / 9.0, "°F"))
    } else {
        None
    }
}

/// Colorize a hardware temperature line (`"<label>: <val>°C"` or `"<val>°F"`):
/// `< 60°C` (`< 140°F`) green, `60..80°C` (`140..176°F`) yellow, `>= 80°C` (`>= 176°F`) red.
fn colorize_sensor_temp(s: &str) -> String {
    let Some((label_part, val_part)) = s.rsplit_once(':') else {
        return s.to_string();
    };
    let trimmed = val_part.trim();
    let Some((_, temp_c, _)) = parse_sensor_temp(trimmed) else {
        return s.to_string();
    };
    let colored = if temp_c < 60.0 {
        sgr_green(trimmed)
    } else if temp_c < 80.0 {
        sgr_yellow(trimmed)
    } else {
        sgr_red(trimmed)
    };
    format!("{label_part}: {colored}")
}

/// Colorize ambient temperature tokens (`<num>°C` or `<num>°F`) in a `Weather` string.
///
/// Ambient thresholds in Celsius (converting `°F` via `(f - 32) * 5 / 9`):
/// `< 0°C` (`< 32°F`) freezing → yellow, `0..30°C` (`32..86°F`) mild → green,
/// `30..38°C` (`86..100.4°F`) hot → yellow, `>= 38°C` (`>= 100.4°F`) extreme heat → red.
fn colorize_weather_temp(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = String::with_capacity(s.len() + 16);
    let mut copied_to = 0;
    let mut i = 0;

    while i < bytes.len() {
        let valid_left = i == 0 || bytes[i - 1].is_ascii_whitespace() || bytes[i - 1] == b'(';
        let is_sign =
            matches!(bytes[i], b'+' | b'-') && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit();
        if valid_left && (bytes[i].is_ascii_digit() || is_sign) {
            let start = i;
            if is_sign {
                i += 1;
            }
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let rest = &s[i..];
            let unit = if rest.starts_with("°C") {
                Some(('C', "°C".len()))
            } else if rest.starts_with("°F") {
                Some(('F', "°F".len()))
            } else {
                None
            };
            if let Some((u, unit_len)) = unit {
                let end = i + unit_len;
                let valid_right = end == bytes.len()
                    || bytes[end].is_ascii_whitespace()
                    || matches!(bytes[end], b')' | b',' | b';');
                if valid_right {
                    if let Ok(raw_val) = s[start..i].parse::<f32>() {
                        let temp_c = if u == 'F' {
                            (raw_val - 32.0) * 5.0 / 9.0
                        } else {
                            raw_val
                        };
                        let token = &s[start..end];
                        let colored = if temp_c < 0.0 {
                            sgr_yellow(token)
                        } else if temp_c < 30.0 {
                            sgr_green(token)
                        } else if temp_c < 38.0 {
                            sgr_yellow(token)
                        } else {
                            sgr_red(token)
                        };
                        out.push_str(&s[copied_to..start]);
                        out.push_str(&colored);
                        copied_to = end;
                        i = end;
                        continue;
                    }
                }
            }
            continue;
        }
        i += 1;
    }

    out.push_str(&s[copied_to..]);
    out
}

/// Colorize battery charge/health percentages and parenthesized state items.
///
/// State items inside the first `( ... )` group are matched as whole comma-separated entries
/// so `"20m until full"` never has `"full"` partially matched and `"not charging"` is matched
/// as a single yellow state rather than green `"charging"`.
fn colorize_battery_value(s: &str) -> String {
    let with_states = if let Some(open) = s.find('(') {
        if let Some(rel_close) = s[open + 1..].find(')') {
            let close = open + 1 + rel_close;
            let inner = &s[open + 1..close];
            let colored_items: Vec<String> = inner
                .split(", ")
                .map(|item| match item.trim() {
                    "charging" | "full" => sgr_green(item.trim()),
                    "discharging" | "not charging" => sgr_yellow(item.trim()),
                    _ => item.to_string(),
                })
                .collect();
            format!(
                "{}({}){}",
                &s[..open],
                colored_items.join(", "),
                &s[close + 1..]
            )
        } else {
            s.to_string()
        }
    } else {
        s.to_string()
    };
    colorize_percentages(&with_states, PctKind::HealthOrSignal, true)
}

/// Colorize Bluetooth controller state (`On` / `Off`) and connected device battery percentages.
fn colorize_bluetooth_value(s: &str) -> String {
    let with_state = if s == "On" {
        sgr_green("On")
    } else if let Some(rest) = s.strip_prefix("On ") {
        format!("{} {rest}", sgr_green("On"))
    } else if s == "Off" {
        sgr_red("Off")
    } else if let Some(rest) = s.strip_prefix("Off ") {
        format!("{} {rest}", sgr_red("Off"))
    } else {
        s.to_string()
    };
    colorize_percentages(&with_state, PctKind::HealthOrSignal, false)
}

/// Colorize power adapter connection state (`connected`, `not connected`, `unknown`).
fn colorize_power_adapter_value(s: &str) -> String {
    if let Some(prefix) = s.strip_suffix("(not connected)") {
        format!("{prefix}({})", sgr_red("not connected"))
    } else if let Some(prefix) = s.strip_suffix("(connected)") {
        format!("{prefix}({})", sgr_green("connected"))
    } else if let Some(prefix) = s.strip_suffix("(unknown)") {
        format!("{prefix}({})", sgr_yellow("unknown"))
    } else {
        match s.trim() {
            "connected" => sgr_green(s.trim()),
            "not connected" => sgr_red(s.trim()),
            "unknown" => sgr_yellow(s.trim()),
            _ => s.to_string(),
        }
    }
}

/// Colorize media player playback state (`(Playing)`, `(Paused)`, `(Buffering)`, `(Stopped)`).
fn colorize_player_value(s: &str) -> String {
    for (suffix, color_fn) in [
        ("(Playing)", sgr_green as fn(&str) -> String),
        ("(Paused)", sgr_yellow),
        ("(Buffering)", sgr_yellow),
        ("(Stopped)", sgr_red),
    ] {
        if let Some(prefix) = s.strip_suffix(suffix) {
            let inner = &suffix[1..suffix.len() - 1];
            return format!("{prefix}({})", color_fn(inner));
        }
    }
    s.to_string()
}

/// Colorize ZFS pool health state (`(ONLINE)`, `(DEGRADED)`, `(FAULTED)`, etc.).
fn colorize_zpool_value(s: &str) -> String {
    for (suffix, color_fn) in [
        ("(ONLINE)", sgr_green as fn(&str) -> String),
        ("(DEGRADED)", sgr_yellow),
        ("(FAULTED)", sgr_red),
        ("(OFFLINE)", sgr_red),
        ("(UNAVAIL)", sgr_red),
        ("(REMOVED)", sgr_red),
        ("(SUSPENDED)", sgr_red),
    ] {
        if let Some(prefix) = s.strip_suffix(suffix) {
            let inner = &suffix[1..suffix.len() - 1];
            return format!("{prefix}({})", color_fn(inner));
        }
    }
    s.to_string()
}

/// Colorize parenthesized OS security status tags (`(On)`, `(Enabled)`, `(Enforcing)`,
/// `(Permissive)`, `(Setup Mode)`, `(Off)`, `(Disabled)`, etc.).
fn colorize_security_value(s: &str) -> String {
    let mut out = s.to_string();
    for (token, color_fn) in [
        ("(On)", sgr_green as fn(&str) -> String),
        ("(Enabled)", sgr_green),
        ("(Enforcing)", sgr_green),
        ("(Encrypting)", sgr_yellow),
        ("(Decrypting)", sgr_yellow),
        ("(Permissive)", sgr_yellow),
        ("(Custom)", sgr_yellow),
        ("(Setup Mode)", sgr_yellow),
        ("(Off)", sgr_red),
        ("(Disabled)", sgr_red),
    ] {
        if out.contains(token) {
            let inner = &token[1..token.len() - 1];
            let colored = format!("({})", color_fn(inner));
            out = out.replace(token, &colored);
        }
    }
    out
}

/// Apply semantic SGR coloring to percentages, temperatures, and status tokens within a
/// sanitized field value before the theme wraps it with [`Theme::color_value`].
///
/// Because [`Theme::color_value`] delegates to [`colorize_nested`], every `\x1b[39m` emitted
/// here automatically restores the active theme's outer value color (or active-interface
/// highlight), and [`strip_sgr`] strips all SGR codes cleanly when color is disabled.
fn colorize_field_value(label: &str, value: &str) -> String {
    match label {
        "CPU Usage" | "GPU Usage" => colorize_percentages(value, PctKind::Usage, true),
        "Memory Usage" | "Swap" | "Disk" => colorize_percentages(value, PctKind::Usage, false),
        "Battery" => colorize_battery_value(value),
        "Wi-Fi" | "Wi-Fi Link" | "Gamepad" => {
            colorize_percentages(value, PctKind::HealthOrSignal, false)
        }
        "Bluetooth" => colorize_bluetooth_value(value),
        "Brightness" => colorize_percentages(value, PctKind::Level, true),
        "Audio" => colorize_percentages(value, PctKind::Level, false),
        "Temp" => colorize_sensor_temp(value),
        "Weather" => colorize_weather_temp(value),
        "Power Adapter" => colorize_power_adapter_value(value),
        "Player" => colorize_player_value(value),
        "Zpool" => colorize_zpool_value(value),
        "Security" => colorize_security_value(value),
        "Top" => colorize_percentages(value, PctKind::Usage, true),
        _ => value.to_string(),
    }
}

/// Gap in terminal columns between a left-aligned logo and the info block.
const LEFT_LOGO_GAP: usize = 3;

/// Result of [`plan_layout_with_position`]: whether the logo sits beside the text, the width
/// the info lines beside the logo wrap to, the column the logo itself starts at, and (for
/// [`LogoPosition::Left`]) the column where info lines begin.
///
/// `text_column_width` and `logo_column` are deliberately **separate**. The first bounds how
/// wide a beside-logo info line may grow; the second is where the logo block starts. Folding
/// them into one value is what let the logo drift inward: the text column is clamped to 65
/// columns, so on a wide terminal the logo was drawn at column 65 with the rest of the
/// terminal left empty.
struct LayoutPlan {
    side_by_side: bool,
    text_column_width: usize,
    logo_column: usize,
    info_column: usize,
}

/// Decide side-by-side vs. stacked layout, and column geometry, from the info widths, active
/// logo dimensions, terminal width, and requested [`LogoPosition`].
///
/// Only the info lines that actually sit **beside** the logo — the first `logo_height` rows —
/// constrain the layout. In `--long`/`--full` the widest lines (Wi-Fi, Network, Battery) fall
/// *below* the logo, where nothing overlaps them, so they must neither widen the text column
/// nor force a stacked layout. Basing the decision on every line (the previous behaviour) let
/// a single 150+ char Wi-Fi line push the logo above the text on any normal-width terminal.
///
/// This is logo-type-agnostic: `logo_height`/`logo_width` are supplied by the caller from the
/// active logo, so it works identically for ASCII art, Chafa (both rendered as text lines),
/// and the graphical image protocols (Kitty/iTerm2/Sixel, whose cell footprint comes from
/// [`logo::fit_logo_cells`] — the *same* call the emitters use to size the image, so the
/// reserved area and the drawn area cannot disagree).
///
/// In [`LogoPosition::Right`] side-by-side mode the logo is **flush against the right margin**
/// (`logo_column = term_width - logo_width`), not butted up against the end of the text
/// column. In [`LogoPosition::Left`] side-by-side mode the logo sits at column `0` and all
/// info rows align at `info_column = logo_width + LEFT_LOGO_GAP`. In [`LogoPosition::Top`]
/// the logo always stacks above the info block.
///
/// `info_widths` are the ANSI-stripped visible widths of the info lines, in render order.
fn plan_layout_with_position(
    info_widths: &[usize],
    logo_height: usize,
    logo_width: usize,
    term_width: usize,
    show_logo: bool,
    position: LogoPosition,
) -> LayoutPlan {
    let beside_count = info_widths.len().min(logo_height);
    let max_beside_width = info_widths[..beside_count]
        .iter()
        .copied()
        .max()
        .unwrap_or(0);

    match position {
        LogoPosition::Top => LayoutPlan {
            side_by_side: false,
            text_column_width: std::cmp::max(max_beside_width + 4, 45),
            logo_column: 0,
            info_column: 0,
        },
        LogoPosition::Left => {
            let info_column = logo_width.saturating_add(LEFT_LOGO_GAP);
            let text_column_width = term_width.saturating_sub(info_column);
            let side_by_side = show_logo
                && logo_height > 0
                && logo_width > 0
                && term_width >= 95
                && term_width >= info_column + 45;
            LayoutPlan {
                side_by_side,
                text_column_width,
                logo_column: 0,
                info_column,
            }
        }
        LogoPosition::Right => {
            let text_column_width = if term_width >= 95 {
                (term_width.saturating_sub(logo_width + 4))
                    .min(std::cmp::max(max_beside_width + 4, 45))
                    .clamp(45, 65)
            } else {
                std::cmp::max(max_beside_width + 4, 45)
            };
            let side_by_side =
                show_logo && term_width >= 95 && term_width >= text_column_width + logo_width;
            // Flush right. The `max(text_column_width)` floor is belt-and-braces: the
            // `side_by_side` condition above already guarantees it, and unused when stacked.
            let logo_column = term_width.saturating_sub(logo_width).max(text_column_width);
            LayoutPlan {
                side_by_side,
                text_column_width,
                logo_column,
                info_column: 0,
            }
        }
    }
}

#[cfg(test)]
fn plan_layout(
    info_widths: &[usize],
    logo_height: usize,
    logo_width: usize,
    term_width: usize,
    show_logo: bool,
) -> LayoutPlan {
    plan_layout_with_position(
        info_widths,
        logo_height,
        logo_width,
        term_width,
        show_logo,
        LogoPosition::Right,
    )
}

/// Strip ANSI escape sequences and return the string's width in **terminal columns**.
///
/// Not a character count. A CJK ideograph or a Hangul syllable occupies two columns, a
/// combining mark occupies none, and an emoji followed by the variation selector U+FE0F
/// (`☀️`) is two columns even though its base character alone would be one — none of which a
/// `chars().count()` can express.
///
/// This matters because every layout decision in this module is denominated in columns: the
/// padding that positions the logo, the wrap width for beside-logo lines, and the logo's own
/// measured width. Counting characters undercounted `Media: 宇多田ヒカル - 花束を君に` by 11
/// columns, so the line overran its column and pushed the logo out of alignment on that row.
/// `media`/`player` (v0.8.0) read arbitrary track metadata, so non-Latin text is an ordinary
/// input here, not an exotic one.
///
/// Escape handling is unchanged: `\x1b` opens a sequence that ends at the first ASCII letter,
/// which covers the CSI (`\x1b[…m`), charset (`\x1b(B`) and private (`\x1b[?25l`) forms that
/// `owo_colors` and `chafa` emit.
///
/// The visible characters are measured as one run rather than summed per character, because
/// width is not a per-character property: variation-selector and zero-width-joiner sequences
/// are only correct when the whole grapheme is measured together.
pub fn visible_len(s: &str) -> usize {
    use unicode_width::UnicodeWidthStr;

    let mut visible = String::with_capacity(s.len());
    let mut in_esc = false;
    for c in s.chars() {
        if c == '\x1b' {
            in_esc = true;
        } else if in_esc {
            if c.is_ascii_alphabetic() {
                in_esc = false;
            }
        } else {
            visible.push(c);
        }
    }
    visible.width()
}

/// Wrap a formatted info line (key: value) at logical boundaries to fit within `max_width`.
///
/// Continuation lines are indented to align with the start of the value portion.
/// Prefers splitting on logical delimiters (e.g. `, `, ` - `) over arbitrary space boundaries,
/// keeping atomic pairs (like `RX: ... TX: ...`) on the same line.
pub fn wrap_info_line(line: &str, max_width: usize) -> Vec<String> {
    let vis_len = visible_len(line);
    if vis_len <= max_width || max_width < 20 {
        return vec![line.to_string()];
    }

    let prefix_len = if let Some(idx) = line.find(':') {
        let prefix_sub = &line[..=idx];
        let extra_space = if line[idx + 1..].starts_with(' ') {
            1
        } else {
            0
        };
        visible_len(prefix_sub) + extra_space
    } else {
        4
    };

    let indent = " ".repeat(prefix_len.min(max_width / 2));

    // Try logical splitting by comma (", ") if present
    if line.contains(", ") {
        let parts: Vec<&str> = line.split(", ").collect();
        let mut lines = Vec::new();
        let mut current = String::new();

        for (i, part) in parts.iter().enumerate() {
            let item = if i == 0 {
                part.to_string()
            } else {
                format!(", {}", part)
            };
            let item_vis = visible_len(&item);

            if current.is_empty() || visible_len(&current) + item_vis <= max_width {
                current.push_str(&item);
            } else {
                // Keep the separator we split on. Dropping it changed the *data*, not just
                // its appearance: `American Megatrends International, LLC.` wrapped to
                // `…International` / `LLC.`, which reads as two values rather than one
                // company name. The comma stays on the preceding line, as in prose.
                lines.push(format!("{current},"));
                current = format!("{}{}", indent, part);
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
        if lines.iter().all(|l| visible_len(l) <= max_width + 10) {
            return carry_sgr_across_lines(lines);
        }
    }

    // Whitespace splitting fallback: group RX/TX headers with their values
    let raw_words: Vec<&str> = line.split_whitespace().collect();
    let mut words: Vec<String> = Vec::new();
    let mut idx = 0;
    while idx < raw_words.len() {
        if raw_words[idx] == "RX:"
            && idx + 3 < raw_words.len()
            && raw_words.iter().skip(idx).any(|&w| w == "TX:")
        {
            let rx_tx = format!(
                "{} {} {} {} {} {}",
                raw_words[idx],
                raw_words[idx + 1],
                raw_words[idx + 2],
                raw_words[idx + 3],
                raw_words.get(idx + 4).copied().unwrap_or(""),
                raw_words.get(idx + 5).copied().unwrap_or("")
            );
            words.push(rx_tx.trim().to_string());
            idx += if idx + 5 < raw_words.len() { 6 } else { 4 };
            continue;
        }
        words.push(raw_words[idx].to_string());
        idx += 1;
    }

    let mut lines = Vec::new();
    let mut current = String::new();

    for word in words {
        let word_vis = visible_len(&word);
        if current.is_empty() {
            current.push_str(&word);
        } else if visible_len(&current) + 1 + word_vis <= max_width {
            current.push(' ');
            current.push_str(&word);
        } else {
            lines.push(current);
            current = format!("{}{}", indent, word);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }

    if lines.is_empty() {
        vec![line.to_string()]
    } else {
        // No separator to retain here — this branch breaks on whitespace, and a space at a
        // line break needs no visible marker the way a comma does.
        carry_sgr_across_lines(lines)
    }
}

/// The foreground-colour SGR sequence still in effect at the end of `s`, given the sequence
/// `entry` that was in effect when it started.
///
/// Only foreground colour is tracked, because that is all `Theme`/`owo_colors` emit here.
/// A reset — `\x1b[0m` or `\x1b[39m` — clears it; any other `…m` sequence becomes the new
/// state. Non-`m` sequences (cursor moves, chafa's `\x1b[?25l`) are ignored.
fn active_sgr_after(s: &str, entry: Option<String>) -> Option<String> {
    let mut active = entry;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != 0x1b {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < bytes.len() && !bytes[i].is_ascii_alphabetic() {
            i += 1;
        }
        if i < bytes.len() {
            let seq = &s[start..=i];
            if seq.ends_with('m') {
                active = if seq == "\x1b[0m" || seq == "\x1b[39m" {
                    None
                } else {
                    Some(seq.to_string())
                };
            }
            i += 1;
        }
    }
    active
}

/// Re-open the active colour on every continuation line, and close it at each line end.
///
/// Info lines are colourised **before** they are wrapped, so a value split across lines has
/// its opening SGR on the first line and its closing `\x1b[39m` on the last: every line in
/// between renders in the terminal's default colour. Reported against a wrapped `BIOS:` value,
/// whose second line came out uncoloured while the first was cyan.
///
/// Fixing it at the wrap step rather than by colourising after wrapping is deliberate — the
/// wrap points are chosen from *visible* width, so wrapping has to see the escapes anyway.
///
/// Only zero-width escape sequences are added, so [`visible_len`] of every line is unchanged
/// and the widths the layout already computed still hold.
fn carry_sgr_across_lines(lines: Vec<String>) -> Vec<String> {
    let mut active: Option<String> = None;
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let reopened = match &active {
            Some(sgr) => format!("{sgr}{line}"),
            None => line.clone(),
        };
        let end_state = active_sgr_after(&line, active.clone());
        active = end_state.clone();
        out.push(match end_state {
            // Close the colour at the line end so it cannot bleed into the logo column.
            Some(_) => format!("{reopened}\x1b[39m"),
            None => reopened,
        });
    }
    out
}

/// Split the Wi-Fi detail string into `(hardware, connection)` for two-line display.
///
/// The Linux `iw` path builds `"{adapter model} [{iface}] - {SSID} ({band/rate})"` — hardware
/// and connection joined by `" - "`. Splitting on the first `" - "` puts the adapter on one
/// line ("Wi-Fi") and the live connection on a second ("Wi-Fi Link"), so neither is the
/// 150+ char line that used to wrap and collide with the logo. The fallback detectors
/// (nmcli/iwgetid/macOS/Windows) return only the connection with no `" - "`, so those render
/// as a single line (`connection` is `None`).
fn split_wifi_line(wifi: &str) -> (&str, Option<&str>) {
    match wifi.split_once(" - ") {
        Some((hardware, connection)) => (hardware, Some(connection)),
        None => (wifi, None),
    }
}

/// Compose one row of the side-by-side layout: the info line, padded out to `logo_column`,
/// followed by the logo line.
///
/// Padding goes to the **logo column** (the right margin), not merely to the end of the text
/// column. Rows with no logo content get none at all — otherwise every line below the logo
/// would carry ~90 trailing spaces.
///
/// Extracted from `display()`'s render loop deliberately. This arithmetic used to be inline
/// there, alongside a local `visible_len` closure that shadowed the module function for the
/// whole of `display()`; the shadow was a byte-for-byte copy of an older, character-counting
/// implementation, so the layout silently measured characters while the module function —
/// and its unit tests — measured columns. A free function cannot be shadowed by a local
/// binding in another function's body, so the two can no longer diverge, and this is now
/// directly testable without a pseudo-terminal.
fn compose_side_by_side_row(info_line: &str, logo_line: &str, logo_column: usize) -> String {
    let vis_len = visible_len(info_line);
    if logo_line.is_empty() || vis_len >= logo_column {
        return format!("{info_line}{logo_line}");
    }
    format!(
        "{info_line}{}{logo_line}",
        " ".repeat(logo_column - vis_len)
    )
}

/// Compose one row of [`LogoPosition::Left`] side-by-side output: the logo line at column 0,
/// padded out to `info_column`, followed by the info line.
///
/// Below the logo (`logo_line.is_empty()`), this still pads by `info_column` so long-mode info
/// rows stay vertically aligned beneath the beside-logo block; trailing empty `info_line` rows
/// omit right padding.
fn compose_left_side_by_side_row(logo_line: &str, info_line: &str, info_column: usize) -> String {
    if info_line.is_empty() {
        return logo_line.to_string();
    }
    let vis_len = visible_len(logo_line);
    let pad = info_column.saturating_sub(vis_len);
    format!("{logo_line}{}{info_line}", " ".repeat(pad))
}

/// Escape prelude for [`render_graphical_side_by_side`]: reserve `logo_rows` rows with
/// newlines, move back up to the image-top row, shift right to `logo_column`, and save the
/// cursor (`\x1b7`).
///
/// The reservation is the scroll-safety mechanism: printing the newlines *first* forces any
/// scrolling to happen before the cursor is saved, so nothing between the save and the
/// restore can scroll. Without it, drawing the image with the cursor near the bottom margin
/// scrolled the screen mid-draw, and `\x1b8` — which restores a *viewport-relative*
/// position — landed on the row below the image instead of beside its top (text rendered
/// under the logo; reproduced on Rio and kitty alike whenever the prompt sat near the
/// bottom of a used terminal).
///
/// `logo_rows == 0` emits no reservation and no cursor-up (`CSI 0 A` would still move one
/// row on real terminals).
fn graphical_side_by_side_prelude(logo_column: usize, logo_rows: usize) -> String {
    let mut prelude = String::new();
    if logo_rows > 0 {
        prelude.push_str(&"\n".repeat(logo_rows));
        prelude.push_str(&format!("\x1b[{}A", logo_rows));
    }
    prelude.push_str(&format!("\x1b[{}C\x1b7", logo_column));
    prelude
}

/// Escape prelude for [`LogoPosition::Left`] graphical logos: reserve `logo_rows` rows up
/// front, return to the top row at column 0, and save the cursor (`\r\x1b7`).
fn graphical_left_side_by_side_prelude(logo_rows: usize) -> String {
    let mut prelude = String::new();
    if logo_rows > 0 {
        prelude.push_str(&"\n".repeat(logo_rows));
        prelude.push_str(&format!("\x1b[{}A", logo_rows));
    }
    prelude.push_str("\r\x1b7");
    prelude
}

/// Format an info line for [`LogoPosition::Left`] graphical mode using cursor-forward (`CUF`)
/// rather than leading spaces so image pixels at columns `0..logo_width` are never erased.
fn format_graphical_left_row(info_line: &str, info_column: usize) -> String {
    if info_line.is_empty() || info_column == 0 {
        return info_line.to_string();
    }
    format!("\x1b[{info_column}C{info_line}")
}

/// Shared scroll-safe driver for right- and left-aligned graphical side-by-side rendering.
fn render_graphical_side_by_side_with<W: std::io::Write>(
    out: &mut W,
    prelude: String,
    info_lines: &[String],
    logo_rows: usize,
    info_column: Option<usize>,
    draw: impl FnOnce(&mut W),
) {
    let _ = write!(out, "{prelude}");
    draw(out); // emits the image escape (and may move the cursor / print a newline)
    let _ = write!(out, "\x1b8\r");
    for line in info_lines {
        match info_column {
            Some(col) => {
                let _ = writeln!(out, "{}", format_graphical_left_row(line, col));
            }
            None => {
                let _ = writeln!(out, "{line}");
            }
        }
    }
    // If the image is taller than the text block, advance past its bottom edge so a following
    // shell prompt doesn't overlap it.
    for _ in info_lines.len()..logo_rows {
        let _ = writeln!(out);
    }
}

/// Render an image-protocol logo (Kitty/iTerm2/Sixel) beside the info text on the right,
/// scroll-safely.
///
/// The logo's rows are **reserved first** (newlines, then cursor-up — see
/// [`graphical_side_by_side_prelude`]) so any scrolling happens up front; the image is then
/// drawn at the top of the logo column bracketed by save/restore (`\x1b7`/`\x1b8`), which is
/// only valid because no scroll can occur between the two. The info lines are then printed
/// top-to-bottom at column 0, so the terminal scrolls naturally and carries the cell-anchored
/// image with it.
///
/// This replaces two broken predecessors: "print all text, then `\x1b[{n}A` back up and draw"
/// (clamped at the viewport top for tall `--long`/`--full` output, drawing the image
/// mid-text) and the v0.6.8 unreserved save/draw/restore (correct on a fresh screen, but with
/// the prompt near the bottom the draw scrolled the screen and the restore landed *below* the
/// image). Residual risk: the draw can still scroll only if the image's real row count
/// exceeds `logo_rows` — the same cell-height estimate the layout already trusts.
fn render_graphical_side_by_side<W: std::io::Write>(
    out: &mut W,
    position: LogoPosition,
    logo_column: usize,
    info_column: usize,
    info_lines: &[String],
    logo_rows: usize,
    draw: impl FnOnce(&mut W),
) {
    let (prelude, left_col) = if position == LogoPosition::Left {
        (
            graphical_left_side_by_side_prelude(logo_rows),
            Some(info_column),
        )
    } else {
        (graphical_side_by_side_prelude(logo_column, logo_rows), None)
    };
    render_graphical_side_by_side_with(out, prelude, info_lines, logo_rows, left_col, draw);
}

/// Renders the collected system information to the terminal.
///
/// This function handles theme selection, logo rendering (including fallbacks
/// between graphics, Chafa, and ASCII), and field filtering based on
/// CLI flags and configuration.
/// Splits interfaces into (active, everything else), preserving order within each group.
///
/// **The active interface is identified by an exact NAME match**, which is the whole point
/// of this function existing. It replaces `line.contains(active)` over the rendered line,
/// which matched any interface whose *presentation* happened to contain the active name:
/// on Windows `Wi-Fi` matched the `Wi-Fi-Native WiFi Filter Driver-0000` pseudo-interface,
/// so both were printed as the active interface; on Linux `eth0` matches an `eth0.100`
/// VLAN or a `veth0…` pair. Substring-matching a formatted string cannot answer a question
/// about identity, and it also read the addresses and byte counts, not just the name.
pub(crate) fn partition_net_lines<'a>(
    nets: &'a [NetworkInterface],
    active: Option<&str>,
) -> (Vec<&'a NetworkInterface>, Vec<&'a NetworkInterface>) {
    nets.iter().partition(|n| active == Some(n.name.as_str()))
}

/// Chooses the single interface standard mode shows: the active one, else the first that
/// is up.
///
/// The fallback is the part that was broken. It used to test `line.contains("[Up]")`, but
/// the status is colourised before the line is built, so the bytes are
/// `[` + `ESC[32m` + `Up` + `ESC[39m` + `]` and the literal `[Up]` **never appears** —
/// the branch could not fire, and standard mode printed no `Net` line at all whenever the
/// active interface could not be resolved. Keyed on the interface's own `is_up` now.
pub(crate) fn choose_net_line<'a>(
    nets: &'a [NetworkInterface],
    active: Option<&str>,
) -> Option<&'a NetworkInterface> {
    nets.iter()
        .find(|n| active == Some(n.name.as_str()))
        .or_else(|| nets.iter().find(|n| n.is_up))
}

/// Resolve the active [`Theme`] from CLI flags and configuration.
///
/// When `--theme <name>` is passed on the CLI with a name other than `"custom"`
/// (case-insensitive), `[custom_theme]` overrides from config are skipped so the
/// explicit CLI theme is not silently clobbered (e.g. when `config.toml` includes a
/// full theme fragment). Omitting `--theme` or passing `--theme custom` still applies
/// `[custom_theme]`.
fn resolve_theme(cli_theme: Option<&str>, config: &Config) -> Theme {
    let theme_name = cli_theme.or(config.theme.as_deref());
    let base = match theme_name {
        Some(name) => Theme::from_name(name),
        None => Theme::detect_system_theme(),
    };
    let cli_selected_non_custom = cli_theme
        .map(|name| !name.eq_ignore_ascii_case("custom"))
        .unwrap_or(false);
    if cli_selected_non_custom {
        base
    } else if let Some(custom) = &config.custom_theme {
        Theme::with_custom_overrides(base, custom)
    } else {
        base
    }
}

/// Canonical display order for mode-based output (`Host` first, `Weather` last).
///
/// Kept separate from `src/fields.rs::FIELDS` because `FIELDS` is grouped for the generated
/// config comment, whereas terminal output leads with `Host` and groups system identity before
/// hardware, storage, network, and environment. Custom `fields` lists override this order.
pub(crate) const CANONICAL_DISPLAY_ORDER: &[&str] = &[
    "host",
    "os",
    "kernel",
    "domain",
    "domain-search",
    "chassis",
    "virtualization",
    "init",
    "locale",
    "arch",
    "users",
    "packages",
    "user",
    "uptime",
    "datetime",
    "cpu",
    "cpu-freq",
    "cpu-cache",
    "cpu-usage",
    "motherboard",
    "bios",
    "bootmgr",
    "tpm",
    "security",
    "gpu",
    "gpu-usage",
    "npu",
    "display",
    "vulkan",
    "opengl",
    "opencl",
    "codec",
    "brightness",
    "audio",
    "camera",
    "gamepad",
    "keyboard",
    "mouse",
    "battery",
    "power-adapter",
    "power-profile",
    "memory",
    "phys-mem",
    "swap",
    "procs",
    "load",
    "top",
    "disk",
    "phys-disk",
    "disk-io",
    "btrfs",
    "zpool",
    "temp",
    "net",
    "net-io",
    "public-ip",
    "dns",
    "wifi",
    "bluetooth",
    "shell",
    "editor",
    "terminal",
    "terminal-size",
    "desktop",
    "wm",
    "wm-theme",
    "wallpaper",
    "login-manager",
    "player",
    "media",
    "theme",
    "icons",
    "cursor",
    "font",
    "terminal-font",
    "terminal-theme",
    "weather",
    "colors",
];

/// Render 8 terminal color swatches (`███` each, 24 visible columns) for `codes`.
fn format_color_palette_row(codes: std::ops::RangeInclusive<u8>) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for code in codes {
        let _ = write!(out, "\x1b[{code}m███");
    }
    out.push_str("\x1b[39m");
    out
}

/// Emit the two 8-color swatch rows (standard SGR `30..=37`, bright SGR `90..=97`) for `"colors"`.
fn emit_colors_lines(info_lines: &mut Vec<String>, theme: &Theme) {
    info_lines.push(format!(
        "{}{} {}",
        theme.color_label("Colors"),
        theme.color_separator(":"),
        format_color_palette_row(30..=37)
    ));
    info_lines.push(format!(
        "{}{}",
        " ".repeat(8),
        format_color_palette_row(90..=97)
    ));
}

pub(crate) fn for_each_selected_key(
    selection: &fields::FieldSelection,
    mut visit: impl FnMut(&str),
) {
    if selection.custom_order {
        for key in &selection.fields {
            visit(key);
        }
    } else {
        let active: std::collections::HashSet<&str> =
            selection.fields.iter().map(String::as_str).collect();
        for &key in CANONICAL_DISPLAY_ORDER {
            if active.contains(key) {
                visit(key);
            }
        }
    }
}

pub(crate) fn is_duplicate_wm(info: &SystemInfo, wm: &str) -> bool {
    info.desktop
        .as_deref()
        .is_some_and(|de| de.eq_ignore_ascii_case(wm))
}

/// Emit formatted `(label, value)` line(s) for a single canonical field key.
pub(crate) fn emit_field_lines(
    key: &str,
    info: &SystemInfo,
    mode: Mode,
    emit: &mut impl FnMut(&str, &str),
) {
    match key {
        "host" => {
            if let Some(host) = &info.hostname {
                emit("Host", host);
            }
        }
        "os" => emit("OS", &info.os),
        "kernel" => {
            if let Some(kernel) = &info.kernel {
                emit("Kernel", kernel);
            }
        }
        "domain" => {
            if let Some(domain) = &info.domain {
                emit("Domain", domain);
            }
        }
        "domain-search" => {
            for entry in &info.domain_search {
                emit("Domain Search", entry);
            }
        }
        "chassis" => {
            if let Some(chassis) = &info.chassis {
                emit("Chassis", chassis);
            }
        }
        "virtualization" => {
            if let Some(virt) = &info.virtualization {
                emit("Virtualization", virt);
            }
        }
        "init" => {
            if let Some(init) = &info.init_system {
                emit("Init", init);
            }
        }
        "locale" => {
            if let Some(locale) = &info.locale {
                emit("Locale", locale);
            }
        }
        "arch" => emit("Arch", &info.arch),
        // Suppress "Users: 0" — a 0 means the count couldn't be determined (e.g. the Unix
        // uid>=1000 heuristic on a platform that keys users differently), not that nobody is
        // logged in. Mirrors the `packages` guard below.
        "users" => {
            if info.users > 0 {
                emit("Users", &info.users.to_string());
            }
        }
        "packages" => {
            if let Some(pkgs) = &info.packages {
                if !pkgs.is_empty() {
                    emit("Packages", pkgs);
                }
            }
        }
        "user" => {
            if let Some(user) = &info.current_user {
                emit("User", user);
            }
        }
        // Uptime belongs with system identity, not hardware
        "uptime" => {
            let uptime_str = format_uptime(&info.uptime);
            let boot_display = format!("{} since {}", uptime_str, info.boot_time);
            emit("Uptime", &boot_display);
        }
        "datetime" => {
            if let Some(dt) = &info.datetime {
                emit("DateTime", dt);
            }
        }
        "cpu" => emit("CPU", &format!("{} ({})", info.cpu, info.cpu_core_info)),
        "cpu-freq" => {
            if let Some(freq) = &info.cpu_freq {
                emit("CPU Freq", freq);
            }
        }
        "cpu-cache" => {
            if let Some(cache) = &info.cpu_cache {
                emit("CPU Cache", cache);
            }
        }
        "cpu-usage" => {
            if let Some(usage) = &info.cpu_usage {
                emit("CPU Usage", usage);
            }
        }
        "motherboard" => {
            if let Some(motherboard) = &info.motherboard {
                emit("Motherboard", motherboard);
            }
        }
        "bios" => {
            if let Some(bios) = &info.bios {
                emit("BIOS", bios);
            }
        }
        "bootmgr" => {
            if let Some(bootmgr) = &info.bootmgr {
                emit("Bootmgr", bootmgr);
            }
        }
        "tpm" => {
            if let Some(tpm) = &info.tpm {
                emit("TPM", tpm);
            }
        }
        "security" => {
            if let Some(security) = &info.security {
                emit("Security", security);
            }
        }
        "gpu" => {
            for gpu in &info.gpu {
                emit("GPU", gpu);
            }
        }
        "gpu-usage" => {
            for usage in &info.gpu_usage {
                emit("GPU Usage", usage);
            }
        }
        "npu" => {
            for npu in &info.npu {
                emit("NPU", npu);
            }
        }
        "display" => {
            for display in &info.displays {
                emit("Display", display);
            }
        }
        "vulkan" => {
            if let Some(vulkan) = &info.vulkan {
                emit("Vulkan", vulkan);
            }
        }
        "opengl" => {
            if let Some(opengl) = &info.opengl {
                emit("OpenGL", opengl);
            }
        }
        "opencl" => {
            if let Some(opencl) = &info.opencl {
                emit("OpenCL", opencl);
            }
        }
        "codec" => {
            if let Some(codec) = &info.codec {
                emit("Codec", codec);
            }
        }
        "brightness" => {
            if let Some(brightness) = &info.brightness {
                emit("Brightness", brightness);
            }
        }
        "audio" => {
            if let Some(audio) = &info.audio {
                emit("Audio", audio);
            }
        }
        "camera" => {
            for cam in &info.camera {
                emit("Camera", cam);
            }
        }
        "gamepad" => {
            for gp in &info.gamepad {
                emit("Gamepad", gp);
            }
        }
        "keyboard" => {
            for kb in &info.keyboard {
                emit("Keyboard", kb);
            }
        }
        "mouse" => {
            for m in &info.mouse {
                emit("Mouse", m);
            }
        }
        "wifi" => {
            if let Some(wifi) = &info.wifi {
                // Split the (often 150+ char) Wi-Fi string into a hardware line and a connection
                // line so neither wraps and collides with the logo. See `split_wifi_line`.
                let (hardware, connection) = split_wifi_line(wifi);
                emit("Wi-Fi", hardware);
                if let Some(conn) = connection {
                    emit("Wi-Fi Link", conn);
                }
            }
        }
        "bluetooth" => {
            if let Some(bt) = &info.bluetooth {
                emit("Bluetooth", bt);
            }
        }
        "battery" => {
            if let Some(bat) = &info.battery {
                emit("Battery", bat);
            }
        }
        "power-adapter" => {
            if let Some(power) = &info.power_adapter {
                emit("Power Adapter", power);
            }
        }
        "power-profile" => {
            if let Some(profile) = &info.power_profile {
                emit("Power Profile", profile);
            }
        }
        "memory" => emit("Memory Usage", &info.memory),
        "phys-mem" => {
            if let Some(phys_mem) = &info.physical_memory {
                emit("Phys Mem", phys_mem);
            }
        }
        "swap" => emit("Swap", &info.swap),
        "procs" => emit("Procs", &info.processes.to_string()),
        "load" => {
            if let Some(load) = &info.load_avg {
                emit("Load", load);
            }
        }
        "top" => {
            for entry in &info.top {
                emit("Top", entry);
            }
        }
        "disk" => {
            for disk in &info.disks {
                emit("Disk", disk);
            }
        }
        "phys-disk" => {
            for disk in &info.physical_disks {
                emit("Phys Disk", disk);
            }
        }
        "disk-io" => {
            for io in &info.disk_io {
                emit("Disk IO", io);
            }
        }
        "btrfs" => {
            for vol in &info.btrfs {
                emit("Btrfs", vol);
            }
        }
        "zpool" => {
            for pool in &info.zpool {
                emit("Zpool", pool);
            }
        }
        "temp" => {
            if mode == Mode::Full {
                for temp in &info.temps {
                    emit("Temp", temp);
                }
            } else {
                for temp in consolidate_temps(&info.temps) {
                    emit("Temp", &temp);
                }
            }
        }
        "net" => {
            let active = info.active_interface.as_deref();
            if mode >= Mode::Long {
                let (active_nets, others) = partition_net_lines(&info.networks, active);
                for net in active_nets {
                    // Re-assert bright blue after the nested green "Up" /
                    // red "Down" reset so the whole active line stays blue
                    // (brackets and RX/TX included), not just up to "[".
                    emit("Net", &colorize_nested(&net.line, ACTIVE_IFACE_PREFIX));
                }
                for net in others {
                    emit("Net", &net.line);
                }
            } else if let Some(net) = choose_net_line(&info.networks, active) {
                emit("Net", &net.line);
            }
        }
        "net-io" => {
            for io in &info.net_io {
                emit("Net IO", io);
            }
        }
        "public-ip" => {
            if let Some(ip) = &info.public_ip {
                emit("Public IP", ip);
            }
        }
        "dns" => {
            if !info.dns.is_empty() {
                emit("DNS Server", &info.dns.join(", "));
            }
        }
        "shell" => {
            if let Some(shell) = &info.shell {
                emit("Shell", shell);
            }
        }
        "editor" => {
            if let Some(editor) = &info.editor {
                emit("Editor", editor);
            }
        }
        "terminal" => {
            if let Some(term) = &info.terminal {
                emit("Terminal", term);
            }
        }
        "terminal-size" => {
            if let Some(ts) = &info.terminal_size {
                emit("Terminal Size", ts);
            }
        }
        "desktop" => {
            if let Some(de) = &info.desktop {
                emit("Desktop", de);
            }
        }
        "wm" => {
            if let Some(wm) = &info.wm {
                if !is_duplicate_wm(info, wm) {
                    emit("WM", wm);
                }
            }
        }
        "wm-theme" => {
            if let Some(wm_theme) = &info.wm_theme {
                emit("WM Theme", wm_theme);
            }
        }
        "wallpaper" => {
            if let Some(wallpaper) = &info.wallpaper {
                emit("Wallpaper", wallpaper);
            }
        }
        "login-manager" => {
            if let Some(lm) = &info.login_manager {
                emit("Login Manager", lm);
            }
        }
        "player" => {
            if let Some(player) = &info.player {
                emit("Player", player);
            }
        }
        "media" => {
            if let Some(media) = &info.media {
                emit("Media", media);
            }
        }
        "theme" => {
            if let Some(ui_theme) = &info.ui_theme {
                emit("Theme", ui_theme);
            }
        }
        "icons" => {
            if let Some(icons) = &info.icons {
                emit("Icons", icons);
            }
        }
        "cursor" => {
            if let Some(cursor) = &info.cursor {
                emit("Cursor", cursor);
            }
        }
        "font" => {
            if let Some(font) = &info.font {
                emit("Font", font);
            }
        }
        "terminal-font" => {
            if let Some(term_font) = &info.terminal_font {
                emit("Terminal Font", term_font);
            }
        }
        "terminal-theme" => {
            if let Some(term_theme) = &info.terminal_theme {
                emit("Terminal Theme", term_theme);
            }
        }
        "weather" => {
            if let Some(weather) = &info.weather {
                emit("Weather", weather);
            }
        }
        _ => {}
    }
}

/// Complete rendered terminal frame produced by [`render_frame`].
#[derive(Debug, Clone)]
pub struct RenderedFrame {
    /// Complete byte sequence ready to write to stdout.
    pub bytes: Vec<u8>,
    /// Whether the frame embeds a graphical-protocol logo (Kitty, iTerm2, or Sixel).
    pub is_graphical: bool,
    /// Whether the frame embeds a Kitty graphics protocol logo specifically.
    pub is_kitty: bool,
}

fn format_section_header(section: &str, theme: &Theme) -> String {
    format!(
        "{} {} {}",
        theme.color_separator("──"),
        theme.color_accent(section),
        theme.color_separator("──")
    )
}

/// Optional overrides and `--watch` overlays for [`render_frame_with_options`].
#[derive(Default)]
pub struct RenderOptions<'a> {
    /// Override active verbosity mode (used by `--watch` interactive `m` cycling).
    pub mode_override: Option<Mode>,
    /// Override active field selection (used by `--watch` interactive `m` cycling).
    pub selection_override: Option<&'a fields::FieldSelection>,
    /// Optional rolling sparkline history appended beside `--bars` fields in `--watch`.
    pub sparklines: Option<&'a crate::watch::WatchHistory>,
    /// Optional single-line footer rendered below the output block (e.g. `--watch` status bar).
    pub footer: Option<&'a str>,
    /// Highlights the `PAUSED` token in `footer` when `true`.
    pub footer_paused: bool,
}

/// Renders the collected system information into a complete byte buffer without writing to stdout.
pub fn render_frame(
    info: &SystemInfo,
    cli: &Cli,
    config: &Config,
) -> anyhow::Result<RenderedFrame> {
    render_frame_with_options(info, cli, config, &RenderOptions::default())
}

/// Renders the collected system information with optional `--watch` mode/selection overrides,
/// sparkline overlays, and status footer.
pub fn render_frame_with_options(
    info: &SystemInfo,
    cli: &Cli,
    config: &Config,
    opts: &RenderOptions<'_>,
) -> anyhow::Result<RenderedFrame> {
    use std::io::Write;

    let _config = config;

    // Determine terminal width.
    let term_size = terminal_size::terminal_size();
    let term_width = if let Some((terminal_size::Width(w), _)) = term_size {
        w as usize
    } else {
        80
    };
    // Use isatty() directly — terminal_size() can return Some() when a pager
    // (e.g. bat) allocates a PTY, giving a false positive.
    let stdout_is_tty = std::io::IsTerminal::is_terminal(&std::io::stdout());
    let color_choice = cli.color.or(_config.color);
    let use_color = should_use_color(
        color_choice,
        std::env::var_os("NO_COLOR").as_deref(),
        std::env::var_os("TERM").as_deref(),
        stdout_is_tty,
    );

    // Skip reading GTK/KDE theme files from disk when ANSI color is disabled.
    let theme = if !use_color {
        Theme::neutral()
    } else {
        resolve_theme(cli.theme.as_deref(), _config)
    };

    let explicit_ascii_logo_path = cli
        .logo_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .is_some_and(|p| logo::is_ascii_logo_path(std::path::Path::new(p)));

    let show_logo = should_show_logo(
        _config.show_logo,
        cli.no_logo,
        cli.ascii_logo,
        explicit_ascii_logo_path,
        stdout_is_tty,
    );

    // Determine active mode and fields using the shared helpers (`src/fields.rs`)
    // so collection (`main.rs`) and display stay in sync.
    let mode = opts
        .mode_override
        .unwrap_or_else(|| fields::resolve_mode(cli, _config));
    let resolved_selection;
    let selection = match opts.selection_override {
        Some(sel) => sel,
        None => {
            resolved_selection = fields::resolve_field_selection(cli, _config);
            &resolved_selection
        }
    };
    let show_bars = _config.show_bars.unwrap_or(false);
    let show_sections = _config.sections.unwrap_or(false);

    // Helper for right-aligned labels
    let label_width = 10;
    let mut info_lines = Vec::new();
    let format_line = |key: &str, line_idx: usize, label: &str, value: &str| -> String {
        let safe_value = sanitize_terminal_text(value);
        let colored_value = colorize_field_value(label, &safe_value);
        let with_bar = if show_bars {
            append_progress_bar(label, &safe_value, colored_value)
        } else {
            colored_value
        };
        let rendered_value = if show_bars {
            if let Some(history) = opts.sparklines {
                append_sparkline(key, line_idx, label, &safe_value, with_bar, history)
            } else {
                with_bar
            }
        } else {
            with_bar
        };
        format!(
            "{:>width$}{} {}",
            theme.color_label(label),
            theme.color_separator(":"),
            theme.color_value(&rendered_value),
            width = label_width
        )
    };

    let mut last_section: Option<&'static str> = None;
    for_each_selected_key(selection, |key| {
        let mut key_lines = Vec::new();
        if key == "colors" {
            emit_colors_lines(&mut key_lines, &theme);
        } else {
            let mut line_idx = 0usize;
            emit_field_lines(key, info, mode, &mut |label, value| {
                key_lines.push(format_line(key, line_idx, label, value));
                line_idx += 1;
            });
        }
        if key_lines.is_empty() {
            return;
        }
        if show_sections {
            let section = fields::field_section(key);
            if last_section != Some(section) {
                info_lines.push(format_section_header(section, &theme));
                last_section = Some(section);
            }
        }
        info_lines.extend(key_lines);
    });

    // Setup logo representation. The three image variants are constructed only with the
    // `graphics` feature; the code that lays them out is shared, so it stays compiled and the
    // variants are allowed to be unused in a `--no-default-features` build.
    #[cfg_attr(not(feature = "graphics"), allow(dead_code))]
    enum ActiveLogo {
        Lines(Vec<String>),
        Kitty(Vec<u8>, usize, usize), // bytes, cols, rows
        Iterm2(Vec<u8>, usize, usize),
        Sixel(Vec<u8>, usize, usize),
        None,
    }

    let mut active_logo = ActiveLogo::None;

    if show_logo {
        let distro_candidates: Vec<String> = if let Some(forced) = _config
            .logo
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            vec![forced.to_string()]
        } else {
            logo::detect_distro_candidates()
        };
        let custom_logo_path = _config
            .logo_path
            .as_deref()
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(logo::expand_tilde);
        let want_ascii = wants_ascii_logo(cli.ascii_logo, _config.ascii_only);

        if let Some(path) = custom_logo_path
            .as_deref()
            .filter(|p| logo::is_ascii_logo_path(p))
        {
            active_logo = ActiveLogo::Lines(logo::load_custom_ascii_logo(path)?);
        } else if want_ascii {
            if let logo::ResolvedLogo::Ascii(lines) =
                logo::resolve_distro_logo(&distro_candidates, true, false)
            {
                active_logo = ActiveLogo::Lines(lines);
            }
        } else {
            let want_chafa = _config.chafa.unwrap_or(false) || cli.chafa_logo;

            #[cfg(feature = "graphics")]
            let (can_kitty, can_iterm2, can_sixel) = if want_chafa {
                (false, false, false)
            } else {
                let kitty = logo::supports_kitty();
                let iterm2 = !kitty && logo::supports_iterm2();
                let sixel = !kitty && !iterm2 && logo::supports_sixel();
                (kitty, iterm2, sixel)
            };
            #[cfg(feature = "graphics")]
            let has_native_image = can_kitty || can_iterm2 || can_sixel;
            #[cfg(not(feature = "graphics"))]
            let has_native_image = false;

            let can_chafa = if want_chafa || !has_native_image {
                use_color && logo::chafa_available()
            } else {
                false
            };
            let can_render_image = has_native_image || can_chafa;

            let resolved = if let Some(path) = custom_logo_path.as_deref() {
                logo::ResolvedLogo::Image(logo::load_custom_image_logo(path)?)
            } else if can_render_image {
                let user_logo_bytes = dirs::config_dir()
                    .map(|dir| dir.join("retch").join("logo.png"))
                    .filter(|p| p.is_file())
                    .and_then(|p| {
                        logo::read_bounded_bytes(&p, logo::MAX_USER_IMAGE_LOGO_BYTES, "user logo")
                            .ok()
                    });
                match user_logo_bytes {
                    Some(bytes) => logo::ResolvedLogo::Image(bytes),
                    None => logo::resolve_distro_logo(&distro_candidates, false, true),
                }
            } else {
                logo::resolve_distro_logo(&distro_candidates, false, false)
            };

            match resolved {
                logo::ResolvedLogo::Ascii(lines) => {
                    active_logo = ActiveLogo::Lines(lines);
                }
                logo::ResolvedLogo::Image(bytes) => {
                    if can_render_image && !bytes.is_empty() {
                        #[cfg(feature = "graphics")]
                        if !want_chafa && can_kitty {
                            let (cols, rows) = graphical_logo_cells(&bytes);
                            active_logo = ActiveLogo::Kitty(bytes, cols, rows);
                        } else if !want_chafa && can_iterm2 {
                            let (cols, rows) = graphical_logo_cells(&bytes);
                            active_logo = ActiveLogo::Iterm2(bytes, cols, rows);
                        } else if !want_chafa && can_sixel {
                            let (cols, rows) = graphical_logo_cells(&bytes);
                            active_logo = ActiveLogo::Sixel(bytes, cols, rows);
                        } else if can_chafa {
                            if let Some(lines) = logo::get_chafa_logo_lines_from_bytes(&bytes) {
                                active_logo = ActiveLogo::Lines(lines);
                            }
                        }

                        #[cfg(not(feature = "graphics"))]
                        if can_chafa {
                            if let Some(lines) = logo::get_chafa_logo_lines_from_bytes(&bytes) {
                                active_logo = ActiveLogo::Lines(lines);
                            }
                        }
                    }

                    if matches!(active_logo, ActiveLogo::None) {
                        if let logo::ResolvedLogo::Ascii(lines) =
                            logo::resolve_distro_logo(&distro_candidates, true, false)
                        {
                            active_logo = ActiveLogo::Lines(lines);
                        }
                    }
                }
            }
        }
    }

    // Colour off: strip here, after every line is formatted and before anything is measured,
    // so the layout below sees exactly the widths it would have seen with colour on.
    if !use_color {
        info_lines = info_lines.iter().map(|line| strip_sgr(line)).collect();
        if let ActiveLogo::Lines(logo_lines) = &mut active_logo {
            *logo_lines = logo_lines.iter().map(|line| strip_sgr(line)).collect();
        }
    }

    // NOTE: `display()` previously defined a local `visible_len` closure here that was a
    // byte-for-byte copy of the module-level [`visible_len`] and shadowed it for this entire
    // function — which is where every layout decision is made. It has been removed so there
    // is one implementation. Do not reintroduce a local helper by this name: the shadow was
    // invisible at every call site (the calls below read identically either way), and it
    // silently reverted this module's width handling for the layout while the module
    // function's own unit tests kept passing.
    let info_widths: Vec<usize> = info_lines.iter().map(|line| visible_len(line)).collect();

    // Height (row count) and width of the active logo, whatever its kind. ASCII and Chafa are
    // both `Lines`; the graphical protocols carry their pixel-derived row count and use the
    // fixed image column width.
    let (logo_height, max_logo_width) = match &active_logo {
        ActiveLogo::Lines(logo_lines) => (
            logo_lines.len(),
            logo_lines
                .iter()
                .map(|line| visible_len(line))
                .max()
                .unwrap_or(0),
        ),
        ActiveLogo::Kitty(_, cols, rows)
        | ActiveLogo::Iterm2(_, cols, rows)
        | ActiveLogo::Sixel(_, cols, rows) => (*rows, *cols),
        ActiveLogo::None => (0, 0),
    };

    let logo_position = _config.logo_position.unwrap_or_default();

    // Only the lines beside the logo constrain placement — a long Wi-Fi/Network line below it
    // must not force a stacked layout. See `plan_layout_with_position`.
    let LayoutPlan {
        side_by_side,
        text_column_width,
        logo_column,
        info_column,
    } = plan_layout_with_position(
        &info_widths,
        logo_height,
        max_logo_width,
        term_width,
        show_logo,
        logo_position,
    );

    let is_graphical = matches!(
        active_logo,
        ActiveLogo::Kitty(..) | ActiveLogo::Iterm2(..) | ActiveLogo::Sixel(..)
    );
    let is_kitty = matches!(active_logo, ActiveLogo::Kitty(..));

    let mut out = Vec::with_capacity(4096);
    writeln!(out)?; // leading newline

    let formatted_info_lines: Vec<String> = if side_by_side && text_column_width > 15 {
        let mut result = Vec::new();
        for (i, line) in info_lines.iter().enumerate() {
            let max_w = if logo_position == LogoPosition::Left {
                term_width.saturating_sub(info_column + 2)
            } else if i < logo_height {
                // Beside-logo rows may use every column up to the logo, not just the text
                // column. Those were the same number until the logo was anchored to the right
                // margin; afterwards, wrapping at the text column left a wrapped line with the
                // whole gap to the logo unused — a 283-column terminal wrapped `BIOS:` at 55
                // columns with ~177 free to its right. Below-logo rows already use the full
                // terminal width, so this makes the two consistent.
                logo_column.saturating_sub(2)
            } else {
                term_width.saturating_sub(2)
            };
            result.extend(wrap_info_line(line, max_w));
        }
        result
    } else {
        info_lines.clone()
    };

    if side_by_side {
        match active_logo {
            ActiveLogo::Lines(logo_lines) => {
                let max_lines = std::cmp::max(formatted_info_lines.len(), logo_lines.len());
                for i in 0..max_lines {
                    let info_line = formatted_info_lines.get(i).cloned().unwrap_or_default();
                    let logo_line = logo_lines.get(i).cloned().unwrap_or_default();
                    let row = if logo_position == LogoPosition::Left {
                        compose_left_side_by_side_row(&logo_line, &info_line, info_column)
                    } else {
                        compose_side_by_side_row(&info_line, &logo_line, logo_column)
                    };
                    writeln!(out, "{row}")?;
                }
            }
            ActiveLogo::Kitty(bytes, _, logo_rows) => {
                render_graphical_side_by_side(
                    &mut out,
                    logo_position,
                    logo_column,
                    info_column,
                    &formatted_info_lines,
                    logo_rows,
                    |buf| logo::write_graphical_logo_at_cursor(buf, &bytes),
                );
            }
            ActiveLogo::Iterm2(bytes, _, logo_rows) => {
                render_graphical_side_by_side(
                    &mut out,
                    logo_position,
                    logo_column,
                    info_column,
                    &formatted_info_lines,
                    logo_rows,
                    |buf| logo::write_iterm2_logo(buf, &bytes),
                );
            }
            ActiveLogo::Sixel(bytes, _, logo_rows) => {
                render_graphical_side_by_side(
                    &mut out,
                    logo_position,
                    logo_column,
                    info_column,
                    &formatted_info_lines,
                    logo_rows,
                    |buf| logo::write_sixel_logo(buf, &bytes),
                );
            }
            ActiveLogo::None => {
                for line in &formatted_info_lines {
                    writeln!(out, "{line}")?;
                }
            }
        }
    } else {
        // Narrow or no-logo fallback: render logo, then data
        match active_logo {
            ActiveLogo::Lines(logo_lines) => {
                for line in logo_lines {
                    writeln!(out, "{line}")?;
                }
                writeln!(out)?;
            }
            ActiveLogo::Kitty(bytes, _, _) => {
                logo::write_graphical_logo(&mut out, &bytes);
                writeln!(out)?;
            }
            ActiveLogo::Iterm2(bytes, _, _) => {
                logo::write_iterm2_logo(&mut out, &bytes);
                writeln!(out)?;
            }
            ActiveLogo::Sixel(bytes, _, _) => {
                logo::write_sixel_logo(&mut out, &bytes);
                writeln!(out)?;
            }
            ActiveLogo::None => {}
        }
        for line in &info_lines {
            writeln!(out, "{line}")?;
        }
    }

    if let Some(footer_text) = opts.footer {
        let mut formatted_footer = if opts.footer_paused {
            if let Some((before, after)) = footer_text.split_once("PAUSED") {
                format!(
                    "{}{}{}",
                    theme.color_separator(before),
                    theme.color_accent("PAUSED"),
                    theme.color_separator(after),
                )
            } else {
                theme.color_separator(footer_text)
            }
        } else {
            theme.color_separator(footer_text)
        };
        if !use_color {
            formatted_footer = strip_sgr(&formatted_footer);
        }
        writeln!(out)?;
        writeln!(out, "{formatted_footer}")?;
    }

    Ok(RenderedFrame {
        bytes: out,
        is_graphical,
        is_kitty,
    })
}

/// Renders collected system information to stdout in a single buffered write.
pub fn display(info: &SystemInfo, cli: &Cli, config: &Config) -> anyhow::Result<()> {
    use std::io::Write;

    let frame = render_frame(info, cli, config)?;
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(&frame.bytes)?;
    stdout.flush()?;
    Ok(())
}

/// Returns the highest temperature per physical category from a raw sensor list.
///
/// Input strings are formatted as `"label: 83°C"`. Output is one entry per
/// detected category (CPU / GPU / NVMe / WiFi / Battery / System), ordered
/// from most to least specific. Used by `--long` mode; `--full` shows the raw list.
pub(crate) fn consolidate_temps(temps: &[String]) -> Vec<String> {
    fn categorize(label: &str) -> &'static str {
        let l = label.to_lowercase();
        if l.contains("cpu")
            || l.contains("core")
            || l.contains("k10temp")
            || l.contains("k8temp")
            || l.contains("coretemp")
            || l.contains("tctl")
            || l.contains("tdie")
            || l.contains("tccd")
            || l.contains("package")
        {
            "CPU"
        } else if l.contains("gpu")
            || l.contains("nouveau")
            || l.contains("radeon")
            || l.contains("amdgpu")
        {
            "GPU"
        } else if l.contains("nvme") || l.contains("nand") {
            "NVMe"
        } else if l.contains("ath")
            || l.contains("wifi")
            || l.contains("wireless")
            || l.contains("wlan")
            || l.contains("iwl")
        {
            "WiFi"
        } else if l.contains("bat") {
            "Battery"
        } else {
            "System"
        }
    }

    let mut max: std::collections::HashMap<&str, (f32, f32, &'static str)> =
        std::collections::HashMap::new();
    for s in temps {
        // Parse "some label: 83°C" or "some label: 181°F"
        if let Some((label_part, val_part)) = s.rsplit_once(':') {
            if let Some((raw_val, temp_c, unit)) = parse_sensor_temp(val_part.trim()) {
                let cat = categorize(label_part.trim());
                match max.get_mut(cat) {
                    Some(entry) if temp_c > entry.0 => {
                        *entry = (temp_c, raw_val, unit);
                    }
                    None => {
                        max.insert(cat, (temp_c, raw_val, unit));
                    }
                    _ => {}
                }
            }
        }
    }

    const ORDER: &[&str] = &["CPU", "GPU", "NVMe", "WiFi", "Battery", "System"];
    ORDER
        .iter()
        .filter_map(|cat| {
            max.get(cat)
                .map(|(_, raw_val, unit)| format!("{cat}: {raw_val:.0}{unit}"))
        })
        .collect()
}

/// Formats a raw uptime string (in seconds) into a human-readable duration.
///
/// Example: "45224s" -> "12h 33m 44s"
pub(crate) fn format_uptime(uptime: &str) -> String {
    // Parse the uptime string (e.g. "45224s")
    let seconds: u64 = uptime.trim_end_matches('s').parse().unwrap_or(0);

    let years = seconds / (365 * 24 * 3600);
    let days = (seconds % (365 * 24 * 3600)) / (24 * 3600);
    let hours = (seconds % (24 * 3600)) / 3600;
    let minutes = (seconds % 3600) / 60;
    let secs = seconds % 60;

    let mut parts = Vec::new();
    if years > 0 {
        parts.push(format!("{}y", years));
    }
    if days > 0 {
        parts.push(format!("{}d", days));
    }
    if hours > 0 {
        parts.push(format!("{}h", hours));
    }
    if minutes > 0 {
        parts.push(format!("{}m", minutes));
    }
    if secs > 0 || parts.is_empty() {
        parts.push(format!("{}s", secs));
    }

    parts.join(" ")
}

/// Returns the `(columns, rows)` a graphical logo image will occupy on this terminal.
///
/// Delegates to [`logo::logo_cells_for`], which is also what the Kitty/iTerm2/Sixel emitters
/// use to size the image itself — so the footprint reserved by [`plan_layout`] and the
/// footprint actually drawn are the same numbers by construction. They used to be computed
/// independently (rows here from the pixel height, width hardcoded to 40, and the Kitty
/// escape hardcoding a third answer), which is how the logo ended up stretched *and*
/// mis-positioned.
#[cfg(feature = "graphics")]
fn graphical_logo_cells(bytes: &[u8]) -> (usize, usize) {
    let (img_w, img_h) = image::load_from_memory(bytes)
        .map(|img| (img.width(), img.height()))
        .unwrap_or((0, 0));
    let fit = logo::logo_cells_for(img_w, img_h);
    (fit.cols, fit.rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── net line selection ────────────────────────────────────────────────────

    fn net(name: &str, is_up: bool) -> NetworkInterface {
        // The status is COLOURISED, exactly as `detect_networks` builds it, so the literal
        // "[Up]" does not appear in the line. That is not incidental detail: the bug being
        // guarded is a `line.contains("[Up]")` test that could never match, and a fixture
        // with a plain "[Up]" would let that broken predicate pass and prove nothing.
        let status = if is_up {
            "\x1b[32mUp\x1b[39m"
        } else {
            "\x1b[31mDown\x1b[39m"
        };
        NetworkInterface {
            name: name.to_string(),
            is_up,
            line: format!("{name} (10.0.0.1) [{status}] RX: 1.0 MB TX: 1.0 MB"),
        }
    }

    #[test]
    fn test_active_interface_is_matched_by_exact_name_not_substring() {
        // The Windows case that shipped: an NDIS filter pseudo-interface whose name has
        // the real adapter's name as a prefix. Both were previously printed as active.
        let nets = vec![
            net("Wi-Fi-Native WiFi Filter Driver-0000", true),
            net("Wi-Fi", true),
        ];
        let (active, others) = partition_net_lines(&nets, Some("Wi-Fi"));
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].name, "Wi-Fi");
        assert_eq!(others.len(), 1);
        assert_eq!(others[0].name, "Wi-Fi-Native WiFi Filter Driver-0000");
    }

    #[test]
    fn test_active_interface_does_not_match_a_vlan_or_veth_sibling() {
        // The same defect on Linux, where it is not hidden by any filtering: a VLAN and a
        // veth pair both carry the parent's name as a prefix.
        let nets = vec![
            net("eth0", true),
            net("eth0.100", true),
            net("veth0a1b2c3", true),
        ];
        let (active, others) = partition_net_lines(&nets, Some("eth0"));
        assert_eq!(active.len(), 1);
        assert_eq!(active[0].name, "eth0");
        assert_eq!(others.len(), 2);
    }

    #[test]
    fn test_no_active_interface_means_no_line_is_highlighted() {
        let nets = vec![net("eth0", true), net("wlan0", true)];
        let (active, others) = partition_net_lines(&nets, None);
        assert!(active.is_empty());
        assert_eq!(others.len(), 2);
    }

    #[test]
    fn test_standard_mode_prefers_the_active_interface() {
        let nets = vec![net("docker0", true), net("wlan0", true)];
        let chosen = choose_net_line(&nets, Some("wlan0")).expect("a line");
        assert_eq!(chosen.name, "wlan0");
    }

    #[test]
    fn test_standard_mode_falls_back_to_the_first_up_interface() {
        // This is the branch that could never fire: it tested the rendered line for the
        // literal "[Up]", which is never present because the status is colourised. With
        // no active interface, standard mode printed NO Net line at all.
        let nets = vec![net("eth0", false), net("wlan0", true), net("eth1", true)];
        let chosen = choose_net_line(&nets, None).expect("a line, not None");
        assert_eq!(chosen.name, "wlan0");

        // Same fallback when the active interface is known but absent from the list.
        let chosen = choose_net_line(&nets, Some("ppp0")).expect("a line, not None");
        assert_eq!(chosen.name, "wlan0");
    }

    #[test]
    fn test_standard_mode_reports_nothing_when_every_interface_is_down() {
        // Under-reporting beats asserting something false: no up interface means no line,
        // rather than presenting a down one as the connection.
        let nets = vec![net("eth0", false), net("eth1", false)];
        assert!(choose_net_line(&nets, None).is_none());
    }

    // ── wants_ascii_logo ──────────────────────────────────────────────────────

    #[test]
    fn test_ascii_only_config_selects_the_ascii_logo() {
        // The regression: `ascii_only = true` in config.toml was never read here.
        assert!(wants_ascii_logo(false, Some(true)));
        assert!(wants_ascii_logo(true, None));
        assert!(
            wants_ascii_logo(true, Some(false)),
            "the flag wins over a config false"
        );
        assert!(!wants_ascii_logo(false, Some(false)));
        assert!(!wants_ascii_logo(false, None));
    }

    // ── should_show_logo ──────────────────────────────────────────────────────

    #[test]
    fn test_show_logo_auto_requires_tty() {
        // Auto mode (no explicit flags): logo only on a TTY.
        assert!(should_show_logo(None, false, false, false, true));
        assert!(!should_show_logo(None, false, false, false, false));
    }

    #[test]
    fn test_show_logo_ascii_forces_without_tty() {
        // --ascii-logo forces the logo even when stdout is not a TTY (pipe / CI).
        assert!(should_show_logo(None, false, true, false, false));
        assert!(should_show_logo(None, false, true, false, true));
    }

    #[test]
    fn test_show_logo_explicit_path_forces_without_tty() {
        // Pipe-safe ASCII --logo-path forces logo display without a TTY unless --no-logo.
        assert!(should_show_logo(None, false, false, true, false));
        assert!(should_show_logo(Some(false), false, false, true, false));
        assert!(!should_show_logo(None, true, false, true, true));
    }

    #[test]
    fn test_show_logo_no_logo_always_wins() {
        // --no-logo suppresses even when --ascii-logo is set or on a TTY.
        assert!(!should_show_logo(None, true, true, false, true));
        assert!(!should_show_logo(None, true, false, false, true));
    }

    #[test]
    fn test_show_logo_config_disable() {
        // config show_logo=false suppresses in auto mode...
        assert!(!should_show_logo(Some(false), false, false, false, true));
        // ...but an explicit --ascii-logo still forces it on (CLI overrides config default).
        assert!(should_show_logo(Some(false), false, true, false, false));
    }

    // ── visible_len ───────────────────────────────────────────────────────────

    #[test]
    fn test_visible_len_strips_every_escape_form_retch_emits() {
        // owo_colors' SGR, its default-reset, chafa's private-mode cursor hide, and the
        // charset designator. `\x1b[?25l` is the one that bit a measurement harness during
        // this work: it is 6 characters and an SGR-only stripper leaves all of them.
        assert_eq!(visible_len("plain"), 5);
        assert_eq!(visible_len("\x1b[38;2;1;2;3mabc\x1b[39m"), 3);
        assert_eq!(visible_len("\x1b[?25labc"), 3);
        assert_eq!(visible_len("\x1b(Babc"), 3);
        assert_eq!(visible_len("\x1b[0m \x1b[38;2;0;0;0m\u{2582}"), 2);
    }

    #[test]
    fn test_visible_len_counts_columns_not_characters() {
        // Regression: this returned a char count, so every wide glyph was undercounted by
        // one column. `media`/`player` (v0.8.0) surface arbitrary track metadata, so CJK and
        // Hangul are ordinary inputs.
        assert_eq!(visible_len("宇多田ヒカル"), 12); // 6 ideographs, 2 columns each
        assert_eq!(visible_len("아이유"), 6); // 3 Hangul syllables
        assert_eq!(visible_len("Media: 宇多田ヒカル - 花束を君に"), 32);
        assert_eq!(visible_len("Media: 아이유 - 밤편지"), 22);

        // Combining marks add no width: "cafe" + U+0301 renders as four columns.
        assert_eq!(visible_len("cafe\u{301}"), 4);
        // Precomposed form measures the same, so the two spellings cannot disagree.
        assert_eq!(visible_len("café"), 4);

        // A colour-wrapped wide value must measure the same as the bare one — the layout
        // sees the wrapped form.
        assert_eq!(
            visible_len("\x1b[38;2;1;2;3m宇多田\x1b[39m"),
            visible_len("宇多田")
        );
    }

    #[test]
    fn test_visible_len_ascii_art_and_chafa_symbols_are_one_column_each() {
        // Every shipped logo is ASCII or narrow block-drawing, which is why the char-count
        // bug never showed on a logo. Pin that across all registered distros so a future
        // wide-glyph asset fails here rather than silently overflowing the right margin.
        for &(id, _) in logo::KNOWN_LOGOS {
            for line in logo::get_distro_logo_lines(Some(id)) {
                let stripped: String = strip_for_test(&line);
                assert_eq!(
                    visible_len(&line),
                    stripped.chars().count(),
                    "{id} ASCII logo line is not one column per character: {stripped:?}"
                );
            }
        }
        for line in logo::get_distro_logo_lines(None) {
            let stripped: String = strip_for_test(&line);
            assert_eq!(
                visible_len(&line),
                stripped.chars().count(),
                "default tux ASCII logo line is not one column per character: {stripped:?}"
            );
        }
        // Chafa's half-block/quadrant symbols are all narrow.
        for sym in [
            '\u{2580}', '\u{2584}', '\u{2588}', '\u{258c}', '\u{2596}', '\u{2582}',
        ] {
            assert_eq!(visible_len(&sym.to_string()), 1, "{sym:?} is not 1 column");
        }
    }

    /// Test-only escape stripper, deliberately independent of [`visible_len`] so the test
    /// above compares two different implementations rather than one against itself.
    fn strip_for_test(s: &str) -> String {
        let mut out = String::new();
        let mut in_esc = false;
        for c in s.chars() {
            if c == '\x1b' {
                in_esc = true;
            } else if in_esc {
                if c.is_ascii_alphabetic() {
                    in_esc = false;
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    // ── wrap_info_line: separator retention and colour carry ──────────────────

    /// The shape `Theme::color_value` produces: `<SGR>value<reset>`.
    const CYAN: &str = "\x1b[38;2;0;255;255m";
    const RESET: &str = "\x1b[39m";

    #[test]
    fn test_wrap_keeps_the_comma_it_split_on() {
        // Regression: the comma was dropped at the break, so a wrapped
        // `American Megatrends International, LLC.` read as two separate values. That is a
        // change to the data, not to its presentation.
        let out = wrap_info_line(
            "BIOS: American Megatrends International, LLC. HN7306EAC.310 (8//20/07/0)",
            40,
        );
        assert!(out.len() > 1, "expected a wrap, got {out:?}");
        assert!(
            out[0].ends_with(','),
            "separator lost at the break: {:?}",
            out[0]
        );
        // And nothing is invented or dropped: rejoining recovers the original text.
        let rejoined: String = out
            .iter()
            .map(|l| l.trim_start().to_string())
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(
            rejoined,
            "BIOS: American Megatrends International, LLC. HN7306EAC.310 (8//20/07/0)"
        );
    }

    #[test]
    fn test_wrap_reopens_the_colour_on_every_continuation_line() {
        // Reported symptom: a wrapped BIOS value rendered its second line in the terminal
        // default because the opening SGR stayed on line 1 and the closing reset landed on
        // the last line.
        let line =
            format!("BIOS: {CYAN}American Megatrends International, LLC. HN7306EAC.310{RESET}");
        let out = wrap_info_line(&line, 40);
        assert!(out.len() > 1, "expected a wrap, got {out:?}");
        for (i, l) in out.iter().enumerate().skip(1) {
            assert!(
                l.contains(CYAN),
                "continuation line {i} has no colour: {l:?}"
            );
        }
        // Every line that opens a colour also closes it, so none can bleed into the logo.
        for l in &out {
            if l.contains(CYAN) {
                assert!(l.ends_with(RESET), "colour left open on {l:?}");
            }
        }
    }

    #[test]
    fn test_wrap_colour_carry_does_not_change_visible_width() {
        // The escapes added must be zero-width, or every layout number computed from these
        // lines would be wrong.
        let plain = "BIOS: American Megatrends International, LLC. HN7306EAC.310";
        let coloured =
            format!("BIOS: {CYAN}American Megatrends International, LLC. HN7306EAC.310{RESET}");
        let a = wrap_info_line(plain, 40);
        let b = wrap_info_line(&coloured, 40);
        assert_eq!(a.len(), b.len());
        for (x, y) in a.iter().zip(b.iter()) {
            assert_eq!(visible_len(x), visible_len(y), "{x:?} vs {y:?}");
        }
    }

    #[test]
    fn test_wrap_uncoloured_line_is_untouched_by_the_carry() {
        let out = wrap_info_line("Disk: aaaa, bbbb, cccc, dddd, eeee, ffff, gggg, hhhh", 24);
        assert!(out.len() > 1);
        assert!(
            out.iter().all(|l| !l.contains('\x1b')),
            "carry injected escapes into an uncoloured line: {out:?}"
        );
    }

    #[test]
    fn test_active_sgr_after_tracks_open_and_reset() {
        assert_eq!(active_sgr_after("plain", None), None);
        assert_eq!(active_sgr_after(CYAN, None), Some(CYAN.to_string()));
        assert_eq!(active_sgr_after(&format!("{CYAN}x{RESET}"), None), None);
        assert_eq!(active_sgr_after("\x1b[0m", Some(CYAN.into())), None);
        // Carried in from the previous line and never reset here.
        assert_eq!(
            active_sgr_after("more text", Some(CYAN.into())),
            Some(CYAN.to_string())
        );
        // A non-`m` sequence (chafa's cursor hide) must not disturb the colour state.
        assert_eq!(
            active_sgr_after("\x1b[?25l", Some(CYAN.into())),
            Some(CYAN.to_string())
        );
    }

    #[test]
    fn test_active_sgr_after_takes_the_last_colour_when_nested() {
        // The `Net` line embeds a green Up inside the value colour (v0.5.1). Whatever the
        // nesting, the state at end-of-line is simply the last sequence seen.
        let green = "\x1b[32m";
        let s = format!("{CYAN}[{green}Up{RESET}] RX: 1 MB");
        assert_eq!(active_sgr_after(&s, None), None); // last was the reset
        let s2 = format!("{CYAN}[{green}Up{RESET}]{CYAN} RX: 1 MB");
        assert_eq!(active_sgr_after(&s2, None), Some(CYAN.to_string()));
    }

    // ── compose_side_by_side_row ──────────────────────────────────────────────

    #[test]
    fn test_row_places_the_logo_at_the_logo_column() {
        let row = compose_side_by_side_row("OS: Fedora", "###", 20);
        assert_eq!(row, format!("OS: Fedora{}###", " ".repeat(10)));
        assert_eq!(visible_len(&row), 23);
    }

    #[test]
    fn test_row_aligns_wide_characters_by_column_not_character_count() {
        // The regression that hid behind a shadowed `visible_len`: the layout measured
        // characters while the module function measured columns, so a CJK value pushed the
        // logo right by one column per wide glyph. Both rows below must put the logo at
        // exactly the same column.
        let latin = compose_side_by_side_row("Locale: en_US.UTF-8", "###", 40);
        let cjk = compose_side_by_side_row("Locale: ja_JP.宇多田ヒカル", "###", 40);
        assert_eq!(visible_len(&latin), 43);
        assert_eq!(
            visible_len(&cjk),
            43,
            "a wide-character info line must not shift the logo column"
        );
        // And the logo really is at column 40 in both, not merely the same total width.
        assert!(latin.ends_with("   ###") && cjk.ends_with("  ###"));
    }

    #[test]
    fn test_row_without_a_logo_gets_no_trailing_padding() {
        // Lines below the logo would otherwise carry ~90 trailing spaces each.
        assert_eq!(compose_side_by_side_row("Net: eth0", "", 40), "Net: eth0");
    }

    #[test]
    fn test_row_with_overlong_info_does_not_underflow() {
        // An info line wider than the logo column must not panic on the subtraction.
        let row = compose_side_by_side_row("x".repeat(50).as_str(), "###", 40);
        assert_eq!(row, format!("{}###", "x".repeat(50)));
    }

    #[test]
    fn test_row_ignores_ansi_colour_when_measuring() {
        let plain = compose_side_by_side_row("abc", "###", 10);
        let coloured = compose_side_by_side_row("\x1b[31mabc\x1b[39m", "###", 10);
        assert_eq!(visible_len(&plain), visible_len(&coloured));
    }

    // ── plan_layout ───────────────────────────────────────────────────────────

    // A ~20-row logo with the widest beside-logo line = 54 (e.g. the CPU line), then a very
    // long Wi-Fi line (158) far below it — the real --full shape on this hardware.
    fn realistic_full_widths() -> Vec<usize> {
        let mut w = vec![40; 20]; // rows 0..20 sit beside the logo
        w[13] = 54; // CPU line, still beside the logo
        w.extend([158, 91, 79, 60, 45, 62]); // Wi-Fi/Net/Battery/etc., all BELOW the logo
        w
    }

    #[test]
    fn test_layout_long_line_below_logo_stays_side_by_side() {
        // The 158-wide Wi-Fi line is below the 20-row logo, so it must NOT force a stack.
        let p = plan_layout(&realistic_full_widths(), 20, 40, 120, true);
        assert!(p.side_by_side);
        // Text column is driven by the widest BESIDE-logo line (54), not the 158 below it.
        assert_eq!(p.text_column_width, 58); // 54 + 4
    }

    #[test]
    fn test_layout_old_behavior_would_have_stacked() {
        // Sanity: the pre-fix rule (widest of ALL lines) would need 158+4+40 = 202 cols and
        // stack at 120. Confirm the *new* rule does not, on the same inputs.
        let widths = realistic_full_widths();
        let old_text_col = std::cmp::max(widths.iter().copied().max().unwrap() + 4, 45);
        assert!(120 < old_text_col + 40); // old rule: stacked
        assert!(plan_layout(&widths, 20, 40, 120, true).side_by_side); // new rule: side-by-side
    }

    #[test]
    fn test_layout_long_line_within_logo_wraps_and_stays_side_by_side() {
        // A 158-wide line among the first `logo_height` rows no longer breaks side-by-side layout
        // because text_column_width is clamped and the line is wrapped.
        let mut w = vec![40; 20];
        w[5] = 158;
        let p = plan_layout(&w, 20, 40, 120, true);
        assert!(p.side_by_side);
        assert_eq!(p.text_column_width, 65);
    }

    #[test]
    fn test_layout_narrow_terminal_stacks() {
        assert!(!plan_layout(&[40; 30], 20, 40, 94, true).side_by_side); // < 95 hard floor
        assert!(!plan_layout(&[40; 30], 20, 40, 80, true).side_by_side);
    }

    #[test]
    fn test_layout_show_logo_false_stacks() {
        assert!(!plan_layout(&[40; 30], 20, 40, 200, false).side_by_side);
    }

    #[test]
    fn test_layout_column_floor_and_graphical_width() {
        // Tiny lines → text column floored at 45; graphical logo width (40) still applies.
        let p = plan_layout(&[10; 25], 20, 40, 100, true);
        assert!(p.side_by_side);
        assert_eq!(p.text_column_width, 45); // max(10+4, 45)
    }

    #[test]
    fn test_layout_widened_logo_box_still_fits_at_the_side_by_side_threshold() {
        // The logo cell box grew from 28 to `logo::LOGO_MAX_COLS` (45) so wide-aspect logos get
        // enough rows to stay legible. That must not cost the side-by-side layout at the 95-col
        // threshold: the text column floors at 45, and 45 + 45 = 90 <= 95.
        let p = plan_layout(&[10; 25], 10, logo::LOGO_MAX_COLS, 95, true);
        assert!(
            p.side_by_side,
            "a full-width logo must still sit beside the text at 95 columns"
        );
        assert!(p.text_column_width + logo::LOGO_MAX_COLS <= 95);

        // And a wide terminal is unaffected — the text column still reaches its 65 cap.
        let wide = plan_layout(&[120; 25], 10, logo::LOGO_MAX_COLS, 169, true);
        assert!(wide.side_by_side);
        assert_eq!(wide.text_column_width, 65);
    }

    #[test]
    fn test_layout_logo_taller_than_text() {
        // Fewer info lines than logo rows: all lines are beside the logo (no panic on slice).
        let p = plan_layout(&[50, 30, 54], 20, 40, 120, true);
        assert!(p.side_by_side);
        assert_eq!(p.text_column_width, 58); // widest of the 3 (54) + 4
    }

    #[test]
    fn test_layout_logo_is_flush_with_the_right_margin() {
        // The drift this fixes: on a wide terminal the logo used to be drawn at
        // `text_column_width` (capped at 65), stranding everything to its right. Measured on
        // arrakis at 138 columns with the 49-wide Windows ASCII logo: output stopped at
        // column 103, leaving 35 dead columns.
        let p = plan_layout(&realistic_full_widths(), 20, 49, 138, true);
        assert!(p.side_by_side);
        assert_eq!(p.text_column_width, 58); // unchanged: still driven by the beside lines
        assert_eq!(p.logo_column, 138 - 49); // logo now ends exactly at the right margin
        assert!(
            p.logo_column > p.text_column_width,
            "the pre-fix behaviour was logo_column == text_column_width"
        );
    }

    #[test]
    fn test_layout_right_anchor_never_overlaps_the_text_column() {
        // At the 95-column threshold with a full-width logo the two columns meet exactly;
        // the logo must never be pulled left of where beside-logo text can reach.
        for term_width in 95..200 {
            let p = plan_layout(&[120; 25], 10, logo::LOGO_MAX_COLS, term_width, true);
            if p.side_by_side {
                assert!(
                    p.logo_column >= p.text_column_width,
                    "logo_column {} < text_column_width {} at {} cols",
                    p.logo_column,
                    p.text_column_width,
                    term_width
                );
                assert_eq!(p.logo_column + logo::LOGO_MAX_COLS, term_width);
            }
        }
    }

    #[test]
    fn test_layout_logo_column_does_not_underflow_on_an_oversized_logo() {
        // A logo wider than the terminal stacks, and the (unused) column must not underflow.
        let p = plan_layout(&[40; 10], 10, 200, 100, true);
        assert!(!p.side_by_side);
        assert_eq!(p.logo_column, p.text_column_width);
    }

    // ── graphical_side_by_side_prelude ────────────────────────────────────────

    #[test]
    fn test_prelude_reserves_rows_before_saving_cursor() {
        // Regression for the below-the-logo bug (Rio/kitty, prompt at the bottom row): the
        // scroll-forcing reservation (newlines) and the cursor-up must both come BEFORE the
        // cursor save, so nothing between save and restore can scroll.
        let p = graphical_side_by_side_prelude(52, 3);
        assert_eq!(p, "\n\n\n\x1b[3A\x1b[52C\x1b7");
    }

    #[test]
    fn test_prelude_v068_shape_only_differs_by_reservation() {
        // With the reservation stripped, the prelude is exactly the v0.6.8 bytes — the fresh
        // top-of-screen rendering (where no scroll happens) is unchanged.
        let p = graphical_side_by_side_prelude(45, 20);
        assert_eq!(
            p.replace(&format!("{}\x1b[20A", "\n".repeat(20)), ""),
            "\x1b[45C\x1b7"
        );
    }

    #[test]
    fn test_prelude_zero_rows_skips_reservation_and_cursor_up() {
        // CSI 0 A still moves one row on real terminals, so logo_rows == 0 must emit
        // neither the reservation nor the cursor-up.
        let p = graphical_side_by_side_prelude(45, 0);
        assert_eq!(p, "\x1b[45C\x1b7");
    }

    // ── split_wifi_line ───────────────────────────────────────────────────────

    #[test]
    fn test_split_wifi_hardware_and_connection() {
        // The real `iw`-path shape: "{adapter} [{iface}] - {ssid} ({details})".
        let s = "MEDIATEK Corp. MT7925 802.11be [Filogic 360] [wlp194s0] - myssid (5.0 GHz ch36 [↓866 ↑866])";
        let (hw, conn) = split_wifi_line(s);
        assert_eq!(
            hw,
            "MEDIATEK Corp. MT7925 802.11be [Filogic 360] [wlp194s0]"
        );
        assert_eq!(conn, Some("myssid (5.0 GHz ch36 [↓866 ↑866])"));
    }

    #[test]
    fn test_split_wifi_splits_on_first_separator() {
        // Only the first " - " (the hardware|connection boundary) splits; a " - " inside the
        // SSID/details stays with the connection.
        let (hw, conn) = split_wifi_line("Card X [wlan0] - Guest - 5G (5 GHz)");
        assert_eq!(hw, "Card X [wlan0]");
        assert_eq!(conn, Some("Guest - 5G (5 GHz)"));
    }

    #[test]
    fn test_split_wifi_connection_only_fallback() {
        // Fallback detectors (nmcli/iwgetid/macOS/Windows) have no " - " → single line.
        let (hw, conn) = split_wifi_line("myssid (300 Mbps)");
        assert_eq!(hw, "myssid (300 Mbps)");
        assert_eq!(conn, None);
    }

    #[test]
    fn test_consolidate_temps_basic() {
        let raw = vec![
            "k10temp Tctl: 83°C".to_string(),
            "amdgpu edge: 65°C".to_string(),
            "nvme Composite: 62°C".to_string(),
            "ath11k_hwmon temp1: 58°C".to_string(),
            "acpitz temp1: 77°C".to_string(),
        ];
        let result = consolidate_temps(&raw);
        assert_eq!(
            result,
            vec![
                "CPU: 83°C",
                "GPU: 65°C",
                "NVMe: 62°C",
                "WiFi: 58°C",
                "System: 77°C"
            ]
        );
    }

    #[test]
    fn test_consolidate_temps_highest_wins() {
        let raw = vec![
            "thinkpad CPU: 83°C".to_string(),
            "k10temp Tctl: 79°C".to_string(),
            "nvme Composite: 62°C".to_string(),
            "nvme Sensor 1: 59°C".to_string(),
            "nvme Sensor 2: 56°C".to_string(),
        ];
        let result = consolidate_temps(&raw);
        assert!(result.contains(&"CPU: 83°C".to_string()));
        assert!(result.contains(&"NVMe: 62°C".to_string()));
        assert!(!result
            .iter()
            .any(|s| s.contains("79") || s.contains("59") || s.contains("56")));
    }

    #[test]
    fn test_consolidate_temps_fahrenheit() {
        let raw = vec![
            "k10temp Tctl: 140°F".to_string(),
            "k10temp Tccd1: 181°F".to_string(),
            "nvme Composite: 113°F".to_string(),
        ];
        let result = consolidate_temps(&raw);
        assert_eq!(result, vec!["CPU: 181°F", "NVMe: 113°F"]);
    }

    #[test]
    fn test_consolidate_temps_order() {
        let raw = vec![
            "acpitz: 60°C".to_string(),
            "nvme: 55°C".to_string(),
            "amdgpu edge: 65°C".to_string(),
            "k10temp Tctl: 80°C".to_string(),
        ];
        let result = consolidate_temps(&raw);
        let cpu_pos = result.iter().position(|s| s.starts_with("CPU"));
        let gpu_pos = result.iter().position(|s| s.starts_with("GPU"));
        let nvme_pos = result.iter().position(|s| s.starts_with("NVMe"));
        let sys_pos = result.iter().position(|s| s.starts_with("System"));
        assert!(cpu_pos < gpu_pos);
        assert!(gpu_pos < nvme_pos);
        assert!(nvme_pos < sys_pos);
    }

    #[test]
    fn test_consolidate_temps_empty() {
        assert!(consolidate_temps(&[]).is_empty());
    }

    #[test]
    fn test_format_uptime() {
        assert_eq!(format_uptime("60s"), "1m");
        assert_eq!(format_uptime("3600s"), "1h");
        assert_eq!(format_uptime("3661s"), "1h 1m 1s");
        assert_eq!(format_uptime("86400s"), "1d");
        assert_eq!(format_uptime("90061s"), "1d 1h 1m 1s");
        assert_eq!(format_uptime("31536000s"), "1y");
        assert_eq!(format_uptime("31626061s"), "1y 1d 1h 1m 1s");
        assert_eq!(format_uptime("0s"), "0s");
    }

    #[test]
    fn test_wrap_info_line_short_line_unchanged() {
        let line = "Audio: Windows Audio (USB Audio Device)";
        let wrapped = wrap_info_line(line, 50);
        assert_eq!(wrapped, vec![line.to_string()]);
    }

    #[test]
    fn test_wrap_info_line_wraps_and_indents() {
        let line = "Audio: Windows Audio (USB Audio Device, AMD High Definition Audio Device, AMD SoundWire Device)";
        let wrapped = wrap_info_line(line, 45);
        assert!(wrapped.len() > 1);
        assert!(wrapped[0].starts_with("Audio: Windows Audio"));
        assert!(wrapped[1].starts_with("       "));
    }

    // ── colour on/off ─────────────────────────────────────────────────────────

    #[test]
    fn test_should_use_color_explicit_choice_beats_everything() {
        let set = Some(std::ffi::OsStr::new("1"));
        let dumb = Some(std::ffi::OsStr::new("dumb"));
        let xterm = Some(std::ffi::OsStr::new("xterm-256color"));
        for tty in [true, false] {
            for env in [None, set] {
                for term in [None, xterm, dumb] {
                    assert!(should_use_color(Some(ColorChoice::Always), env, term, tty));
                    assert!(!should_use_color(Some(ColorChoice::Never), env, term, tty));
                }
            }
        }
    }

    #[test]
    fn test_should_use_color_auto_needs_tty_and_no_no_color() {
        let xterm = Some(std::ffi::OsStr::new("xterm-256color"));
        for choice in [None, Some(ColorChoice::Auto)] {
            assert!(should_use_color(choice, None, xterm, true));
            assert!(
                !should_use_color(choice, None, xterm, false),
                "piped output"
            );
            assert!(
                !should_use_color(choice, Some(std::ffi::OsStr::new("1")), xterm, true),
                "NO_COLOR set"
            );
            // no-color.org: "present and not an empty string". An empty value is not a
            // request, so colour stays on.
            assert!(
                should_use_color(choice, Some(std::ffi::OsStr::new("")), xterm, true),
                "NO_COLOR empty"
            );
        }
    }

    #[test]
    fn test_should_use_color_dumb_term_disables_auto_color() {
        for dumb in ["dumb", "DUMB"] {
            let term = Some(std::ffi::OsStr::new(dumb));
            for choice in [None, Some(ColorChoice::Auto)] {
                assert!(
                    !should_use_color(choice, None, term, true),
                    "TERM={dumb} must disable colour in auto mode"
                );
            }
            assert!(
                should_use_color(Some(ColorChoice::Always), None, term, true),
                "always overrides TERM={dumb}"
            );
        }
    }

    #[test]
    fn test_strip_sgr_removes_every_colour_form() {
        let theme = Theme::neutral();
        // A real print_line row: truecolor label, separator and value, with the library's
        // basic-ANSI green "Up" nested inside and the bright-blue active-interface wrap.
        let net = colorize_nested(
            &format!("eth0 [{}] RX: 1 GB", "\x1b[32mUp\x1b[39m"),
            ACTIVE_IFACE_PREFIX,
        );
        let row = format!(
            "{}{} {}",
            theme.color_label("Net"),
            theme.color_separator(":"),
            theme.color_value(&net)
        );
        assert_eq!(strip_sgr(&row), "Net: eth0 [Up] RX: 1 GB");
        // The ASCII logo's forms: 256-colour, and the bare `ESC[m` / `ESC[0m` resets.
        assert_eq!(strip_sgr("\x1b[38;5;252m/\\\x1b[0m\x1b[m"), "/\\");
    }

    #[test]
    fn test_strip_sgr_keeps_everything_that_is_not_sgr() {
        // Not colour, so not ours to remove: a cursor move, chafa's cursor-hide (the `?`
        // makes it non-SGR), and a lone ESC at the end of the string.
        for s in ["\x1b[5Cx", "\x1b[?25lx", "x\x1b", "\x1b[", "plain 宇多田"] {
            assert_eq!(strip_sgr(s), s);
        }
    }

    #[test]
    fn test_strip_sgr_preserves_visible_width() {
        // Stripping must not move anything: the layout is computed from visible widths.
        let theme = Theme::neutral();
        let row = format!(
            "{:>10}{} {}",
            theme.color_label("Media"),
            theme.color_separator(":"),
            theme.color_value("宇多田ヒカル - 花束を君に")
        );
        assert_eq!(visible_len(&strip_sgr(&row)), visible_len(&row));
    }

    #[test]
    fn test_sanitize_terminal_text_strips_injection_keeps_sgr() {
        // Retain valid SGR sequences (like the network interface Up/Down status).
        let sgr = "eth0 [\x1b[32mUp\x1b[39m] RX: 1.0 GB";
        assert_eq!(sanitize_terminal_text(sgr), sgr);

        // Strip OSC 52 clipboard injection and OSC window title spoofing (BEL and ST terminated).
        assert_eq!(
            sanitize_terminal_text("EvilSSID\x1b]52;c;SGVsbG8=\x07-5G"),
            "EvilSSID-5G"
        );
        assert_eq!(
            sanitize_terminal_text("Track\x1b]0;pwned\x1b\\Name"),
            "TrackName"
        );

        // Strip non-SGR CSI sequences (screen clear, cursor movement, private modes).
        assert_eq!(
            sanitize_terminal_text(" Monitor\x1b[2J\x1b[?25l\x1b[5CPro "),
            " MonitorPro "
        );

        // Strip C0/C1 control characters (CR, BS, NUL, DEL, C1 CSI).
        assert_eq!(
            sanitize_terminal_text("Host\rSpoof\x08\x00\x7f\u{009b}name"),
            "HostSpoofname"
        );
    }

    // ── semantic value colorization ───────────────────────────────────────────

    #[test]
    fn test_colorize_usage_percentages_thresholds() {
        // CPU Usage: top-level percentage (lower is better: <50 green, 50..80 yellow, >=80 red)
        assert_eq!(
            colorize_field_value("CPU Usage", "5.1% (load: 2.17, 2.03, 1.88)"),
            "\x1b[32m5.1%\x1b[39m (load: 2.17, 2.03, 1.88)"
        );
        assert_eq!(
            colorize_field_value("CPU Usage", "49.9%"),
            "\x1b[32m49.9%\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("CPU Usage", "50.0%"),
            "\x1b[33m50.0%\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("CPU Usage", "79.9%"),
            "\x1b[33m79.9%\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("CPU Usage", "80.0%"),
            "\x1b[31m80.0%\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("CPU Usage", "100%"),
            "\x1b[31m100%\x1b[39m"
        );

        // Memory Usage, Swap, Disk: parenthesized percentage only
        assert_eq!(
            colorize_field_value("Memory Usage", "12.5 / 121.5 GB (10%)"),
            "12.5 / 121.5 GB (\x1b[32m10%\x1b[39m)"
        );
        assert_eq!(
            colorize_field_value("Swap", "0.0 / 8.0 GB (0%)"),
            "0.0 / 8.0 GB (\x1b[32m0%\x1b[39m)"
        );
        assert_eq!(colorize_field_value("Swap", "No swap"), "No swap");
        assert_eq!(
            colorize_field_value("Disk", "/ (btrfs): 405.2 GB free / 951.3 GB (57%)"),
            "/ (btrfs): 405.2 GB free / 951.3 GB (\x1b[33m57%\x1b[39m)"
        );
        assert_eq!(
            colorize_field_value("Disk", "/var (ext4): 10.0 GB free / 100.0 GB (90%)"),
            "/var (ext4): 10.0 GB free / 100.0 GB (\x1b[31m90%\x1b[39m)"
        );
        // Top-level % in a mountpoint path must NOT be colored for Disk
        assert_eq!(
            colorize_field_value("Disk", "/mnt/100% (ext4): 80.0 GB free / 100.0 GB (20%)"),
            "/mnt/100% (ext4): 80.0 GB free / 100.0 GB (\x1b[32m20%\x1b[39m)"
        );
    }

    #[test]
    fn test_colorize_battery_states_and_percentages() {
        // Higher is better for charge and health: >=50 green, 20..50 yellow, <20 red.
        // Also verifies "20m until full" does NOT have "full" partially colored!
        assert_eq!(
            colorize_field_value(
                "Battery",
                "79% (20m until full, charging, 97% health) [ASUSTeK ASUS Battery]"
            ),
            "\x1b[32m79%\x1b[39m (20m until full, \x1b[32mcharging\x1b[39m, \x1b[32m97%\x1b[39m health) [ASUSTeK ASUS Battery]"
        );
        assert_eq!(
            colorize_field_value("Battery", "35% (1h 10m remaining, discharging, 88% health)"),
            "\x1b[33m35%\x1b[39m (1h 10m remaining, \x1b[33mdischarging\x1b[39m, \x1b[32m88%\x1b[39m health)"
        );
        assert_eq!(
            colorize_field_value("Battery", "15% (not charging, 45% health)"),
            "\x1b[31m15%\x1b[39m (\x1b[33mnot charging\x1b[39m, \x1b[33m45%\x1b[39m health)"
        );
        assert_eq!(
            colorize_field_value("Battery", "100% (full, 19% health)"),
            "\x1b[32m100%\x1b[39m (\x1b[32mfull\x1b[39m, \x1b[31m19%\x1b[39m health)"
        );
    }

    #[test]
    fn test_colorize_wifi_and_bluetooth_and_levels() {
        // Wi-Fi Link signal quality: higher is better, only inside parentheses
        assert_eq!(
            colorize_field_value(
                "Wi-Fi Link",
                "GT (802.11be, 6.1 GHz ch37 [↑72.0 Mbps], 66%)"
            ),
            "GT (802.11be, 6.1 GHz ch37 [↑72.0 Mbps], \x1b[32m66%\x1b[39m)"
        );
        assert_eq!(
            colorize_field_value("Wi-Fi Link", "100% Cafe (802.11ac, 5 GHz, 35%)"),
            "100% Cafe (802.11ac, 5 GHz, \x1b[33m35%\x1b[39m)"
        );
        assert_eq!(
            colorize_field_value("Wi-Fi", "WeakNet (802.11n, 2.4 GHz, 12%)"),
            "WeakNet (802.11n, 2.4 GHz, \x1b[31m12%\x1b[39m)"
        );

        // Bluetooth: leading On/Off + connected device battery %
        assert_eq!(
            colorize_field_value(
                "Bluetooth",
                "On [hci0] (MediaTek Wireless_Device) - 0 connected"
            ),
            "\x1b[32mOn\x1b[39m [hci0] (MediaTek Wireless_Device) - 0 connected"
        );
        assert_eq!(
            colorize_field_value("Bluetooth", "Off (Apple Bluetooth)"),
            "\x1b[31mOff\x1b[39m (Apple Bluetooth)"
        );
        assert_eq!(
            colorize_field_value(
                "Bluetooth",
                "On (Apple BCM_4388) - 1 connected (AirPods Pro (85%))"
            ),
            "\x1b[32mOn\x1b[39m (Apple BCM_4388) - 1 connected (AirPods Pro (\x1b[32m85%\x1b[39m))"
        );

        // Brightness & Audio: level percentages in green
        assert_eq!(
            colorize_field_value("Brightness", "100%"),
            "\x1b[32m100%\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("Brightness", "80% (LG HDR 4K) [External]"),
            "\x1b[32m80%\x1b[39m (LG HDR 4K) [External]"
        );
        assert_eq!(
            colorize_field_value("Audio", "CoreAudio (Realtek USB2.0 Audio (25%) *)"),
            "CoreAudio (Realtek USB2.0 Audio (\x1b[32m25%\x1b[39m) *)"
        );
    }

    #[test]
    fn test_colorize_temperatures_and_weather() {
        // Hardware sensor temperatures: <60 green, 60..80 yellow, >=80 red
        assert_eq!(
            colorize_field_value("Temp", "CPU: 56°C"),
            "CPU: \x1b[32m56°C\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("Temp", "amdgpu edge: 60°C"),
            "amdgpu edge: \x1b[33m60°C\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("Temp", "k10temp Tctl: 83°C"),
            "k10temp Tctl: \x1b[31m83°C\x1b[39m"
        );
        // Fahrenheit sensor temperatures convert to Celsius thresholds (131°F=55°C, 149°F=65°C, 185°F=85°C)
        assert_eq!(
            colorize_field_value("Temp", "CPU: 131°F"),
            "CPU: \x1b[32m131°F\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("Temp", "amdgpu edge: 149°F"),
            "amdgpu edge: \x1b[33m149°F\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("Temp", "k10temp Tctl: 185°F"),
            "k10temp Tctl: \x1b[31m185°F\x1b[39m"
        );

        // Weather temperatures (°C and °F)
        assert_eq!(
            colorize_field_value("Weather", "Newbury Park, California: ☀️ 79°F"),
            "Newbury Park, California: ☀️ \x1b[32m79°F\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("Weather", "London: ☁️ 15°C"),
            "London: ☁️ \x1b[32m15°C\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("Weather", "Oslo: ❄️ -5°C"),
            "Oslo: ❄️ \x1b[33m-5°C\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("Weather", "Phoenix: ☀️ 104°F"),
            "Phoenix: ☀️ \x1b[31m104°F\x1b[39m"
        );
    }

    #[test]
    fn test_colorize_power_adapter_player_and_zpool_states() {
        // Power Adapter
        assert_eq!(
            colorize_field_value("Power Adapter", "96W USB-C Power Adapter (connected)"),
            "96W USB-C Power Adapter (\x1b[32mconnected\x1b[39m)"
        );
        assert_eq!(
            colorize_field_value("Power Adapter", "AC Adapter (not connected)"),
            "AC Adapter (\x1b[31mnot connected\x1b[39m)"
        );
        assert_eq!(
            colorize_field_value("Power Adapter", "connected"),
            "\x1b[32mconnected\x1b[39m"
        );
        assert_eq!(
            colorize_field_value("Power Adapter", "AC Adapter (unknown)"),
            "AC Adapter (\x1b[33munknown\x1b[39m)"
        );

        // Player
        assert_eq!(
            colorize_field_value("Player", "Spotify (Playing)"),
            "Spotify (\x1b[32mPlaying\x1b[39m)"
        );
        assert_eq!(
            colorize_field_value("Player", "Firefox (Paused)"),
            "Firefox (\x1b[33mPaused\x1b[39m)"
        );
        assert_eq!(
            colorize_field_value("Player", "mpv (Buffering)"),
            "mpv (\x1b[33mBuffering\x1b[39m)"
        );
        assert_eq!(
            colorize_field_value("Player", "VLC (Stopped)"),
            "VLC (\x1b[31mStopped\x1b[39m)"
        );

        // Zpool
        assert_eq!(
            colorize_field_value("Zpool", "tank: 1.2 / 4.0 TB (ONLINE)"),
            "tank: 1.2 / 4.0 TB (\x1b[32mONLINE\x1b[39m)"
        );
        assert_eq!(
            colorize_field_value("Zpool", "tank: 1.2 / 4.0 TB (DEGRADED)"),
            "tank: 1.2 / 4.0 TB (\x1b[33mDEGRADED\x1b[39m)"
        );
        assert_eq!(
            colorize_field_value("Zpool", "tank: 1.2 / 4.0 TB (FAULTED)"),
            "tank: 1.2 / 4.0 TB (\x1b[31mFAULTED\x1b[39m)"
        );

        // Security
        assert_eq!(
            colorize_field_value("Security", "Secure Boot (On), SELinux (Enforcing)"),
            "Secure Boot (\x1b[32mOn\x1b[39m), SELinux (\x1b[32mEnforcing\x1b[39m)"
        );
        assert_eq!(
            colorize_field_value("Security", "Secure Boot (Off), SELinux (Permissive)"),
            "Secure Boot (\x1b[31mOff\x1b[39m), SELinux (\x1b[33mPermissive\x1b[39m)"
        );

        // Top
        assert_eq!(
            colorize_field_value("Top", "firefox (100) - 42.0% CPU, 1.2 GiB"),
            "firefox (100) - \x1b[32m42.0%\x1b[39m CPU, 1.2 GiB"
        );
    }

    #[test]
    fn test_colorize_field_value_composes_with_theme_and_strip_sgr() {
        let theme = Theme::neutral();
        let raw = "79% (20m until full, charging, 97% health) [ASUSTeK ASUS Battery]";
        let colored = colorize_field_value("Battery", raw);
        let themed = theme.color_value(&colored);

        // Stripping SGR restores the exact original string and preserves visible column width.
        assert_eq!(strip_sgr(&themed), raw);
        assert_eq!(visible_len(&themed), visible_len(raw));

        // Every nested `\x1b[39m` inside `colored` is followed by the outer theme value prefix
        // (`\x1b[38;2;255;255;255m`) so the brackets, parens, and surrounding words stay themed.
        assert!(themed.contains("\x1b[32m79%\x1b[39m\x1b[38;2;255;255;255m (20m until full, "));
        assert!(themed.contains("\x1b[32mcharging\x1b[39m\x1b[38;2;255;255;255m, "));
        assert!(themed.contains("\x1b[32m97%\x1b[39m\x1b[38;2;255;255;255m health)"));
    }

    #[test]
    fn test_resolve_theme_cli_precedence_over_custom_theme() {
        use crate::config::CustomTheme;
        use owo_colors::Rgb;

        let custom_cfg = Config {
            theme: Some("custom".to_string()),
            custom_theme: Some(CustomTheme {
                label_color: Some("#123456".to_string()),
                value_color: Some("#abcdef".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };

        // Without CLI override, custom_theme applies over config theme.
        let resolved = resolve_theme(None, &custom_cfg);
        assert_eq!(resolved.label_color, Rgb(0x12, 0x34, 0x56));
        assert_eq!(resolved.value_color, Rgb(0xab, 0xcd, 0xef));

        // Partial custom_theme over a built-in config theme preserves both when CLI is omitted.
        let partial_cfg = Config {
            theme: Some("catppuccin-mocha".to_string()),
            custom_theme: Some(CustomTheme {
                label_color: Some("#123456".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let resolved_partial = resolve_theme(None, &partial_cfg);
        assert_eq!(resolved_partial.label_color, Rgb(0x12, 0x34, 0x56));
        assert_eq!(
            resolved_partial.value_color,
            Theme::catppuccin_mocha().value_color
        );

        // Passing --theme <builtin> ignores config.custom_theme so the requested theme wins.
        let solarized = resolve_theme(Some("solarized-dark"), &custom_cfg);
        let expected_solarized = Theme::solarized_dark();
        assert_eq!(solarized.label_color, expected_solarized.label_color);
        assert_eq!(solarized.value_color, expected_solarized.value_color);
        assert_eq!(
            solarized.separator_color,
            expected_solarized.separator_color
        );

        // Passing --theme custom / CUSTOM preserves config.custom_theme.
        for cli_val in ["custom", "CUSTOM"] {
            let resolved_custom = resolve_theme(Some(cli_val), &custom_cfg);
            assert_eq!(resolved_custom.label_color, Rgb(0x12, 0x34, 0x56));
            assert_eq!(resolved_custom.value_color, Rgb(0xab, 0xcd, 0xef));
        }
    }

    #[test]
    fn test_canonical_display_order_matches_registry() {
        let mut seen = std::collections::HashSet::new();
        for &key in CANONICAL_DISPLAY_ORDER {
            assert!(
                seen.insert(key),
                "duplicate key in CANONICAL_DISPLAY_ORDER: {key}"
            );
        }
        let registry: std::collections::HashSet<&str> = fields::all_keys().into_iter().collect();
        assert_eq!(
            seen, registry,
            "CANONICAL_DISPLAY_ORDER drifted from src/fields.rs"
        );
        assert_eq!(CANONICAL_DISPLAY_ORDER[0], "host");
    }

    #[test]
    fn test_colors_palette_rows_width_and_strip_sgr() {
        let mut rows = Vec::new();
        emit_colors_lines(&mut rows, &Theme::neutral());
        assert_eq!(rows.len(), 2);
        assert_eq!(visible_len(&rows[0]), 32);
        assert_eq!(visible_len(&rows[1]), 32);

        for code in 30..=37 {
            assert!(
                rows[0].contains(&format!("\x1b[{code}m███")),
                "missing SGR {code} swatch in row 0"
            );
        }
        for code in 90..=97 {
            assert!(
                rows[1].contains(&format!("\x1b[{code}m███")),
                "missing SGR {code} swatch in row 1"
            );
        }

        let blocks = "███".repeat(8);
        assert_eq!(strip_sgr(&rows[0]), format!("Colors: {blocks}"));
        assert_eq!(strip_sgr(&rows[1]), format!("{}{blocks}", " ".repeat(8)));
    }

    #[test]
    fn test_progress_bar_extraction_and_rendering() {
        let mem = extract_bar_percentage("Memory Usage", "12.3 GiB / 32.0 GiB (38.4%)").unwrap();
        assert!(matches!(mem.0, PctKind::Usage));
        assert!((mem.1 - 38.4).abs() < 1e-6);

        let swap = extract_bar_percentage("Swap", "0 B / 8.0 GiB (0%)").unwrap();
        assert!((swap.1 - 0.0).abs() < 1e-6);

        let disk = extract_bar_percentage(
            "Disk",
            "/mnt/100%data (btrfs): 120.5 GiB / 950.0 GiB (12.7%)",
        )
        .unwrap();
        assert!((disk.1 - 12.7).abs() < 1e-6);

        let cpu = extract_bar_percentage("CPU Usage", "87.5% (16 cores)").unwrap();
        assert!(matches!(cpu.0, PctKind::Usage));
        assert!((cpu.1 - 87.5).abs() < 1e-6);

        let bat = extract_bar_percentage("Battery", "85% (discharging, 96% health)").unwrap();
        assert!(matches!(bat.0, PctKind::HealthOrSignal));
        assert!((bat.1 - 85.0).abs() < 1e-6);

        let gpu_u = extract_bar_percentage("GPU Usage", "42% (VRAM: 2.0 / 8.0 GiB, 25%)").unwrap();
        assert!(matches!(gpu_u.0, PctKind::Usage));
        assert!((gpu_u.1 - 42.0).abs() < 1e-6);

        let gpu_vram = extract_bar_percentage("GPU Usage", "VRAM: 2.0 / 16.0 GiB (13%)").unwrap();
        assert!(matches!(gpu_vram.0, PctKind::Usage));
        assert!((gpu_vram.1 - 13.0).abs() < 1e-6);

        assert!(extract_bar_percentage("OS", "Fedora Linux").is_none());

        for (pct, expected_stripped) in [
            (-5.0, "[░░░░░░░░░░]"),
            (0.0, "[░░░░░░░░░░]"),
            (50.0, "[█████░░░░░]"),
            (100.0, "[██████████]"),
            (120.0, "[██████████]"),
            (f64::NAN, "[░░░░░░░░░░]"),
        ] {
            let rendered = render_progress_bar(pct, PctKind::Usage);
            assert_eq!(strip_sgr(&rendered), expected_stripped);
            assert_eq!(visible_len(&rendered), 12);
        }

        assert!(render_progress_bar(20.0, PctKind::Usage).contains("\x1b[32m"));
        assert!(render_progress_bar(85.0, PctKind::Usage).contains("\x1b[31m"));
        assert!(render_progress_bar(85.0, PctKind::HealthOrSignal).contains("\x1b[32m"));
        assert!(render_progress_bar(15.0, PctKind::HealthOrSignal).contains("\x1b[31m"));

        let with_bar = append_progress_bar(
            "Memory Usage",
            "16.0 GiB / 32.0 GiB (50.0%)",
            "16.0 GiB / 32.0 GiB (50.0%)".to_string(),
        );
        assert!(strip_sgr(&with_bar).contains("[█████░░░░░]"));
        assert_eq!(
            append_progress_bar("OS", "Linux", "Linux".to_string()),
            "Linux"
        );
    }

    #[test]
    fn test_plan_layout_with_position_variants() {
        let left = plan_layout_with_position(&[40; 10], 15, 24, 100, true, LogoPosition::Left);
        assert!(left.side_by_side);
        assert_eq!(left.logo_column, 0);
        assert_eq!(left.info_column, 27);
        assert_eq!(left.text_column_width, 73);

        let left_narrow =
            plan_layout_with_position(&[40; 10], 15, 24, 94, true, LogoPosition::Left);
        assert!(!left_narrow.side_by_side);

        let left_cramped =
            plan_layout_with_position(&[40; 10], 15, 50, 96, true, LogoPosition::Left);
        assert!(!left_cramped.side_by_side);

        let top = plan_layout_with_position(&[40; 10], 15, 24, 180, true, LogoPosition::Top);
        assert!(!top.side_by_side);
        assert_eq!(top.logo_column, 0);
        assert_eq!(top.info_column, 0);
    }

    #[test]
    fn test_left_logo_composition_and_graphical_helpers() {
        assert_eq!(
            compose_left_side_by_side_row("\x1b[36m##\x1b[0m", "OS: Fedora", 10),
            "\x1b[36m##\x1b[0m        OS: Fedora"
        );
        assert_eq!(
            compose_left_side_by_side_row("", "Net: eth0", 10),
            "          Net: eth0"
        );
        assert_eq!(compose_left_side_by_side_row("##", "", 10), "##");

        assert_eq!(graphical_left_side_by_side_prelude(0), "\r\x1b7");
        assert_eq!(
            graphical_left_side_by_side_prelude(12),
            format!("{}\x1b[12A\r\x1b7", "\n".repeat(12))
        );

        assert_eq!(
            format_graphical_left_row("OS: Fedora", 31),
            "\x1b[31COS: Fedora"
        );
        assert_eq!(format_graphical_left_row("", 31), "");
        assert_eq!(format_graphical_left_row("OS: Fedora", 0), "OS: Fedora");
    }

    #[test]
    fn test_canonical_display_order_sections_are_contiguous() {
        let mut seen_sections = std::collections::HashSet::new();
        let mut last_section: Option<&'static str> = None;

        for &key in CANONICAL_DISPLAY_ORDER {
            let section = fields::field_section(key);
            if last_section != Some(section) {
                assert!(
                    seen_sections.insert(section),
                    "section {section:?} appeared non-contiguously at key {key:?}"
                );
                last_section = Some(section);
            }
        }
    }

    #[test]
    fn test_render_frame_sections_headers_and_empty_omission() {
        use clap::Parser;

        let mut info = crate::json::tests::sample_system_info();
        info.battery = None;
        info.power_adapter = None;
        info.power_profile = None;

        let cli = Cli::try_parse_from([
            "retch",
            "--no-logo",
            "--full",
            "--sections",
            "--color=never",
        ])
        .unwrap();
        let cfg = Config::default().merge_with_cli(&cli);
        let frame = render_frame(&info, &cli, &cfg).unwrap();
        let plain = String::from_utf8(frame.bytes).unwrap();
        assert!(!frame.is_graphical);
        assert!(!frame.is_kitty);
        assert!(!plain.contains('\x1b'));
        assert!(plain.contains("── System ──"));
        assert!(plain.contains("── Hardware ──"));
        assert!(plain.contains("── Network ──"));
        assert!(
            !plain.contains("── Power ──"),
            "empty Power section header should be omitted:\n{plain}"
        );

        let cli_color = Cli::try_parse_from([
            "retch",
            "--no-logo",
            "--short",
            "--sections",
            "--color=always",
        ])
        .unwrap();
        let cfg_color = Config::default().merge_with_cli(&cli_color);
        let colored_frame = render_frame(&info, &cli_color, &cfg_color).unwrap();
        let colored_raw = String::from_utf8(colored_frame.bytes).unwrap();
        assert!(colored_raw.contains('\x1b'));
        let stripped = strip_sgr(&colored_raw);
        assert!(stripped.contains("── System ──"));
        assert!(stripped.contains("── Memory ──"));
        assert!(!stripped.contains("── Environment ──"));
    }

    #[test]
    fn test_render_frame_with_options_sparklines_footer_and_overrides() {
        use clap::Parser;

        let mut info = crate::json::tests::sample_system_info();
        info.memory = "8.0 GiB / 32.0 GiB (25.0%)".into();
        info.cpu_usage = Some("4%".into());
        info.disks = vec!["/home (btrfs): 180.0 GB free / 200.0 GB (10%)".into()];
        info.disk_io = vec!["nvme0n1 R: 1.0 MB/s W: 0 B/s".into()];
        info.net_io = vec!["wlan0 RX: 10.0 KB/s TX: 2.0 KB/s".into()];

        let mut history = crate::watch::WatchHistory::default();
        history.record_snapshot(&info);
        // Single snapshot must not render a 1-char sparkline yet.
        let cli_bars = Cli::try_parse_from([
            "retch",
            "--no-logo",
            "--bars",
            "--fields",
            "cpu-usage,gpu-usage,memory,disk,disk-io,net-io",
            "--color=always",
        ])
        .unwrap();
        let cfg_bars = Config::default().merge_with_cli(&cli_bars);
        let tick1 = render_frame_with_options(
            &info,
            &cli_bars,
            &cfg_bars,
            &RenderOptions {
                sparklines: Some(&history),
                ..Default::default()
            },
        )
        .unwrap();
        let tick1_plain = strip_sgr(&String::from_utf8(tick1.bytes).unwrap());
        for line in tick1_plain.lines() {
            assert!(
                !line
                    .trim_end()
                    .ends_with(|c: char| ('▁'..='█').contains(&c)),
                "single snapshot should not emit trailing sparkline: {line:?}"
            );
        }

        // Second snapshot enables sparklines on percentage and I/O lines.
        let mut info2 = info.clone();
        info2.cpu_usage = Some("84%".into());
        info2.gpu_usage = vec!["72% (VRAM: 4.0 / 8.0 GiB, 50%)".into()];
        info2.memory = "16.0 GiB / 32.0 GiB (50.0%)".into();
        info2.disks = vec![
            "/ (btrfs): 40.0 GB free / 100.0 GB (60%)".into(),
            "/home (btrfs): 40.0 GB free / 200.0 GB (80%)".into(),
        ];
        info2.disk_io = vec!["nvme0n1 R: 4.0 MB/s W: 0 B/s".into()];
        info2.net_io = vec!["wlan0 RX: 40.0 KB/s TX: 0 B/s".into()];
        history.record_snapshot(&info2);

        let override_sel = fields::FieldSelection {
            fields: vec![
                "cpu-usage".into(),
                "gpu-usage".into(),
                "memory".into(),
                "disk".into(),
                "disk-io".into(),
                "net-io".into(),
            ],
            custom_order: true,
        };
        let footer = "watch 2s · telemetry · PAUSED · [p]resume [r]efresh [m]ode [q]uit";
        let frame_colored = render_frame_with_options(
            &info2,
            &cli_bars,
            &cfg_bars,
            &RenderOptions {
                mode_override: Some(Mode::Long),
                selection_override: Some(&override_sel),
                sparklines: Some(&history),
                footer: Some(footer),
                footer_paused: true,
            },
        )
        .unwrap();
        let colored_str = String::from_utf8(frame_colored.bytes).unwrap();
        assert!(colored_str.contains('\x1b'));
        let stripped = strip_sgr(&colored_str);
        assert!(stripped.contains("84% [████████░░] ▁▇"), "got:\n{stripped}");
        assert!(
            stripped.contains("72% (VRAM: 4.0 / 8.0 GiB, 50%) [███████░░░] ▃▆"),
            "got:\n{stripped}"
        );
        assert!(
            stripped.contains("16.0 GiB / 32.0 GiB (50.0%) [█████░░░░░] ▃▅"),
            "got:\n{stripped}"
        );
        assert!(
            stripped.contains("/ (btrfs): 40.0 GB free / 100.0 GB (60%) [██████░░░░]\n"),
            "single-sample mount should not gain another mount's sparkline:\n{stripped}"
        );
        assert!(
            stripped.contains("/home (btrfs): 40.0 GB free / 200.0 GB (80%) [████████░░] ▂▇"),
            "got:\n{stripped}"
        );
        assert!(
            stripped.contains("nvme0n1 R: 4.0 MB/s W: 0 B/s ▃█"),
            "got:\n{stripped}"
        );
        assert!(
            stripped.contains("wlan0 RX: 40.0 KB/s TX: 0 B/s ▃█"),
            "got:\n{stripped}"
        );
        assert!(stripped.contains(footer));

        // Plain `--color=never` strips all SGR codes cleanly and keeps sparklines/footer.
        let cli_plain = Cli::try_parse_from([
            "retch",
            "--no-logo",
            "--bars",
            "--fields",
            "cpu-usage,disk-io",
            "--color=never",
        ])
        .unwrap();
        let cfg_plain = Config::default().merge_with_cli(&cli_plain);
        let frame_plain = render_frame_with_options(
            &info2,
            &cli_plain,
            &cfg_plain,
            &RenderOptions {
                sparklines: Some(&history),
                footer: Some(footer),
                footer_paused: true,
                ..Default::default()
            },
        )
        .unwrap();
        let plain_str = String::from_utf8(frame_plain.bytes).unwrap();
        assert!(!plain_str.contains('\x1b'));
        assert!(plain_str.contains("▁▇"));
        assert!(plain_str.contains("▃█"));
        assert!(plain_str.contains(footer));

        // Without `--bars`, sparklines are omitted even when `history` is populated.
        let cli_no_bars =
            Cli::try_parse_from(["retch", "--no-logo", "--fields", "cpu-usage,disk-io"]).unwrap();
        let cfg_no_bars = Config::default().merge_with_cli(&cli_no_bars);
        let frame_no_bars = render_frame_with_options(
            &info2,
            &cli_no_bars,
            &cfg_no_bars,
            &RenderOptions {
                sparklines: Some(&history),
                ..Default::default()
            },
        )
        .unwrap();
        let no_bars_str = String::from_utf8(frame_no_bars.bytes).unwrap();
        assert!(!no_bars_str.contains("▁▇"));
        assert!(!no_bars_str.contains("▃█"));
    }
}
