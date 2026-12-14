// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Configuration introspection and validation (`--print-config`, `--check-config`).
//!
//! Resolves the active config file, include/include_optional trace, CLI-merged settings, logo
//! resolution path, and configuration warnings without querying slow hardware probes or `/dev/tty`.

use serde::Serialize;
use std::fmt::Write as _;
use std::path::PathBuf;

use crate::cli::{resolve_output_format, Cli, ColorChoice, LogoPosition, OutputFormat};
use crate::config::{Config, ConfigIncludeEntry, CustomTheme, LoadedConfig};
use crate::fields::{resolve_field_selection, resolve_mode, Mode};
use crate::logo::{describe_logo_resolution, LogoResolution};

/// Effective merged configuration settings after applying CLI overrides and defaults.
#[derive(Debug, Clone, Serialize)]
pub struct EffectiveConfig {
    /// Active output stratum (`short`, `standard`, `long`, or `full`).
    pub mode: Mode,
    /// Active output format (`text`, `json`, `jsonl`, `markdown`, or `raw`).
    pub format: OutputFormat,
    /// ANSI color mode (`auto`, `always`, or `never`).
    pub color: ColorChoice,
    /// Active theme name (or `"auto"` when unset).
    pub theme: String,
    /// Whether logo display is enabled (`show_logo` / `--no-logo`).
    pub show_logo: bool,
    /// Forced distro logo name, if configured.
    pub logo: Option<String>,
    /// Custom logo file path, if configured.
    pub logo_path: Option<String>,
    /// Logo placement relative to fields (`right`, `left`, or `top`).
    pub logo_position: LogoPosition,
    /// Force ASCII logo rendering.
    pub ascii_only: bool,
    /// Force Chafa symbol logo rendering.
    pub chafa: bool,
    /// Show inline percentage progress bars (and watch sparklines).
    pub show_bars: bool,
    /// Group output under themed section headers.
    pub sections: bool,
    /// Skip outbound network probes (`public-ip`, `weather`).
    pub offline: bool,
    /// Redact or omit identifying details.
    pub private: bool,
    /// Hardware temperature unit (`celsius` or `fahrenheit`).
    pub temp_unit: retch_sysinfo::TempUnit,
    /// Weather temperature unit (`fahrenheit` or `celsius`).
    pub weather_unit: retch_sysinfo::WeatherUnit,
    /// Optional explicit location for `weather`.
    pub weather_location: Option<String>,
    /// Effective ordered field list after mode/config/CLI resolution and exclusions.
    pub fields: Vec<String>,
    /// Excluded field keys currently applied.
    pub exclude_fields: Vec<String>,
    /// Custom theme overrides, if active.
    pub custom_theme: Option<CustomTheme>,
}

/// Complete configuration diagnostic report produced for `--print-config` / `--check-config`.
#[derive(Debug, Clone, Serialize)]
pub struct ConfigReport {
    /// Target config path (from `-c/--config` or platform default), if known.
    pub source_path: Option<PathBuf>,
    /// Whether `source_path` existed on disk.
    pub source_exists: bool,
    /// Ordered trace of visited root and include/include_optional files.
    pub include_chain: Vec<ConfigIncludeEntry>,
    /// Merged effective configuration settings.
    pub effective: EffectiveConfig,
    /// Resolved logo behavior and search paths.
    pub logo: LogoResolution,
    /// Configuration, field, theme, weather unit, path, and explicit-source warnings.
    pub warnings: Vec<String>,
}

