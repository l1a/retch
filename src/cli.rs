// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Command-line interface definitions.
//!
//! Defines the CLI arguments, flags, and options using the `clap` crate.

use clap::{Parser, ValueEnum};

/// Command-line arguments for retch.
#[derive(Parser, Debug, Default, PartialEq)]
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
    #[arg(long, conflicts_with = "show_logo")]
    pub no_logo: bool,

    /// Show logo (overrides show_logo = false in config; still TTY-gated)
    #[arg(long, conflicts_with = "no_logo")]
    pub show_logo: bool,

    /// Show only ASCII logo (even if graphics are supported)
    #[arg(long, conflicts_with = "no_ascii_logo")]
    pub ascii_logo: bool,

    /// Disable forced ASCII logo (overrides ascii_only = true in config)
    #[arg(long, conflicts_with = "ascii_logo")]
    pub no_ascii_logo: bool,

    /// Force Chafa symbols output (even if graphics are supported)
    #[arg(long, conflicts_with = "no_chafa_logo")]
    pub chafa_logo: bool,

    /// Disable forced Chafa logo (overrides chafa = true in config)
    #[arg(long, conflicts_with = "chafa_logo")]
    pub no_chafa_logo: bool,

    /// Show inline percentage progress bars on resource/battery lines (enabled by default in --watch, with history sparklines)
    #[arg(long, conflicts_with = "no_bars")]
    pub bars: bool,

    /// Disable inline progress bars and watch sparklines (overrides --watch default and show_bars = true in config)
    #[arg(long, conflicts_with = "bars")]
    pub no_bars: bool,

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

    /// Print resolved config, include chain, logo resolution, and warnings (do not run probes)
    #[arg(long, conflicts_with = "check_config")]
    pub print_config: bool,

    /// Validate active config and options (exits non-zero on any warning)
    #[arg(long, conflicts_with = "print_config")]
    pub check_config: bool,

    /// Fields to display (comma separated). Overrides mode/config and uses this order
    #[arg(long)]
    pub fields: Option<String>,

    /// Fields to exclude from the active mode or fields list (comma separated)
    #[arg(long, value_name = "FIELDS")]
    pub exclude_fields: Option<String>,

    /// Emit machine-readable JSON output for the active fields
    #[arg(long, conflicts_with_all = ["markdown", "raw", "format"])]
    pub json: bool,

    /// Emit GitHub-Flavored Markdown table output for bug reports and notes
    #[arg(long, conflicts_with_all = ["json", "raw", "format"])]
    pub markdown: bool,

    /// Emit bare unstyled field values (one per line, for scripts and status bars)
    #[arg(long, conflicts_with_all = ["json", "markdown", "format"])]
    pub raw: bool,

    /// Output format: "text" (default), "json", "jsonl" (compact single-line JSON), "markdown", or "raw". Overrides config
    #[arg(long, value_enum, value_name = "FORMAT", conflicts_with_all = ["json", "markdown", "raw"])]
    pub format: Option<OutputFormat>,

    /// Group output fields under themed section headers
    #[arg(long, conflicts_with = "no_sections")]
    pub sections: bool,

    /// Disable section headers (overrides sections = true in config)
    #[arg(long, conflicts_with = "sections")]
    pub no_sections: bool,

    /// List all supported field keys and their minimum output mode
    #[arg(long)]
    pub list_fields: bool,

    /// Emit per-probe timing offsets and durations to stderr
    #[arg(long)]
    pub timing: bool,

    /// Skip network probes (public-ip, weather)
    #[arg(long, conflicts_with = "online")]
    pub offline: bool,

    /// Enable network probes (overrides offline = true in config)
    #[arg(long, conflicts_with = "offline", alias = "no-offline")]
    pub online: bool,

    /// Redact or omit identifying details (host, user, IPs, Wi-Fi SSID, domains, weather location)
    #[arg(long, visible_alias = "redact", conflicts_with = "no_private")]
    pub private: bool,

    /// Disable redaction (overrides private = true in config)
    #[arg(long, conflicts_with = "private", alias = "no-redact")]
    pub no_private: bool,

    /// Continuously refresh output every SECS seconds (default: 2, minimum: 0.5; keys: arrows/j/k/PgUp/PgDn/Home/End scroll, p pause, r refresh, m preset, q/Ctrl+C quit)
    #[arg(short = 'w', long, value_name = "SECS", num_args = 0..=1, default_missing_value = "2", allow_negative_numbers = true)]
    pub watch: Option<f64>,

    /// Unit for hardware temperatures: "celsius" (default) or "fahrenheit". Overrides config
    #[arg(long, value_enum, ignore_case = true, value_name = "UNIT")]
    pub temp_unit: Option<TempUnitChoice>,

    /// Location for weather lookup (city name, ZIP code, airport code, or coordinates). Overrides config
    #[arg(long)]
    pub weather_location: Option<String>,

    /// Temperature unit for weather: "fahrenheit" (default) or "celsius". Overrides config
    #[arg(long, value_enum, ignore_case = true, value_name = "UNIT")]
    pub weather_unit: Option<WeatherUnitChoice>,

    /// Generate shell completions
    #[arg(long, value_enum)]
    pub completions: Option<CompletionShell>,

    /// When to use colour: "auto" (a non-dumb terminal, and NO_COLOR unset), "always" or "never". Overrides config
    #[arg(long, value_enum, value_name = "WHEN")]
    pub color: Option<ColorChoice>,
}

