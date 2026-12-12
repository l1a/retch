// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Command-line interface definitions.
//!
//! Defines the CLI arguments, flags, and options using the `clap` crate.

use clap::{Parser, ValueEnum};

/// Command-line arguments for retch.
#[derive(Parser, Debug)]
#[command(name = "retch", author, version, about, long_about = None)]
pub struct Cli {
    /// Output mode: short, standard (default), long, or full
    #[arg(short, long, value_enum, value_name = "MODE", conflicts_with_all = ["short", "long", "full"])]
    pub mode: Option<crate::fields::Mode>,

    /// Use a specific theme
    #[arg(short, long)]
    pub theme: Option<String>,

    /// Path to custom config file
    #[arg(short, long)]
    pub config: Option<String>,

    /// Force a specific distribution logo by name/ID
    #[arg(long)]
    pub logo: Option<String>,

    /// Path to a custom logo file (PNG/image or ASCII .txt). Overrides --logo
    #[arg(long, value_name = "PATH")]
    pub logo_path: Option<String>,

    /// Logo placement: "right" (default), "left", or "top". Overrides config
    #[arg(long, value_enum, value_name = "POSITION")]
    pub logo_position: Option<LogoPosition>,

    /// Disable logo
    #[arg(long)]
    pub no_logo: bool,

    /// Show only ASCII logo (even if graphics are supported)
    #[arg(long)]
    pub ascii_logo: bool,

    /// Force Chafa symbols output (even if graphics are supported)
    #[arg(long)]
    pub chafa_logo: bool,

    /// Show inline percentage progress bars on memory, swap, disk, battery, cpu-usage, and gpu-usage
    #[arg(long)]
    pub bars: bool,

    /// Short output mode (Host, OS, Kernel, CPU, GPU, Memory, Disk)
    #[arg(short, long)]
    pub short: bool,

    /// Long output mode (show all fields)
    #[arg(short, long)]
    pub long: bool,

    /// Full output mode (all fields including cosmetic and slow queries)
    #[arg(short, long)]
    pub full: bool,

    /// List available themes
    #[arg(long)]
    pub list_themes: bool,

    /// Print an example custom theme template
    #[arg(long)]
    pub print_theme_template: bool,

    /// List known distros
    #[arg(long)]
    pub list_distros: bool,

    /// Print logos for known distros
    #[arg(long)]
    pub print_logos: bool,

    /// Print default config (commented) to stdout
    #[arg(long)]
    pub generate_config: bool,

    /// Write default config to a file (uses default location if no path given)
    #[arg(long)]
    pub write_config: bool,

    /// Path(s) to write the config file to. Only the first value is used.
    #[arg(trailing_var_arg = true, num_args = 0..)]
    pub write_config_path: Vec<String>,

    /// Merge default settings (as comments) into existing config
    #[arg(long)]
    pub merge_config: bool,

    /// Fields to display (comma separated). Overrides mode/config and uses this order
    #[arg(long)]
    pub fields: Option<String>,

    /// Fields to exclude from the active mode or fields list (comma separated)
    #[arg(long, value_name = "FIELDS")]
    pub exclude_fields: Option<String>,

    /// Emit machine-readable JSON output for the active fields
    #[arg(long)]
    pub json: bool,

    /// List all supported field keys and their minimum output mode
    #[arg(long)]
    pub list_fields: bool,

    /// Emit per-probe timing offsets and durations to stderr
    #[arg(long)]
    pub timing: bool,

    /// Skip network probes (public-ip, weather)
    #[arg(long)]
    pub offline: bool,

    /// Redact or omit identifying details (host, user, IPs, Wi-Fi SSID, domains, weather location)
    #[arg(long, visible_alias = "redact")]
    pub private: bool,

    /// Continuously refresh output every SECS seconds (default: 2, minimum: 0.5)
    #[arg(short = 'w', long, value_name = "SECS", num_args = 0..=1, default_missing_value = "2", allow_negative_numbers = true)]
    pub watch: Option<f64>,

    /// Unit for hardware temperatures: "celsius" (default) or "fahrenheit". Overrides config
    #[arg(long, value_enum, value_name = "UNIT")]
    pub temp_unit: Option<TempUnitChoice>,

    /// Location for weather lookup (city name, ZIP code, airport code, or coordinates). Overrides config
    #[arg(long)]
    pub weather_location: Option<String>,

    /// Temperature unit for weather: "fahrenheit" or "celsius". Overrides config
    #[arg(long)]
    pub weather_unit: Option<String>,

    /// Generate shell completions
    #[arg(long, value_enum)]
    pub completions: Option<CompletionShell>,

    /// When to use colour: "auto" (a non-dumb terminal, and NO_COLOR unset), "always" or "never". Overrides config
    #[arg(long, value_enum, value_name = "WHEN")]
    pub color: Option<ColorChoice>,
}

impl Cli {
    /// Parses the comma-separated `--fields` argument into trimmed, non-empty field names.
    ///
    /// Returns `None` when `--fields` was omitted or contained only separators/whitespace.
    pub fn parsed_fields(&self) -> Option<Vec<String>> {
        parse_csv_fields(self.fields.as_deref())
    }

    /// Parses the comma-separated `--exclude-fields` argument into trimmed, non-empty names.
    ///
    /// Returns `None` when `--exclude-fields` was omitted or contained only separators/whitespace.
    pub fn parsed_exclude_fields(&self) -> Option<Vec<String>> {
        parse_csv_fields(self.exclude_fields.as_deref())
    }
}

fn parse_csv_fields(raw: Option<&str>) -> Option<Vec<String>> {
    let fields_str = raw?;
    let parsed: Vec<String> = fields_str
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    (!parsed.is_empty()).then_some(parsed)
}

/// When to emit ANSI colour, from `--color` or `config.toml`'s `color` key.
///
/// Omitting both is the same as `auto`. Only `always` and `never` override the
/// `NO_COLOR` environment variable and `TERM=dumb`, because `auto` means "decide from the
/// environment".
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ColorChoice {
    /// Colour when stdout is a terminal, `TERM` is not `dumb`, and `NO_COLOR` is unset or empty.
    Auto,
    /// Always colour, even when piped, `TERM=dumb`, or `NO_COLOR` is set.
    Always,
    /// Never colour.
    Never,
}

/// Unit for hardware sensor temperatures, from `--temp-unit`.
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempUnitChoice {
    /// Degrees Celsius (default).
    #[value(alias = "c")]
    Celsius,
    /// Degrees Fahrenheit.
    #[value(alias = "f")]
    Fahrenheit,
}

impl From<TempUnitChoice> for retch_sysinfo::TempUnit {
    fn from(choice: TempUnitChoice) -> Self {
        match choice {
            TempUnitChoice::Celsius => Self::Celsius,
            TempUnitChoice::Fahrenheit => Self::Fahrenheit,
        }
    }
}

/// Logo placement relative to system information fields.
#[derive(
    ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum LogoPosition {
    /// Display logo to the right of system information (default).
    #[default]
    Right,
    /// Display logo to the left of system information.
    Left,
    /// Stack logo above system information.
    Top,
}

/// Supported shells for completion generation.
#[derive(ValueEnum, Clone, Debug)]
pub enum CompletionShell {
    Bash,
    Elvish,
    Fish,
    #[clap(name = "power-shell")]
    PowerShell,
    Zsh,
    Nushell,
}
