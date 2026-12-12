// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Single source of truth for the set of displayable fields and their output strata.
//!
//! Historically the field list was hand-duplicated across `main.rs` (collection
//! allow-lists *and* the generated config template), `display.rs` (display
//! allow-lists), `config.rs` (`DEFAULT_FIELDS_BLOCK`), plus `README.md` and
//! `docs/retch.1.md`. Every copy was a raw list of `&str` literals with no shared
//! definition, so adding or renaming a field risked silent drift — a field could
//! be collected but never displayed (or vice versa), or documented inconsistently.
//!
//! This module replaces the in-code copies with one `FIELDS` table. `main.rs`
//! and `display.rs` derive their per-strata allow-lists from [`fields_for`], and
//! both config-generation paths derive the commented `fields = [...]` block from
//! [`config_fields_block`]. The documentation copies (`README.md`,
//! `docs/retch.1.md`) can't be generated from Rust, so a guardrail test in
//! `tests/cli_tests.rs` asserts every `FIELDS` key appears in both, turning
//! future drift into a test failure instead of a silent bug.

/// Output verbosity mode, ordered from least to most verbose.
///
/// Each mode is a strict superset of the one before it (see NOTES.md §4), so a
/// field can be described by the single least-verbose mode in which it appears.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    clap::ValueEnum,
    serde::Serialize,
    serde::Deserialize,
)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// `--short`: fast hardware-only snapshot.
    Short,
    /// Default (no flag): daily-use system overview.
    #[value(alias = "default")]
    #[serde(alias = "default")]
    Standard,
    /// `--long`: diagnostics — firmware, network detail, consolidated thermals.
    Long,
    /// `--full`: everything, including slow and cosmetic fields.
    Full,
}

impl Mode {
    /// Canonical lowercase name of this mode (`"short"`, `"standard"`, `"long"`, `"full"`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::Standard => "standard",
            Self::Long => "long",
            Self::Full => "full",
        }
    }
}

/// A single displayable field: its canonical config/CLI key and the least-verbose
/// [`Mode`] in which it is shown.
///
/// The `key` is the canonical hyphenated form (e.g. `"phys-mem"`, `"terminal-font"`)
/// as accepted by the `fields` config key and `--fields`. Field-name matching in
/// the collection and display layers normalizes `-`/`_`/spaces, so only the
/// canonical form needs to live here.
struct FieldDef {
    /// Canonical field key (hyphenated).
    key: &'static str,
    /// Least-verbose mode in which the field appears.
    min_mode: Mode,
}

