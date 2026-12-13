// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Color theming and styling.
//!
//! Defines color palettes and provides functionality for applying
//! colors to the output text.

use owo_colors::{OwoColorize, Rgb};

/// Parse a color name or hex string into an RGB value.
///
/// Supports named colors (e.g., "blue", "bright_red") and hex values
/// (e.g., "#ff6432" or "ff6432").
pub fn parse_color(input: &str) -> Option<Rgb> {
    let s = input.trim();

    // Hex color support
    if s.starts_with('#') || s.len() == 6 {
        let hex = s.strip_prefix('#').unwrap_or(s);
        if hex.len() == 6 {
            if let (Ok(r), Ok(g), Ok(b)) = (
                u8::from_str_radix(&hex[0..2], 16),
                u8::from_str_radix(&hex[2..4], 16),
                u8::from_str_radix(&hex[4..6], 16),
            ) {
                return Some(Rgb(r, g, b));
            }
        }
    }

    // Named colors
    match s.to_lowercase().as_str() {
        "black" => Some(Rgb(0, 0, 0)),
        "red" => Some(Rgb(255, 0, 0)),
        "green" => Some(Rgb(0, 255, 0)),
        "yellow" => Some(Rgb(255, 255, 0)),
        "blue" => Some(Rgb(0, 0, 255)),
        "magenta" => Some(Rgb(255, 0, 255)),
        "cyan" => Some(Rgb(0, 255, 255)),
        "white" => Some(Rgb(255, 255, 255)),
        "bright_black" | "grey" | "gray" => Some(Rgb(128, 128, 128)),
        "bright_red" => Some(Rgb(255, 128, 128)),
        "bright_green" => Some(Rgb(128, 255, 128)),
        "bright_yellow" => Some(Rgb(255, 255, 128)),
        "bright_blue" => Some(Rgb(128, 128, 255)),
        "bright_magenta" => Some(Rgb(255, 128, 255)),
        "bright_cyan" => Some(Rgb(128, 255, 255)),
        "bright_white" => Some(Rgb(255, 255, 255)),
        _ => None,
    }
}

/// Canonical list of built-in theme names displayed by `--list-themes`.
pub const BUILTIN_THEME_NAMES: &[&str] = &[
    "neutral",
    "dark",
    "light",
    "catppuccin-latte",
    "catppuccin-frappe",
    "catppuccin-macchiato",
    "catppuccin-mocha",
    "solarized-light",
    "solarized-dark",
    "nord",
    "dracula",
    "gruvbox-dark",
    "gruvbox-light",
    "tokyo-night",
    "rose-pine",
    "everforest",
];

/// A collection of colors used for terminal output.
///
/// Themes define how various parts of the system information fetch
/// (labels, values, titles, etc.) are colored in the terminal.
#[derive(Debug, Clone)]
pub struct Theme {
    /// The unique name of the theme.
    pub name: String,
    /// Color for field labels (e.g., "OS", "CPU").
    pub label_color: Rgb,
    /// Color for field values (e.g., "Fedora Linux", "Intel i7").
    pub value_color: Rgb,
    /// Color for accents and highlights.
    pub accent_color: Rgb,
    /// Color for the title/username line.
    pub title_color: Rgb,
    /// Color for separators like ":" or "---".
    pub separator_color: Rgb,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            name: "neutral".to_string(),
            label_color: Rgb(0, 255, 255),       // Cyan
            value_color: Rgb(255, 255, 255),     // White
            accent_color: Rgb(0, 255, 0),        // Green
            title_color: Rgb(255, 255, 0),       // Yellow
            separator_color: Rgb(128, 128, 128), // BrightBlack / Gray
        }
    }
}

impl Theme {
    /// Returns the built-in neutral theme.
    pub fn neutral() -> Self {
        Self::default()
    }

    /// Alias for `neutral()` for backward compatibility.
    pub fn new_default() -> Self {
        Self::neutral()
    }

    /// Returns the built-in dark theme.
    pub fn dark() -> Self {
        Self {
            name: "dark".to_string(),
            label_color: Rgb(128, 128, 255),     // Bright Blue
            value_color: Rgb(255, 255, 255),     // Bright White
            accent_color: Rgb(128, 255, 128),    // Bright Green
            title_color: Rgb(255, 255, 128),     // Bright Yellow
            separator_color: Rgb(128, 128, 128), // Bright Black / Gray
        }
    }

