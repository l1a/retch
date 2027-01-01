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
///   or CI's release dry run) or passes an ASCII `--logo-path` (`.txt`, `.asc`,
///   `.ansi`) explicitly should get it — mirroring how `--no-logo` is honored regardless
///   of TTY. `--chafa-logo`/graphical modes and image `--logo-path` files are
///   deliberately NOT forced here, since they emit terminal-specific control sequences
///   that are only meaningful on a real terminal.
fn should_show_logo(
    config_show_logo: Option<bool>,
    no_logo: bool,
    show_logo: bool,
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
    if show_logo {
        return stdout_is_tty; // overrides config show_logo=false, still TTY-gated
    }
    config_show_logo.unwrap_or(true) && stdout_is_tty // auto mode: default-on, but TTY-gated
}

/// Whether to draw the ASCII logo instead of an image or Chafa logo: the `--ascii-logo` flag
/// or `ascii_only = true` in the config, overridden off by `--no-ascii-logo`. Until v0.20.12 only
/// the flag was read here, so the config key did nothing. (`should_show_logo` still keys on
/// `--ascii-logo` alone: forcing a logo into a pipe is for an explicit command-line request, not
/// a standing config preference.)
fn wants_ascii_logo(
    cli_ascii_logo: bool,
    cli_no_ascii_logo: bool,
    config_ascii_only: Option<bool>,
) -> bool {
    if cli_no_ascii_logo {
        false
    } else {
        cli_ascii_logo || config_ascii_only.unwrap_or(false)
    }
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

/// Resolve whether inline percentage progress bars (and `--watch` sparklines) are enabled.
///
/// Precedence:
/// 1. Explicit CLI flags (`--no-bars` -> `false`, `--bars` -> `true`) always win.
/// 2. Explicit `show_bars` in `config.toml` applies when set (including `show_bars = false`
///    in `--watch`).
/// 3. When unset in both CLI and config, defaults to `true` in `--watch` mode and `false`
///    for one-shot invocations.
pub fn effective_show_bars(config: &Config, cli: &Cli) -> bool {
    if cli.no_bars {
        return false;
    }
    if cli.bars {
        return true;
    }
    config.show_bars.unwrap_or(cli.watch.is_some())
}

mod colorize;
mod layout;
#[cfg(test)]
mod tests;

use colorize::*;
use layout::*;

pub(crate) use colorize::{extract_bar_percentage, sanitize_terminal_text, strip_sgr};
pub use layout::{visible_len, wrap_info_line};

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
    "npu-usage",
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
        "npu-usage" => {
            for usage in &info.npu_usage {
                emit("NPU Usage", usage);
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
                // Split `"{adapter} [{iface}] - {connection}"` into adapter hardware ("Wi-Fi")
                // and live link ("Wi-Fi Link"). Standard/Short modes (and bare `--watch`) show
                // only the concise "Wi-Fi Link" line; `--long`/`--full` include the hardware
                // adapter line too.
                let (hardware, connection) = split_wifi_line(wifi);
                if let Some(conn) = connection {
                    if mode >= Mode::Long {
                        emit("Wi-Fi", hardware);
                    }
                    emit("Wi-Fi Link", conn);
                } else if mode >= Mode::Long {
                    emit("Wi-Fi", hardware);
                } else {
                    emit("Wi-Fi Link", hardware);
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
    /// Total logical body rows before viewport slicing (used by `--watch` scrolling).
    pub total_lines: usize,
    /// Number of body rows actually emitted in this frame.
    pub visible_lines: usize,
    /// Clamped scroll offset applied to this frame.
    pub scroll_offset: usize,
}

/// Parameters for formatting a `--watch` status footer once the final visible window is known.
#[derive(Debug, Clone, Copy)]
pub struct WatchFooterSpec<'a> {
    /// Watch refresh interval.
    pub interval: std::time::Duration,
    /// Active view/preset label (e.g. `"telemetry"`, `"compact"`, `"detailed"`).
    pub mode_label: &'a str,
    /// Whether automatic watch refreshes are currently paused.
    pub paused: bool,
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
    /// Optional terminal row height enabling bounded viewport rendering and scrolling.
    pub viewport_height: Option<usize>,
    /// Requested top body-line scroll offset when `viewport_height` is `Some`.
    pub scroll_offset: usize,
    /// Optional structured watch footer formatted with the final `(first, last, total)` window.
    pub scroll_footer: Option<WatchFooterSpec<'a>>,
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

    let explicit_ascii_logo_path = logo::explicit_ascii_logo_path(cli);

    let show_logo = should_show_logo(
        _config.show_logo,
        cli.no_logo,
        cli.show_logo,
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
    let show_bars = effective_show_bars(_config, cli);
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
        let want_ascii = wants_ascii_logo(cli.ascii_logo, cli.no_ascii_logo, _config.ascii_only);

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
            let want_chafa = if cli.no_chafa_logo {
                false
            } else {
                cli.chafa_logo || _config.chafa.unwrap_or(false)
            };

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
    } else if opts.viewport_height.is_some() {
        let max_w = term_width.saturating_sub(2);
        let mut result = Vec::new();
        for line in &info_lines {
            result.extend(wrap_info_line(line, max_w));
        }
        result
    } else {
        info_lines.clone()
    };

    let format_footer = |footer_text: &str, paused: bool, truncate_to: Option<usize>| -> String {
        let plain = match truncate_to {
            Some(max_w) => truncate_visible(footer_text, max_w),
            None => footer_text.to_string(),
        };
        let styled = if paused {
            if let Some((before, after)) = plain.split_once("PAUSED") {
                format!(
                    "{}{}{}",
                    theme.color_separator(before),
                    theme.color_accent("PAUSED"),
                    theme.color_separator(after),
                )
            } else {
                theme.color_separator(&plain)
            }
        } else {
            theme.color_separator(&plain)
        };
        if !use_color {
            strip_sgr(&styled)
        } else {
            styled
        }
    };

    if let Some(viewport_rows) = opts.viewport_height {
        let has_footer = opts.scroll_footer.is_some() || opts.footer.is_some();
        let (footer_rows, include_footer_separator) = if !has_footer {
            (0, false)
        } else if viewport_rows >= 4 {
            (2, true)
        } else if viewport_rows >= 2 {
            (1, false)
        } else {
            (0, false)
        };
        let body_viewport = viewport_rows.saturating_sub(footer_rows).max(1);
        let keep_graphical_side_by_side = should_keep_graphical_side_by_side(
            is_graphical,
            side_by_side,
            opts.scroll_offset,
            formatted_info_lines.len(),
            logo_height,
            body_viewport,
        );

        let (frame_is_graphical, frame_is_kitty, total_lines, visible_lines, clamped_offset) =
            if keep_graphical_side_by_side {
                let total_lines = formatted_info_lines.len().max(logo_height);
                let info_slice_len = formatted_info_lines.len().min(body_viewport);
                let info_slice = &formatted_info_lines[..info_slice_len];
                let visible_lines = info_slice_len.max(logo_height);
                match active_logo {
                    ActiveLogo::Kitty(bytes, _, logo_rows) => {
                        render_graphical_side_by_side(
                            &mut out,
                            logo_position,
                            logo_column,
                            info_column,
                            info_slice,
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
                            info_slice,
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
                            info_slice,
                            logo_rows,
                            |buf| logo::write_sixel_logo(buf, &bytes),
                        );
                    }
                    ActiveLogo::Lines(_) | ActiveLogo::None => {}
                }
                (true, is_kitty, total_lines, visible_lines, 0)
            } else {
                let mut body_rows: Vec<String> = Vec::new();
                if side_by_side {
                    match active_logo {
                        ActiveLogo::Lines(logo_lines) => {
                            let max_lines =
                                std::cmp::max(formatted_info_lines.len(), logo_lines.len());
                            for i in 0..max_lines {
                                let info_line =
                                    formatted_info_lines.get(i).cloned().unwrap_or_default();
                                let logo_line = logo_lines.get(i).cloned().unwrap_or_default();
                                let row = if logo_position == LogoPosition::Left {
                                    compose_left_side_by_side_row(
                                        &logo_line,
                                        &info_line,
                                        info_column,
                                    )
                                } else {
                                    compose_side_by_side_row(&info_line, &logo_line, logo_column)
                                };
                                body_rows.push(row);
                            }
                        }
                        ActiveLogo::Kitty(..)
                        | ActiveLogo::Iterm2(..)
                        | ActiveLogo::Sixel(..)
                        | ActiveLogo::None => {
                            body_rows.extend(formatted_info_lines);
                        }
                    }
                } else {
                    if let ActiveLogo::Lines(logo_lines) = active_logo {
                        body_rows.extend(logo_lines);
                        body_rows.push(String::new());
                    }
                    body_rows.extend(formatted_info_lines);
                }

                let total_lines = body_rows.len();
                let max_offset = total_lines.saturating_sub(body_viewport);
                let clamped_offset = opts.scroll_offset.min(max_offset);
                let end = (clamped_offset + body_viewport).min(total_lines);
                let visible = &body_rows[clamped_offset..end];
                for (i, line) in visible.iter().enumerate() {
                    if i > 0 {
                        out.push(b'\n');
                    }
                    out.extend_from_slice(line.as_bytes());
                }
                (false, false, total_lines, visible.len(), clamped_offset)
            };

        if footer_rows > 0 {
            let scroll_window = if total_lines > visible_lines && visible_lines > 0 {
                Some((
                    clamped_offset + 1,
                    clamped_offset + visible_lines,
                    total_lines,
                ))
            } else {
                None
            };
            let raw_footer = if let Some(spec) = opts.scroll_footer {
                Some((
                    crate::watch::format_watch_footer_with_scroll(
                        spec.interval,
                        spec.mode_label,
                        spec.paused,
                        scroll_window,
                    ),
                    spec.paused,
                ))
            } else {
                opts.footer.map(|t| (t.to_string(), opts.footer_paused))
            };
            if let Some((footer_text, paused)) = raw_footer {
                let formatted_footer = format_footer(&footer_text, paused, Some(term_width));
                if keep_graphical_side_by_side {
                    // `render_graphical_side_by_side` ends with a trailing newline.
                    if include_footer_separator {
                        out.push(b'\n');
                    }
                } else if visible_lines > 0 {
                    if include_footer_separator {
                        out.extend_from_slice(b"\n\n");
                    } else {
                        out.push(b'\n');
                    }
                }
                out.extend_from_slice(formatted_footer.as_bytes());
            }
        }

        return Ok(RenderedFrame {
            bytes: out,
            is_graphical: frame_is_graphical,
            is_kitty: frame_is_kitty,
            total_lines,
            visible_lines,
            scroll_offset: clamped_offset,
        });
    }

    writeln!(out)?; // leading newline

    let total_lines = if side_by_side {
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
                max_lines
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
                formatted_info_lines.len().max(logo_rows)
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
                formatted_info_lines.len().max(logo_rows)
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
                formatted_info_lines.len().max(logo_rows)
            }
            ActiveLogo::None => {
                for line in &formatted_info_lines {
                    writeln!(out, "{line}")?;
                }
                formatted_info_lines.len()
            }
        }
    } else {
        // Narrow or no-logo fallback: render logo, then data
        let mut count = 0usize;
        match active_logo {
            ActiveLogo::Lines(logo_lines) => {
                count += logo_lines.len() + 1;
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
        count += info_lines.len();
        for line in &info_lines {
            writeln!(out, "{line}")?;
        }
        count
    };

    let raw_footer = if let Some(spec) = opts.scroll_footer {
        Some((
            crate::watch::format_watch_footer_with_scroll(
                spec.interval,
                spec.mode_label,
                spec.paused,
                None,
            ),
            spec.paused,
        ))
    } else {
        opts.footer.map(|t| (t.to_string(), opts.footer_paused))
    };
    if let Some((footer_text, paused)) = raw_footer {
        let formatted_footer = format_footer(&footer_text, paused, None);
        writeln!(out)?;
        writeln!(out, "{formatted_footer}")?;
    }

    Ok(RenderedFrame {
        bytes: out,
        is_graphical,
        is_kitty,
        total_lines,
        visible_lines: total_lines,
        scroll_offset: 0,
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

fn should_keep_graphical_side_by_side(
    is_graphical: bool,
    side_by_side: bool,
    scroll_offset: usize,
    info_lines: usize,
    logo_height: usize,
    body_viewport: usize,
) -> bool {
    let effective_scroll_offset = scroll_offset.min(info_lines.saturating_sub(body_viewport));
    is_graphical && side_by_side && effective_scroll_offset == 0 && logo_height <= body_viewport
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
