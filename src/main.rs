// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Main entry point for the retch CLI.
//!
//! Handles CLI initialization, completion generation, and main execution flow.

use clap::{CommandFactory, Parser};
use clap_complete::generate;
use retch_cli::cli::{resolve_output_format, Cli, CompletionShell, OutputFormat};
use retch_cli::config::Config;
use retch_cli::display;
use retch_cli::fetch::{CollectOptions, SystemInfo};
use retch_cli::fields::{self, Mode};
use std::io::Write;

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    // Handle special CLI commands
    if let Some(shell) = cli.completions {
        let mut cmd = Cli::command();
        let bin_name = cmd.get_name().to_string();

        match shell {
            CompletionShell::Bash => generate(
                clap_complete::Shell::Bash,
                &mut cmd,
                bin_name,
                &mut std::io::stdout(),
            ),
            CompletionShell::Elvish => generate(
                clap_complete::Shell::Elvish,
                &mut cmd,
                bin_name,
                &mut std::io::stdout(),
            ),
            CompletionShell::Fish => generate(
                clap_complete::Shell::Fish,
                &mut cmd,
                bin_name,
                &mut std::io::stdout(),
            ),
            CompletionShell::PowerShell => generate(
                clap_complete::Shell::PowerShell,
                &mut cmd,
                bin_name,
                &mut std::io::stdout(),
            ),
            CompletionShell::Zsh => generate(
                clap_complete::Shell::Zsh,
                &mut cmd,
                bin_name,
                &mut std::io::stdout(),
            ),
            CompletionShell::Nushell => generate(
                clap_complete_nushell::Nushell,
                &mut cmd,
                bin_name,
                &mut std::io::stdout(),
            ),
        }
        return Ok(());
    }

    if cli.list_themes {
        println!("Built-in themes:");
        for &name in retch_cli::theme::BUILTIN_THEME_NAMES {
            if name == "neutral" {
                println!("  neutral (formerly default)");
            } else {
                println!("  {name}");
            }
        }
        println!();
        println!(
            "You can also use 'custom' + [custom_theme] in config.toml for fully custom colors."
        );
        return Ok(());
    }

    if cli.print_theme_template {
        println!("# Example custom theme configuration");
        println!("# Add this to your config.toml (or use with theme = \"custom\")");
        println!();
        println!("[custom_theme]");
        println!("# label_color = \"bright_cyan\"");
        println!("# value_color = \"white\"");
        println!("# accent_color = \"bright_green\"");
        println!("# title_color = \"bright_yellow\"");
        println!("# separator_color = \"bright_black\"");
        println!();
        println!("# Available color names or hex values:");
        println!("#   Names: black, red, green, yellow, blue, magenta, cyan, white,");
        println!(
            "#          bright_black, bright_red, bright_green, bright_yellow, bright_blue, ..."
        );
        println!("#   Hex:   \"#ff6432\", \"89b4fa\", etc.");
        return Ok(());
    }

    if cli.list_distros {
        let external = retch_cli::logo::discover_external_logos();
        println!("Known distros:");
        for (id, name) in retch_cli::logo::KNOWN_LOGOS {
            if let Some(ext) = external.get(*id) {
                println!(
                    "  {id} ({name}) [override: {}]",
                    format_external_logo_paths(ext)
                );
            } else {
                println!("  {id} ({name})");
            }
        }
        let custom: Vec<_> = external
            .iter()
            .filter(|(id, _)| !is_known_or_tux(id))
            .collect();
        if !custom.is_empty() {
            println!();
            println!("Custom logos (from data directories):");
            for (id, ext) in custom {
                println!("  {id} ({})", format_external_logo_paths(ext));
            }
        }
        if let Some(tux_ext) = external.get("tux") {
            println!(
                "  (others fall back to Tux [override: {}])",
                format_external_logo_paths(tux_ext)
            );
        } else {
            println!("  (others fall back to Tux)");
        }
        return Ok(());
    }

    if cli.list_fields {
        println!("Available fields (with minimum default mode):");
        for (key, mode) in fields::all_fields_with_mode() {
            println!("  {key:<16} {}", mode.as_str());
        }
        return Ok(());
    }

    if cli.print_logos {
        use retch_cli::logo;

        let external = logo::discover_external_logos();
        println!("Available logos:\n");

        for &(id, name) in logo::KNOWN_LOGOS {
            println!("{}:", name);
            logo::print_distro_logo_with_ascii(Some(id), cli.ascii_logo, cli.chafa_logo);
            println!();
        }

        for id in external.keys() {
            if !is_known_or_tux(id) {
                println!("{id} (custom):");
                logo::print_distro_logo_with_ascii(Some(id), cli.ascii_logo, cli.chafa_logo);
                println!();
            }
        }

        println!("(default fallback for unknown distros: Tux)");
        println!("Tux:");
        logo::print_distro_logo_with_ascii(None, cli.ascii_logo, cli.chafa_logo);
        println!();
        return Ok(());
    }

    if cli.generate_config {
        print_default_config();
        return Ok(());
    }

    if cli.write_config {
        let path = if !cli.write_config_path.is_empty() {
            std::path::PathBuf::from(&cli.write_config_path[0])
        } else {
            retch_cli::config::Config::config_path()
                .unwrap_or_else(|| std::path::PathBuf::from("retch-config.toml"))
        };
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let content = default_config_content();
        std::fs::write(&path, content)?;
        println!("Wrote default config to {}", path.display());
        return Ok(());
    }

    if cli.merge_config {
        merge_default_config()?;
        return Ok(());
    }

    // Load config and emit any non-fatal typo/unknown-key warnings once before output.
    let (raw_config, config_warnings) = Config::load_with_warnings(cli.config.as_deref())?;
    for warning in config_warnings
        .into_iter()
        .chain(fields::unknown_field_warnings(&cli, &raw_config))
    {
        eprintln!("{warning}");
    }
    let config = raw_config.merge_with_cli(&cli);

    // Determine active mode, fields, format, and sections so collection, terminal display, JSON,
    // and Markdown stay in sync.
    let mode = fields::resolve_mode(&cli, &config);
    let selection = fields::resolve_field_selection(&cli, &config);
    let output_format = resolve_output_format(&cli, &config);
    let sections = config.sections.unwrap_or(false);

    if let Some(secs) = cli.watch {
        let interval = retch_cli::watch::validate_interval(secs)?;
        let dynamic_fields = fields::dynamic_fields_subset(&selection.fields);
        let mut cached_info: Option<SystemInfo> = None;
        let use_alt_screen = !matches!(output_format, OutputFormat::Json | OutputFormat::Jsonl);

        retch_cli::watch::run_watch(interval, use_alt_screen, || {
            match &mut cached_info {
                None => {
                    let info = collect_system_info(&cli, &config, mode, selection.fields.clone())?;
                    cached_info = Some(info);
                }
                Some(base) => {
                    if !dynamic_fields.is_empty() {
                        let fresh =
                            collect_system_info(&cli, &config, mode, dynamic_fields.clone())?;
                        fields::merge_dynamic_fields(base, fresh, &dynamic_fields);
                    }
                }
            }
            let base = cached_info
                .as_ref()
                .expect("cached_info initialized on every watch tick");
            render_output_frame(
                base,
                &cli,
                &config,
                mode,
                &selection,
                output_format,
                sections,
                true,
            )
        })?;
        return Ok(());
    }

    let info = collect_system_info(&cli, &config, mode, selection.fields.clone())?;
    let (bytes, _, _) = render_output_frame(
        &info,
        &cli,
        &config,
        mode,
        &selection,
        output_format,
        sections,
        false,
    )?;
    let mut stdout = std::io::stdout().lock();
    stdout.write_all(&bytes)?;
    stdout.flush()?;
    Ok(())
}