/// The authoritative field table.
///
/// Ordered for a sensible generated config comment; ordering has no effect on
/// collection or display (both are membership tests — display order is fixed by
/// the `print_line` call sequence in `display.rs`). To add a field, add one row
/// here and wire its `print_line`/collector; the strata allow-lists and config
/// template update automatically.
const FIELDS: &[FieldDef] = &[
    // --- Standard identity/OS (Short subset marked below) ---
    FieldDef {
        key: "os",
        min_mode: Mode::Short,
    },
    FieldDef {
        key: "kernel",
        min_mode: Mode::Short,
    },
    FieldDef {
        key: "host",
        min_mode: Mode::Short,
    },
    FieldDef {
        key: "domain",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "domain-search",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "chassis",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "virtualization",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "init",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "locale",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "arch",
        min_mode: Mode::Long,
    },
    // --- CPU ---
    FieldDef {
        key: "cpu",
        min_mode: Mode::Short,
    },
    FieldDef {
        key: "cpu-freq",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "cpu-cache",
        min_mode: Mode::Standard,
    },
    // Long, not Standard: on Linux and macOS a usage figure needs two samples at least
    // 200 ms apart (sysinfo's minimum refresh interval), and nothing else in the default
    // mode takes that long -- it was ~80% of the default mode's runtime, and the reason
    // retch was slower than fastfetch there (fastfetch's own default omits CPU usage).
    FieldDef {
        key: "cpu-usage",
        min_mode: Mode::Long,
    },
    // --- Graphics / firmware / peripherals ---
    FieldDef {
        key: "gpu",
        min_mode: Mode::Short,
    },
    FieldDef {
        key: "gpu-usage",
        min_mode: Mode::Long,
    },
    // Graphics/compute API versions. Full-mode: each opens a driver stack and, for
    // OpenGL, creates a context — measured at ~100 ms combined on this hardware, which
    // is too much to put in --long while NOTES.md §3 treats slower-than-fastfetch as
    // blocking. See the v0.11.6 release entry for the measurement.
    FieldDef {
        key: "vulkan",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "opengl",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "opencl",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "codec",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "motherboard",
        min_mode: Mode::Standard,
    },
    FieldDef {
        key: "bios",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "bootmgr",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "tpm",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "security",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "display",
        min_mode: Mode::Standard,
    },
    FieldDef {
        key: "brightness",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "audio",
        min_mode: Mode::Standard,
    },
    FieldDef {
        key: "camera",
        min_mode: Mode::Standard,
    },
    FieldDef {
        key: "gamepad",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "keyboard",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "mouse",
        min_mode: Mode::Long,
    },
    // --- Memory / storage ---
    FieldDef {
        key: "memory",
        min_mode: Mode::Short,
    },
    FieldDef {
        key: "phys-mem",
        min_mode: Mode::Standard,
    },
    FieldDef {
        key: "swap",
        min_mode: Mode::Standard,
    },
    FieldDef {
        key: "uptime",
        min_mode: Mode::Standard,
    },
    FieldDef {
        key: "datetime",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "procs",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "load",
        min_mode: Mode::Standard,
    },
    FieldDef {
        key: "top",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "disk",
        min_mode: Mode::Short,
    },
    FieldDef {
        key: "phys-disk",
        min_mode: Mode::Standard,
    },
    FieldDef {
        key: "disk-io",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "btrfs",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "zpool",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "temp",
        min_mode: Mode::Long,
    },
    // --- Network ---
    FieldDef {
        key: "net",
        min_mode: Mode::Short,
    },
    FieldDef {
        key: "net-io",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "public-ip",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "wifi",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "dns",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "bluetooth",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "battery",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "power-adapter",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "power-profile",
        min_mode: Mode::Long,
    },
    // --- Environment ---
    FieldDef {
        key: "shell",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "editor",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "terminal",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "terminal-font",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "terminal-size",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "desktop",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "wm",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "login-manager",
        min_mode: Mode::Long,
    },
    // --- Media ---
    FieldDef {
        key: "player",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "media",
        min_mode: Mode::Long,
    },
    // --- Cosmetic / slow (Full-only unless noted) ---
    FieldDef {
        key: "wm-theme",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "wallpaper",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "terminal-theme",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "theme",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "icons",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "cursor",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "font",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "users",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "user",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "packages",
        min_mode: Mode::Long,
    },
    FieldDef {
        key: "weather",
        min_mode: Mode::Full,
    },
    FieldDef {
        key: "colors",
        min_mode: Mode::Full,
    },
];

/// Returns the ordered list of field keys visible in the given [`Mode`].
///
/// A field is included when its `min_mode` is at or below `mode` (modes are
/// strictly nested supersets). Used by both the collection allow-list in
/// `main.rs` and the display allow-list in `display.rs`.
pub fn fields_for(mode: Mode) -> Vec<String> {
    FIELDS
        .iter()
        .filter(|f| f.min_mode <= mode)
        .map(|f| f.key.to_string())
        .collect()
}

/// Result of resolving which fields to collect/display and whether the caller
/// requested an explicit ordering.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldSelection {
    /// Ordered list of active canonical field keys.
    pub fields: Vec<String>,
    /// `true` when `fields` came from an explicit `--fields` or non-empty `config.fields`
    /// list (so display preserves that order instead of `CANONICAL_DISPLAY_ORDER`).
    pub custom_order: bool,
}