/// Collects non-fatal and validation warnings across `loaded` config and CLI-merged options.
pub fn validate_config(loaded: &LoadedConfig, merged: &Config, cli: &Cli) -> Vec<String> {
    let mut warnings = loaded.warnings.clone();
    warnings.extend(crate::fields::unknown_field_warnings(cli, &loaded.config));

    if let Some(theme_name) = merged.theme.as_deref() {
        if !crate::theme::Theme::is_known_theme_name(theme_name) {
            warnings.push(format!(
                "warning: unknown theme \"{theme_name}\" (run `retch --list-themes` to see valid themes)"
            ));
        }
    }

    if let Some(custom) = &merged.custom_theme {
        for (slot, value) in [
            ("label_color", &custom.label_color),
            ("value_color", &custom.value_color),
            ("accent_color", &custom.accent_color),
            ("title_color", &custom.title_color),
            ("separator_color", &custom.separator_color),
        ] {
            if let Some(color_str) = value.as_deref() {
                if crate::theme::parse_color(color_str).is_none() {
                    warnings.push(format!(
                        "warning: invalid [custom_theme].{slot} color \"{color_str}\""
                    ));
                }
            }
        }
    }

    if let Some(raw_path) = merged
        .logo_path
        .as_deref()
        .map(str::trim)
        .filter(|p| !p.is_empty())
    {
        let expanded = crate::logo::expand_tilde(raw_path);
        if !expanded.is_file() {
            warnings.push(format!(
                "warning: logo_path {} does not exist or is not a regular file",
                expanded.display()
            ));
        }
    }

    if let Some(explicit) = cli.config.as_deref() {
        if !loaded.source_exists {
            warnings.push(format!(
                "warning: config file \"{explicit}\" does not exist"
            ));
        }
    }

    warnings
}

/// Builds a [`ConfigReport`] using caller-supplied logo diagnostics (for deterministic tests).
pub fn build_config_report_with_logo(
    loaded: &LoadedConfig,
    merged: &Config,
    cli: &Cli,
    logo: LogoResolution,
) -> ConfigReport {
    let mode = resolve_mode(cli, merged);
    let selection = resolve_field_selection(cli, merged);
    let output_format = resolve_output_format(cli, merged);

    let exclude_fields = if cli.parsed_fields().is_some() {
        cli.parsed_exclude_fields().unwrap_or_default()
    } else {
        let mut combined = merged.exclude_fields.clone().unwrap_or_default();
        if let Some(cli_ex) = cli.parsed_exclude_fields() {
            for f in cli_ex {
                if !combined.iter().any(|existing| existing == &f) {
                    combined.push(f);
                }
            }
        }
        combined
    };

    let effective = EffectiveConfig {
        mode,
        format: output_format,
        color: merged.color.unwrap_or(ColorChoice::Auto),
        theme: merged.theme.clone().unwrap_or_else(|| "auto".to_string()),
        show_logo: crate::logo::effective_show_logo(merged, cli),
        logo: merged.logo.clone(),
        logo_path: merged.logo_path.clone(),
        logo_position: merged.logo_position.unwrap_or_default(),
        ascii_only: merged.ascii_only.unwrap_or(false),
        chafa: merged.chafa.unwrap_or(false),
        show_bars: crate::display::effective_show_bars(merged, cli),
        sections: merged.sections.unwrap_or(false),
        offline: merged.offline.unwrap_or(false),
        private: merged.private.unwrap_or(false),
        temp_unit: merged.temp_unit.unwrap_or_default(),
        weather_unit: merged.weather_unit.unwrap_or_default(),
        weather_location: merged.weather_location.clone(),
        fields: selection.fields,
        exclude_fields,
        custom_theme: merged.custom_theme.clone(),
    };

    ConfigReport {
        source_path: loaded.source_path.clone(),
        source_exists: loaded.source_exists,
        include_chain: loaded.include_chain.clone(),
        effective,
        logo,
        warnings: validate_config(loaded, merged, cli),
    }
}

/// Builds a [`ConfigReport`] using host distro candidates and search paths for logo diagnostics.
pub fn build_config_report(loaded: &LoadedConfig, merged: &Config, cli: &Cli) -> ConfigReport {
    let output_format = resolve_output_format(cli, merged);
    let logo = describe_logo_resolution(merged, cli, output_format);
    build_config_report_with_logo(loaded, merged, cli, logo)
}

fn mode_name(mode: Mode) -> &'static str {
    mode.as_str()
}

fn format_name(fmt: OutputFormat) -> &'static str {
    match fmt {
        OutputFormat::Text => "text",
        OutputFormat::Json => "json",
        OutputFormat::Jsonl => "jsonl",
        OutputFormat::Markdown => "markdown",
        OutputFormat::Raw => "raw",
    }
}

fn color_name(color: ColorChoice) -> &'static str {
    match color {
        ColorChoice::Auto => "auto",
        ColorChoice::Always => "always",
        ColorChoice::Never => "never",
    }
}

fn logo_position_name(pos: LogoPosition) -> &'static str {
    match pos {
        LogoPosition::Right => "right",
        LogoPosition::Left => "left",
        LogoPosition::Top => "top",
    }
}

