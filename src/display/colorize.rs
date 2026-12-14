// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! ANSI SGR stripping, terminal text sanitization, field colorization, bars, and sparklines.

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
pub(super) fn sgr_green(s: &str) -> String {
    format!("\x1b[32m{s}\x1b[39m")
}

/// Wrap `s` in standard SGR yellow (`\x1b[33m...\x1b[39m`).
pub(super) fn sgr_yellow(s: &str) -> String {
    format!("\x1b[33m{s}\x1b[39m")
}

/// Wrap `s` in standard SGR red (`\x1b[31m...\x1b[39m`).
pub(super) fn sgr_red(s: &str) -> String {
    format!("\x1b[31m{s}\x1b[39m")
}

/// Wrap `s` in standard SGR cyan (`\x1b[36m...\x1b[39m`).
pub(super) fn sgr_cyan(s: &str) -> String {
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
pub(super) fn find_percentage_tokens(s: &str, allow_top_level: bool) -> Vec<(usize, usize, f64)> {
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
pub(super) fn colorize_percentages(s: &str, kind: PctKind, allow_top_level: bool) -> String {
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
        "CPU Usage" | "GPU Usage" | "NPU Usage" => find_percentage_tokens(raw_value, true)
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
pub(super) fn render_progress_bar(percent: f64, kind: PctKind) -> String {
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
pub(super) fn append_progress_bar(label: &str, raw_value: &str, colored_value: String) -> String {
    match extract_bar_percentage(label, raw_value) {
        Some((kind, pct)) => format!("{colored_value} {}", render_progress_bar(pct, kind)),
        None => colored_value,
    }
}

/// Append a Unicode history sparkline to `rendered` when `--bars` is active during `--watch`.
pub(super) fn append_sparkline(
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
        "gpu-usage" | "npu-usage" => {
            let Some((kind, pct)) = extract_bar_percentage(label, raw_value) else {
                return rendered;
            };
            let series_key = format!("{key}:{line_idx}");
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
pub(super) fn parse_sensor_temp(trimmed: &str) -> Option<(f32, f32, &'static str)> {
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
pub(super) fn colorize_sensor_temp(s: &str) -> String {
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
pub(super) fn colorize_weather_temp(s: &str) -> String {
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
pub(super) fn colorize_battery_value(s: &str) -> String {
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
pub(super) fn colorize_bluetooth_value(s: &str) -> String {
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
pub(super) fn colorize_power_adapter_value(s: &str) -> String {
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
pub(super) fn colorize_player_value(s: &str) -> String {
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
pub(super) fn colorize_zpool_value(s: &str) -> String {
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
pub(super) fn colorize_security_value(s: &str) -> String {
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
pub(super) fn colorize_field_value(label: &str, value: &str) -> String {
    match label {
        "CPU Usage" | "GPU Usage" | "NPU Usage" => {
            colorize_percentages(value, PctKind::Usage, true)
        }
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