/// Normalize a user-supplied field name or display alias to its canonical `FIELDS` key.
///
/// Comparison is case-insensitive and ignores spaces, `-`, and `_` (so `"CPU Freq"`,
/// `"cpu_freq"`, and `"cpu-freq"` all resolve to `"cpu-freq"`), plus documented aliases
/// such as `"memory usage"` → `"memory"`, `"dns server"` → `"dns"`, `"wi-fi link"` → `"wifi"`,
/// `"init system"` → `"init"`, `"lm"` → `"login-manager"`, `"virt"` → `"virtualization"`, and `"boot"` → `"bootmgr"`.
pub fn canonical_key(input: &str) -> Option<&'static str> {
    let compact: String = input
        .trim()
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '_')
        .flat_map(|c| c.to_lowercase())
        .collect();
    if compact.is_empty() {
        return None;
    }
    match compact.as_str() {
        "memoryusage" => return Some("memory"),
        "dnsserver" => return Some("dns"),
        "wifilink" => return Some("wifi"),
        "initsystem" => return Some("init"),
        "lm" => return Some("login-manager"),
        "boot" => return Some("bootmgr"),
        "virt" => return Some("virtualization"),
        "power" => return Some("power-profile"),
        "vram" => return Some("gpu-usage"),
        _ => {}
    }
    FIELDS
        .iter()
        .map(|f| f.key)
        .find(|key| key.replace('-', "") == compact)
}

/// Resolve the active [`Mode`] from CLI flags and configuration.
///
/// Precedence: explicit CLI mode flags (`--full`, `--long`, `--short`, `--mode <MODE>`)
/// override `config.mode`, which otherwise defaults to [`Mode::Standard`].
pub fn resolve_mode(cli: &crate::cli::Cli, config: &crate::config::Config) -> Mode {
    if cli.full {
        Mode::Full
    } else if cli.long {
        Mode::Long
    } else if cli.short {
        Mode::Short
    } else if let Some(mode) = cli.mode {
        mode
    } else if let Some(mode) = config.mode {
        mode
    } else {
        Mode::Standard
    }
}

fn canonicalize_dedup(raw: &[String]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::with_capacity(raw.len());
    for entry in raw {
        if let Some(key) = canonical_key(entry) {
            if seen.insert(key) {
                out.push(key.to_string());
            }
        }
    }
    out
}

fn exclude_set(raw: Option<&[String]>) -> std::collections::HashSet<&'static str> {
    raw.into_iter()
        .flatten()
        .filter_map(|s| canonical_key(s))
        .collect()
}

/// Resolve the active field list and ordering mode from CLI arguments and configuration.
///
/// Precedence:
/// 1. Explicit `--fields` on the CLI always wins (`custom_order = true`), even when combined
///    with `--short`/`--long`/`--full`/`--mode`; filtered only by `--exclude-fields` (never
///    `config.exclude_fields`, so config exclusions never silently block an explicit CLI ask).
/// 2. Explicit CLI mode (`--full`, `--long`, `--short`, or `--mode`) selects that stratum
///    (`custom_order = false`), filtered by `config.exclude_fields` + `--exclude-fields`.
/// 3. Non-empty `fields` in `config.toml` (`custom_order = true`), filtered by both exclusions.
/// 4. Resolved mode (`config.mode` or [`Mode::Standard`], `custom_order = false`), filtered by
///    both exclusions.
pub fn resolve_field_selection(
    cli: &crate::cli::Cli,
    config: &crate::config::Config,
) -> FieldSelection {
    let cli_excludes = exclude_set(cli.parsed_exclude_fields().as_deref());
    let cfg_excludes = exclude_set(config.exclude_fields.as_deref());

    if let Some(parsed) = cli.parsed_fields() {
        let fields = canonicalize_dedup(&parsed)
            .into_iter()
            .filter(|k| !cli_excludes.contains(k.as_str()))
            .collect();
        return FieldSelection {
            fields,
            custom_order: true,
        };
    }

    let filter_both = |list: Vec<String>| -> Vec<String> {
        list.into_iter()
            .filter(|k| !cli_excludes.contains(k.as_str()) && !cfg_excludes.contains(k.as_str()))
            .collect()
    };

    if cli.full || cli.long || cli.short || cli.mode.is_some() {
        return FieldSelection {
            fields: filter_both(fields_for(resolve_mode(cli, config))),
            custom_order: false,
        };
    }

    if let Some(cfg_fields) = config.fields.as_deref().filter(|f| !f.is_empty()) {
        return FieldSelection {
            fields: filter_both(canonicalize_dedup(cfg_fields)),
            custom_order: true,
        };
    }

    FieldSelection {
        fields: filter_both(fields_for(resolve_mode(cli, config))),
        custom_order: false,
    }
}

