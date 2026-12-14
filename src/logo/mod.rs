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
        Some("alma") => Some(include_bytes!("../../assets/logos/alma.png")),
        Some("alpine") => Some(include_bytes!("../../assets/logos/alpine.png")),
        Some("arch") => Some(include_bytes!("../../assets/logos/arch.png")),
        Some("bazzite") => Some(include_bytes!("../../assets/logos/bazzite.png")),
        Some("cachyos") => Some(include_bytes!("../../assets/logos/cachyos.png")),
        Some("debian") => Some(include_bytes!("../../assets/logos/debian.png")),
        Some("fedora") => Some(include_bytes!("../../assets/logos/fedora.png")),
        Some("freebsd") => Some(include_bytes!("../../assets/logos/freebsd.png")),
        Some("gentoo") => Some(include_bytes!("../../assets/logos/gentoo.png")),
        Some("nixos") => Some(include_bytes!("../../assets/logos/nixos.png")),
        Some("ubuntu") => Some(include_bytes!("../../assets/logos/ubuntu.png")),
        Some("pop") => Some(include_bytes!("../../assets/logos/pop.png")),
        Some("manjaro") => Some(include_bytes!("../../assets/logos/manjaro.png")),
        Some("endeavouros") => Some(include_bytes!("../../assets/logos/endeavouros.png")),
        Some("opensuse") => Some(include_bytes!("../../assets/logos/opensuse.png")),
        Some("mx") => Some(include_bytes!("../../assets/logos/mx.png")),
        Some("linuxmint") => Some(include_bytes!("../../assets/logos/linuxmint.png")),
        Some("kali") => Some(include_bytes!("../../assets/logos/kali.png")),
        Some("kinoite") => Some(include_bytes!("../../assets/logos/kinoite.png")),
        Some("retch") => Some(include_bytes!("../../assets/logos/retch.png")),
        Some("rocky") => Some(include_bytes!("../../assets/logos/rocky.png")),
        Some("silverblue") => Some(include_bytes!("../../assets/logos/silverblue.png")),
        Some("steamos") => Some(include_bytes!("../../assets/logos/steamos.png")),
        Some("void") => Some(include_bytes!("../../assets/logos/void.png")),
        Some("zorin") => Some(include_bytes!("../../assets/logos/zorin.png")),
        Some("garuda") => Some(include_bytes!("../../assets/logos/garuda.png")),
        Some("macos") => Some(include_bytes!("../../assets/logos/macos.png")),
        Some("windows") => Some(include_bytes!("../../assets/logos/windows.png")),
        _ => Some(include_bytes!("../../assets/logos/tux.png")),
    }
}

/// Fallback for non-graphics build to provide Tux bytes for Chafa if needed.
#[cfg(not(feature = "graphics"))]
pub fn get_embedded_logo(_distro: Option<&str>) -> Option<&'static [u8]> {
    Some(include_bytes!("../../assets/logos/tux.png"))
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
        Some("alma") => include_str!("../../assets/logos/alma.txt"),
        Some("alpine") => include_str!("../../assets/logos/alpine.txt"),
        Some("arch") => include_str!("../../assets/logos/arch.txt"),
        Some("bazzite") => include_str!("../../assets/logos/bazzite.txt"),
        Some("cachyos") => include_str!("../../assets/logos/cachyos.txt"),
        Some("debian") => include_str!("../../assets/logos/debian.txt"),
        Some("fedora") => include_str!("../../assets/logos/fedora.txt"),
        Some("freebsd") => include_str!("../../assets/logos/freebsd.txt"),
        Some("gentoo") => include_str!("../../assets/logos/gentoo.txt"),
        Some("nixos") => include_str!("../../assets/logos/nixos.txt"),
        Some("ubuntu") => include_str!("../../assets/logos/ubuntu.txt"),
        Some("pop") => include_str!("../../assets/logos/pop.txt"),
        Some("manjaro") => include_str!("../../assets/logos/manjaro.txt"),
        Some("endeavouros") => include_str!("../../assets/logos/endeavouros.txt"),
        Some("opensuse") => include_str!("../../assets/logos/opensuse.txt"),
        Some("mx") => include_str!("../../assets/logos/mx.txt"),
        Some("linuxmint") => include_str!("../../assets/logos/linuxmint.txt"),
        Some("kali") => include_str!("../../assets/logos/kali.txt"),
        Some("kinoite") => include_str!("../../assets/logos/kinoite.txt"),
        Some("retch") => include_str!("../../assets/logos/retch.txt"),
        Some("rocky") => include_str!("../../assets/logos/rocky.txt"),
        Some("silverblue") => include_str!("../../assets/logos/silverblue.txt"),
        Some("steamos") => include_str!("../../assets/logos/steamos.txt"),
        Some("void") => include_str!("../../assets/logos/void.txt"),
        Some("zorin") => include_str!("../../assets/logos/zorin.txt"),
        Some("garuda") => include_str!("../../assets/logos/garuda.txt"),
        Some("macos") => include_str!("../../assets/logos/macos.txt"),
        Some("windows") => include_str!("../../assets/logos/windows.txt"),
        _ => include_str!("../../assets/logos/tux.txt"),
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

mod external;
mod render;
mod terminal;
#[cfg(test)]
mod tests;

pub use external::{
    describe_logo_resolution, describe_logo_resolution_in, discover_external_logos,
    discover_external_logos_in, effective_show_logo, expand_tilde, is_ascii_logo_path,
    load_custom_ascii_logo, load_custom_image_logo, load_xdg_ascii_logo, logo_search_dirs,
    resolve_distro_logo, resolve_distro_logo_in, ExternalLogoEntry, LogoResolution, ResolvedLogo,
    MAX_USER_ASCII_LOGO_BYTES, MAX_USER_IMAGE_LOGO_BYTES,
};
pub(crate) use external::{explicit_ascii_logo_path, read_bounded_bytes};
pub use render::{
    chafa_available, chafa_size_arg, chafa_supports_probe, fit_logo_cells, get_chafa_logo_lines,
    get_chafa_logo_lines_from_bytes, kitty_placement_spec, logo_cells_for, print_graphical_logo,
    print_graphical_logo_at_cursor, print_iterm2_logo, print_sixel_logo, print_with_chafa,
    print_with_chafa_bytes, terminal_cell_size_px, write_graphical_logo,
    write_graphical_logo_at_cursor, write_iterm2_logo, write_sixel_logo, LogoFit, LOGO_MAX_COLS,
    LOGO_MAX_ROWS,
};
#[cfg(feature = "graphics")]
pub use render::{
    print_graphical_logo_from_path, print_iterm2_logo_from_path, print_sixel_logo_from_path,
    print_sixel_rgba, write_sixel_rgba,
};
pub use terminal::{is_dumb_term, supports_iterm2, supports_kitty, supports_sixel};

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
