// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Structured JSON output formatter (`--json`).
//!
//! Serializes only the active fields resolved by [`crate::fields::resolve_field_selection`],
//! matching terminal visibility and consolidation rules while stripping ANSI SGR sequences
//! and non-printable terminal control escapes from every emitted string.

use crate::display::{
    choose_net_line, consolidate_temps, for_each_selected_key, format_uptime, is_duplicate_wm,
    partition_net_lines, sanitize_terminal_text, strip_sgr,
};
use crate::fetch::SystemInfo;
use crate::fields::{FieldSelection, Mode};
use retch_sysinfo::network::NetworkInterface;
use serde_json::{Map, Value};

fn clean(s: &str) -> String {
    strip_sgr(&sanitize_terminal_text(s))
}

fn push_str(map: &mut Map<String, Value>, key: &str, value: &str) {
    let cleaned = clean(value);
    if !cleaned.is_empty() {
        map.insert(key.to_string(), Value::String(cleaned));
    }
}

fn push_opt_str(map: &mut Map<String, Value>, key: &str, value: Option<&str>) {
    if let Some(s) = value {
        push_str(map, key, s);
    }
}

fn push_vec(map: &mut Map<String, Value>, key: &str, values: &[String]) {
    let cleaned: Vec<Value> = values
        .iter()
        .map(|s| clean(s))
        .filter(|s| !s.is_empty())
        .map(Value::String)
        .collect();
    if !cleaned.is_empty() {
        map.insert(key.to_string(), Value::Array(cleaned));
    }
}

