// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! External XDG/platform logo discovery, custom image/ASCII loading, and resolution diagnostics.

use super::{
    canonical_builtin_id, detect_distro_candidates, get_distro_colors, get_distro_logo_lines,
    get_embedded_logo, interpolate_ascii_color_lines, is_valid_logo_id,
};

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

pub(super) const ASCII_LOGO_EXTS: &[&str] = &["txt", "asc", "ansi"];
pub(super) const IMAGE_LOGO_EXTS: &[&str] = &["png", "webp", "jpg", "jpeg", "gif", "bmp", "ico"];
pub(super) const DEFAULT_CUSTOM_ASCII_COLORS: &[&str] = &[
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

pub(super) fn read_ascii_logo_text(path: &std::path::Path) -> anyhow::Result<String> {
    use anyhow::Context;

    let bytes = read_bounded_bytes(path, MAX_USER_ASCII_LOGO_BYTES, "custom ASCII logo")?;
    String::from_utf8(bytes)
        .with_context(|| format!("Custom ASCII logo {} is not valid UTF-8", path.display()))
}

pub(super) fn seal_sanitized_ansi_lines(lines: Vec<String>) -> Vec<String> {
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

pub(super) fn has_color_placeholders(line: &str) -> bool {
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

pub(super) fn should_emit_logo_warning(
    seen: &mut std::collections::HashSet<std::path::PathBuf>,
    path: &std::path::Path,
) -> bool {
    seen.insert(path.to_path_buf())
}

pub(super) fn warn_invalid_logo_once(path: &std::path::Path, err: &anyhow::Error) {
    static WARNED: std::sync::OnceLock<
        std::sync::Mutex<std::collections::HashSet<std::path::PathBuf>>,
    > = std::sync::OnceLock::new();
    let seen = WARNED.get_or_init(|| std::sync::Mutex::new(std::collections::HashSet::new()));
    let mut guard = seen.lock().unwrap_or_else(|e| e.into_inner());
    if should_emit_logo_warning(&mut guard, path) {
        eprintln!("warning: skipping invalid logo {}: {err}", path.display());
    }
}

pub(super) fn probe_dir_for_stem(
    dir: &std::path::Path,
    stem: &str,
    try_images: bool,
) -> Option<ResolvedLogo> {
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

pub(super) fn ordered_logo_stems(candidates: &[String]) -> Vec<String> {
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

pub(super) fn find_external_logo_path_for_stem(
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
    if cli.ascii_logo || explicit_ascii_logo_path(cli) || cli.show_logo {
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

    let want_ascii = if cli.no_ascii_logo {
        false
    } else {
        cli.ascii_logo || config.ascii_only.unwrap_or(false)
    };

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

pub(super) fn normalize_discovered_logo_name(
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