    /// Returns the built-in light theme.
    pub fn light() -> Self {
        Self {
            name: "light".to_string(),
            label_color: Rgb(0, 0, 255),     // Blue
            value_color: Rgb(0, 0, 0),       // Black
            accent_color: Rgb(0, 255, 0),    // Green
            title_color: Rgb(255, 255, 128), // Bright Yellow
            separator_color: Rgb(0, 0, 0),   // Black
        }
    }

    // === Popular Community Themes ===

    /// Returns the Catppuccin Latte (light) theme.
    pub fn catppuccin_latte() -> Self {
        Self {
            name: "catppuccin-latte".to_string(),
            label_color: Rgb(30, 102, 245),      // Blue      #1e66f5
            value_color: Rgb(76, 79, 105),       // Text      #4c4f69
            accent_color: Rgb(64, 160, 43),      // Green     #40a02b
            title_color: Rgb(223, 142, 29),      // Yellow    #df8e1d
            separator_color: Rgb(140, 143, 161), // Overlay0  #8c8fa1
        }
    }

    /// Returns the Catppuccin Frappe theme.
    pub fn catppuccin_frappe() -> Self {
        Self {
            name: "catppuccin-frappe".to_string(),
            label_color: Rgb(137, 180, 250),    // Blue      #89b4fa
            value_color: Rgb(198, 208, 245),    // Text      #c6d0f5
            accent_color: Rgb(166, 227, 161),   // Green     #a6e3a1
            title_color: Rgb(249, 226, 175),    // Yellow    #f9e2af
            separator_color: Rgb(98, 104, 128), // Overlay0  #626880
        }
    }

    /// Returns the Catppuccin Macchiato theme.
    pub fn catppuccin_macchiato() -> Self {
        Self {
            name: "catppuccin-macchiato".to_string(),
            label_color: Rgb(138, 173, 244),   // Blue      #8aadf4
            value_color: Rgb(202, 211, 245),   // Text      #cad3f5
            accent_color: Rgb(166, 218, 149),  // Green     #a6da95
            title_color: Rgb(238, 212, 159),   // Yellow    #eed6af
            separator_color: Rgb(91, 96, 120), // Overlay0  #5b6078
        }
    }

    /// Returns the Catppuccin Mocha theme.
    pub fn catppuccin_mocha() -> Self {
        Self {
            name: "catppuccin-mocha".to_string(),
            label_color: Rgb(137, 180, 250),     // Blue      #89b4fa
            value_color: Rgb(205, 214, 244),     // Text      #cdd6f4
            accent_color: Rgb(245, 194, 231),    // Pink      #f5c2e7
            title_color: Rgb(249, 226, 175),     // Yellow    #f9e2af
            separator_color: Rgb(108, 112, 134), // Overlay0  #6c7086
        }
    }

    /// Returns the Solarized Light theme.
    pub fn solarized_light() -> Self {
        Self {
            name: "solarized-light".to_string(),
            label_color: Rgb(38, 139, 210),      // blue      #268bd2
            value_color: Rgb(101, 123, 131),     // base00    #657b83
            accent_color: Rgb(181, 137, 0),      // yellow    #b58900
            title_color: Rgb(203, 75, 22),       // orange    #cb4b16
            separator_color: Rgb(147, 161, 161), // base1     #93a1a1
        }
    }

    /// Returns the Solarized Dark theme.
    pub fn solarized_dark() -> Self {
        Self {
            name: "solarized-dark".to_string(),
            label_color: Rgb(38, 139, 210),      // blue      #268bd2
            value_color: Rgb(131, 148, 150),     // base0     #839496
            accent_color: Rgb(181, 137, 0),      // yellow    #b58900
            title_color: Rgb(203, 75, 22),       // orange    #cb4b16
            separator_color: Rgb(147, 161, 161), // base1     #93a1a1
        }
    }

    /// Returns the Nord theme.
    pub fn nord() -> Self {
        Self {
            name: "nord".to_string(),
            label_color: Rgb(136, 192, 208),   // nord8
            value_color: Rgb(236, 239, 244),   // nord6
            accent_color: Rgb(163, 190, 140),  // nord14
            title_color: Rgb(235, 203, 139),   // nord13
            separator_color: Rgb(76, 86, 106), // nord3
        }
    }

