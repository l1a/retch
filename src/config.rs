// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Configuration management and parsing.
//!
//! This module handles loading, parsing, and merging of user-defined
//! TOML configurations with the default settings.
//!
//! Config files may pull in other TOML files via `include` (required) or
//! `include_optional` (skips missing files), each accepting a string or array
//! of strings. Relative paths resolve against the including file's directory.
//! Required includes merge left-to-right, then optional includes left-to-right,
//! then the including file's own keys overlay them. Nested includes are
//! supported up to `MAX_INCLUDE_DEPTH`.

use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Maximum size of a single config or include file (1 MiB).
const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// Maximum nesting depth for `include` chains (root file counts as depth 0).
const MAX_INCLUDE_DEPTH: usize = 8;

/// Configuration for the retch CLI.
///
/// This struct represents the options that can be set in the `config.toml` file.
#[derive(Debug, Serialize, Deserialize, Default, Clone)]
pub struct Config {
    /// The name of the theme to use (e.g., "dark", "catppuccin-mocha").
    pub theme: Option<String>,
    /// When to emit ANSI colour: "auto", "always", or "never".
    pub color: Option<crate::cli::ColorChoice>,
    /// Whether to display the distro logo.
    pub show_logo: Option<bool>,
    /// Whether to force ASCII-only logo output.
    pub ascii_only: Option<bool>,
    /// Whether to force Chafa symbols output.
    pub chafa: Option<bool>,
    /// Force a specific distribution logo by name/ID.
    pub logo: Option<String>,
    /// Path to a custom logo file (PNG/image or ASCII .txt). Overrides `--logo`.
    pub logo_path: Option<String>,
    /// Logo placement relative to system information: `"right"` (default), `"left"`, or `"top"`.
    pub logo_position: Option<crate::cli::LogoPosition>,
    /// Whether to show inline percentage progress bars on resource/battery/CPU-usage lines.
    pub show_bars: Option<bool>,
    /// Default output mode ("short", "standard"/"default", "long", or "full").
    pub mode: Option<crate::fields::Mode>,
    /// Default output format: `"text"` (default), `"json"`, `"jsonl"`, `"markdown"`, or `"raw"`.
    pub format: Option<crate::cli::OutputFormat>,
    /// Group output fields under themed section headers (`--sections`).
    pub sections: Option<bool>,
    /// List of fields to display, in order.
    pub fields: Option<Vec<String>>,
    /// Fields to exclude from the active mode or `fields` list.
    pub exclude_fields: Option<Vec<String>>,
    /// Skip network probes (`public-ip`, `weather`).
    pub offline: Option<bool>,
    /// Redact or omit identifying details (`--private` / `--redact`).
    pub private: Option<bool>,
    /// Unit for hardware sensor temperatures: `"celsius"` (default) or `"fahrenheit"`.
    pub temp_unit: Option<retch_sysinfo::TempUnit>,
    /// Custom theme color overrides.
    pub custom_theme: Option<CustomTheme>,
    /// Location for weather lookup (city name, ZIP code, airport code, or coordinates).
    pub weather_location: Option<String>,
    /// Temperature unit for weather: `"fahrenheit"` (default) or `"celsius"` (aliases `"f"`, `"c"`).
    pub weather_unit: Option<retch_sysinfo::WeatherUnit>,
}

/// Custom color overrides for themes.
///
/// Allows users to specify hex codes or color names for specific UI elements.
#[derive(Debug, Serialize, Deserialize, Default, Clone)]
pub struct CustomTheme {
    /// Color for field labels.
    pub label_color: Option<String>,
    /// Color for field values.
    pub value_color: Option<String>,
    /// Color for accent elements.
    pub accent_color: Option<String>,
    /// Color for the title/username line.
    pub title_color: Option<String>,
    /// Color for separators.
    pub separator_color: Option<String>,
}

/// Entry in the configuration include resolution trace.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ConfigIncludeEntry {
    /// Resolved path of the config or included file.
    pub path: PathBuf,
    /// Entry role (`"root"`, `"include"`, or `"include_optional"`).
    pub kind: &'static str,
    /// Nesting depth (`0` for the root config file).
    pub depth: usize,
    /// Whether the file existed and was loaded (`false` for skipped missing `include_optional`).
    pub loaded: bool,
}

/// Loaded configuration together with source-file, include-chain, and unknown-key diagnostics.
#[derive(Debug, Clone)]
pub struct LoadedConfig {
    /// Parsed TOML configuration (merged across any includes).
    pub config: Config,
    /// Config path that was checked (custom path or default platform `config.toml`), if resolved.
    pub source_path: Option<PathBuf>,
    /// Whether `source_path` existed on disk.
    pub source_exists: bool,
    /// Ordered trace of visited root and included config paths.
    pub include_chain: Vec<ConfigIncludeEntry>,
    /// Non-fatal warnings for unrecognized keys in config or `[custom_theme]`.
    pub warnings: Vec<String>,
}

impl Config {
    /// Loads the configuration from `custom_path` or the default system path together with
    /// include-chain and unknown-key diagnostics.
    pub fn load_with_diagnostics(custom_path: Option<&str>) -> anyhow::Result<LoadedConfig> {
        let source_path = if let Some(p) = custom_path {
            Some(PathBuf::from(p))
        } else {
            Self::config_path()
        };

        if let Some(ref path) = source_path {
            if path.exists() {
                let mut visiting = HashSet::new();
                let mut include_chain = Vec::new();
                let table =
                    load_toml_table(path, 0, false, "root", &mut visiting, &mut include_chain)?
                        .expect("required root config load always yields a table");
                let warnings = unknown_key_warnings(&table);
                let config: Config = table.try_into().map_err(|e| {
                    anyhow::anyhow!("Failed to parse config {}: {e}", path.display())
                })?;
                return Ok(LoadedConfig {
                    config,
                    source_path,
                    source_exists: true,
                    include_chain,
                    warnings,
                });
            }
        }
        Ok(LoadedConfig {
            config: Self::default(),
            source_path,
            source_exists: false,
            include_chain: Vec::new(),
            warnings: Vec::new(),
        })
    }

    /// Loads the configuration from `custom_path` or the default system path, returning
    /// non-fatal warnings for any unrecognized config or `[custom_theme]` keys.
    ///
    /// Reads `retch/config.toml` under `dirs::config_dir()` when `custom_path` is `None`:
    /// `$XDG_CONFIG_HOME` or `~/.config` on Linux, `~/Library/Application Support` on macOS,
    /// `%APPDATA%` on Windows.
    ///
    /// When the file sets `include` or `include_optional` (a path string or
    /// array of paths), those TOML files are loaded and deep-merged first
    /// (required includes, then optional includes); keys in this file then
    /// overlay them. Missing paths in `include_optional` are silently skipped,
    /// while missing `include` paths and non-`NotFound` errors fail loudly.
    /// Relative include paths are resolved against the including file's directory.
    pub fn load_with_warnings(custom_path: Option<&str>) -> anyhow::Result<(Self, Vec<String>)> {
        let loaded = Self::load_with_diagnostics(custom_path)?;
        Ok((loaded.config, loaded.warnings))
    }

    /// Loads the configuration from `custom_path` or the default system path and
    /// discards unknown-key warnings. See [`Self::load_with_warnings`] for
    /// path resolution and `include` / `include_optional` handling.
    pub fn load(custom_path: Option<&str>) -> anyhow::Result<Self> {
        Self::load_with_warnings(custom_path).map(|(config, _)| config)
    }

