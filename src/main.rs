// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Main entry point for the retch CLI.
//!
//! Handles CLI initialization, completion generation, and main execution flow.

use clap::CommandFactory;
use clap_complete::generate;
use retch_cli::cli::{resolve_output_format, Cli, CompletionShell, OutputFormat};
use retch_cli::config::Config;
use retch_cli::display;
use retch_cli::fetch::{CollectOptions, CollectState, SystemInfo};
use retch_cli::fields::{self, Mode};
use retch_cli::watch::{run_watch_interactive, WatchEvent, WatchHistory};

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse_fast();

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

    if cli.print_config || cli.check_config {
        let loaded = Config::load_with_diagnostics(cli.config.as_deref())?;
        let config = loaded.config.merge_with_cli(&cli);
        let report = retch_cli::introspect::build_config_report(&loaded, &config, &cli);
        // Only explicit CLI serialization flags (--json / --format) switch diagnostic output
        // away from human text; a saved `config.format` is shown in `effective.format` without
        // unexpectedly altering `--print-config` / `--check-config` output.
        let diagnostic_format = if cli.json {
            OutputFormat::Json
        } else {
            cli.format.unwrap_or(OutputFormat::Text)
        };
        let is_json = matches!(diagnostic_format, OutputFormat::Json | OutputFormat::Jsonl);
        let is_jsonl = diagnostic_format == OutputFormat::Jsonl;

        if cli.print_config {
            if is_json {
                let body = retch_cli::introspect::format_config_report_json(&report, is_jsonl)?;
                println!("{body}");
            } else {
                println!(
                    "{}",
                    retch_cli::introspect::format_config_report_text(&report)
                );
            }
            return Ok(());
        }

        if !report.warnings.is_empty() {
            for warning in &report.warnings {
                eprintln!("{warning}");
            }
            anyhow::bail!(
                "configuration check failed with {} warning(s)",
                report.warnings.len()
            );
        }

        if is_json {
            let body = retch_cli::introspect::format_config_report_json(&report, is_jsonl)?;
            println!("{body}");
        } else {
            let summary = match &report.source_path {
                Some(path) if report.source_exists => {
                    let loaded_count = report
                        .include_chain
                        .iter()
                        .filter(|entry| entry.loaded)
                        .count();
                    if loaded_count > 1 {
                        format!(
                            "Configuration OK ({}, {} files loaded)",
                            path.display(),
                            loaded_count
                        )
                    } else {
                        format!("Configuration OK ({})", path.display())
                    }
                }
                Some(path) => format!(
                    "Configuration OK (defaults; no config file at {})",
                    path.display()
                ),
                None => "Configuration OK (defaults)".to_string(),
            };
            println!("{summary}");
        }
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
        let use_alt_screen = !matches!(
            output_format,
            OutputFormat::Json | OutputFormat::Jsonl | OutputFormat::Raw
        );
        let interactive_controls = interactive_controls_enabled(
            output_format,
            use_alt_screen,
            std::io::IsTerminal::is_terminal(&std::io::stdout()),
            std::io::IsTerminal::is_terminal(&std::io::stdin()),
        );

        let mut view = WatchViewState::from_startup(&cli, &config, mode, selection);
        let mut active_mode = view.active_mode();
        let mut active_selection = view.current_selection(&cli, &config);
        let mut dynamic_fields = fields::dynamic_fields_subset(&active_selection.fields);
        let mut cached_info: Option<SystemInfo> = None;
        let mut collect_state = CollectState::new();
        let mut history = WatchHistory::default();
        let mut paused = false;
        let mut scroll_offset: usize = 0;
        let mut last_page_size: usize = 10;

        run_watch_interactive(interval, use_alt_screen, interactive_controls, |event| {
            let refresh_cached = |cached: &mut Option<SystemInfo>,
                                  state: &mut CollectState,
                                  hist: &mut WatchHistory,
                                  mode: Mode,
                                  sel: &fields::FieldSelection,
                                  dyn_fields: &[String]|
             -> anyhow::Result<()> {
                match cached {
                    None => {
                        let info = collect_system_info_with_state(
                            &cli,
                            &config,
                            mode,
                            sel.fields.clone(),
                            state,
                        )?;
                        *cached = Some(info);
                    }
                    Some(base) => {
                        if !dyn_fields.is_empty() {
                            let fresh = collect_system_info_with_state(
                                &cli,
                                &config,
                                mode,
                                dyn_fields.to_vec(),
                                state,
                            )?;
                            fields::merge_dynamic_fields(base, fresh, dyn_fields);
                        }
                    }
                }
                if let Some(base) = cached.as_ref() {
                    hist.record_snapshot(base);
                }
                Ok(())
            };

            match event {
                WatchEvent::Tick => {
                    refresh_cached(
                        &mut cached_info,
                        &mut collect_state,
                        &mut history,
                        active_mode,
                        &active_selection,
                        &dynamic_fields,
                    )?;
                }
                WatchEvent::ForceRefresh => {
                    cached_info = None;
                    collect_state.clear();
                    refresh_cached(
                        &mut cached_info,
                        &mut collect_state,
                        &mut history,
                        active_mode,
                        &active_selection,
                        &dynamic_fields,
                    )?;
                }
                WatchEvent::PauseChanged(now_paused) => {
                    paused = now_paused;
                    if !paused {
                        collect_state.clear();
                        refresh_cached(
                            &mut cached_info,
                            &mut collect_state,
                            &mut history,
                            active_mode,
                            &active_selection,
                            &dynamic_fields,
                        )?;
                    }
                }
                WatchEvent::CycleMode => {
                    view.cycle();
                    active_mode = view.active_mode();
                    active_selection = view.current_selection(&cli, &config);
                    dynamic_fields = fields::dynamic_fields_subset(&active_selection.fields);
                    scroll_offset = 0;
                    // Discard cross-pause baselines so cycling modes while paused does not
                    // average CPU, top, or I/O counters across the frozen interval.
                    if paused {
                        collect_state.clear();
                    }
                    cached_info = None;
                    refresh_cached(
                        &mut cached_info,
                        &mut collect_state,
                        &mut history,
                        active_mode,
                        &active_selection,
                        &dynamic_fields,
                    )?;
                }
                WatchEvent::Scroll(action) => {
                    use retch_cli::watch::ScrollAction;
                    scroll_offset = match action {
                        ScrollAction::Up => scroll_offset.saturating_sub(1),
                        ScrollAction::Down => scroll_offset.saturating_add(1),
                        ScrollAction::PageUp => scroll_offset.saturating_sub(last_page_size),
                        ScrollAction::PageDown => scroll_offset.saturating_add(last_page_size),
                        ScrollAction::Top => 0,
                        ScrollAction::Bottom => usize::MAX,
                    };
                    if cached_info.is_none() {
                        refresh_cached(
                            &mut cached_info,
                            &mut collect_state,
                            &mut history,
                            active_mode,
                            &active_selection,
                            &dynamic_fields,
                        )?;
                    }
                }
                WatchEvent::Resize => {
                    if cached_info.is_none() {
                        refresh_cached(
                            &mut cached_info,
                            &mut collect_state,
                            &mut history,
                            active_mode,
                            &active_selection,
                            &dynamic_fields,
                        )?;
                    }
                }
                WatchEvent::Redraw => {
                    if !paused || cached_info.is_none() {
                        collect_state.clear();
                        refresh_cached(
                            &mut cached_info,
                            &mut collect_state,
                            &mut history,
                            active_mode,
                            &active_selection,
                            &dynamic_fields,
                        )?;
                    }
                }
            }

            let base = cached_info
                .as_ref()
                .expect("cached_info initialized on every watch event");
            let viewport_height = if interactive_controls {
                terminal_size::terminal_size().map(|(_, terminal_size::Height(h))| h as usize)
            } else {
                None
            };
            let scroll_footer = interactive_controls.then_some(display::WatchFooterSpec {
                interval,
                mode_label: view.label(),
                paused,
            });
            let render_opts = display::RenderOptions {
                mode_override: Some(active_mode),
                selection_override: Some(&active_selection),
                sparklines: (output_format == OutputFormat::Text).then_some(&history),
                footer: None,
                footer_paused: paused,
                viewport_height,
                scroll_offset,
                scroll_footer,
            };
            let frame = render_output_frame(
                base,
                &cli,
                &config,
                active_mode,
                &active_selection,
                output_format,
                sections,
                true,
                &render_opts,
            )?;
            scroll_offset = frame.scroll_offset;
            if frame.visible_lines > 0 {
                last_page_size = frame.visible_lines.saturating_sub(1).max(1);
            }
            Ok(Some((frame.bytes, frame.is_graphical, frame.is_kitty)))
        })?;
        return Ok(());
    }

    let info = collect_system_info(&cli, &config, mode, selection.fields.clone())?;
    let frame = render_output_frame(
        &info,
        &cli,
        &config,
        mode,
        &selection,
        output_format,
        sections,
        false,
        &display::RenderOptions::default(),
    )?;
    let mut stdout = std::io::stdout().lock();
    let _ = retch_cli::watch::write_frame_checked(&mut stdout, &frame.bytes)?;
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