    /// Returns the Dracula theme.
    pub fn dracula() -> Self {
        Self {
            name: "dracula".to_string(),
            label_color: Rgb(189, 147, 249),    // Purple
            value_color: Rgb(248, 248, 242),    // Foreground
            accent_color: Rgb(80, 250, 123),    // Green
            title_color: Rgb(255, 121, 198),    // Pink
            separator_color: Rgb(98, 114, 164), // Comment
        }
    }

    /// Returns the Gruvbox Dark theme.
    pub fn gruvbox_dark() -> Self {
        Self {
            name: "gruvbox-dark".to_string(),
            label_color: Rgb(250, 189, 47),      // bright yellow
            value_color: Rgb(235, 219, 178),     // fg1
            accent_color: Rgb(184, 187, 38),     // bright green
            title_color: Rgb(254, 128, 25),      // bright orange
            separator_color: Rgb(146, 131, 116), // gray
        }
    }

    /// Returns the Gruvbox Light theme.
    pub fn gruvbox_light() -> Self {
        Self {
            name: "gruvbox-light".to_string(),
            label_color: Rgb(181, 118, 20),      // faded yellow
            value_color: Rgb(60, 56, 54),        // fg1
            accent_color: Rgb(121, 116, 14),     // faded green
            title_color: Rgb(175, 58, 3),        // faded orange
            separator_color: Rgb(124, 111, 100), // bg4
        }
    }

    /// Returns the Tokyo Night theme.
    pub fn tokyo_night() -> Self {
        Self {
            name: "tokyo-night".to_string(),
            label_color: Rgb(122, 162, 247),   // blue
            value_color: Rgb(192, 202, 245),   // fg
            accent_color: Rgb(158, 206, 106),  // green
            title_color: Rgb(187, 154, 247),   // purple
            separator_color: Rgb(86, 95, 137), // comment
        }
    }

    /// Returns the Rosé Pine theme.
    pub fn rose_pine() -> Self {
        Self {
            name: "rose-pine".to_string(),
            label_color: Rgb(156, 207, 216),     // foam
            value_color: Rgb(224, 222, 244),     // text
            accent_color: Rgb(235, 188, 186),    // rose
            title_color: Rgb(246, 193, 119),     // gold
            separator_color: Rgb(110, 106, 134), // muted
        }
    }

    /// Returns the Everforest theme.
    pub fn everforest() -> Self {
        Self {
            name: "everforest".to_string(),
            label_color: Rgb(167, 192, 128),     // green
            value_color: Rgb(211, 198, 170),     // fg
            accent_color: Rgb(131, 192, 146),    // aqua
            title_color: Rgb(219, 188, 127),     // yellow
            separator_color: Rgb(133, 146, 137), // grey1
        }
    }

    /// Return `true` if `name` matches any built-in theme, `"auto"`, `"custom"`, or alias.
    pub fn is_known_theme_name(name: &str) -> bool {
        matches!(
            name.to_lowercase().replace('_', "-").as_str(),
            "dark"
                | "light"
                | "neutral"
                | "default"
                | "custom"
                | "auto"
                | "catppuccin-latte"
                | "latte"
                | "catppuccin-frappe"
                | "frappe"
                | "catppuccin-macchiato"
                | "macchiato"
                | "catppuccin-mocha"
                | "mocha"
                | "solarized-light"
                | "solarized-dark"
                | "nord"
                | "dracula"
                | "gruvbox-dark"
                | "gruvbox"
                | "gruvbox-light"
                | "tokyo-night"
                | "tokyonight"
                | "rose-pine"
                | "rosepine"
                | "everforest"
        )
    }

    /// Look up a built-in theme by its name.
    pub fn from_name(name: &str) -> Self {
        match name.to_lowercase().replace('_', "-").as_str() {
            "dark" => Self::dark(),
            "light" => Self::light(),
            "neutral" | "default" => Self::neutral(), // "default" kept for backward compat
            "custom" => Self::default(),
            "auto" => Self::detect_system_theme(),
            "catppuccin-latte" | "latte" => Self::catppuccin_latte(),
            "catppuccin-frappe" | "frappe" => Self::catppuccin_frappe(),
            "catppuccin-macchiato" | "macchiato" => Self::catppuccin_macchiato(),
            "catppuccin-mocha" | "mocha" => Self::catppuccin_mocha(),
            "solarized-light" => Self::solarized_light(),
            "solarized-dark" => Self::solarized_dark(),
            "nord" => Self::nord(),
            "dracula" => Self::dracula(),
            "gruvbox-dark" | "gruvbox" => Self::gruvbox_dark(),
            "gruvbox-light" => Self::gruvbox_light(),
            "tokyo-night" | "tokyonight" => Self::tokyo_night(),
            "rose-pine" | "rosepine" => Self::rose_pine(),
            "everforest" => Self::everforest(),
            _ => Self::default(),
        }
    }