    /// Returns the expected path to the configuration file.
    pub fn config_path() -> Option<PathBuf> {
        dirs::config_dir().map(|mut p| {
            p.push("retch");
            p.push("config.toml");
            p
        })
    }

    /// Merges CLI options into the configuration.
    ///
    /// CLI arguments take precedence over values defined in the config file.
    pub fn merge_with_cli(&self, cli: &crate::cli::Cli) -> Self {
        let mut merged = self.clone();

        if let Some(theme) = &cli.theme {
            merged.theme = Some(theme.clone());
            // An explicit CLI built-in theme (anything other than "custom") must
            // not be silently clobbered by `[custom_theme]` overrides from config.
            if !theme.eq_ignore_ascii_case("custom") {
                merged.custom_theme = None;
            }
        }
        if let Some(color) = cli.color {
            merged.color = Some(color);
        }
        if cli.no_logo {
            merged.show_logo = Some(false);
        } else if cli.show_logo {
            merged.show_logo = Some(true);
        }
        if cli.no_ascii_logo {
            merged.ascii_only = Some(false);
        } else if cli.ascii_logo {
            merged.ascii_only = Some(true);
        }
        if cli.no_chafa_logo {
            merged.chafa = Some(false);
        } else if cli.chafa_logo {
            merged.chafa = Some(true);
        }
        if let Some(logo) = &cli.logo {
            merged.logo = Some(logo.clone());
        }
        if let Some(logo_path) = &cli.logo_path {
            merged.logo_path = Some(logo_path.clone());
        }
        if let Some(pos) = cli.logo_position {
            merged.logo_position = Some(pos);
        }
        if cli.no_bars {
            merged.show_bars = Some(false);
        } else if cli.bars {
            merged.show_bars = Some(true);
        }
        if cli.json {
            merged.format = Some(crate::cli::OutputFormat::Json);
        } else if cli.markdown {
            merged.format = Some(crate::cli::OutputFormat::Markdown);
        } else if cli.raw {
            merged.format = Some(crate::cli::OutputFormat::Raw);
        } else if let Some(format) = cli.format {
            merged.format = Some(format);
        }
        if cli.no_sections {
            merged.sections = Some(false);
        } else if cli.sections {
            merged.sections = Some(true);
        }
        if let Some(fields) = cli.parsed_fields() {
            merged.fields = Some(fields);
        }
        if let Some(loc) = &cli.weather_location {
            merged.weather_location = Some(loc.clone());
        }
        if let Some(unit) = cli.weather_unit {
            merged.weather_unit = Some(unit.into());
        }
        if cli.online {
            merged.offline = Some(false);
        } else if cli.offline {
            merged.offline = Some(true);
        }
        if cli.no_private {
            merged.private = Some(false);
        } else if cli.private {
            merged.private = Some(true);
        }
        if let Some(unit) = cli.temp_unit {
            merged.temp_unit = Some(unit.into());
        }

        merged
    }

    /// Merges missing default options as commented blocks into the existing configuration string.
    ///
    /// Returns the updated configuration content and a vector of the names of settings that were added.
    pub fn merge_defaults(existing: &str) -> (String, Vec<&'static str>) {
        let mut new_content = existing.trim_end().to_string();
        let mut additions = Vec::new();

        // The fields block is generated from the single field registry
        // (src/fields.rs) so it stays in sync with the strata allow-lists and
        // with main.rs's full-config template. Held in a local so the `checks`
        // array can borrow it alongside the static blocks.
        let fields_block = crate::fields::config_fields_block();

        let checks = [
            ("theme", DEFAULT_THEME_BLOCK),
            ("include", DEFAULT_INCLUDE_BLOCK),
            ("include_optional", DEFAULT_INCLUDE_OPTIONAL_BLOCK),
            ("color", DEFAULT_COLOR_BLOCK),
            ("show_logo", DEFAULT_SHOW_LOGO_BLOCK),
            ("ascii_only", DEFAULT_ASCII_ONLY_BLOCK),
            ("chafa", DEFAULT_CHAFA_BLOCK),
            ("logo", DEFAULT_LOGO_BLOCK),
            ("logo_path", DEFAULT_LOGO_PATH_BLOCK),
            ("logo_position", DEFAULT_LOGO_POSITION_BLOCK),
            ("show_bars", DEFAULT_SHOW_BARS_BLOCK),
            ("mode", DEFAULT_MODE_BLOCK),
            ("format", DEFAULT_FORMAT_BLOCK),
            ("sections", DEFAULT_SECTIONS_BLOCK),
            ("fields", fields_block.as_str()),
            ("exclude_fields", DEFAULT_EXCLUDE_FIELDS_BLOCK),
            ("offline", DEFAULT_OFFLINE_BLOCK),
            ("private", DEFAULT_PRIVATE_BLOCK),
            ("temp_unit", DEFAULT_TEMP_UNIT_BLOCK),
            ("weather_location", DEFAULT_WEATHER_LOCATION_BLOCK),
            ("weather_unit", DEFAULT_WEATHER_UNIT_BLOCK),
        ];

        for &(key, block) in &checks {
            if !contains_key_line(existing, key) {
                if !new_content.is_empty() {
                    new_content.push_str("\n\n");
                }
                new_content.push_str(block);
                additions.push(key);
            }
        }

        if !contains_custom_theme(existing) {
            if !new_content.is_empty() {
                new_content.push_str("\n\n");
            }
            new_content.push_str(DEFAULT_CUSTOM_THEME_BLOCK);
            additions.push("custom_theme");
        }

        if !new_content.is_empty() && !new_content.ends_with('\n') {
            new_content.push('\n');
        }

        (new_content, additions)
    }
}

const DEFAULT_THEME_BLOCK: &str = r##"# Theme to use. Defaults to "auto" (follows system dark/light preference).
# Other options: "neutral", "dark", "light", "custom",
# or popular themes: "catppuccin-mocha", "solarized-dark", etc.
# theme = "auto""##;

const DEFAULT_INCLUDE_BLOCK: &str = r##"# Merge another TOML file (or list of files) into this config.
# Relative paths resolve against this file's directory. Included tables are
# deep-merged first; keys in this file then overlay them. Missing files error.
# Do not write other keys as `name =` in these comments — --merge-config
# treats any commented `key =` line as that key already being present.
# include = "base.toml"
# include = ["base.toml", "overrides.toml"]"##;

const DEFAULT_INCLUDE_OPTIONAL_BLOCK: &str = r##"# Like include, but silently skips missing files (useful for theme fragments
# generated by an external tool such as Noctalia before its first render).
# Relative paths resolve against this file's directory; optional includes
# merge after required includes and before this file's own keys.
# include_optional = "themes/noctalia.toml"
# include_optional = ["themes/noctalia.toml", "local.toml"]"##;

const DEFAULT_COLOR_BLOCK: &str = r##"# When to emit ANSI colour: "auto" (default), "always", or "never".
# "always" and "never" override the NO_COLOR environment variable.
# color = "auto""##;

const DEFAULT_CUSTOM_THEME_BLOCK: &str = r##"# Custom theme color overrides (used when theme = "custom" or when partial overrides are provided)
# Colors can be named (e.g. "bright_cyan") or hex (e.g. "#89b4fa")
# [custom_theme]
# label_color = "bright_cyan"
# value_color = "white"
# accent_color = "bright_green"
# title_color = "bright_yellow"
# separator_color = "bright_black""##;

const DEFAULT_SHOW_LOGO_BLOCK: &str = r##"# Whether to show the ASCII logo (CLI: --show-logo / --no-logo)
# show_logo = true"##;

