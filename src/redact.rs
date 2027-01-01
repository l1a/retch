// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Redaction of identifying fields for `--private` / `--redact`.
//!
//! Strips or replaces hostnames, usernames, local/public IP addresses, Wi-Fi SSIDs,
//! DNS domains/servers, weather locations, and home-directory usernames in wallpaper paths
//! consistently across both terminal display and `--json`.

use crate::fetch::SystemInfo;

const REDACTED: &str = "<redacted>";

/// Redact or omit identifying details from a collected [`SystemInfo`] snapshot.
pub fn redact_info(info: &mut SystemInfo) {
    if info.hostname.is_some() {
        info.hostname = Some(REDACTED.to_string());
    }
    if info.current_user.is_some() {
        info.current_user = Some(REDACTED.to_string());
    }
    info.public_ip = None;
    info.local_ip = None;
    info.domain = None;
    info.domain_search.clear();
    info.dns.clear();

    for net in &mut info.networks {
        net.line = redact_net_line(&net.line);
    }
    if let Some(wifi) = info.wifi.take() {
        info.wifi = Some(redact_wifi(&wifi));
    }
    if let Some(weather) = info.weather.take() {
        info.weather = Some(redact_weather(&weather));
    }
    if let Some(wallpaper) = info.wallpaper.take() {
        info.wallpaper = Some(redact_home_path(&wallpaper));
    }
}

/// Mask the `" (<ips>)"` segment in a formatted [`NetworkInterface::line`](retch_sysinfo::network::NetworkInterface::line)
/// while keeping interface name, colorized status, and RX/TX byte counters.
pub(crate) fn redact_net_line(line: &str) -> String {
    let Some((prefix, rest)) = line.split_once(" [") else {
        return line.to_string();
    };
    if prefix.ends_with(')') {
        if let Some((iface, _ips)) = prefix.rsplit_once(" (") {
            return format!("{iface} ({REDACTED}) [{rest}");
        }
    }
    line.to_string()
}

fn looks_like_wifi_metrics(inner: &str) -> bool {
    inner.contains("Hz")
        || inner.contains("bps")
        || inner.contains("Bit/s")
        || inner.contains("dBm")
        || inner.contains("Wi-Fi")
        || inner.contains("ch ")
        || inner.contains('↓')
        || inner.contains('↑')
}

/// Split a trailing balanced parenthesized group (`"prefix (inner)"` -> `Some(("prefix ", "inner"))`),
/// handling nested parentheses such as macOS `"802.11ax (Wi-Fi 6), ..."`.
fn split_trailing_balanced_parens(s: &str) -> Option<(&str, &str)> {
    if !s.ends_with(')') {
        return None;
    }
    let mut depth = 0usize;
    for (idx, ch) in s.char_indices().rev() {
        match ch {
            ')' => depth += 1,
            '(' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    let prefix = &s[..idx];
                    let inner = &s[idx + 1..s.len() - 1];
                    return Some((prefix, inner));
                }
            }
            _ => {}
        }
    }
    None
}

/// Check whether a parenthesized suffix matches a genuine Wi-Fi metrics group.
///
/// Only macOS CoreWLAN's leading `"802.11<mode> (Wi-Fi <gen>)"` tag may contain nested parens;
/// all other nested-paren groups fail closed so SSIDs containing metric-like text cannot leak.
fn is_valid_wifi_metrics(inner: &str) -> bool {
    if inner.contains('(') || inner.contains(')') {
        let Some(rest) = inner.strip_prefix("802.11") else {
            return false;
        };
        let Some((phy_suffix, after_open)) = rest.split_once(" (Wi-Fi ") else {
            return false;
        };
        if phy_suffix.is_empty() || !phy_suffix.bytes().all(|b| b.is_ascii_alphanumeric()) {
            return false;
        }
        let Some((gen_tag, tail)) = after_open.split_once(')') else {
            return false;
        };
        if gen_tag.is_empty()
            || !gen_tag.bytes().all(|b| b.is_ascii_alphanumeric())
            || tail.contains('(')
            || tail.contains(')')
        {
            return false;
        }
        return tail.is_empty() || tail.starts_with(", ");
    }
    looks_like_wifi_metrics(inner)
}

/// Mask the SSID in a formatted `wifi` string while keeping hardware model, interface tag,
/// and link metrics (`"(5 GHz, 866 Mbps)"`, including macOS `"802.11ax (Wi-Fi 6), ..."`) intact.
pub(crate) fn redact_wifi(wifi: &str) -> String {
    let (prefix, conn) = match wifi.find("] - ") {
        Some(idx) => (Some(&wifi[..=idx]), &wifi[idx + 4..]),
        None => (None, wifi),
    };
    let redacted_conn = if let Some((ssid_prefix, inner)) = split_trailing_balanced_parens(conn) {
        if ssid_prefix.ends_with(' ') && is_valid_wifi_metrics(inner) {
            format!("{REDACTED} ({inner})")
        } else {
            REDACTED.to_string()
        }
    } else {
        REDACTED.to_string()
    };
    match prefix {
        Some(hw) => format!("{hw} - {redacted_conn}"),
        None => redacted_conn,
    }
}