    /// Detect system dark/light preference (currently supports GTK settings).
    ///
    /// Falls back to `Self::neutral()` when headless, `Self::dark()` when a display is present but no GTK preference is found.
    pub fn detect_system_theme() -> Self {
        // Skip GTK detection when running over SSH/mosh or without a display server.
        // Shell profiles often set $DISPLAY even in SSH sessions, so check SSH vars too.
        let is_ssh = std::env::var_os("SSH_CLIENT").is_some()
            || std::env::var_os("SSH_TTY").is_some()
            || std::env::var_os("SSH_CONNECTION").is_some();
        let has_display =
            std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some();
        if is_ssh || !has_display {
            return Self::neutral();
        }

        if let Some(config_dir) = dirs::config_dir() {
            // GTK / GNOME: gtk-3.0/settings.ini
            let gtk_settings = config_dir.join("gtk-3.0").join("settings.ini");
            if gtk_settings.exists() {
                if let Ok(contents) = std::fs::read_to_string(&gtk_settings) {
                    for line in contents.lines() {
                        if line.to_lowercase().contains("prefer-dark-theme") {
                            if line.to_lowercase().contains("true") {
                                return Self::dark();
                            } else {
                                return Self::light();
                            }
                        }
                    }
                }
            }

            // KDE / Plasma: kdeglobals [Colors:Window] BackgroundNormal luminance
            let kdeglobals = config_dir.join("kdeglobals");
            if kdeglobals.exists() {
                if let Ok(contents) = std::fs::read_to_string(&kdeglobals) {
                    let mut in_colors_window = false;
                    for line in contents.lines() {
                        let trimmed = line.trim();
                        if trimmed.starts_with('[') {
                            in_colors_window = trimmed == "[Colors:Window]";
                            continue;
                        }
                        if in_colors_window {
                            if let Some(val) = trimmed.strip_prefix("BackgroundNormal=") {
                                let rgb: Vec<u8> = val
                                    .split(',')
                                    .filter_map(|s| s.trim().parse().ok())
                                    .collect();
                                if rgb.len() == 3 {
                                    let luminance = rgb[0] as f32 * 0.299
                                        + rgb[1] as f32 * 0.587
                                        + rgb[2] as f32 * 0.114;
                                    return if luminance < 128.0 {
                                        Self::dark()
                                    } else {
                                        Self::light()
                                    };
                                }
                            }
                        }
                    }
                }
            }
        }
        // No preference detected
        Self::neutral()
    }

    /// Build a new theme by applying custom color overrides to an existing base theme.
    pub fn with_custom_overrides(base: Self, custom: &crate::config::CustomTheme) -> Self {
        let mut theme = base;

        if let Some(color) = &custom.label_color {
            if let Some(c) = parse_color(color) {
                theme.label_color = c;
            }
        }
        if let Some(color) = &custom.value_color {
            if let Some(c) = parse_color(color) {
                theme.value_color = c;
            }
        }
        if let Some(color) = &custom.accent_color {
            if let Some(c) = parse_color(color) {
                theme.accent_color = c;
            }
        }
        if let Some(color) = &custom.title_color {
            if let Some(c) = parse_color(color) {
                theme.title_color = c;
            }
        }
        if let Some(color) = &custom.separator_color {
            if let Some(c) = parse_color(color) {
                theme.separator_color = c;
            }
        }

        theme
    }

    /// Apply the theme's label color to the given text.
    pub fn color_label(&self, text: &str) -> String {
        text.color(self.label_color).to_string()
    }

    /// Apply the theme's value color to the given text.
    ///
    /// Uses `colorize_nested` rather than a plain `owo_colors` wrap so that a
    /// value string containing a *nested* colored span (e.g. the green `Up` /
    /// red `Down` inside a network line) keeps the value color for the text that
    /// follows the nested span, instead of dropping to the terminal default.
    pub fn color_value(&self, text: &str) -> String {
        colorize_nested(text, &rgb_prefix(self.value_color))
    }