fn insert_json_field(map: &mut Map<String, Value>, key: &str, info: &SystemInfo, mode: Mode) {
    match key {
        "host" => push_opt_str(map, key, info.hostname.as_deref()),
        "os" => push_str(map, key, &info.os),
        "kernel" => push_opt_str(map, key, info.kernel.as_deref()),
        "domain" => push_opt_str(map, key, info.domain.as_deref()),
        "domain-search" => push_vec(map, key, &info.domain_search),
        "chassis" => push_opt_str(map, key, info.chassis.as_deref()),
        "init" => push_opt_str(map, key, info.init_system.as_deref()),
        "locale" => push_opt_str(map, key, info.locale.as_deref()),
        "arch" => push_str(map, key, &info.arch),
        "users" => {
            if info.users > 0 {
                map.insert(key.to_string(), Value::from(info.users));
            }
        }
        "packages" => push_opt_str(map, key, info.packages.as_deref()),
        "user" => push_opt_str(map, key, info.current_user.as_deref()),
        "uptime" => {
            if !info.uptime.is_empty() || !info.boot_time.is_empty() {
                let formatted = format!("{} since {}", format_uptime(&info.uptime), info.boot_time);
                push_str(map, key, &formatted);
            }
        }
        "cpu" => {
            if !info.cpu.is_empty() {
                let formatted = format!("{} ({})", info.cpu, info.cpu_core_info);
                push_str(map, key, &formatted);
            }
        }
        "cpu-freq" => push_opt_str(map, key, info.cpu_freq.as_deref()),
        "cpu-cache" => push_opt_str(map, key, info.cpu_cache.as_deref()),
        "cpu-usage" => push_opt_str(map, key, info.cpu_usage.as_deref()),
        "motherboard" => push_opt_str(map, key, info.motherboard.as_deref()),
        "bios" => push_opt_str(map, key, info.bios.as_deref()),
        "bootmgr" => push_opt_str(map, key, info.bootmgr.as_deref()),
        "tpm" => push_opt_str(map, key, info.tpm.as_deref()),
        "gpu" => push_vec(map, key, &info.gpu),
        "display" => push_vec(map, key, &info.displays),
        "vulkan" => push_opt_str(map, key, info.vulkan.as_deref()),
        "opengl" => push_opt_str(map, key, info.opengl.as_deref()),
        "opencl" => push_opt_str(map, key, info.opencl.as_deref()),
        "brightness" => push_opt_str(map, key, info.brightness.as_deref()),
        "audio" => push_opt_str(map, key, info.audio.as_deref()),
        "camera" => push_vec(map, key, &info.camera),
        "gamepad" => push_vec(map, key, &info.gamepad),
        "keyboard" => push_vec(map, key, &info.keyboard),
        "mouse" => push_vec(map, key, &info.mouse),
        "wifi" => push_opt_str(map, key, info.wifi.as_deref()),
        "bluetooth" => push_opt_str(map, key, info.bluetooth.as_deref()),
        "battery" => push_opt_str(map, key, info.battery.as_deref()),
        "power-adapter" => push_opt_str(map, key, info.power_adapter.as_deref()),
        "memory" => push_str(map, key, &info.memory),
        "phys-mem" => push_opt_str(map, key, info.physical_memory.as_deref()),
        "swap" => push_str(map, key, &info.swap),
        "procs" => {
            map.insert(key.to_string(), Value::from(info.processes));
        }
        "load" => push_opt_str(map, key, info.load_avg.as_deref()),
        "disk" => push_vec(map, key, &info.disks),
        "phys-disk" => push_vec(map, key, &info.physical_disks),
        "disk-io" => push_vec(map, key, &info.disk_io),
        "btrfs" => push_vec(map, key, &info.btrfs),
        "zpool" => push_vec(map, key, &info.zpool),
        "temp" => {
            if mode == Mode::Full {
                push_vec(map, key, &info.temps);
            } else {
                let consolidated = consolidate_temps(&info.temps);
                push_vec(map, key, &consolidated);
            }
        }
        "net" => {
            let active = info.active_interface.as_deref();
            let entries: Vec<&NetworkInterface> = if mode >= Mode::Long {
                let (active_nets, others) = partition_net_lines(&info.networks, active);
                active_nets.into_iter().chain(others).collect()
            } else {
                choose_net_line(&info.networks, active)
                    .into_iter()
                    .collect()
            };
            if !entries.is_empty() {
                let items: Vec<Value> = entries
                    .into_iter()
                    .map(|n| {
                        serde_json::json!({
                            "name": clean(&n.name),
                            "is_up": n.is_up,
                            "active": active == Some(n.name.as_str()),
                            "line": clean(&n.line),
                        })
                    })
                    .collect();
                map.insert(key.to_string(), Value::Array(items));
            }
        }
        "net-io" => push_vec(map, key, &info.net_io),
        "public-ip" => push_opt_str(map, key, info.public_ip.as_deref()),
        "dns" => push_vec(map, key, &info.dns),
        "shell" => push_opt_str(map, key, info.shell.as_deref()),
        "editor" => push_opt_str(map, key, info.editor.as_deref()),
        "terminal" => push_opt_str(map, key, info.terminal.as_deref()),
        "terminal-size" => push_opt_str(map, key, info.terminal_size.as_deref()),
        "desktop" => push_opt_str(map, key, info.desktop.as_deref()),
        "wm" => {
            if let Some(wm) = &info.wm {
                if !is_duplicate_wm(info, wm) {
                    push_str(map, key, wm);
                }
            }
        }
        "wm-theme" => push_opt_str(map, key, info.wm_theme.as_deref()),
        "wallpaper" => push_opt_str(map, key, info.wallpaper.as_deref()),
        "login-manager" => push_opt_str(map, key, info.login_manager.as_deref()),
        "player" => push_opt_str(map, key, info.player.as_deref()),
        "media" => push_opt_str(map, key, info.media.as_deref()),
        "theme" => push_opt_str(map, key, info.ui_theme.as_deref()),
        "icons" => push_opt_str(map, key, info.icons.as_deref()),
        "cursor" => push_opt_str(map, key, info.cursor.as_deref()),
        "font" => push_opt_str(map, key, info.font.as_deref()),
        "terminal-font" => push_opt_str(map, key, info.terminal_font.as_deref()),
        "terminal-theme" => push_opt_str(map, key, info.terminal_theme.as_deref()),
        "weather" => push_opt_str(map, key, info.weather.as_deref()),
        _ => {}
    }
}