impl Cli {
    /// Parses common zero-argument and single-mode invocations without initializing `clap`.
    ///
    /// Returns `None` for multi-argument, non-UTF-8, or any other flag so callers can fall
    /// back to [`Parser::parse`].
    pub fn try_parse_fast_from<I, T>(args: I) -> Option<Self>
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString>,
    {
        let mut iter = args.into_iter();
        let _bin = iter.next()?;
        let first = iter.next();
        if iter.next().is_some() {
            return None;
        }
        let Some(arg) = first else {
            return Some(Self::default());
        };
        let arg = arg.into();
        match arg.to_str()? {
            "-s" | "--short" => Some(Self {
                short: true,
                ..Self::default()
            }),
            "-l" | "--long" => Some(Self {
                long: true,
                ..Self::default()
            }),
            "-f" | "--full" => Some(Self {
                full: true,
                ..Self::default()
            }),
            _ => None,
        }
    }

    /// Fast-paths bare `retch` and `-s`/`--short`/`-l`/`--long`/`-f`/`--full`, falling back
    /// to `clap` parsing for all other invocations.
    pub fn parse_fast() -> Self {
        Self::try_parse_fast_from(std::env::args_os()).unwrap_or_else(Self::parse)
    }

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

/// Temperature unit for weather display, from `--weather-unit`.
#[derive(ValueEnum, Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeatherUnitChoice {
    /// Degrees Fahrenheit (default).
    #[value(alias = "f")]
    Fahrenheit,
    /// Degrees Celsius.
    #[value(alias = "c")]
    Celsius,
}