fn build_collect_options(
    cli: &Cli,
    config: &Config,
    mode: Mode,
    fields_override: Vec<String>,
) -> CollectOptions {
    CollectOptions::new()
        .with_long(mode >= Mode::Long)
        .with_full(mode == Mode::Full)
        .with_fields(Some(fields_override))
        .with_weather_location(config.weather_location.clone())
        .with_weather_unit(config.weather_unit.unwrap_or_default())
        .with_timing(cli.timing)
        .with_offline(config.offline.unwrap_or(false))
        .with_private(config.private.unwrap_or(false))
        .with_temp_unit(config.temp_unit.unwrap_or_default())
}

fn collect_system_info(
    cli: &Cli,
    config: &Config,
    mode: Mode,
    fields_override: Vec<String>,
) -> anyhow::Result<SystemInfo> {
    SystemInfo::collect(build_collect_options(cli, config, mode, fields_override))
}

fn collect_system_info_with_state(
    cli: &Cli,
    config: &Config,
    mode: Mode,
    fields_override: Vec<String>,
    state: &mut CollectState,
) -> anyhow::Result<SystemInfo> {
    SystemInfo::collect_with_state(
        build_collect_options(cli, config, mode, fields_override),
        state,
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WatchBaseKind {
    PresetsOnly,
    Custom,
    InitialMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WatchActive {
    Preset(fields::WatchPreset),
    InitialCustom,
    InitialMode(Mode),
}

#[derive(Debug, Clone)]
struct WatchViewState {
    base: WatchBaseKind,
    active: WatchActive,
    initial_mode: Mode,
    initial_selection: fields::FieldSelection,
}

impl WatchViewState {
    fn from_startup(
        cli: &Cli,
        config: &Config,
        initial_mode: Mode,
        initial_selection: fields::FieldSelection,
    ) -> Self {
        let has_cli_fields = cli.parsed_fields().is_some();
        let has_cli_mode = cli.full || cli.long || cli.short || cli.mode.is_some();
        let has_cfg_fields = config.fields.as_deref().is_some_and(|f| !f.is_empty());
        let has_cfg_mode = config.mode.is_some();

        let (base, active) = if has_cli_fields || (!has_cli_mode && has_cfg_fields) {
            (WatchBaseKind::Custom, WatchActive::InitialCustom)
        } else if !has_cli_mode && !has_cfg_mode && cli.watch.is_some() {
            (
                WatchBaseKind::PresetsOnly,
                WatchActive::Preset(fields::WatchPreset::Telemetry),
            )
        } else {
            (
                WatchBaseKind::InitialMode,
                WatchActive::InitialMode(initial_mode),
            )
        };
        Self {
            base,
            active,
            initial_mode,
            initial_selection,
        }
    }

    fn cycle(&mut self) {
        self.active = match self.active {
            WatchActive::InitialCustom | WatchActive::InitialMode(_) => {
                WatchActive::Preset(fields::WatchPreset::Telemetry)
            }
            WatchActive::Preset(fields::WatchPreset::Telemetry) => {
                WatchActive::Preset(fields::WatchPreset::Detailed)
            }
            WatchActive::Preset(fields::WatchPreset::Detailed) => {
                WatchActive::Preset(fields::WatchPreset::Compact)
            }
            WatchActive::Preset(fields::WatchPreset::Compact) => match self.base {
                WatchBaseKind::PresetsOnly => WatchActive::Preset(fields::WatchPreset::Telemetry),
                WatchBaseKind::Custom => WatchActive::InitialCustom,
                WatchBaseKind::InitialMode => WatchActive::InitialMode(self.initial_mode),
            },
        };
    }

    fn active_mode(&self) -> Mode {
        match self.active {
            WatchActive::Preset(p) => p.detail_mode(),
            WatchActive::InitialCustom => self.initial_mode,
            WatchActive::InitialMode(m) => m,
        }
    }

    fn current_selection(&self, cli: &Cli, config: &Config) -> fields::FieldSelection {
        match self.active {
            WatchActive::Preset(p) => fields::watch_preset_selection(p, cli, config),
            WatchActive::InitialCustom => self.initial_selection.clone(),
            WatchActive::InitialMode(m) => fields::field_selection_for_mode(m, cli, config),
        }
    }

    fn label(&self) -> &'static str {
        match self.active {
            WatchActive::Preset(p) => p.label(),
            WatchActive::InitialCustom => "custom",
            WatchActive::InitialMode(m) => m.as_str(),
        }
    }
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
    render_opts: &display::RenderOptions<'_>,
) -> anyhow::Result<display::RenderedFrame> {
    let rendered: std::borrow::Cow<'_, SystemInfo> = if config.private.unwrap_or(false) {
        let mut copy = info.clone();
        retch_cli::redact::redact_info(&mut copy);
        std::borrow::Cow::Owned(copy)
    } else {
        std::borrow::Cow::Borrowed(info)
    };

    match output_format {
        OutputFormat::Text => {
            display::render_frame_with_options(&rendered, cli, config, render_opts)
        }
        OutputFormat::Json if !is_watch => {
            let mut bytes = retch_cli::json::format_json(&rendered, selection, mode)?.into_bytes();
            bytes.push(b'\n');
            Ok(display::RenderedFrame {
                bytes,
                is_graphical: false,
                is_kitty: false,
                total_lines: 0,
                visible_lines: 0,
                scroll_offset: 0,
            })
        }
        OutputFormat::Json | OutputFormat::Jsonl => {
            let mut bytes =
                retch_cli::json::format_json_compact(&rendered, selection, mode)?.into_bytes();
            bytes.push(b'\n');
            Ok(display::RenderedFrame {
                bytes,
                is_graphical: false,
                is_kitty: false,
                total_lines: 0,
                visible_lines: 0,
                scroll_offset: 0,
            })
        }
        OutputFormat::Markdown => {
            let mut bytes =
                retch_cli::markdown::format_markdown(&rendered, selection, mode, sections)
                    .into_bytes();
            bytes.push(b'\n');
            Ok(display::RenderedFrame {
                bytes,
                is_graphical: false,
                is_kitty: false,
                total_lines: 0,
                visible_lines: 0,
                scroll_offset: 0,
            })
        }
        OutputFormat::Raw => {
            let mut bytes = retch_cli::raw::format_raw(&rendered, selection, mode).into_bytes();
            if !bytes.is_empty() {
                bytes.push(b'\n');
            }
            Ok(display::RenderedFrame {
                bytes,
                is_graphical: false,
                is_kitty: false,
                total_lines: 0,
                visible_lines: 0,
                scroll_offset: 0,
            })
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

# Whether to show the ASCII logo (CLI: --show-logo / --no-logo)
# show_logo = true

# Force ASCII-only output (even if graphical logos are supported) (CLI: --ascii-logo / --no-ascii-logo)
# ascii_only = false

# Force Chafa symbols output (even if graphical logos are supported) (CLI: --chafa-logo / --no-chafa-logo)
# chafa = false

# Force a specific distribution logo by name/ID
# logo = "arch"

# Path to a custom logo file (PNG/image or ASCII .txt). Overrides detected distro and --logo
# logo_path = ""

# Logo placement relative to system information: "right" (default), "left", or "top" (CLI: --logo-position)
# logo_position = "right"

# Show inline percentage progress bars on memory, swap, disk, battery, cpu-usage, gpu-usage, and npu-usage, plus rolling sparklines in --watch (defaults to on in --watch, off otherwise; CLI: --bars / --no-bars)
# show_bars = false

# Default output mode: "short", "standard" (default), "long", or "full"
# Overridden by --mode, --short, --long, or --full on the CLI.
# mode = "standard"

# Default output format: "text" (default), "json", "jsonl", "markdown", or "raw"
# Overridden by --format, --json, --markdown, or --raw on the CLI.
# format = "text"

# Group output fields under themed section headers (CLI: --sections / --no-sections)
# sections = false

# Fields to omit from the active mode or fields list (comma-separated on CLI via --exclude-fields)
# exclude_fields = []

# Skip network probes (public-ip, weather) by default (CLI: --offline / --online)
# offline = false

# Redact or omit identifying fields (host, user, IPs, Wi-Fi SSID, domains, weather location) (CLI: --private / --redact / --no-private)
# private = false

# Unit for hardware sensor temperatures: "celsius" (default) or "fahrenheit" (aliases "c", "f") (CLI: --temp-unit)
# temp_unit = "celsius"

# Location for weather lookup (city name, ZIP code, airport code, or lat/lon coordinates).
# If unset, your location is auto-detected from your IP address.
# Examples: "London", "10001", "SFO", "48.8566,2.3522"
# weather_location = ""

# Temperature unit for weather: "fahrenheit" (default) or "celsius" (aliases "f", "c") (CLI: --weather-unit)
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

/// Returns `true` when interactive footer hints and `p`/`r`/`m` controls should be active.
///
/// Key polling activates only when stdin is a terminal, and visual footer/alt-screen controls apply
/// only in plain text TTY output.
fn interactive_controls_enabled(
    output_format: OutputFormat,
    use_alt_screen: bool,
    stdout_is_tty: bool,
    stdin_is_tty: bool,
) -> bool {
    use_alt_screen && stdout_is_tty && stdin_is_tty && output_format == OutputFormat::Text
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    #[test]
    fn watch_view_state_cycles_telemetry_custom_and_explicit_modes() {
        // Bare --watch cycles telemetry -> detailed -> compact -> telemetry.
        let cli_bare = Cli::try_parse_from(["retch", "--watch"]).unwrap();
        let cfg = Config::default();
        let mode = fields::resolve_mode(&cli_bare, &cfg);
        let sel = fields::resolve_field_selection(&cli_bare, &cfg);
        let mut view = WatchViewState::from_startup(&cli_bare, &cfg, mode, sel);
        assert_eq!(view.label(), "telemetry");
        assert_eq!(view.active_mode(), Mode::Standard);
        assert_eq!(
            view.current_selection(&cli_bare, &cfg).fields,
            fields::watch_default_fields()
        );
        view.cycle();
        assert_eq!(view.label(), "detailed");
        assert_eq!(view.active_mode(), Mode::Full);
        assert_eq!(
            view.current_selection(&cli_bare, &cfg).fields,
            fields::WATCH_DETAILED_FIELDS
                .iter()
                .map(|s| (*s).to_string())
                .collect::<Vec<_>>()
        );
        view.cycle();
        assert_eq!(view.label(), "compact");
        assert_eq!(view.active_mode(), Mode::Short);
        assert_eq!(
            view.current_selection(&cli_bare, &cfg).fields,
            fields::WATCH_COMPACT_FIELDS
                .iter()
                .map(|s| (*s).to_string())
                .collect::<Vec<_>>()
        );
        view.cycle();
        assert_eq!(view.label(), "telemetry");
        assert_eq!(
            view.current_selection(&cli_bare, &cfg).fields,
            fields::watch_default_fields()
        );

        // Custom --fields respects --exclude-fields during preset cycling.
        let cli_custom = Cli::try_parse_from([
            "retch",
            "--watch",
            "--fields",
            "os,cpu",
            "--exclude-fields",
            "gpu",
        ])
        .unwrap();
        let mode_c = fields::resolve_mode(&cli_custom, &cfg);
        let sel_c = fields::resolve_field_selection(&cli_custom, &cfg);
        let mut custom_view = WatchViewState::from_startup(&cli_custom, &cfg, mode_c, sel_c);
        assert_eq!(custom_view.label(), "custom");
        custom_view.cycle();
        assert_eq!(custom_view.label(), "telemetry");
        assert!(!custom_view
            .current_selection(&cli_custom, &cfg)
            .fields
            .iter()
            .any(|f| f == "gpu"));
        custom_view.cycle();
        assert_eq!(custom_view.label(), "detailed");
        custom_view.cycle();
        assert_eq!(custom_view.label(), "compact");
        custom_view.cycle();
        assert_eq!(custom_view.label(), "custom");
        assert_eq!(
            custom_view.current_selection(&cli_custom, &cfg).fields,
            vec!["os".to_string(), "cpu".to_string()]
        );

        // Explicit --long cycles long -> telemetry -> detailed -> compact -> long.
        let cli_long = Cli::try_parse_from(["retch", "--watch", "--long"]).unwrap();
        let mode_l = fields::resolve_mode(&cli_long, &cfg);
        let sel_l = fields::resolve_field_selection(&cli_long, &cfg);
        let mut mode_view = WatchViewState::from_startup(&cli_long, &cfg, mode_l, sel_l);
        assert_eq!(mode_view.label(), "long");
        mode_view.cycle();
        assert_eq!(mode_view.label(), "telemetry");
        mode_view.cycle();
        assert_eq!(mode_view.label(), "detailed");
        mode_view.cycle();
        assert_eq!(mode_view.label(), "compact");
        mode_view.cycle();
        assert_eq!(mode_view.label(), "long");
    }

    #[test]
    fn interactive_controls_require_both_tty_stdout_and_tty_stdin() {
        assert!(interactive_controls_enabled(
            OutputFormat::Text,
            true,
            true,
            true
        ));
        // Redirected stdin cannot poll keys, so footer/controls stay disabled.
        assert!(!interactive_controls_enabled(
            OutputFormat::Text,
            true,
            true,
            false
        ));
        assert!(!interactive_controls_enabled(
            OutputFormat::Text,
            true,
            false,
            true
        ));
        assert!(!interactive_controls_enabled(
            OutputFormat::Markdown,
            true,
            true,
            true
        ));
        assert!(!interactive_controls_enabled(
            OutputFormat::Json,
            false,
            true,
            true
        ));
    }

    #[test]
    fn render_output_frame_borrows_when_public_and_redacts_copy_when_private() {
        let mut info = SystemInfo::default();
        info.hostname = Some("test-host".to_string());
        info.os = "Linux (Test OS)".to_string();
        info.local_ip = Some("192.0.2.10".to_string());
        let cli = Cli::try_parse_from(["retch", "--short", "--raw"]).unwrap();
        let selection = fields::resolve_field_selection(&cli, &Config::default());

        let pub_cfg = Config {
            private: Some(false),
            ..Config::default()
        };
        let pub_frame = render_output_frame(
            &info,
            &cli,
            &pub_cfg,
            Mode::Short,
            &selection,
            OutputFormat::Raw,
            false,
            false,
            &display::RenderOptions::default(),
        )
        .unwrap();
        let pub_text = String::from_utf8(pub_frame.bytes).unwrap();
        assert!(pub_text.contains("test-host"));

        let priv_cfg = Config {
            private: Some(true),
            ..Config::default()
        };
        let priv_frame = render_output_frame(
            &info,
            &cli,
            &priv_cfg,
            Mode::Short,
            &selection,
            OutputFormat::Raw,
            false,
            false,
            &display::RenderOptions::default(),
        )
        .unwrap();
        let priv_text = String::from_utf8(priv_frame.bytes).unwrap();
        assert!(!priv_text.contains("test-host"));
        assert_eq!(info.hostname.as_deref(), Some("test-host"));
        assert_eq!(info.local_ip.as_deref(), Some("192.0.2.10"));
    }
}