    /// Apply the theme's accent color to the given text.
    pub fn color_accent(&self, text: &str) -> String {
        text.color(self.accent_color).to_string()
    }

    /// Apply the theme's separator color to the given text.
    pub fn color_separator(&self, text: &str) -> String {
        text.color(self.separator_color).to_string()
    }
}

/// ANSI escape that resets the foreground color to the terminal default.
///
/// This is the closer `owo_colors` emits for *every* foreground color
/// (`\x1b[32m…\x1b[39m` for green, `\x1b[38;2;…m…\x1b[39m` for truecolor, etc.),
/// which is why it is the hook [`colorize_nested`] re-asserts after.
const FG_RESET: &str = "\u{1b}[39m";

/// Build the SGR prefix that sets the foreground to the given truecolor RGB.
///
/// Matches the sequence `owo_colors` emits for `text.color(Rgb(r, g, b))`, so
/// swapping a plain `owo_colors` wrap for [`colorize_nested`] is byte-identical
/// when the wrapped text contains no nested color.
fn rgb_prefix(color: Rgb) -> String {
    let Rgb(r, g, b) = color;
    format!("\u{1b}[38;2;{r};{g};{b}m")
}

/// Wrap `text` in the foreground color given by `prefix`, re-asserting that
/// color after any nested foreground-reset already present in `text`.
///
/// `owo_colors` closes a colored span with `\x1b[39m` — reset the foreground to
/// the terminal *default*, not to the enclosing color. So when a colored value
/// contains a nested colored span (e.g. the green `Up` inside an otherwise
/// white — or, for the active interface, bright-blue — network line), that
/// inner reset drops everything after it back to the default color. Inserting a
/// fresh `prefix` after every interior [`FG_RESET`] keeps the enclosing color
/// intact across the nested span, so color nesting composes correctly at any
/// depth. With no interior reset this is exactly `prefix + text + FG_RESET`,
/// i.e. identical to a plain `owo_colors` wrap.
pub(crate) fn colorize_nested(text: &str, prefix: &str) -> String {
    let inner = text.replace(FG_RESET, &format!("{FG_RESET}{prefix}"));
    format!("{prefix}{inner}{FG_RESET}")
}