fn is_known_or_tux(id: &str) -> bool {
    id == "tux"
        || retch_cli::logo::KNOWN_LOGOS
            .iter()
            .any(|(known_id, _)| *known_id == id)
}

fn format_external_logo_paths(entry: &retch_cli::logo::ExternalLogoEntry) -> String {
    let mut parts = Vec::new();
    if let Some(img) = &entry.image {
        parts.push(img.display().to_string());
    }
    if let Some(ascii) = &entry.ascii {
        parts.push(ascii.display().to_string());
    }
    parts.join(", ")
}

fn collect_system_info(
    cli: &Cli,
    config: &Config,
    mode: Mode,
    fields_override: Vec<String>,
) -> anyhow::Result<SystemInfo> {
    SystemInfo::collect(CollectOptions {
        long: mode >= Mode::Long,
        full: mode == Mode::Full,
        fields: Some(fields_override),
        weather_location: config.weather_location.clone(),
        weather_unit: config
            .weather_unit
            .as_deref()
            .unwrap_or("fahrenheit")
            .parse()
            .unwrap_or_default(),
        timing: cli.timing,
        offline: config.offline.unwrap_or(false),
        private: config.private.unwrap_or(false),
        temp_unit: config.temp_unit.unwrap_or_default(),
    })
}

#[allow(clippy::too_many_arguments)]
fn render_output_frame(
    info: &SystemInfo,
    cli: &Cli,
    config: &Config,
    mode: Mode,
    selection: &fields::FieldSelection,
    output_format: OutputFormat,
    sections: bool,
    is_watch: bool,
) -> anyhow::Result<(Vec<u8>, bool, bool)> {
    let mut rendered = info.clone();
    if config.private.unwrap_or(false) {
        retch_cli::redact::redact_info(&mut rendered);
    }

    match output_format {
        OutputFormat::Text => {
            let frame = display::render_frame(&rendered, cli, config)?;
            Ok((frame.bytes, frame.is_graphical, frame.is_kitty))
        }
        OutputFormat::Json if !is_watch => {
            let mut bytes = retch_cli::json::format_json(&rendered, selection, mode)?.into_bytes();
            bytes.push(b'\n');
            Ok((bytes, false, false))
        }
        OutputFormat::Json | OutputFormat::Jsonl => {
            let mut bytes =
                retch_cli::json::format_json_compact(&rendered, selection, mode)?.into_bytes();
            bytes.push(b'\n');
            Ok((bytes, false, false))
        }
        OutputFormat::Markdown => {
            let mut bytes =
                retch_cli::markdown::format_markdown(&rendered, selection, mode, sections)
                    .into_bytes();
            bytes.push(b'\n');
            Ok((bytes, false, false))
        }
    }
}