const DEFAULT_ASCII_ONLY_BLOCK: &str = r##"# Force ASCII-only output (even if graphical logos are supported) (CLI: --ascii-logo / --no-ascii-logo)
# ascii_only = false"##;

const DEFAULT_CHAFA_BLOCK: &str = r##"# Force Chafa symbols output (even if graphical logos are supported) (CLI: --chafa-logo / --no-chafa-logo)
# chafa = false"##;

const DEFAULT_LOGO_BLOCK: &str = r##"# Force a specific distribution logo by name/ID
# logo = "arch""##;

const DEFAULT_LOGO_PATH_BLOCK: &str = r##"# Path to a custom logo file (PNG/image or ASCII .txt). Overrides detected distro and --logo
# logo_path = """##;

const DEFAULT_LOGO_POSITION_BLOCK: &str = r##"# Logo placement relative to system information: "right" (default), "left", or "top" (CLI: --logo-position)
# logo_position = "right""##;

const DEFAULT_SHOW_BARS_BLOCK: &str = r##"# Show inline percentage progress bars on memory, swap, disk, battery, cpu-usage, gpu-usage, and npu-usage, plus rolling sparklines in --watch (defaults to on in --watch, off otherwise; CLI: --bars / --no-bars)
# show_bars = false"##;

const DEFAULT_MODE_BLOCK: &str = r##"# Default output mode: "short", "standard" (default), "long", or "full"
# Overridden by --mode, --short, --long, or --full on the CLI.
# mode = "standard""##;

const DEFAULT_FORMAT_BLOCK: &str = r##"# Default output format: "text" (default), "json", "jsonl", "markdown", or "raw"
# Overridden by --format, --json, --markdown, or --raw on the CLI.
# format = "text""##;

const DEFAULT_SECTIONS_BLOCK: &str = r##"# Group output fields under themed section headers (CLI: --sections / --no-sections)
# sections = false"##;

/// All recognized top-level [`Config`] keys (must stay 1:1 with [`Config`] fields;
/// `include`/`include_optional` are stripped earlier by `load_toml_table`).
pub(crate) const KNOWN_CONFIG_KEYS: &[&str] = &[
    "theme",
    "color",
    "show_logo",
    "ascii_only",
    "chafa",
    "logo",
    "logo_path",
    "logo_position",
    "show_bars",
    "mode",
    "format",
    "sections",
    "fields",
    "exclude_fields",
    "offline",
    "private",
    "temp_unit",
    "custom_theme",
    "weather_location",
    "weather_unit",
];

/// All recognized `[custom_theme]` keys (must stay 1:1 with [`CustomTheme`] fields).
pub(crate) const KNOWN_CUSTOM_THEME_KEYS: &[&str] = &[
    "label_color",
    "value_color",
    "accent_color",
    "title_color",
    "separator_color",
];

/// Returns non-fatal warnings for unrecognized top-level or `[custom_theme]` keys in `table`.
pub fn unknown_key_warnings(table: &toml::Table) -> Vec<String> {
    let mut warnings = Vec::new();
    for (key, value) in table {
        if !KNOWN_CONFIG_KEYS.contains(&key.as_str()) {
            let msg = if let Some(suggestion) = crate::fields::closest_match(key, KNOWN_CONFIG_KEYS)
            {
                format!("warning: unknown config key \"{key}\" (did you mean '{suggestion}'?)")
            } else {
                format!(
                    "warning: unknown config key \"{key}\" (run `retch --generate-config` to see valid keys)"
                )
            };
            warnings.push(msg);
        } else if key == "custom_theme" {
            if let Some(sub) = value.as_table() {
                for subkey in sub.keys() {
                    if !KNOWN_CUSTOM_THEME_KEYS.contains(&subkey.as_str()) {
                        let msg = if let Some(suggestion) =
                            crate::fields::closest_match(subkey, KNOWN_CUSTOM_THEME_KEYS)
                        {
                            format!(
                                "warning: unknown [custom_theme] key \"{subkey}\" (did you mean '{suggestion}'?)"
                            )
                        } else {
                            format!(
                                "warning: unknown [custom_theme] key \"{subkey}\" (valid keys: {})",
                                KNOWN_CUSTOM_THEME_KEYS.join(", ")
                            )
                        };
                        warnings.push(msg);
                    }
                }
            }
        }
    }
    warnings
}

const DEFAULT_EXCLUDE_FIELDS_BLOCK: &str = r##"# Fields to omit from the active mode or fields list (comma-separated on CLI via --exclude-fields)
# exclude_fields = []"##;

const DEFAULT_OFFLINE_BLOCK: &str = r##"# Skip network probes (public-ip, weather) by default (CLI: --offline / --online)
# offline = false"##;

const DEFAULT_PRIVATE_BLOCK: &str = r##"# Redact or omit identifying fields (host, user, IPs, Wi-Fi SSID, domains, weather location) (CLI: --private / --redact / --no-private)
# private = false"##;

const DEFAULT_TEMP_UNIT_BLOCK: &str = r##"# Unit for hardware sensor temperatures: "celsius" (default) or "fahrenheit" (aliases "c", "f") (CLI: --temp-unit)
# temp_unit = "celsius""##;

const DEFAULT_WEATHER_LOCATION_BLOCK: &str = r##"# Location for weather lookup (city name, ZIP code, airport code, or lat/lon coordinates).
# If unset, your location is auto-detected from your IP address.
# Examples: "London", "10001", "SFO", "48.8566,2.3522"
# weather_location = """##;

const DEFAULT_WEATHER_UNIT_BLOCK: &str = r##"# Temperature unit for weather: "fahrenheit" (default) or "celsius" (aliases "f", "c") (CLI: --weather-unit)
# weather_unit = "fahrenheit""##;

fn contains_key_line(content: &str, key: &str) -> bool {
    for line in content.lines() {
        let trimmed = line.trim();
        let without_comment = trimmed
            .strip_prefix('#')
            .map(|s| s.trim())
            .unwrap_or(trimmed);

        if let Some(rest) = without_comment.strip_prefix(key) {
            let rest = rest.trim();
            if rest.starts_with('=') {
                return true;
            }
        }
    }
    false
}

fn contains_custom_theme(content: &str) -> bool {
    for line in content.lines() {
        let trimmed = line.trim();
        let without_comment = trimmed
            .strip_prefix('#')
            .map(|s| s.trim())
            .unwrap_or(trimmed);

        let cleaned = without_comment.replace(' ', "");
        if cleaned.contains("[custom_theme]") {
            return true;
        }
    }
    false
}