impl From<WeatherUnitChoice> for retch_sysinfo::WeatherUnit {
    fn from(choice: WeatherUnitChoice) -> Self {
        match choice {
            WeatherUnitChoice::Fahrenheit => Self::Fahrenheit,
            WeatherUnitChoice::Celsius => Self::Celsius,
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
#[derive(ValueEnum, Clone, Debug, PartialEq, Eq)]
pub enum CompletionShell {
    Bash,
    Elvish,
    Fish,
    #[value(name = "powershell", alias = "power-shell")]
    PowerShell,
    Zsh,
    Nushell,
}

/// Output format selected via `--format`, `--json`, `--markdown`, or `config.toml`'s `format`.
#[derive(
    ValueEnum, Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    /// Terminal text output with optional logo (default).
    #[default]
    Text,
    /// Pretty-printed JSON object.
    Json,
    /// Compact single-line JSON (suitable for logs and NDJSON streaming).
    Jsonl,
    /// GitHub-Flavored Markdown table for bug reports and notes.
    Markdown,
    /// Bare unstyled field values (one per line, for scripts and status bars).
    Raw,
}

/// Resolves the effective output format from CLI flags and config.
///
/// CLI flags (`--json`, `--markdown`, `--raw`, `--format`) override `config.format`, falling back to
/// [`OutputFormat::Text`] when neither specifies a format.
pub fn resolve_output_format(cli: &Cli, config: &crate::config::Config) -> OutputFormat {
    if cli.json {
        OutputFormat::Json
    } else if cli.markdown {
        OutputFormat::Markdown
    } else if cli.raw {
        OutputFormat::Raw
    } else if let Some(format) = cli.format {
        format
    } else {
        config.format.unwrap_or(OutputFormat::Text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn test_format_flag_parsing_and_conflicts() {
        let cli = Cli::try_parse_from(["retch", "--format", "jsonl", "--sections"]).unwrap();
        assert_eq!(cli.format, Some(OutputFormat::Jsonl));
        assert!(cli.sections);

        let md = Cli::try_parse_from(["retch", "--markdown"]).unwrap();
        assert!(md.markdown);
        assert_eq!(md.format, None);

        let raw = Cli::try_parse_from(["retch", "--raw"]).unwrap();
        assert!(raw.raw);
        assert_eq!(raw.format, None);

        let raw_fmt = Cli::try_parse_from(["retch", "--format", "raw"]).unwrap();
        assert_eq!(raw_fmt.format, Some(OutputFormat::Raw));

        assert!(Cli::try_parse_from(["retch", "--json", "--markdown"]).is_err());
        assert!(Cli::try_parse_from(["retch", "--json", "--format", "jsonl"]).is_err());
        assert!(Cli::try_parse_from(["retch", "--markdown", "--format", "text"]).is_err());
        assert!(Cli::try_parse_from(["retch", "--raw", "--json"]).is_err());
        assert!(Cli::try_parse_from(["retch", "--raw", "--markdown"]).is_err());
        assert!(Cli::try_parse_from(["retch", "--raw", "--format", "text"]).is_err());
        assert!(
            Cli::try_parse_from(["retch", "--print-config"])
                .unwrap()
                .print_config
        );
        assert!(
            Cli::try_parse_from(["retch", "--check-config"])
                .unwrap()
                .check_config
        );
        assert!(Cli::try_parse_from(["retch", "--print-config", "--check-config"]).is_err());
    }

    #[test]
    fn test_resolve_output_format_precedence() {
        let default_cli = Cli::try_parse_from(["retch"]).unwrap();
        assert_eq!(
            resolve_output_format(&default_cli, &Config::default()),
            OutputFormat::Text
        );

        let cfg = Config {
            format: Some(OutputFormat::Markdown),
            ..Default::default()
        };
        assert_eq!(
            resolve_output_format(&default_cli, &cfg),
            OutputFormat::Markdown
        );

        let jsonl_cli = Cli::try_parse_from(["retch", "--format", "jsonl"]).unwrap();
        assert_eq!(resolve_output_format(&jsonl_cli, &cfg), OutputFormat::Jsonl);

        let json_cli = Cli::try_parse_from(["retch", "--json"]).unwrap();
        assert_eq!(resolve_output_format(&json_cli, &cfg), OutputFormat::Json);

        let raw_cli = Cli::try_parse_from(["retch", "--raw"]).unwrap();
        assert_eq!(resolve_output_format(&raw_cli, &cfg), OutputFormat::Raw);
    }

    #[test]
    fn test_parse_fast_matches_clap_exactly() {
        for argv in [
            vec!["retch"],
            vec!["retch", "-s"],
            vec!["retch", "--short"],
            vec!["retch", "-l"],
            vec!["retch", "--long"],
            vec!["retch", "-f"],
            vec!["retch", "--full"],
        ] {
            let fast = Cli::try_parse_fast_from(argv.iter().copied())
                .unwrap_or_else(|| panic!("expected fast path for {argv:?}"));
            let clap = Cli::try_parse_from(argv.iter().copied()).unwrap();
            assert_eq!(fast, clap, "mismatch for {argv:?}");
        }

        for argv in [
            vec!["retch", "--version"],
            vec!["retch", "--help"],
            vec!["retch", "--short", "--raw"],
            vec!["retch", "--short", "--long"],
            vec!["retch", "--mode", "short"],
            vec!["retch", "--unknown"],
        ] {
            assert_eq!(
                Cli::try_parse_fast_from(argv.iter().copied()),
                None,
                "expected clap fallback for {argv:?}"
            );
        }
        assert_eq!(Cli::try_parse_fast_from(Vec::<&str>::new()), None);
    }
}