fn default_config_content() -> String {
    // Static scaffolding; the trailing `fields = [...]` block is generated from
    // the single field registry (src/fields.rs) so it cannot drift from the
    // strata allow-lists or from config.rs's merge path.
    let header = r##"# retch configuration file
#
# This file uses TOML syntax.
# All settings below are commented out by default.
# Uncomment and modify as needed.

# Theme to use. Defaults to "auto" (follows system dark/light preference).
# Other options: "neutral", "dark", "light", "custom",
# or popular themes: "catppuccin-mocha", "solarized-dark", etc.
# theme = "auto"

# Merge another TOML file (or list of files) into this config.
# Relative paths resolve against this file's directory. Included tables are
# deep-merged first; keys in this file then overlay them. Missing files error.
# Do not write other keys as `name =` in these comments — --merge-config
# treats any commented `key =` line as that key already being present.
# include = "base.toml"
# include = ["base.toml", "overrides.toml"]

# Like include, but silently skips missing files (useful for theme fragments
# generated by an external tool such as Noctalia before its first render).
# Relative paths resolve against this file's directory; optional includes
# merge after required includes and before this file's own keys.
# include_optional = "themes/noctalia.toml"
# include_optional = ["themes/noctalia.toml", "local.toml"]

# When to emit ANSI colour: "auto" (default), "always", or "never".
# "always" and "never" override the NO_COLOR environment variable.
# color = "auto"

# Custom theme color overrides (used when theme = "custom" or when partial overrides are provided)
# Colors can be named (e.g. "bright_cyan") or hex (e.g. "#89b4fa")
# [custom_theme]
# label_color = "bright_cyan"
# value_color = "white"
# accent_color = "bright_green"
# title_color = "bright_yellow"
# separator_color = "bright_black"

# Whether to show the ASCII logo
# show_logo = true

# Force ASCII-only output (even if graphical logos are supported)
# ascii_only = false

# Force Chafa symbols output (even if graphical logos are supported)
# chafa = false

# Force a specific distribution logo by name/ID
# logo = "arch"

# Path to a custom logo file (PNG/image or ASCII .txt). Overrides detected distro and --logo
# logo_path = ""

# Logo placement relative to system information: "right" (default), "left", or "top" (CLI: --logo-position)
# logo_position = "right"

# Show inline percentage progress bars on memory, swap, disk, battery, cpu-usage, and gpu-usage (CLI: --bars)
# show_bars = false

# Default output mode: "short", "standard" (default), "long", or "full"
# Overridden by --mode, --short, --long, or --full on the CLI.
# mode = "standard"

# Default output format: "text" (default), "json", "jsonl", or "markdown"
# Overridden by --format, --json, or --markdown on the CLI.
# format = "text"

# Group output fields under themed section headers (CLI: --sections)
# sections = false

# Fields to omit from the active mode or fields list (comma-separated on CLI via --exclude-fields)
# exclude_fields = []

# Skip network probes (public-ip, weather) by default (CLI: --offline)
# offline = false

# Redact or omit identifying fields (host, user, IPs, Wi-Fi SSID, domains, weather location) (CLI: --private / --redact)
# private = false

# Unit for hardware sensor temperatures: "celsius" (default) or "fahrenheit" (CLI: --temp-unit)
# temp_unit = "celsius"

# Location for weather lookup (city name, ZIP code, airport code, or lat/lon coordinates).
# If unset, your location is auto-detected from your IP address.
# Examples: "London", "10001", "SFO", "48.8566,2.3522"
# weather_location = ""

# Temperature unit for weather: "fahrenheit" or "celsius"
# weather_unit = "fahrenheit""##;

    format!("{}\n\n{}\n", header, fields::config_fields_block())
}

fn print_default_config() {
    println!("{}", default_config_content());
}

fn merge_default_config() -> anyhow::Result<()> {
    use retch_cli::config::Config;
    use std::fs;

    if let Some(path) = Config::config_path() {
        let defaults = default_config_content();

        if path.exists() {
            let existing = fs::read_to_string(&path)?;
            let (new_content, additions) = Config::merge_defaults(&existing);

            if !additions.is_empty() {
                fs::write(&path, new_content)?;
                println!(
                    "Merged missing options ({}) into {}",
                    additions.join(", "),
                    path.display()
                );
            } else {
                println!("Config already contains all default options.");
            }
        } else {
            // No existing config, write full defaults
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(&path, defaults)?;
            println!("Created config at {}", path.display());
        }
    }
    Ok(())
}