/// SGR prefix used to highlight the active network interface (bright blue).
///
/// Kept as the exact sequence `owo_colors`' `.bright_blue()` emits so the
/// display layer can compose it through [`colorize_nested`] without changing
/// the rendered color.
pub(crate) const ACTIVE_IFACE_PREFIX: &str = "\u{1b}[94m";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_neutral_theme() {
        let theme = Theme::neutral();
        assert_eq!(theme.name, "neutral");
        assert_eq!(theme.label_color, Rgb(0, 255, 255));
        assert_eq!(theme.value_color, Rgb(255, 255, 255));
        assert_eq!(theme.accent_color, Rgb(0, 255, 0));
        assert_eq!(theme.title_color, Rgb(255, 255, 0));
    }

    #[test]
    fn test_dark_theme() {
        let theme = Theme::dark();
        assert_eq!(theme.name, "dark");
        assert_eq!(theme.label_color, Rgb(128, 128, 255));
        assert_eq!(theme.title_color, Rgb(255, 255, 128));
    }

    #[test]
    fn test_light_theme() {
        let theme = Theme::light();
        assert_eq!(theme.name, "light");
        assert_eq!(theme.label_color, Rgb(0, 0, 255));
        assert_eq!(theme.title_color, Rgb(255, 255, 128));
    }

    #[test]
    fn test_new_default() {
        let theme = Theme::new_default();
        assert_eq!(theme.name, "neutral");
    }

    #[test]
    fn test_parse_color() {
        assert_eq!(parse_color("#ff0000"), Some(Rgb(255, 0, 0)));
        assert_eq!(parse_color("00ff00"), Some(Rgb(0, 255, 0)));
        assert_eq!(parse_color("blue"), Some(Rgb(0, 0, 255)));
        assert_eq!(parse_color("invalid"), None);
    }

    #[test]
    fn test_from_name() {
        assert_eq!(Theme::from_name("dark").name, "dark");
        assert_eq!(Theme::from_name("light").name, "light");
        assert_eq!(Theme::from_name("mocha").name, "catppuccin-mocha");
        assert_eq!(Theme::from_name("gruvbox").name, "gruvbox-dark");
        assert_eq!(Theme::from_name("gruvbox_light").name, "gruvbox-light");
        assert_eq!(Theme::from_name("tokyonight").name, "tokyo-night");
        assert_eq!(Theme::from_name("rosepine").name, "rose-pine");
        assert_eq!(Theme::from_name("unknown").name, "neutral");

        for &name in BUILTIN_THEME_NAMES {
            assert_eq!(
                Theme::from_name(name).name,
                name,
                "BUILTIN_THEME_NAMES entry {name:?} failed round-trip via Theme::from_name"
            );
        }
    }

    #[test]
    fn test_with_custom_overrides_all_fields() {
        let base = Theme::neutral();
        let custom = crate::config::CustomTheme {
            label_color: Some("#123456".to_string()),
            value_color: Some("blue".to_string()),
            accent_color: Some("#ff00ff".to_string()),
            title_color: Some("green".to_string()),
            separator_color: Some("#00ff00".to_string()),
        };
        let theme = Theme::with_custom_overrides(base, &custom);
        assert_eq!(theme.label_color, Rgb(18, 52, 86));
        assert_eq!(theme.value_color, Rgb(0, 0, 255));
        assert_eq!(theme.accent_color, Rgb(255, 0, 255));
        assert_eq!(theme.title_color, Rgb(0, 255, 0));
        assert_eq!(theme.separator_color, Rgb(0, 255, 0));
    }

    #[test]
    fn test_with_custom_overrides_invalid() {
        let base = Theme::neutral();
        let custom = crate::config::CustomTheme {
            label_color: Some("invalid_color".to_string()),
            value_color: Some("#123".to_string()), // invalid hex length
            accent_color: Some("".to_string()),
            title_color: None,
            separator_color: Some("#ffg000".to_string()), // invalid hex char
        };
        let theme = Theme::with_custom_overrides(base.clone(), &custom);
        // Should fallback to base theme colors
        assert_eq!(theme.label_color, base.label_color);
        assert_eq!(theme.value_color, base.value_color);
        assert_eq!(theme.accent_color, base.accent_color);
        assert_eq!(theme.title_color, base.title_color);
        assert_eq!(theme.separator_color, base.separator_color);
    }

    #[test]
    fn test_parse_color_hex_variants() {
        // Upper case hex
        assert_eq!(parse_color("#FF6432"), Some(Rgb(255, 100, 50)));
        // Lower case hex
        assert_eq!(parse_color("#ff6432"), Some(Rgb(255, 100, 50)));
        // Mixed case hex
        assert_eq!(parse_color("#Ff6432"), Some(Rgb(255, 100, 50)));
        // Hex without # prefix
        assert_eq!(parse_color("FF6432"), Some(Rgb(255, 100, 50)));
        // Space padded hex
        assert_eq!(parse_color("  #FF6432  "), Some(Rgb(255, 100, 50)));
        // Invalid hex lengths
        assert_eq!(parse_color("#fff"), None);
        assert_eq!(parse_color("fff"), None);
        assert_eq!(parse_color("#fffffff"), None);
        // Invalid hex chars
        assert_eq!(parse_color("#ff643g"), None);
    }

    #[test]
    fn test_rgb_prefix_matches_owo() {
        // Must be byte-identical to what owo_colors emits for the same color,
        // so colorize_nested is a drop-in for a plain `.color(Rgb)` wrap.
        assert_eq!(rgb_prefix(Rgb(255, 255, 255)), "\u{1b}[38;2;255;255;255m");
        assert_eq!(
            rgb_prefix(Rgb(255, 255, 255)),
            "x".color(Rgb(255, 255, 255))
                .to_string()
                .replace("x\u{1b}[39m", "")
        );
    }

    #[test]
    fn test_colorize_nested_plain_text_is_plain_wrap() {
        // With no interior reset, colorize_nested == prefix + text + reset,
        // i.e. identical to a plain owo_colors wrap — other fields are unchanged.
        let prefix = rgb_prefix(Rgb(255, 255, 255));
        assert_eq!(
            colorize_nested("hello", &prefix),
            format!("{prefix}hello\u{1b}[39m"),
        );
    }

    #[test]
    fn test_colorize_nested_reasserts_after_interior_reset() {
        // A nested green span ("Up") ends with FG_RESET; the enclosing color
        // must be re-asserted right after it so the trailing text keeps it.
        let prefix = "\u{1b}[94m"; // bright blue
        let nested = format!("[{}]tail", "Up".color(Rgb(0, 255, 0)));
        let out = colorize_nested(&nested, prefix);
        // Every interior reset is immediately followed by a re-assert of prefix.
        assert!(out.contains(&format!("\u{1b}[39m{prefix}")));
        // The trailing "]tail" is not left dangling in the default color: the
        // last thing before it (after "Up") is a prefix re-assert.
        assert!(out.contains(&format!("\u{1b}[39m{prefix}]tail")));
        // Opens and closes with the enclosing color.
        assert!(out.starts_with(prefix));
        assert!(out.ends_with("\u{1b}[39m"));
    }

    #[test]
    fn test_colorize_nested_no_default_colored_tail() {
        // Regression for the network "[Up]" bracket-color bug: after wrapping,
        // there must be no point where a foreground reset is followed by
        // visible text without the enclosing color being re-asserted first
        // (other than the single final reset that closes the whole span).
        let prefix = rgb_prefix(Rgb(255, 255, 255));
        let net = format!(
            "eth0 (10.0.0.1) [{}] RX: 1 GB TX: 2 GB",
            "Up".color(Rgb(0, 255, 0))
        );
        let out = colorize_nested(&net, &prefix);
        // Strip the intended re-assert sequences; the only remaining bare reset
        // should be the final closer, which must sit at the very end.
        let stripped = out.replace(&format!("\u{1b}[39m{prefix}"), "");
        assert!(
            stripped.ends_with("\u{1b}[39m"),
            "unexpected mid-string bare reset in {out:?}"
        );
        assert_eq!(
            stripped.matches("\u{1b}[39m").count(),
            1,
            "exactly one bare reset (the final closer) should remain: {out:?}"
        );
    }

    #[test]
    fn test_active_iface_prefix_matches_owo() {
        // ACTIVE_IFACE_PREFIX is a hand-written copy of what `.bright_blue()`
        // emits, so the display layer can compose it through colorize_nested
        // without pulling owo_colors into that call site. Its doc comment has
        // claimed that equality since v0.5.1 with nothing able to falsify it;
        // this is the assertion behind the claim. Added when owo-colors moved
        // 4.3.0 -> 4.4.0 (v0.9.13): a bump of the crate that *produces* these
        // bytes is exactly what can break a hardcoded copy of them silently.
        assert_eq!(
            ACTIVE_IFACE_PREFIX,
            "x".bright_blue()
                .to_string()
                .replace(&format!("x{FG_RESET}"), "")
        );
    }

    #[test]
    fn test_fg_reset_is_owo_closer_for_every_color_form() {
        // colorize_nested finds nested spans by scanning for FG_RESET, so if
        // owo_colors ever closed a span with anything else, the network line's
        // green "Up" would stop being re-wrapped and the enclosing color would
        // drop to the terminal default after it. The nested spans in practice
        // come from `.green()`/`.red()` in retch-sysinfo's network.rs, i.e. the
        // basic-ANSI forms, not just the truecolor one rgb_prefix covers.
        for colored in [
            "Up".green().to_string(),
            "Down".red().to_string(),
            "x".bright_blue().to_string(),
            "x".color(Rgb(137, 180, 250)).to_string(),
        ] {
            assert!(
                colored.ends_with(FG_RESET),
                "owo_colors no longer closes with FG_RESET: {colored:?}"
            );
        }
    }

    #[test]
    fn test_is_known_theme_name_matches_all_builtins_and_aliases() {
        for &name in BUILTIN_THEME_NAMES {
            assert!(Theme::is_known_theme_name(name), "missing {name}");
        }
        for alias in [
            "auto",
            "custom",
            "default",
            "latte",
            "frappe",
            "macchiato",
            "mocha",
            "gruvbox",
            "tokyonight",
            "rosepine",
            "Tokyo_Night",
        ] {
            assert!(Theme::is_known_theme_name(alias), "missing alias {alias}");
        }
        assert!(!Theme::is_known_theme_name("catppuccin-moca"));
        assert!(!Theme::is_known_theme_name("dark "));
    }
}