/// Resolve the active field allow-list from CLI arguments and loaded configuration.
///
/// Convenience wrapper around [`resolve_field_selection`] returning just the field keys.
pub fn resolve_allowed_fields(
    cli: &crate::cli::Cli,
    config: &crate::config::Config,
) -> Vec<String> {
    resolve_field_selection(cli, config).fields
}

/// Returns every field key, in table order.
pub fn all_keys() -> Vec<&'static str> {
    FIELDS.iter().map(|f| f.key).collect()
}

/// Returns every field key paired with its minimum [`Mode`], in table order.
pub fn all_fields_with_mode() -> Vec<(&'static str, Mode)> {
    FIELDS.iter().map(|f| (f.key, f.min_mode)).collect()
}

/// Generates the commented `fields = [...]` block for the default config file.
///
/// Used by both config-generation paths — `default_config_content()` in
/// `main.rs` (full write) and `Config::merge_defaults` in `config.rs` (merge
/// missing) — so the two can no longer drift apart. Emits every field key from
/// `FIELDS`, wrapped to a readable width, all commented out.
pub fn config_fields_block() -> String {
    const PER_LINE: usize = 6;
    let mut out = String::new();
    out.push_str("# List of fields to display (leave empty or omit to show all)\n");
    out.push_str(
        "# Note: \"phys-mem\" on Linux reads /run/udev/data/+dmi:id unprivileged (falls back to dmidecode as root).\n",
    );
    out.push_str(
        "# Note: \"weather\" requires network access and is shown in full mode only by default.\n",
    );
    out.push_str(
        "# Note: \"domain-search\" queries resolvectl and is shown in full mode only by default.\n",
    );
    out.push_str("# fields = [\n");
    for chunk in FIELDS.chunks(PER_LINE) {
        let quoted: Vec<String> = chunk.iter().map(|f| format!("\"{}\"", f.key)).collect();
        out.push_str("#     ");
        out.push_str(&quoted.join(", "));
        out.push_str(",\n");
    }
    // Drop the trailing comma on the last emitted entry for valid TOML-in-comment.
    if let Some(pos) = out.rfind(",\n") {
        out.replace_range(pos..pos + 2, "\n");
    }
    out.push_str("# ]");
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn test_no_duplicate_keys() {
        let mut seen = HashSet::new();
        for f in FIELDS {
            assert!(seen.insert(f.key), "duplicate field key: {}", f.key);
        }
    }

    #[test]
    fn test_strata_strictly_nested() {
        let short: HashSet<_> = fields_for(Mode::Short).into_iter().collect();
        let standard: HashSet<_> = fields_for(Mode::Standard).into_iter().collect();
        let long: HashSet<_> = fields_for(Mode::Long).into_iter().collect();
        let full: HashSet<_> = fields_for(Mode::Full).into_iter().collect();

        assert!(
            short.is_subset(&standard),
            "short must be a subset of standard"
        );
        assert!(
            standard.is_subset(&long),
            "standard must be a subset of long"
        );
        assert!(long.is_subset(&full), "long must be a subset of full");
    }

    #[test]
    fn test_strata_counts() {
        // Golden counts pinning the current strata sizes (see NOTES.md §4).
        // A change here should be deliberate and accompany a docs/NOTES update.
        assert_eq!(fields_for(Mode::Short).len(), 8, "short field count");
        assert_eq!(fields_for(Mode::Standard).len(), 18, "standard field count");
        assert_eq!(fields_for(Mode::Long).len(), 63, "long field count");
        assert_eq!(fields_for(Mode::Full).len(), 77, "full field count");
    }

    #[test]
    fn test_short_set_exact() {
        let short: HashSet<_> = fields_for(Mode::Short).into_iter().collect();
        let expected: HashSet<String> = [
            "os", "kernel", "host", "cpu", "gpu", "memory", "disk", "net",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(short, expected);
    }

    #[test]
    fn test_mode_membership_boundaries() {
        // Fields that must land in specific strata (guards against min_mode typos).
        let standard: HashSet<_> = fields_for(Mode::Standard).into_iter().collect();
        assert!(standard.contains("phys-mem"));
        assert!(standard.contains("cpu-cache"));
        assert!(!standard.contains("bios"), "bios is long+, not standard");
        // cpu-usage costs a fixed 200 ms sampling sleep on Unix, so it must stay out of
        // the default mode (see the FIELDS entry).
        assert!(
            !standard.contains("cpu-usage"),
            "cpu-usage is long+, not standard"
        );

        let long: HashSet<_> = fields_for(Mode::Long).into_iter().collect();
        assert!(long.contains("cpu-usage"));
        assert!(long.contains("bios"));
        assert!(long.contains("terminal-size"));
        assert!(long.contains("wm"));
        assert!(long.contains("login-manager"));
        assert!(long.contains("brightness"));
        assert!(long.contains("power-adapter"));
        assert!(long.contains("power-profile"));
        assert!(long.contains("gpu-usage"));
        assert!(long.contains("keyboard"));
        assert!(long.contains("mouse"));
        assert!(long.contains("tpm"));
        assert!(long.contains("virtualization"));
        assert!(long.contains("security"));
        assert!(long.contains("datetime"));
        assert!(long.contains("top"));
        assert!(long.contains("player"));
        assert!(long.contains("media"));
        assert!(long.contains("user"));
        assert!(!standard.contains("user"), "user is long+, not standard");
        // The input/TPM/media trio is diagnostic, not part of the daily-use overview.
        assert!(!standard.contains("keyboard"), "keyboard is long+");
        assert!(!standard.contains("mouse"), "mouse is long+");
        assert!(!standard.contains("tpm"), "tpm is long+");
        assert!(
            !standard.contains("virtualization"),
            "virtualization is long+"
        );
        assert!(!standard.contains("security"), "security is long+");
        assert!(!standard.contains("datetime"), "datetime is long+");
        assert!(!standard.contains("top"), "top is long+");
        assert!(!standard.contains("player"), "player is long+");
        assert!(!standard.contains("media"), "media is long+");
        // New Long fields must not leak into standard.
        assert!(
            !standard.contains("brightness"),
            "brightness is long+, not standard"
        );
        assert!(
            !standard.contains("power-profile"),
            "power-profile is long+, not standard"
        );
        assert!(
            !standard.contains("gpu-usage"),
            "gpu-usage is long+, not standard"
        );
        assert!(!long.contains("weather"), "weather is full-only");
        assert!(!long.contains("gamepad"), "gamepad is full-only");
        assert!(!long.contains("wm-theme"), "wm-theme is full-only");
        assert!(!long.contains("wallpaper"), "wallpaper is full-only");
        assert!(
            !long.contains("terminal-theme"),
            "terminal-theme is full-only"
        );
        assert!(!long.contains("colors"), "colors is full-only");
        assert!(!long.contains("codec"), "codec is full-only");

        let full: HashSet<_> = fields_for(Mode::Full).into_iter().collect();
        assert!(full.contains("weather"));
        assert!(full.contains("domain-search"));
        assert!(full.contains("wm-theme"));
        assert!(full.contains("wallpaper"));
        assert!(full.contains("terminal-theme"));
        assert!(full.contains("colors"));
        assert!(full.contains("codec"));
    }

    #[test]
    fn test_config_block_shape() {
        let block = config_fields_block();
        assert!(block.contains("# fields = ["));
        assert!(block.trim_end().ends_with("# ]"));
        // Every field key must appear in the generated block.
        for key in all_keys() {
            assert!(
                block.contains(&format!("\"{}\"", key)),
                "config block missing key: {}",
                key
            );
        }
        // Well-formed comment: no line escapes the leading '#'.
        for line in block.lines() {
            assert!(
                line.starts_with('#'),
                "uncommented line in config block: {line:?}"
            );
        }
        // No dangling comma before the closing bracket.
        assert!(
            !block.contains(",\n# ]"),
            "trailing comma before closing bracket"
        );
    }

    #[test]
    fn test_resolve_allowed_fields_precedence() {
        use crate::cli::Cli;
        use crate::config::Config;
        use clap::Parser;

        let config_with_fields = Config {
            fields: Some(vec!["OS".to_string(), "Memory".to_string()]),
            ..Default::default()
        };

        // 1. Explicit --fields overrides --short, --long, --full, and config.fields.
        for flag in ["--short", "--long", "--full"] {
            let cli = Cli::try_parse_from(["retch", flag, "--fields", "CPU, Temp"]).unwrap();
            let merged = config_with_fields.merge_with_cli(&cli);
            assert_eq!(
                resolve_allowed_fields(&cli, &merged),
                vec!["cpu".to_string(), "temp".to_string()],
                "{flag} must not override explicit --fields"
            );
        }

        // 2. Empty/whitespace-only --fields falls through to the mode flag / config.
        let cli = Cli::try_parse_from(["retch", "--short", "--fields", " , "]).unwrap();
        let merged = config_with_fields.merge_with_cli(&cli);
        assert_eq!(
            resolve_allowed_fields(&cli, &merged),
            fields_for(Mode::Short)
        );

        // 3. Mode flags without --fields override config.fields.
        for (flag, mode) in [
            ("--short", Mode::Short),
            ("--long", Mode::Long),
            ("--full", Mode::Full),
        ] {
            let cli = Cli::try_parse_from(["retch", flag]).unwrap();
            assert_eq!(
                resolve_allowed_fields(&cli, &config_with_fields),
                fields_for(mode),
                "{flag} should override config.fields"
            );
        }

        // 4. Default mode uses config.fields when present, otherwise Mode::Standard.
        let cli = Cli::try_parse_from(["retch"]).unwrap();
        assert_eq!(
            resolve_allowed_fields(&cli, &config_with_fields),
            vec!["os".to_string(), "memory".to_string()]
        );
        assert_eq!(
            resolve_allowed_fields(&cli, &Config::default()),
            fields_for(Mode::Standard)
        );
    }

    #[test]
    fn test_canonical_key_normalizes_separators_and_aliases() {
        assert_eq!(canonical_key("CPU Freq"), Some("cpu-freq"));
        assert_eq!(canonical_key("cpu_freq"), Some("cpu-freq"));
        assert_eq!(canonical_key("Memory Usage"), Some("memory"));
        assert_eq!(canonical_key("DNS Server"), Some("dns"));
        assert_eq!(canonical_key("Wi-Fi Link"), Some("wifi"));
        assert_eq!(canonical_key("Init System"), Some("init"));
        assert_eq!(canonical_key("LM"), Some("login-manager"));
        assert_eq!(canonical_key("boot"), Some("bootmgr"));
        assert_eq!(canonical_key("virt"), Some("virtualization"));
        assert_eq!(canonical_key("Virtualization"), Some("virtualization"));
        assert_eq!(canonical_key("Security"), Some("security"));
        assert_eq!(canonical_key("Date Time"), Some("datetime"));
        assert_eq!(canonical_key("top"), Some("top"));
        assert_eq!(canonical_key("codec"), Some("codec"));
        assert_eq!(canonical_key("power"), Some("power-profile"));
        assert_eq!(canonical_key("Power Profile"), Some("power-profile"));
        assert_eq!(canonical_key("vram"), Some("gpu-usage"));
        assert_eq!(canonical_key("GPU Usage"), Some("gpu-usage"));
        assert_eq!(canonical_key("user"), Some("user"));
        assert_eq!(canonical_key("users"), Some("users"));
        assert_eq!(canonical_key("   "), None);
        assert_eq!(canonical_key("nonexistent"), None);
    }

    #[test]
    fn test_resolve_mode_precedence_and_aliases() {
        use crate::cli::Cli;
        use crate::config::Config;
        use clap::Parser;

        let cfg_long = Config {
            mode: Some(Mode::Long),
            ..Default::default()
        };
        let cli_plain = Cli::try_parse_from(["retch"]).unwrap();
        assert_eq!(resolve_mode(&cli_plain, &Config::default()), Mode::Standard);
        assert_eq!(resolve_mode(&cli_plain, &cfg_long), Mode::Long);

        // --mode default resolves to Mode::Standard and overrides config.mode.
        let cli_mode_default = Cli::try_parse_from(["retch", "--mode", "default"]).unwrap();
        assert_eq!(resolve_mode(&cli_mode_default, &cfg_long), Mode::Standard);

        // Shorthand flags override config.mode too.
        let cli_short = Cli::try_parse_from(["retch", "--short"]).unwrap();
        assert_eq!(resolve_mode(&cli_short, &cfg_long), Mode::Short);

        // --mode conflicts with --short/--long/--full.
        assert!(Cli::try_parse_from(["retch", "--mode", "short", "--long"]).is_err());
    }

    #[test]
    fn test_resolve_field_selection_excludes_and_custom_order() {
        use crate::cli::Cli;
        use crate::config::Config;
        use clap::Parser;

        // Mode run preserves custom_order = false and applies both CLI and config exclusions.
        let cfg = Config {
            mode: Some(Mode::Short),
            exclude_fields: Some(vec!["Net".to_string()]),
            ..Default::default()
        };
        let cli = Cli::try_parse_from(["retch", "--exclude-fields", "disk, CPU"]).unwrap();
        let sel = resolve_field_selection(&cli, &cfg);
        assert!(!sel.custom_order);
        assert!(!sel.fields.contains(&"net".to_string()));
        assert!(!sel.fields.contains(&"disk".to_string()));
        assert!(!sel.fields.contains(&"cpu".to_string()));
        assert!(sel.fields.contains(&"os".to_string()));

        // Explicit --fields enables custom_order, deduplicates while keeping order, and ignores config.exclude_fields.
        let cli = Cli::try_parse_from([
            "retch",
            "--fields",
            "Net, os, Memory Usage, os, cpu",
            "--exclude-fields",
            "cpu",
        ])
        .unwrap();
        let sel = resolve_field_selection(&cli, &cfg);
        assert!(sel.custom_order);
        assert_eq!(sel.fields, vec!["net", "os", "memory"]);

        // Empty config.fields falls through to config.mode (custom_order = false).
        let cfg_empty_fields = Config {
            mode: Some(Mode::Short),
            fields: Some(vec![]),
            ..Default::default()
        };
        let sel =
            resolve_field_selection(&Cli::try_parse_from(["retch"]).unwrap(), &cfg_empty_fields);
        assert!(!sel.custom_order);
        assert_eq!(sel.fields, fields_for(Mode::Short));
    }
}
