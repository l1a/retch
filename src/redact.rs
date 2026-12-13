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

/// Mask the SSID in a formatted `wifi` string while keeping hardware model, interface tag,
/// and link metrics (`"(5 GHz, 866 Mbps)"`, etc.) intact.
pub(crate) fn redact_wifi(wifi: &str) -> String {
    let (prefix, conn) = match wifi.find("] - ") {
        Some(idx) => (Some(&wifi[..=idx]), &wifi[idx + 4..]),
        None => (None, wifi),
    };
    let redacted_conn = if conn.ends_with(')') {
        if let Some((_ssid, metrics)) = conn.rsplit_once(" (") {
            let inner = &metrics[..metrics.len() - 1];
            if looks_like_wifi_metrics(inner) {
                format!("{REDACTED} ({inner})")
            } else {
                REDACTED.to_string()
            }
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
        let mut info = SystemInfo {
            os: "Fedora Linux 45".into(),
            kernel: None,
            hostname: Some("my-laptop".into()),
            arch: "x86_64".into(),
            cpu: "CPU".into(),
            cpu_cores: 8,
            cpu_core_info: "8C".into(),
            memory: "1 GiB / 16 GiB".into(),
            swap: "0 B / 0 B".into(),
            uptime: "10s".into(),
            processes: 10,
            load_avg: None,
            disks: vec![],
            temps: vec![],
            networks: vec![NetworkInterface {
                name: "wlan0".into(),
                is_up: true,
                line: "wlan0 (192.168.1.10) [Up] RX: 1 MB TX: 2 MB".into(),
            }],
            boot_time: "2026-12-02".into(),
            battery: None,
            shell: None,
            terminal: None,
            desktop: None,
            cpu_freq: None,
            users: 1,
            gpu: vec![],
            packages: None,
            current_user: Some("alice".into()),
            local_ip: Some("192.168.1.10".into()),
            public_ip: Some("203.0.113.9".into()),
            active_interface: Some("wlan0".into()),
            motherboard: None,
            bios: None,
            displays: vec![],
            audio: None,
            wifi: Some("Intel [wlan0] - CorpNet (5 GHz)".into()),
            bluetooth: None,
            ui_theme: None,
            icons: None,
            cursor: None,
            font: None,
            terminal_font: None,
            camera: vec![],
            gamepad: vec![],
            cpu_cache: None,
            cpu_usage: None,
            physical_disks: vec![],
            vulkan: None,
            opengl: None,
            opencl: None,
            disk_io: vec![],
            net_io: vec![],
            physical_memory: None,
            init_system: None,
            chassis: None,
            locale: None,
            bootmgr: None,
            editor: None,
            weather: Some("Seattle, Washington: ☁️ 50°F".into()),
            wm: None,
            dns: vec!["10.0.0.1".into()],
            domain: Some("corp.internal".into()),
            domain_search: vec!["corp.internal".into()],
            terminal_size: None,
            btrfs: vec![],
            zpool: vec![],
            login_manager: None,
            brightness: None,
            power_adapter: None,
            keyboard: vec![],
            mouse: vec![],
            tpm: None,
            media: None,
            player: None,
            wm_theme: None,
            wallpaper: Some("/home/alice/wall.png".into()),
            terminal_theme: None,
            virtualization: None,
            security: None,
            datetime: None,
            top: vec![],
            codec: None,
            power_profile: None,
            gpu_usage: vec![],
            npu: vec![],
        };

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