/// Read a TOML config file, resolving `include` and `include_optional`
/// recursively into one table.
///
/// Both keys accept a string path or an array of string paths and are stripped
/// from the result (neither is a [`Config`] field). Relative paths resolve
/// against `path`'s parent directory. Required `include` entries merge left-to-right,
/// followed by `include_optional` entries left-to-right (skipping missing files),
/// followed by this file's own keys. Cycle detection uses canonical paths when
/// available, otherwise the path as given.
fn load_toml_table(
    path: &Path,
    depth: usize,
    optional: bool,
    kind: &'static str,
    visiting: &mut HashSet<PathBuf>,
    trace: &mut Vec<ConfigIncludeEntry>,
) -> anyhow::Result<Option<toml::Table>> {
    anyhow::ensure!(
        depth <= MAX_INCLUDE_DEPTH,
        "Config include nesting exceeds maximum depth ({MAX_INCLUDE_DEPTH}) at {}",
        path.display()
    );

    let identity = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    anyhow::ensure!(
        visiting.insert(identity.clone()),
        "Config include cycle detected at {}",
        path.display()
    );

    let Some(contents) = read_config_bytes(path, optional)? else {
        visiting.remove(&identity);
        trace.push(ConfigIncludeEntry {
            path: path.to_path_buf(),
            kind,
            depth,
            loaded: false,
        });
        return Ok(None);
    };
    trace.push(ConfigIncludeEntry {
        path: path.to_path_buf(),
        kind,
        depth,
        loaded: true,
    });
    let mut table: toml::Table = toml::from_str(&contents)
        .map_err(|e| anyhow::anyhow!("Failed to parse config {}: {e}", path.display()))?;

    let include_paths = take_include_paths(&mut table, "include", path)?;
    let optional_paths = take_include_paths(&mut table, "include_optional", path)?;
    let mut merged = toml::Table::new();
    if let Some(parent) = path.parent() {
        for inc in include_paths {
            let resolved = resolve_include_path(parent, &inc);
            let included =
                load_toml_table(&resolved, depth + 1, false, "include", visiting, trace)?
                    .expect("required include always yields a table");
            deep_merge_table(&mut merged, included);
        }
        for inc in optional_paths {
            let resolved = resolve_include_path(parent, &inc);
            if let Some(included) = load_toml_table(
                &resolved,
                depth + 1,
                true,
                "include_optional",
                visiting,
                trace,
            )? {
                deep_merge_table(&mut merged, included);
            }
        }
        if !parent.as_os_str().is_empty() {
            if let Some(toml::Value::String(raw_logo_path)) = table.get_mut("logo_path") {
                let trimmed = raw_logo_path.trim();
                if !trimmed.is_empty() {
                    let expanded = crate::logo::expand_tilde(trimmed);
                    if !expanded.is_absolute() {
                        *raw_logo_path = parent.join(expanded).to_string_lossy().into_owned();
                    }
                }
            }
        }
    }
    deep_merge_table(&mut merged, table);

    visiting.remove(&identity);
    Ok(Some(merged))
}

/// Read a config/include file with the same size and regularity checks as the
/// original single-file loader.
///
/// When `optional` is `true`, [`std::io::ErrorKind::NotFound`] returns `Ok(None)`;
/// all other errors (permission denied, non-regular files, oversized files) fail
/// with the path attached.
fn read_config_bytes(path: &Path, optional: bool) -> anyhow::Result<Option<String>> {
    let path_meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(err) if optional && err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(err) => {
            return Err(err).with_context(|| format!("Failed to read config {}", path.display()));
        }
    };
    anyhow::ensure!(
        path_meta.is_file(),
        "Config path {} is not a regular file",
        path.display()
    );
    anyhow::ensure!(
        path_meta.len() <= MAX_CONFIG_BYTES,
        "Config file {} exceeds maximum size ({} bytes)",
        path.display(),
        MAX_CONFIG_BYTES
    );
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(err) if optional && err.kind() == std::io::ErrorKind::NotFound => {
            return Ok(None);
        }
        Err(err) => {
            return Err(err).with_context(|| format!("Failed to read config {}", path.display()));
        }
    };
    let meta = file
        .metadata()
        .with_context(|| format!("Failed to read config {}", path.display()))?;
    anyhow::ensure!(
        meta.is_file(),
        "Config path {} is not a regular file",
        path.display()
    );
    anyhow::ensure!(
        meta.len() <= MAX_CONFIG_BYTES,
        "Config file {} exceeds maximum size ({} bytes)",
        path.display(),
        MAX_CONFIG_BYTES
    );
    let mut contents = String::with_capacity(meta.len() as usize);
    file.take(MAX_CONFIG_BYTES)
        .read_to_string(&mut contents)
        .with_context(|| format!("Failed to read config {}", path.display()))?;
    Ok(Some(contents))
}

/// Remove and return include paths from `table` under `key` (`"include"` or
/// `"include_optional"`).
///
/// Accepts `key = "file.toml"` or `key = ["a.toml", "b.toml"]`. Empty/blank
/// strings are rejected so typos cannot silently vanish under optional includes.
fn take_include_paths(
    table: &mut toml::Table,
    key: &str,
    source: &Path,
) -> anyhow::Result<Vec<String>> {
    let Some(value) = table.remove(key) else {
        return Ok(Vec::new());
    };
    match value {
        toml::Value::String(s) => {
            anyhow::ensure!(
                !s.trim().is_empty(),
                "Config {key} entry in {} must not be empty",
                source.display()
            );
            Ok(vec![s])
        }
        toml::Value::Array(items) => {
            let mut paths = Vec::with_capacity(items.len());
            for item in items {
                match item {
                    toml::Value::String(s) => {
                        anyhow::ensure!(
                            !s.trim().is_empty(),
                            "Config {key} entry in {} must not be empty",
                            source.display()
                        );
                        paths.push(s);
                    }
                    other => {
                        anyhow::bail!(
                            "Config {key} in {} must be a string or array of strings, got {}",
                            source.display(),
                            other.type_str()
                        );
                    }
                }
            }
            Ok(paths)
        }
        other => anyhow::bail!(
            "Config {key} in {} must be a string or array of strings, got {}",
            source.display(),
            other.type_str()
        ),
    }
}

/// Resolve an include path: absolute paths are used as-is; relative paths are
/// joined to `base` (the including file's directory).
fn resolve_include_path(base: &Path, include: &str) -> PathBuf {
    let candidate = PathBuf::from(include);
    if candidate.is_absolute() {
        candidate
    } else {
        base.join(candidate)
    }
}