/// Format active `SystemInfo` fields as pretty-printed JSON.
pub fn format_json(
    info: &SystemInfo,
    selection: &FieldSelection,
    mode: Mode,
) -> anyhow::Result<String> {
    let mut map = Map::new();
    for_each_selected_key(selection, |key| {
        insert_json_field(&mut map, key, info, mode);
    });
    Ok(serde_json::to_string_pretty(&Value::Object(map))?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fields::all_keys;

    fn sample_system_info() -> SystemInfo {
        SystemInfo {
            os: "Fedora Linux 45".to_string(),
            kernel: Some("6.18.0".to_string()),
            hostname: Some("workstation".to_string()),
            arch: "x86_64".to_string(),
            cpu: "AMD Ryzen 9".to_string(),
            cpu_cores: 16,
            cpu_core_info: "8C / 16T".to_string(),
            memory: "8.0 GiB / 32.0 GiB".to_string(),
            swap: "0 B / 8.0 GiB".to_string(),
            uptime: "3661s".to_string(),
            processes: 250,
            load_avg: Some("0.50 0.40 0.30".to_string()),
            disks: vec!["/ (50 GiB / 500 GiB)".to_string()],
            temps: vec![
                "k10temp Tctl: 52°C".to_string(),
                "k10temp Tccd1: 58°C".to_string(),
                "nvme Composite: 39°C".to_string(),
            ],
            networks: vec![
                NetworkInterface {
                    name: "docker0".to_string(),
                    is_up: true,
                    line: "docker0 (172.17.0.1) [\x1b[32mUp\x1b[39m]".to_string(),
                },
                NetworkInterface {
                    name: "wlan0".to_string(),
                    is_up: true,
                    line: "wlan0 (192.168.1.5) [\x1b[32mUp\x1b[39m]".to_string(),
                },
            ],
            boot_time: "2026-12-02 10:00:00".to_string(),
            battery: Some("100% [AC]".to_string()),
            shell: Some("zsh 5.9".to_string()),
            terminal: Some("kitty".to_string()),
            desktop: Some("GNOME".to_string()),
            cpu_freq: Some("4.50 GHz".to_string()),
            users: 1,
            gpu: vec!["AMD Radeon".to_string()],
            packages: Some("1200 (rpm)".to_string()),
            current_user: Some("alice".to_string()),
            local_ip: Some("192.168.1.5".to_string()),
            public_ip: Some("198.51.100.1".to_string()),
            active_interface: Some("wlan0".to_string()),
            motherboard: Some("Board X".to_string()),
            bios: Some("1.0".to_string()),
            displays: vec!["2560x1440 @ 120Hz".to_string()],
            audio: Some("PipeWire".to_string()),
            wifi: Some("Intel AX210 [wlan0] - HomeNet (5 GHz)".to_string()),
            bluetooth: Some("On (1 connected)".to_string()),
            ui_theme: Some("Adwaita".to_string()),
            icons: Some("Adwaita".to_string()),
            cursor: Some("Adwaita".to_string()),
            font: Some("Cantarell 11".to_string()),
            terminal_font: Some("JetBrains Mono 11".to_string()),
            camera: vec!["Webcam".to_string()],
            gamepad: vec!["DualSense".to_string()],
            cpu_cache: Some("L1d: 8x32K".to_string()),
            cpu_usage: Some("4%".to_string()),
            physical_disks: vec!["NVMe 1 TB".to_string()],
            vulkan: Some("1.4.0".to_string()),
            opengl: Some("4.6".to_string()),
            opencl: Some("3.0".to_string()),
            disk_io: vec!["nvme0n1: 1 MB/s".to_string()],
            net_io: vec!["wlan0: 10 KB/s".to_string()],
            physical_memory: Some("32 GiB DDR5".to_string()),
            init_system: Some("systemd".to_string()),
            chassis: Some("Laptop".to_string()),
            locale: Some("en_US.UTF-8".to_string()),
            bootmgr: Some("systemd-boot".to_string()),
            editor: Some("nvim".to_string()),
            weather: Some("Sunny 70°F".to_string()),
            wm: Some("Mutter".to_string()),
            dns: vec!["1.1.1.1".to_string(), "8.8.8.8".to_string()],
            domain: Some("lan".to_string()),
            domain_search: vec!["lan".to_string()],
            terminal_size: Some("120x40".to_string()),
            btrfs: vec!["/ (50 GiB)".to_string()],
            zpool: vec!["tank (100 GiB)".to_string()],
            login_manager: Some("GDM".to_string()),
            brightness: Some("80%".to_string()),
            power_adapter: Some("USB-C 100W".to_string()),
            keyboard: vec!["Built-in".to_string()],
            mouse: vec!["Touchpad".to_string()],
            tpm: Some("2.0".to_string()),
            media: Some("Track".to_string()),
            player: Some("Spotify".to_string()),
            wm_theme: Some("Adwaita".to_string()),
            wallpaper: Some("/path/to/wall.png".to_string()),
            terminal_theme: Some("Catppuccin".to_string()),
        }
    }

    #[test]
    fn json_covers_every_registry_field_and_strips_sgr() {
        let info = sample_system_info();
        let selection = FieldSelection {
            fields: all_keys().into_iter().map(str::to_string).collect(),
            custom_order: false,
        };
        let rendered = format_json(&info, &selection, Mode::Full).unwrap();
        assert!(!rendered.contains('\x1b'), "ANSI escape leaked into JSON");
        let parsed: Value = serde_json::from_str(&rendered).unwrap();
        let obj = parsed.as_object().unwrap();
        for key in all_keys() {
            assert!(obj.contains_key(key), "JSON missing key {key:?}");
        }
        assert_eq!(obj["procs"], 250);
        assert_eq!(obj["users"], 1);
        assert_eq!(obj["cpu"], "AMD Ryzen 9 (8C / 16T)");
        assert_eq!(obj["uptime"], "1h 1m 1s since 2026-12-02 10:00:00");
        assert_eq!(obj["net"][0]["name"], "wlan0");
        assert_eq!(obj["net"][0]["active"], true);
        assert_eq!(obj["net"][0]["line"], "wlan0 (192.168.1.5) [Up]");
    }

    #[test]
    fn json_respects_mode_consolidation_omissions_and_wm_dedup() {
        let mut info = sample_system_info();
        info.users = 0;
        info.wm = Some("gnome".to_string());
        info.hostname = None;
        info.gamepad.clear();

        let selection = FieldSelection {
            fields: vec![
                "host".into(),
                "users".into(),
                "desktop".into(),
                "wm".into(),
                "gamepad".into(),
                "temp".into(),
                "net".into(),
            ],
            custom_order: true,
        };
        let rendered = format_json(&info, &selection, Mode::Standard).unwrap();
        let obj = serde_json::from_str::<Value>(&rendered)
            .unwrap()
            .as_object()
            .unwrap()
            .clone();
        assert!(!obj.contains_key("host"));
        assert!(!obj.contains_key("users"));
        assert!(!obj.contains_key("wm"));
        assert!(!obj.contains_key("gamepad"));
        assert_eq!(obj["desktop"], "GNOME");
        // Standard mode consolidates temps and picks only the active net interface.
        assert_eq!(obj["temp"], serde_json::json!(["CPU: 58°C", "NVMe: 39°C"]));
        assert_eq!(obj["net"].as_array().unwrap().len(), 1);
        assert_eq!(obj["net"][0]["name"], "wlan0");
    }
}