/// Replace the location prefix before `": "` in a `weather` string with `"<redacted>"`.
pub(crate) fn redact_weather(weather: &str) -> String {
    match weather.split_once(": ") {
        Some((_location, conditions)) => format!("{REDACTED}: {conditions}"),
        None => REDACTED.to_string(),
    }
}

/// Mask usernames following `/home/`, `/Users/`, or `\Users\` in a path or URI.
pub(crate) fn redact_home_path(path: &str) -> String {
    let prefixes = ["/home/", "/users/", "\\users\\"];
    let mut out = String::with_capacity(path.len());
    let mut i = 0;

    while i < path.len() {
        let rest = &path[i..];
        let matched = prefixes.iter().find(|p| {
            rest.len() >= p.len()
                && rest.is_char_boundary(p.len())
                && rest[..p.len()].eq_ignore_ascii_case(p)
        });
        if let Some(p) = matched {
            out.push_str(&rest[..p.len()]);
            i += p.len();
            let after = &path[i..];
            let seg_len = after.find(['/', '\\']).unwrap_or(after.len());
            if seg_len > 0 {
                out.push_str(REDACTED);
                i += seg_len;
            }
            continue;
        }
        if let Some(ch) = rest.chars().next() {
            out.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use retch_sysinfo::network::NetworkInterface;

    #[test]
    fn redact_net_line_masks_ips_and_preserves_status_and_counters() {
        let up = "wlp0s20f3 (10.10.1.78, fd5f::1) [\x1b[32mUp\x1b[39m] RX: 89.5 MB TX: 80.6 MB";
        assert_eq!(
            redact_net_line(up),
            "wlp0s20f3 (<redacted>) [\x1b[32mUp\x1b[39m] RX: 89.5 MB TX: 80.6 MB"
        );

        let down = "eth0 [\x1b[31mDown\x1b[39m] RX: 0 B TX: 0 B";
        assert_eq!(redact_net_line(down), down);

        let parens_in_name = "Adapter (Rev 2) (192.168.1.5) [\x1b[32mUp\x1b[39m] RX: 1 B TX: 2 B";
        assert_eq!(
            redact_net_line(parens_in_name),
            "Adapter (Rev 2) (<redacted>) [\x1b[32mUp\x1b[39m] RX: 1 B TX: 2 B"
        );
    }

    #[test]
    fn redact_wifi_masks_ssid_across_formats() {
        assert_eq!(
            redact_wifi("Intel AX210 [wlan0] - HomeNet (Wi-Fi 6E, 6 GHz, 1200 Mbps)"),
            "Intel AX210 [wlan0] - <redacted> (Wi-Fi 6E, 6 GHz, 1200 Mbps)"
        );
        assert_eq!(
            redact_wifi("Intel AX210 [wlan0] - Guest - 5G (5 GHz)"),
            "Intel AX210 [wlan0] - <redacted> (5 GHz)"
        );
        assert_eq!(
            redact_wifi("[wlan0] - Cafe (Guest)"),
            "[wlan0] - <redacted>"
        );
        assert_eq!(redact_wifi("Home - 5G (5 GHz)"), "<redacted> (5 GHz)");
        assert_eq!(
            redact_wifi("Joe's Cafe - Guest (802.11ax, 866 Mbps)"),
            "<redacted> (802.11ax, 866 Mbps)"
        );
        assert_eq!(redact_wifi("Family - 5GHz"), "<redacted>");
        assert_eq!(redact_wifi("SecretSSID (5 GHz)"), "<redacted> (5 GHz)");
        assert_eq!(redact_wifi("SecretSSID"), "<redacted>");
        assert_eq!(
            redact_wifi("Intel AX210 [wlan0] - HomeNet (802.11ax, 5 GHz ch149 160MHz, ↓2402 / ↑1729 Mbps, -48 dBm / 100%)"),
            "Intel AX210 [wlan0] - <redacted> (802.11ax, 5 GHz ch149 160MHz, ↓2402 / ↑1729 Mbps, -48 dBm / 100%)"
        );
        assert_eq!(
            redact_wifi("Apple Wi-Fi [en0] - HomeNet (802.11ax (Wi-Fi 6), 5 GHz ch149 160MHz, ↑2400 Mbps, -50 dBm / 100%)"),
            "Apple Wi-Fi [en0] - <redacted> (802.11ax (Wi-Fi 6), 5 GHz ch149 160MHz, ↑2400 Mbps, -50 dBm / 100%)"
        );
        assert_eq!(
            redact_wifi("Apple Wi-Fi [en0] - HomeNet (802.11ax (Wi-Fi 6E), 6 GHz ch37 160MHz, ↑2400 Mbps, -46 dBm / 100%)"),
            "Apple Wi-Fi [en0] - <redacted> (802.11ax (Wi-Fi 6E), 6 GHz ch37 160MHz, ↑2400 Mbps, -46 dBm / 100%)"
        );
        assert_eq!(
            redact_wifi("Intel AX210 [wlan0] - Cafe (Guest) (5 GHz, 160MHz, -52 dBm / 96%)"),
            "Intel AX210 [wlan0] - <redacted> (5 GHz, 160MHz, -52 dBm / 96%)"
        );
        assert_eq!(
            redact_wifi("[wlan0] - Connected (802.11ax, 5 GHz ch149 160MHz, -48 dBm / 100%)"),
            "[wlan0] - <redacted> (802.11ax, 5 GHz ch149 160MHz, -48 dBm / 100%)"
        );
        // Fail closed on parenthesized SSIDs and nested-paren SSIDs without separate metrics.
        assert_eq!(redact_wifi("[wlan0] - (Home 5GHz)"), "[wlan0] - <redacted>");
        assert_eq!(redact_wifi("(Guest Wi-Fi)"), "<redacted>");
        assert_eq!(
            redact_wifi("[wlan0] - Coffee (Fast (5 GHz))"),
            "[wlan0] - <redacted>"
        );
        assert_eq!(
            redact_wifi("[wlan0] - Office (Guest (Wi-Fi))"),
            "[wlan0] - <redacted>"
        );
        assert_eq!(
            redact_wifi("[wlan0] - Coffee (802.11ax (Wi-Fi 6) Guest)"),
            "[wlan0] - <redacted>"
        );
    }

    #[test]
    fn redact_weather_and_home_paths() {
        assert_eq!(
            redact_weather("Santa Barbara, California: ☀️ 67°F"),
            "<redacted>: ☀️ 67°F"
        );
        assert_eq!(redact_weather("67°F"), "<redacted>");

        assert_eq!(
            redact_home_path("/home/alice/Pictures/wall.png"),
            "/home/<redacted>/Pictures/wall.png"
        );
        assert_eq!(
            redact_home_path("file:///Users/Bob/Desktop/bg.jpg"),
            "file:///Users/<redacted>/Desktop/bg.jpg"
        );
        assert_eq!(
            redact_home_path(r"C:\Users\charlie\Pictures\img.png"),
            r"C:\Users\<redacted>\Pictures\img.png"
        );
        assert_eq!(
            redact_home_path("/usr/share/backgrounds/default.png"),
            "/usr/share/backgrounds/default.png"
        );
    }

    #[test]
    fn redact_info_clears_and_masks_all_identifying_fields() {
        let mut info = SystemInfo::default();
        info.os = "Fedora Linux 45".into();
        info.hostname = Some("my-laptop".into());
        info.arch = "x86_64".into();
        info.cpu = "CPU".into();
        info.cpu_cores = 8;
        info.cpu_core_info = "8C".into();
        info.memory = "1 GiB / 16 GiB".into();
        info.swap = "0 B / 0 B".into();
        info.uptime = "10s".into();
        info.processes = 10;
        info.networks = vec![NetworkInterface::new(
            "wlan0",
            true,
            "wlan0 (192.168.1.10) [Up] RX: 1 MB TX: 2 MB",
        )];
        info.boot_time = "2026-12-02".into();
        info.users = 1;
        info.current_user = Some("alice".into());
        info.local_ip = Some("192.168.1.10".into());
        info.public_ip = Some("203.0.113.9".into());
        info.active_interface = Some("wlan0".into());
        info.wifi = Some("Intel [wlan0] - CorpNet (5 GHz)".into());
        info.weather = Some("Seattle, Washington: ☁️ 50°F".into());
        info.dns = vec!["10.0.0.1".into()];
        info.domain = Some("corp.internal".into());
        info.domain_search = vec!["corp.internal".into()];
        info.wallpaper = Some("/home/alice/wall.png".into());

        redact_info(&mut info);
        assert_eq!(info.hostname.as_deref(), Some("<redacted>"));
        assert_eq!(info.current_user.as_deref(), Some("<redacted>"));
        assert!(info.public_ip.is_none());
        assert!(info.local_ip.is_none());
        assert!(info.domain.is_none());
        assert!(info.domain_search.is_empty());
        assert!(info.dns.is_empty());
        assert_eq!(
            info.networks[0].line,
            "wlan0 (<redacted>) [Up] RX: 1 MB TX: 2 MB"
        );
        assert_eq!(
            info.wifi.as_deref(),
            Some("Intel [wlan0] - <redacted> (5 GHz)")
        );
        assert_eq!(info.weather.as_deref(), Some("<redacted>: ☁️ 50°F"));
        assert_eq!(info.wallpaper.as_deref(), Some("/home/<redacted>/wall.png"));
    }
}