/// Deep-merge `overlay` into `base`: tables recurse, all other values replace.
fn deep_merge_table(base: &mut toml::Table, overlay: toml::Table) {
    for (key, overlay_value) in overlay {
        match (base.get_mut(&key), overlay_value) {
            (Some(toml::Value::Table(base_table)), toml::Value::Table(overlay_table)) => {
                deep_merge_table(base_table, overlay_table);
            }
            (_, overlay_value) => {
                base.insert(key, overlay_value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Cli;
    use clap::Parser;

    #[test]
    fn test_config_merge_with_cli() {
        use crate::cli::ColorChoice;
        let config = Config {
            theme: Some("dark".to_string()),
            color: Some(ColorChoice::Always),
            show_logo: Some(true),
            ascii_only: Some(false),
            fields: Some(vec!["os".to_string(), "kernel".to_string()]),
            ..Default::default()
        };

        // Test color override and preservation
        let cli = Cli::try_parse_from(["retch"]).unwrap();
        let merged = config.merge_with_cli(&cli);
        assert_eq!(merged.color, Some(ColorChoice::Always));

        let cli = Cli::try_parse_from(["retch", "--color", "never"]).unwrap();
        let merged = config.merge_with_cli(&cli);
        assert_eq!(merged.color, Some(ColorChoice::Never));

        // Test theme override
        let cli = Cli::try_parse_from(["retch", "--theme", "light"]).unwrap();
        let merged = config.merge_with_cli(&cli);
        assert_eq!(merged.theme, Some("light".to_string()));

        // Test no-logo override
        let cli = Cli::try_parse_from(["retch", "--no-logo"]).unwrap();
        let merged = config.merge_with_cli(&cli);
        assert_eq!(merged.show_logo, Some(false));

        // Test ascii-logo override
        let cli = Cli::try_parse_from(["retch", "--ascii-logo"]).unwrap();
        let merged = config.merge_with_cli(&cli);
        assert_eq!(merged.ascii_only, Some(true));

        // Test logo override
        let cli = Cli::try_parse_from(["retch", "--logo", "manjaro"]).unwrap();
        let merged = config.merge_with_cli(&cli);
        assert_eq!(merged.logo, Some("manjaro".to_string()));

        // Test fields override
        let cli = Cli::try_parse_from(["retch", "--fields", "cpu,gpu,memory"]).unwrap();
        let merged = config.merge_with_cli(&cli);
        assert_eq!(
            merged.fields,
            Some(vec![
                "cpu".to_string(),
                "gpu".to_string(),
                "memory".to_string()
            ])
        );
        // Test fields edge case (spaces, empty values)
        let cli = Cli::try_parse_from(["retch", "--fields", "  cpu , , gpu "]).unwrap();
        let merged = config.merge_with_cli(&cli);
        assert_eq!(
            merged.fields,
            Some(vec!["cpu".to_string(), "gpu".to_string()])
        );
    }

    #[test]
    fn test_config_load_valid() {
        let temp_dir = std::env::temp_dir();
        let file_path = temp_dir.join("valid_config.toml");
        std::fs::write(&file_path, "theme = \"dark\"\nshow_logo = true\n").unwrap();

        let config = Config::load(Some(file_path.to_str().unwrap())).unwrap();
        assert_eq!(config.theme, Some("dark".to_string()));
        assert_eq!(config.show_logo, Some(true));

        let _ = std::fs::remove_file(file_path);
    }

    #[test]
    fn test_config_load_invalid() {
        let temp_dir = std::env::temp_dir();
        let file_path = temp_dir.join("invalid_config.toml");
        std::fs::write(&file_path, "theme = dark\n").unwrap(); // Missing quotes makes it invalid TOML

        let config = Config::load(Some(file_path.to_str().unwrap()));
        assert!(config.is_err());

        let _ = std::fs::remove_file(file_path);
    }

    #[test]
    fn test_config_load_missing() {
        let config = Config::load(Some("non_existent_file.toml")).unwrap();
        assert_eq!(config.theme, None);
        assert_eq!(config.show_logo, None);
    }

    #[test]
    fn test_merge_defaults_all_present() {
        let existing = "theme = \"dark\"\ninclude = \"base.toml\"\ninclude_optional = \"themes/noctalia.toml\"\ncolor = \"auto\"\nshow_logo = true\nascii_only = false\nchafa = false\nlogo = \"fedora\"\nlogo_path = \"\"\nlogo_position = \"right\"\nshow_bars = false\nmode = \"standard\"\nformat = \"text\"\nsections = false\nfields = [\"os\"]\nexclude_fields = []\noffline = false\nprivate = false\ntemp_unit = \"celsius\"\nweather_location = \"London\"\nweather_unit = \"fahrenheit\"\n[custom_theme]\nlabel_color = \"red\"\n";
        let (merged, additions) = Config::merge_defaults(existing);
        assert!(additions.is_empty());
        assert_eq!(merged.trim(), existing.trim());
    }

    #[test]
    fn test_merge_defaults_commented_ignored() {
        let existing = "# theme = \"auto\"\n# include = \"base.toml\"\n# include_optional = \"themes/noctalia.toml\"\n# color = \"auto\"\n# show_logo = true\n# ascii_only = false\n# chafa = false\n# logo = \"arch\"\n# logo_path = \"\"\n# logo_position = \"right\"\n# show_bars = false\n# mode = \"standard\"\n# format = \"text\"\n# sections = false\n# fields = []\n# exclude_fields = []\n# offline = false\n# private = false\n# temp_unit = \"celsius\"\n# weather_location = \"\"\n# weather_unit = \"fahrenheit\"\n# [custom_theme]\n";
        let (merged, additions) = Config::merge_defaults(existing);
        assert!(additions.is_empty());
        assert_eq!(merged.trim(), existing.trim());
    }

    #[test]
    fn test_merge_defaults_missing_some() {
        let existing = "theme = \"light\"\n";
        let (merged, additions) = Config::merge_defaults(existing);
        assert_eq!(
            additions,
            vec![
                "include",
                "include_optional",
                "color",
                "show_logo",
                "ascii_only",
                "chafa",
                "logo",
                "logo_path",
                "logo_position",
                "show_bars",
                "mode",
                "format",
                "sections",
                "fields",
                "exclude_fields",
                "offline",
                "private",
                "temp_unit",
                "weather_location",
                "weather_unit",
                "custom_theme"
            ]
        );
        assert!(merged.contains("theme = \"light\""));
        assert!(merged.contains("include = \"base.toml\""));
        assert!(merged.contains("include_optional = \"themes/noctalia.toml\""));
        assert!(merged.contains("color = \"auto\""));
        assert!(merged.contains("show_logo = true"));
        assert!(merged.contains("ascii_only = false"));
        assert!(merged.contains("chafa = false"));
        assert!(merged.contains("logo = \"arch\""));
        assert!(merged.contains("logo_path = \"\""));
        assert!(merged.contains("logo_position = \"right\""));
        assert!(merged.contains("show_bars = false"));
        assert!(merged.contains("mode = \"standard\""));
        assert!(merged.contains("format = \"text\""));
        assert!(merged.contains("sections = false"));
        assert!(merged.contains("fields = ["));
        assert!(merged.contains("exclude_fields = []"));
        assert!(merged.contains("offline = false"));
        assert!(merged.contains("private = false"));
        assert!(merged.contains("temp_unit = \"celsius\""));
        assert!(merged.contains("[custom_theme]"));
    }

    #[test]
    fn test_merge_defaults_include_docs_do_not_poison_other_keys() {
        // Bugbot: an earlier draft of DEFAULT_INCLUDE_BLOCK embedded
        // `#   theme = "custom"` as a usage example. contains_key_line treats
        // any commented `key =` line as the key being present, so a later
        // --merge-config would skip adding the real theme block. Neither
        // include docs block may contain any other key's `name =` shape.
        let other_keys = [
            "theme",
            "color",
            "show_logo",
            "ascii_only",
            "chafa",
            "logo",
            "logo_path",
            "logo_position",
            "show_bars",
            "mode",
            "format",
            "sections",
            "fields",
            "exclude_fields",
            "offline",
            "private",
            "temp_unit",
            "weather_location",
            "weather_unit",
        ];
        for key in other_keys {
            assert!(
                !contains_key_line(DEFAULT_INCLUDE_BLOCK, key),
                "DEFAULT_INCLUDE_BLOCK must not contain commented {key} = line"
            );
            assert!(
                !contains_key_line(DEFAULT_INCLUDE_OPTIONAL_BLOCK, key),
                "DEFAULT_INCLUDE_OPTIONAL_BLOCK must not contain commented {key} = line"
            );
        }
        assert!(!contains_key_line(
            DEFAULT_INCLUDE_BLOCK,
            "include_optional"
        ));
        assert!(!contains_key_line(
            DEFAULT_INCLUDE_OPTIONAL_BLOCK,
            "include"
        ));
        assert!(!contains_custom_theme(DEFAULT_INCLUDE_BLOCK));
        assert!(!contains_custom_theme(DEFAULT_INCLUDE_OPTIONAL_BLOCK));

        let (_, additions_req) = Config::merge_defaults(DEFAULT_INCLUDE_BLOCK);
        assert!(
            additions_req.contains(&"theme") && additions_req.contains(&"include_optional"),
            "include docs alone must still merge theme and include_optional: {additions_req:?}"
        );
        let (_, additions_opt) = Config::merge_defaults(DEFAULT_INCLUDE_OPTIONAL_BLOCK);
        assert!(
            additions_opt.contains(&"theme") && additions_opt.contains(&"include"),
            "include_optional docs alone must still merge theme and include: {additions_opt:?}"
        );
    }

    #[test]
    fn test_config_load_include_string() {
        let dir = std::env::temp_dir().join("retch_include_string_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("themes")).unwrap();
        fs::write(
            dir.join("themes/noctalia.toml"),
            "theme = \"custom\"\n[custom_theme]\nlabel_color = \"#89b4fa\"\nvalue_color = \"#cdd6f4\"\n",
        )
        .unwrap();
        let main = dir.join("config.toml");
        fs::write(
            &main,
            "include = \"themes/noctalia.toml\"\nshow_logo = false\n",
        )
        .unwrap();

        let config = Config::load(Some(main.to_str().unwrap())).unwrap();
        assert_eq!(config.theme.as_deref(), Some("custom"));
        assert_eq!(config.show_logo, Some(false));
        let custom = config.custom_theme.expect("custom_theme from include");
        assert_eq!(custom.label_color.as_deref(), Some("#89b4fa"));
        assert_eq!(custom.value_color.as_deref(), Some("#cdd6f4"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_config_load_include_overlay_wins() {
        let dir = std::env::temp_dir().join("retch_include_overlay_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("themes")).unwrap();
        fs::write(
            dir.join("themes/noctalia.toml"),
            "theme = \"custom\"\n[custom_theme]\nlabel_color = \"#111111\"\nvalue_color = \"#222222\"\n",
        )
        .unwrap();
        let main = dir.join("config.toml");
        fs::write(
            &main,
            "include = \"themes/noctalia.toml\"\ntheme = \"dark\"\n[custom_theme]\nlabel_color = \"#abcdef\"\n",
        )
        .unwrap();

        let config = Config::load(Some(main.to_str().unwrap())).unwrap();
        assert_eq!(config.theme.as_deref(), Some("dark"));
        let custom = config.custom_theme.expect("merged custom_theme");
        // Main overlays include: label from main, value retained from include.
        assert_eq!(custom.label_color.as_deref(), Some("#abcdef"));
        assert_eq!(custom.value_color.as_deref(), Some("#222222"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_config_load_include_array_order() {
        let dir = std::env::temp_dir().join("retch_include_array_test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.toml"), "theme = \"light\"\nlogo = \"arch\"\n").unwrap();
        fs::write(dir.join("b.toml"), "theme = \"dark\"\n").unwrap();
        let main = dir.join("config.toml");
        fs::write(&main, "include = [\"a.toml\", \"b.toml\"]\n").unwrap();

        let config = Config::load(Some(main.to_str().unwrap())).unwrap();
        // Later includes overlay earlier ones; main has no theme of its own.
        assert_eq!(config.theme.as_deref(), Some("dark"));
        assert_eq!(config.logo.as_deref(), Some("arch"));

        let _ = fs::remove_dir_all(&dir);
    }

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("retch_{name}_{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn path(&self) -> &Path {
            &self.0
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn test_config_load_include_missing_errors() {
        let dir = TempDir::new("include_missing_test");
        let main = dir.path().join("config.toml");
        fs::write(&main, "include = \"missing.toml\"\n").unwrap();

        let err = Config::load(Some(main.to_str().unwrap())).unwrap_err();
        let msg = format!("{err:#}");
        assert!(
            msg.contains("missing.toml"),
            "expected missing-include path in error, got: {msg}"
        );
    }

    #[test]
    fn test_config_load_include_cycle_errors() {
        let dir = TempDir::new("include_cycle_test");
        fs::write(dir.path().join("a.toml"), "include = \"b.toml\"\n").unwrap();
        fs::write(dir.path().join("b.toml"), "include = \"a.toml\"\n").unwrap();
        let main = dir.path().join("config.toml");
        fs::write(&main, "include = \"a.toml\"\n").unwrap();

        let err = Config::load(Some(main.to_str().unwrap())).unwrap_err();
        assert!(
            err.to_string().contains("cycle"),
            "expected cycle error, got: {err}"
        );
    }

    #[test]
    fn test_config_load_include_optional_missing_string_succeeds() {
        let dir = TempDir::new("include_opt_missing_str");
        let main = dir.path().join("config.toml");
        fs::write(
            &main,
            "include_optional = \"themes/noctalia.toml\"\ntheme = \"dark\"\n",
        )
        .unwrap();

        let config = Config::load(Some(main.to_str().unwrap())).unwrap();
        assert_eq!(config.theme.as_deref(), Some("dark"));
        assert!(config.custom_theme.is_none());
    }

    #[test]
    fn test_config_load_include_optional_missing_array_entry_skips_missing_and_loads_present() {
        let dir = TempDir::new("include_opt_missing_arr");
        fs::create_dir_all(dir.path().join("themes")).unwrap();
        fs::write(
            dir.path().join("themes/real.toml"),
            "theme = \"custom\"\n[custom_theme]\nlabel_color = \"#89b4fa\"\n",
        )
        .unwrap();
        let main = dir.path().join("config.toml");
        fs::write(
            &main,
            "include_optional = [\"themes/missing.toml\", \"themes/real.toml\", \"themes/also_missing.toml\"]\n",
        )
        .unwrap();

        let config = Config::load(Some(main.to_str().unwrap())).unwrap();
        assert_eq!(config.theme.as_deref(), Some("custom"));
        assert_eq!(
            config.custom_theme.unwrap().label_color.as_deref(),
            Some("#89b4fa")
        );
    }

    #[test]
    fn test_config_load_include_optional_precedence_after_required_before_main() {
        let dir = TempDir::new("include_opt_precedence");
        fs::write(
            dir.path().join("req.toml"),
            "theme = \"dark\"\nlogo = \"arch\"\n[custom_theme]\nlabel_color = \"#111111\"\nvalue_color = \"#222222\"\naccent_color = \"#333333\"\n",
        )
        .unwrap();
        fs::write(
            dir.path().join("opt.toml"),
            "theme = \"custom\"\n[custom_theme]\nlabel_color = \"#444444\"\nvalue_color = \"#555555\"\n",
        )
        .unwrap();
        let main = dir.path().join("config.toml");
        fs::write(
            &main,
            "include = \"req.toml\"\ninclude_optional = \"opt.toml\"\n[custom_theme]\nvalue_color = \"#666666\"\n",
        )
        .unwrap();

        let config = Config::load(Some(main.to_str().unwrap())).unwrap();
        // Required < optional < main
        assert_eq!(config.theme.as_deref(), Some("custom"));
        assert_eq!(config.logo.as_deref(), Some("arch"));
        let custom = config.custom_theme.expect("merged custom_theme");
        assert_eq!(custom.label_color.as_deref(), Some("#444444"));
        assert_eq!(custom.value_color.as_deref(), Some("#666666"));
        assert_eq!(custom.accent_color.as_deref(), Some("#333333"));
    }

    #[test]
    fn test_config_load_include_optional_invalid_toml_errors() {
        let dir = TempDir::new("include_opt_bad_toml");
        fs::write(dir.path().join("bad.toml"), "theme = unquoted\n").unwrap();
        let main = dir.path().join("config.toml");
        fs::write(&main, "include_optional = \"bad.toml\"\n").unwrap();

        let err = Config::load(Some(main.to_str().unwrap())).unwrap_err();
        assert!(err.to_string().contains("bad.toml"), "got: {err}");
    }

    #[test]
    fn test_config_load_include_optional_directory_errors() {
        let dir = TempDir::new("include_opt_dir");
        fs::create_dir_all(dir.path().join("subdir")).unwrap();
        let main = dir.path().join("config.toml");
        fs::write(&main, "include_optional = \"subdir\"\n").unwrap();

        let err = Config::load(Some(main.to_str().unwrap())).unwrap_err();
        assert!(
            err.to_string().contains("not a regular file"),
            "expected non-regular file error, got: {err}"
        );
    }

    #[test]
    fn test_config_load_include_optional_nested_required_missing_errors() {
        let dir = TempDir::new("include_opt_nested_req");
        fs::write(
            dir.path().join("opt.toml"),
            "include = \"missing_inner.toml\"\n",
        )
        .unwrap();
        let main = dir.path().join("config.toml");
        fs::write(&main, "include_optional = \"opt.toml\"\n").unwrap();

        let err = Config::load(Some(main.to_str().unwrap())).unwrap_err();
        let msg = format!("{err:#}");
        assert!(
            msg.contains("missing_inner.toml"),
            "expected nested missing required include error, got: {msg}"
        );
    }

    #[test]
    fn test_config_load_include_optional_cycle_errors() {
        let dir = TempDir::new("include_opt_cycle");
        fs::write(dir.path().join("a.toml"), "include_optional = \"b.toml\"\n").unwrap();
        fs::write(dir.path().join("b.toml"), "include_optional = \"a.toml\"\n").unwrap();
        let main = dir.path().join("config.toml");
        fs::write(&main, "include_optional = \"a.toml\"\n").unwrap();

        let err = Config::load(Some(main.to_str().unwrap())).unwrap_err();
        assert!(
            err.to_string().contains("cycle"),
            "expected cycle error, got: {err}"
        );
    }

    #[test]
    fn test_config_merge_with_cli_theme_precedence_over_custom_theme() {
        let base_cfg = Config {
            theme: Some("custom".to_string()),
            custom_theme: Some(CustomTheme {
                label_color: Some("#123456".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        };

        // No --theme keeps custom_theme.
        let cli = Cli::try_parse_from(["retch"]).unwrap();
        let merged = base_cfg.merge_with_cli(&cli);
        assert_eq!(merged.theme.as_deref(), Some("custom"));
        assert!(merged.custom_theme.is_some());

        // --theme custom / CUSTOM keeps custom_theme.
        for val in ["custom", "CUSTOM"] {
            let cli = Cli::try_parse_from(["retch", "--theme", val]).unwrap();
            let merged = base_cfg.merge_with_cli(&cli);
            assert_eq!(merged.theme.as_deref(), Some(val));
            assert!(
                merged.custom_theme.is_some(),
                "--theme {val} must preserve custom_theme"
            );
        }

        // --theme solarized-dark clears custom_theme so the requested theme is not overridden.
        let cli = Cli::try_parse_from(["retch", "--theme", "solarized-dark"]).unwrap();
        let merged = base_cfg.merge_with_cli(&cli);
        assert_eq!(merged.theme.as_deref(), Some("solarized-dark"));
        assert!(merged.custom_theme.is_none());
    }

    #[test]
    fn test_deep_merge_table_nested() {
        let mut base: toml::Table =
            toml::from_str("[custom_theme]\nlabel_color = \"red\"\nvalue_color = \"white\"\n")
                .unwrap();
        let overlay: toml::Table =
            toml::from_str("[custom_theme]\nlabel_color = \"blue\"\n").unwrap();
        deep_merge_table(&mut base, overlay);
        let custom = base.get("custom_theme").unwrap().as_table().unwrap();
        assert_eq!(custom.get("label_color").unwrap().as_str(), Some("blue"));
        assert_eq!(custom.get("value_color").unwrap().as_str(), Some("white"));
    }

    #[test]
    fn test_config_color_parsing() {
        use crate::cli::ColorChoice;
        for (raw, expected) in [
            ("color = \"auto\"\n", ColorChoice::Auto),
            ("color = \"always\"\n", ColorChoice::Always),
            ("color = \"never\"\n", ColorChoice::Never),
        ] {
            let cfg: Config = toml::from_str(raw).unwrap();
            assert_eq!(cfg.color, Some(expected), "failed for {raw:?}");
        }
        assert!(toml::from_str::<Config>("color = \"bogus\"\n").is_err());
    }

    #[test]
    fn test_config_mode_and_exclude_fields_parsing() {
        use crate::fields::Mode;
        for (raw, expected) in [
            ("mode = \"short\"\n", Mode::Short),
            ("mode = \"standard\"\n", Mode::Standard),
            ("mode = \"default\"\n", Mode::Standard),
            ("mode = \"long\"\n", Mode::Long),
            ("mode = \"full\"\n", Mode::Full),
        ] {
            let cfg: Config = toml::from_str(raw).unwrap();
            assert_eq!(cfg.mode, Some(expected), "failed for {raw:?}");
        }
        assert!(toml::from_str::<Config>("mode = \"bogus\"\n").is_err());

        let cfg: Config =
            toml::from_str("mode = \"long\"\nexclude_fields = [\"public-ip\", \"dns\"]\n").unwrap();
        assert_eq!(cfg.mode, Some(Mode::Long));
        assert_eq!(
            cfg.exclude_fields,
            Some(vec!["public-ip".to_string(), "dns".to_string()])
        );
    }

    #[test]
    fn test_config_offline_private_and_temp_unit_parsing() {
        use retch_sysinfo::TempUnit;
        for (raw, expected) in [
            ("temp_unit = \"celsius\"\n", TempUnit::Celsius),
            ("temp_unit = \"c\"\n", TempUnit::Celsius),
            ("temp_unit = \"fahrenheit\"\n", TempUnit::Fahrenheit),
            ("temp_unit = \"f\"\n", TempUnit::Fahrenheit),
        ] {
            let cfg: Config = toml::from_str(raw).unwrap();
            assert_eq!(cfg.temp_unit, Some(expected), "failed for {raw:?}");
        }
        assert!(toml::from_str::<Config>("temp_unit = \"kelvin\"\n").is_err());

        let cfg: Config = toml::from_str("offline = true\nprivate = true\n").unwrap();
        assert_eq!(cfg.offline, Some(true));
        assert_eq!(cfg.private, Some(true));

        let cli = Cli::try_parse_from([
            "retch",
            "--offline",
            "--redact",
            "--temp-unit",
            "fahrenheit",
        ])
        .unwrap();
        let merged = Config::default().merge_with_cli(&cli);
        assert_eq!(merged.offline, Some(true));
        assert_eq!(merged.private, Some(true));
        assert_eq!(merged.temp_unit, Some(TempUnit::Fahrenheit));
    }

    #[test]
    fn test_default_fields_include_battery() {
        assert!(crate::fields::config_fields_block().contains("battery"));
    }

    #[test]
    fn test_config_visual_options_parsing_and_merge() {
        use crate::cli::LogoPosition;

        for (raw, expected) in [
            ("logo_position = \"right\"\n", LogoPosition::Right),
            ("logo_position = \"left\"\n", LogoPosition::Left),
            ("logo_position = \"top\"\n", LogoPosition::Top),
        ] {
            let cfg: Config = toml::from_str(raw).unwrap();
            assert_eq!(cfg.logo_position, Some(expected), "failed for {raw:?}");
        }
        assert!(toml::from_str::<Config>("logo_position = \"bottom\"\n").is_err());

        let cfg: Config = toml::from_str(
            "show_bars = true\nlogo_path = \"/tmp/custom.png\"\nlogo_position = \"left\"\n",
        )
        .unwrap();
        assert_eq!(cfg.show_bars, Some(true));
        assert_eq!(cfg.logo_path.as_deref(), Some("/tmp/custom.png"));
        assert_eq!(cfg.logo_position, Some(LogoPosition::Left));

        let cli = Cli::try_parse_from([
            "retch",
            "--bars",
            "--logo-path",
            "/tmp/override.txt",
            "--logo-position",
            "top",
        ])
        .unwrap();
        let merged = cfg.merge_with_cli(&cli);
        assert_eq!(merged.show_bars, Some(true));
        assert_eq!(merged.logo_path.as_deref(), Some("/tmp/override.txt"));
        assert_eq!(merged.logo_position, Some(LogoPosition::Top));
    }

    #[test]
    fn test_config_load_resolves_relative_logo_path_against_config_dir() {
        let dir =
            std::env::temp_dir().join(format!("retch_cfg_logo_path_dir_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("themes")).unwrap();

        // Root config relative path resolves against config directory.
        let root_cfg = dir.join("config.toml");
        let root_cfg_str = root_cfg.to_str().unwrap();
        fs::write(&root_cfg, "logo_path = \"art/logo.txt\"\n").unwrap();
        let loaded = Config::load(Some(root_cfg_str)).unwrap();
        assert_eq!(
            loaded.logo_path.as_deref(),
            Some(dir.join("art/logo.txt").to_string_lossy().as_ref())
        );

        // Included fragment relative path resolves against the fragment's directory.
        let frag_cfg = dir.join("themes/theme.toml");
        fs::write(&frag_cfg, "logo_path = \"local.png\"\n").unwrap();
        fs::write(&root_cfg, "include = \"themes/theme.toml\"\n").unwrap();
        let from_include = Config::load(Some(root_cfg_str)).unwrap();
        assert_eq!(
            from_include.logo_path.as_deref(),
            Some(
                dir.join("themes")
                    .join("local.png")
                    .to_string_lossy()
                    .as_ref()
            )
        );

        // Empty string stays empty; absolute path stays unchanged.
        fs::write(&root_cfg, "logo_path = \"\"\n").unwrap();
        assert_eq!(
            Config::load(Some(root_cfg_str))
                .unwrap()
                .logo_path
                .as_deref(),
            Some("")
        );

        let abs_logo = dir.join("abs.png");
        let abs_str = abs_logo.to_string_lossy().into_owned();
        fs::write(&root_cfg, format!("logo_path = '{abs_str}'\n")).unwrap();
        assert_eq!(
            Config::load(Some(root_cfg_str))
                .unwrap()
                .logo_path
                .as_deref(),
            Some(abs_str.as_str())
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_known_config_keys_match_serde_structs() {
        let cfg_val = serde_json::to_value(Config::default()).unwrap();
        let cfg_keys: HashSet<String> = cfg_val.as_object().unwrap().keys().cloned().collect();
        let known_cfg: HashSet<String> = KNOWN_CONFIG_KEYS.iter().map(|s| s.to_string()).collect();
        assert_eq!(cfg_keys, known_cfg);

        let theme_val = serde_json::to_value(CustomTheme::default()).unwrap();
        let theme_keys: HashSet<String> = theme_val.as_object().unwrap().keys().cloned().collect();
        let known_theme: HashSet<String> = KNOWN_CUSTOM_THEME_KEYS
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(theme_keys, known_theme);
    }

    #[test]
    fn test_unknown_key_warnings_and_load_with_warnings() {
        let dir =
            std::env::temp_dir().join(format!("retch_unknown_keys_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();

        let inc_path = dir.join("base.toml");
        fs::write(&inc_path, "format = \"markdown\"\nsections = true\n").unwrap();

        let valid_cfg = dir.join("valid.toml");
        fs::write(
            &valid_cfg,
            "include = \"base.toml\"\n[custom_theme]\nlabel_color = \"cyan\"\n",
        )
        .unwrap();
        let (cfg, warnings) =
            Config::load_with_warnings(Some(valid_cfg.to_str().unwrap())).unwrap();
        assert!(warnings.is_empty(), "expected no warnings: {warnings:?}");
        assert_eq!(cfg.format, Some(crate::cli::OutputFormat::Markdown));
        assert_eq!(cfg.sections, Some(true));

        let bad_cfg = dir.join("bad.toml");
        fs::write(
            &bad_cfg,
            "them = \"dark\"\nshow_lgo = true\ncompletely_bogus_setting = 42\n\n[custom_theme]\nlabel_colr = \"#ffffff\"\nzebra = \"red\"\n",
        )
        .unwrap();
        let (_cfg, warnings) = Config::load_with_warnings(Some(bad_cfg.to_str().unwrap())).unwrap();
        assert_eq!(
            warnings,
            vec![
                "warning: unknown config key \"completely_bogus_setting\" (run `retch --generate-config` to see valid keys)".to_string(),
                "warning: unknown [custom_theme] key \"label_colr\" (did you mean 'label_color'?)".to_string(),
                "warning: unknown [custom_theme] key \"zebra\" (valid keys: label_color, value_color, accent_color, title_color, separator_color)".to_string(),
                "warning: unknown config key \"show_lgo\" (did you mean 'show_logo'?)".to_string(),
                "warning: unknown config key \"them\" (did you mean 'theme'?)".to_string(),
            ]
        );

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_load_with_diagnostics_include_chain_and_missing_root() {
        let dir = std::env::temp_dir().join(format!("retch_diag_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("sub")).unwrap();

        let nested = dir.join("sub/nested.toml");
        fs::write(&nested, "offline = true\n").unwrap();
        let base = dir.join("base.toml");
        fs::write(&base, "include = \"sub/nested.toml\"\nsections = true\n").unwrap();
        let opt_present = dir.join("opt.toml");
        fs::write(&opt_present, "theme = \"nord\"\n").unwrap();
        let root = dir.join("config.toml");
        fs::write(
            &root,
            "include = \"base.toml\"\ninclude_optional = [\"opt.toml\", \"missing.toml\"]\n",
        )
        .unwrap();

        let loaded = Config::load_with_diagnostics(Some(root.to_str().unwrap())).unwrap();
        assert!(loaded.source_exists);
        assert!(loaded.warnings.is_empty());
        assert_eq!(loaded.config.theme.as_deref(), Some("nord"));
        assert_eq!(loaded.config.offline, Some(true));
        assert_eq!(loaded.config.sections, Some(true));
        assert_eq!(
            loaded.include_chain,
            vec![
                ConfigIncludeEntry {
                    path: root.clone(),
                    kind: "root",
                    depth: 0,
                    loaded: true,
                },
                ConfigIncludeEntry {
                    path: base,
                    kind: "include",
                    depth: 1,
                    loaded: true,
                },
                ConfigIncludeEntry {
                    path: nested,
                    kind: "include",
                    depth: 2,
                    loaded: true,
                },
                ConfigIncludeEntry {
                    path: opt_present,
                    kind: "include_optional",
                    depth: 1,
                    loaded: true,
                },
                ConfigIncludeEntry {
                    path: dir.join("missing.toml"),
                    kind: "include_optional",
                    depth: 1,
                    loaded: false,
                },
            ]
        );

        let missing =
            Config::load_with_diagnostics(Some(dir.join("nonexistent.toml").to_str().unwrap()))
                .unwrap();
        assert!(!missing.source_exists);
        assert!(missing.include_chain.is_empty());

        let _ = fs::remove_dir_all(&dir);
    }
}