/// Renders a human-readable multi-section report for `--print-config`.
pub fn format_config_report_text(report: &ConfigReport) -> String {
    let mut out = String::new();
    match &report.source_path {
        Some(path) if report.source_exists => {
            let _ = writeln!(out, "Config file: {} (loaded)", path.display());
        }
        Some(path) => {
            let _ = writeln!(
                out,
                "Config file: {} (not found; using defaults)",
                path.display()
            );
        }
        None => {
            let _ = writeln!(out, "Config file: none (using defaults)");
        }
    }

    if !report.include_chain.is_empty() {
        out.push_str("\nInclude chain:\n");
        for entry in &report.include_chain {
            let indent = "  ".repeat(entry.depth);
            let status = if entry.loaded {
                "loaded"
            } else {
                "skipped (missing)"
            };
            let _ = writeln!(
                out,
                "  {indent}[{}] {} ({})",
                entry.kind,
                entry.path.display(),
                status
            );
        }
    }

    let eff = &report.effective;
    out.push_str("\nEffective settings:\n");
    let _ = writeln!(out, "  mode:          {}", mode_name(eff.mode));
    let _ = writeln!(out, "  format:        {}", format_name(eff.format));
    let _ = writeln!(out, "  color:         {}", color_name(eff.color));
    let _ = writeln!(out, "  theme:         {}", eff.theme);
    let _ = writeln!(out, "  show_logo:     {}", eff.show_logo);
    if let Some(logo) = &eff.logo {
        let _ = writeln!(out, "  logo:          {logo}");
    }
    if let Some(path) = &eff.logo_path {
        let _ = writeln!(out, "  logo_path:     {path}");
    }
    let _ = writeln!(
        out,
        "  logo_position: {}",
        logo_position_name(eff.logo_position)
    );
    let _ = writeln!(out, "  ascii_only:    {}", eff.ascii_only);
    let _ = writeln!(out, "  chafa:         {}", eff.chafa);
    let _ = writeln!(out, "  show_bars:     {}", eff.show_bars);
    let _ = writeln!(out, "  sections:      {}", eff.sections);
    let _ = writeln!(out, "  offline:       {}", eff.offline);
    let _ = writeln!(out, "  private:       {}", eff.private);
    let _ = writeln!(out, "  temp_unit:     {}", eff.temp_unit.as_str());
    let _ = writeln!(out, "  weather_unit:  {}", eff.weather_unit.as_str());
    if let Some(loc) = &eff.weather_location {
        let _ = writeln!(out, "  weather_loc:   {loc}");
    }
    let _ = writeln!(
        out,
        "  fields ({}):   {}",
        eff.fields.len(),
        eff.fields.join(", ")
    );
    if !eff.exclude_fields.is_empty() {
        let _ = writeln!(out, "  excludes:      {}", eff.exclude_fields.join(", "));
    }
    if let Some(custom) = &eff.custom_theme {
        out.push_str("  custom_theme:\n");
        for (slot, val) in [
            ("label_color", &custom.label_color),
            ("value_color", &custom.value_color),
            ("accent_color", &custom.accent_color),
            ("title_color", &custom.title_color),
            ("separator_color", &custom.separator_color),
        ] {
            if let Some(v) = val {
                let _ = writeln!(out, "    {slot}: {v}");
            }
        }
    }

    out.push_str("\nLogo resolution:\n");
    let _ = writeln!(out, "  enabled:       {}", report.logo.enabled);
    let _ = writeln!(out, "  source:        {}", report.logo.source);
    let _ = writeln!(
        out,
        "  candidates:    {}",
        if report.logo.candidates.is_empty() {
            "(none)".to_string()
        } else {
            report.logo.candidates.join(", ")
        }
    );
    if report.logo.search_dirs.is_empty() {
        out.push_str("  search_dirs:   (none)\n");
    } else {
        out.push_str("  search_dirs:\n");
        for dir in &report.logo.search_dirs {
            let _ = writeln!(out, "    - {}", dir.display());
        }
    }

    out.push_str("\nWarnings:\n");
    if report.warnings.is_empty() {
        out.push_str("  (none)\n");
    } else {
        for warning in &report.warnings {
            let _ = writeln!(out, "  {warning}");
        }
    }

    while out.ends_with('\n') {
        out.pop();
    }
    out
}

/// Serializes a [`ConfigReport`] as pretty JSON or compact single-line JSON (`compact = true`).
pub fn format_config_report_json(report: &ConfigReport, compact: bool) -> anyhow::Result<String> {
    if compact {
        serde_json::to_string(report).map_err(Into::into)
    } else {
        serde_json::to_string_pretty(report).map_err(Into::into)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn clean_config_report_renders_text_and_json() {
        let dir = std::env::temp_dir().join(format!("retch_introspect_ok_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let base = dir.join("base.toml");
        std::fs::write(&base, "theme = \"nord\"\nsections = true\n").unwrap();
        let root = dir.join("config.toml");
        std::fs::write(
            &root,
            "include = \"base.toml\"\ninclude_optional = \"absent.toml\"\nmode = \"long\"\nweather_unit = \"c\"\n",
        )
        .unwrap();

        let cli = Cli::try_parse_from([
            "retch",
            "--config",
            root.to_str().unwrap(),
            "--raw",
            "--print-config",
        ])
        .unwrap();
        let loaded = Config::load_with_diagnostics(cli.config.as_deref()).unwrap();
        let merged = loaded.config.merge_with_cli(&cli);
        let logo = LogoResolution {
            enabled: false,
            source: "disabled (non-text format)".to_string(),
            candidates: vec!["fedora".to_string()],
            search_dirs: vec![dir.join("logos")],
        };
        let report = build_config_report_with_logo(&loaded, &merged, &cli, logo);

        assert!(report.source_exists);
        assert!(report.warnings.is_empty(), "got: {:?}", report.warnings);
        assert_eq!(report.include_chain.len(), 3);
        assert_eq!(report.effective.mode, Mode::Long);
        assert_eq!(report.effective.format, OutputFormat::Raw);
        assert_eq!(
            report.effective.weather_unit,
            retch_sysinfo::WeatherUnit::Celsius
        );

        let text = format_config_report_text(&report);
        assert!(text.contains("(loaded)"));
        assert!(text.contains("[include_optional]"));
        assert!(text.contains("(skipped (missing))"));
        assert!(text.contains("format:        raw"));
        assert!(text.contains("Warnings:\n  (none)"));

        let compact = format_config_report_json(&report, true).unwrap();
        assert!(!compact.contains('\n'));
        let parsed: serde_json::Value = serde_json::from_str(&compact).unwrap();
        assert_eq!(parsed["effective"]["format"], "raw");
        assert_eq!(parsed["effective"]["weather_unit"], "celsius");
        assert_eq!(parsed["warnings"].as_array().unwrap().len(), 0);

        // `show_logo = false` is overridden in effective settings by `--ascii-logo`.
        let mut hidden_loaded = loaded.clone();
        hidden_loaded.config.show_logo = Some(false);
        let cli_ascii = Cli::try_parse_from(["retch", "--ascii-logo", "--print-config"]).unwrap();
        let merged_ascii = hidden_loaded.config.merge_with_cli(&cli_ascii);
        let ascii_logo_diag = LogoResolution {
            enabled: true,
            source: "embedded fedora ascii".to_string(),
            candidates: vec!["fedora".to_string()],
            search_dirs: vec![],
        };
        let ascii_report = build_config_report_with_logo(
            &hidden_loaded,
            &merged_ascii,
            &cli_ascii,
            ascii_logo_diag,
        );
        assert!(ascii_report.effective.show_logo);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn validate_config_reports_all_warning_categories() {
        let dir =
            std::env::temp_dir().join(format!("retch_introspect_warn_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let bad = dir.join("bad.toml");
        std::fs::write(
            &bad,
            "bogus_key = true\ntheme = \"not-a-theme\"\nlogo_path = \"./missing_logo.png\"\nfields = [\"os\", \"bogus_field\"]\n\n[custom_theme]\nlabel_color = \"notacolor\"\n",
        )
        .unwrap();

        let cli =
            Cli::try_parse_from(["retch", "--config", bad.to_str().unwrap(), "--check-config"])
                .unwrap();
        let loaded = Config::load_with_diagnostics(cli.config.as_deref()).unwrap();
        let merged = loaded.config.merge_with_cli(&cli);
        let warnings = validate_config(&loaded, &merged, &cli);

        assert!(warnings.iter().any(|w| w.contains("unknown config key")));
        assert!(warnings.iter().any(|w| w.contains("unknown field")));
        assert!(warnings.iter().any(|w| w.contains("unknown theme")));
        assert!(warnings
            .iter()
            .any(|w| w.contains("[custom_theme].label_color")));
        assert!(warnings.iter().any(|w| w.contains("logo_path")));

        // Invalid or whitespace-padded weather_unit values fail at TOML parse time.
        let bad_unit = dir.join("bad_unit.toml");
        for bad_body in [
            "weather_unit = \"kelvin\"\n",
            "weather_unit = \" celsius \"\n",
        ] {
            std::fs::write(&bad_unit, bad_body).unwrap();
            let err = Config::load_with_diagnostics(Some(bad_unit.to_str().unwrap()))
                .expect_err("invalid weather_unit should fail parse");
            assert!(
                err.to_string().contains("Failed to parse config"),
                "unexpected error for {bad_body:?}: {err}"
            );
        }

        // Explicit missing --config path flags missing source file too.
        let missing_path = dir.join("does_not_exist.toml");
        let missing_cli = Cli::try_parse_from([
            "retch",
            "--config",
            missing_path.to_str().unwrap(),
            "--check-config",
        ])
        .unwrap();
        let missing_loaded = Config::load_with_diagnostics(missing_cli.config.as_deref()).unwrap();
        let missing_merged = missing_loaded.config.merge_with_cli(&missing_cli);
        let missing_warnings = validate_config(&missing_loaded, &missing_merged, &missing_cli);
        assert!(missing_warnings
            .iter()
            .any(|w| w.contains("does not exist")));

        // Runtime theme lookups do not trim whitespace or treat "" as "auto".
        let padded_cfg = dir.join("padded.toml");
        for (cfg_body, expected_theme, expected_warn) in [
            ("theme = \"\"\n", "", "unknown theme"),
            ("theme = \" nord \"\n", " nord ", "unknown theme"),
        ] {
            std::fs::write(&padded_cfg, cfg_body).unwrap();
            let pcli = Cli::try_parse_from([
                "retch",
                "--config",
                padded_cfg.to_str().unwrap(),
                "--check-config",
            ])
            .unwrap();
            let ploaded = Config::load_with_diagnostics(pcli.config.as_deref()).unwrap();
            let pmerged = ploaded.config.merge_with_cli(&pcli);
            let preport = build_config_report_with_logo(
                &ploaded,
                &pmerged,
                &pcli,
                LogoResolution {
                    enabled: false,
                    source: "disabled".to_string(),
                    candidates: vec![],
                    search_dirs: vec![],
                },
            );
            assert_eq!(preport.effective.theme, expected_theme);
            assert_eq!(
                preport.effective.weather_unit,
                retch_sysinfo::WeatherUnit::Fahrenheit
            );
            assert!(
                preport.warnings.iter().any(|w| w.contains(expected_warn)),
                "expected {expected_warn:?} for {cfg_body:?}, got: {:?}",
                preport.warnings
            );
        }

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn watch_effective_show_bars_defaults_on_and_respects_overrides() {
        let logo = || LogoResolution {
            enabled: false,
            source: "disabled".to_string(),
            candidates: vec![],
            search_dirs: vec![],
        };
        let loaded_with = |show_bars: Option<bool>| LoadedConfig {
            config: Config {
                show_bars,
                ..Default::default()
            },
            source_path: None,
            source_exists: false,
            include_chain: vec![],
            warnings: vec![],
        };

        for (args, cfg_bars, expected) in [
            (vec!["retch", "--watch", "--print-config"], None, true),
            (
                vec!["retch", "--watch", "--print-config"],
                Some(false),
                false,
            ),
            (
                vec!["retch", "--watch", "--no-bars", "--print-config"],
                None,
                false,
            ),
            (
                vec!["retch", "--watch", "--bars", "--print-config"],
                Some(false),
                true,
            ),
        ] {
            let cli = Cli::try_parse_from(&args).unwrap();
            let loaded = loaded_with(cfg_bars);
            let merged = loaded.config.merge_with_cli(&cli);
            let report = build_config_report_with_logo(&loaded, &merged, &cli, logo());
            assert_eq!(
                report.effective.show_bars, expected,
                "unexpected effective.show_bars for args={args:?} cfg={cfg_bars:?}"
            );
        }
    }
}
