// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! GitHub-Flavored Markdown table output (`--markdown` / `--format markdown`).
//!
//! Intended for bug reports, issue templates, and Markdown notes. Field values have ANSI escapes
//! and control characters stripped and pipe characters (`|`) escaped so values cannot break
//! table formatting.

use std::fmt::Write;

use crate::display::{emit_field_lines, for_each_selected_key, sanitize_terminal_text, strip_sgr};
use crate::fetch::SystemInfo;
use crate::fields::{field_section, FieldSelection, Mode};

/// Strips ANSI/control characters and escapes Markdown table delimiters in a cell string.
fn escape_markdown_cell(value: &str) -> String {
    let single_line = value.replace("\r\n", " ").replace(['\r', '\n'], " ");
    let safe = sanitize_terminal_text(&single_line);
    // Escape backslashes before pipes so literal UNC/Windows backslashes stay intact and `\|`
    // cannot unescape a pipe boundary.
    strip_sgr(&safe).replace('\\', "\\\\").replace('|', "\\|")
}

fn write_table_header(out: &mut String) {
    out.push_str("| Field | Value |\n| --- | --- |");
}

/// Format active [`SystemInfo`] fields as a GitHub-Flavored Markdown table.
///
/// Omits a trailing newline (matching [`crate::json::format_json`]) and skips terminal color
/// swatches (`"colors"`). When `sections` is `true`, groups fields under `### <Section>` headings
/// and omits empty sections.
pub fn format_markdown(
    info: &SystemInfo,
    selection: &FieldSelection,
    mode: Mode,
    sections: bool,
) -> String {
    let mut out = String::new();

    if !sections {
        write_table_header(&mut out);
        for_each_selected_key(selection, |key| {
            if key == "colors" {
                return;
            }
            emit_field_lines(key, info, mode, &mut |label, value| {
                let _ = write!(
                    out,
                    "\n| {} | {} |",
                    escape_markdown_cell(label),
                    escape_markdown_cell(value)
                );
            });
        });
        return out;
    }

    let mut current_section: Option<&'static str> = None;
    for_each_selected_key(selection, |key| {
        if key == "colors" {
            return;
        }
        let section = field_section(key);
        let mut rows: Vec<(String, String)> = Vec::new();
        emit_field_lines(key, info, mode, &mut |label, value| {
            rows.push((escape_markdown_cell(label), escape_markdown_cell(value)));
        });
        if rows.is_empty() {
            return;
        }
        if current_section != Some(section) {
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            let _ = write!(out, "### {section}\n\n");
            write_table_header(&mut out);
            current_section = Some(section);
        }
        for (label, value) in rows {
            let _ = write!(out, "\n| {label} | {value} |");
        }
    });

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fields::{all_keys, SECTION_NAMES};
    use crate::json::tests::sample_system_info;

    #[test]
    fn markdown_covers_all_fields_escapes_pipes_strips_ansi_and_skips_colors() {
        let mut info = sample_system_info();
        info.hostname = Some("host|name\\share\\|x\x1b]52;c;YQ==\x07\nline2".to_string());

        let selection = FieldSelection {
            fields: all_keys().into_iter().map(str::to_string).collect(),
            custom_order: false,
        };
        let md = format_markdown(&info, &selection, Mode::Full, false);

        assert!(!md.contains('\x1b'), "ANSI escape leaked into Markdown");
        assert!(!md.ends_with('\n'), "Markdown must omit trailing newline");
        assert!(md.starts_with("| Field | Value |\n| --- | --- |\n"));
        assert!(md.contains("| Host | host\\|name\\\\share\\\\\\|x line2 |"));
        assert!(md.contains("| Codec | Decode: H.264, VP9, AV1 \\| Encode: H.264, VP9 |"));
        assert!(md.contains("| Net | wlan0 (192.168.1.5) [Up] |"));
        assert!(!md.contains("| Colors |"));
    }

    #[test]
    fn markdown_sections_emit_headings_and_omit_empty_sections() {
        let mut info = sample_system_info();
        info.battery = None;
        info.power_adapter = None;
        info.power_profile = None;

        let selection = FieldSelection {
            fields: all_keys().into_iter().map(str::to_string).collect(),
            custom_order: false,
        };
        let md = format_markdown(&info, &selection, Mode::Full, true);

        for &sec in SECTION_NAMES {
            if sec == "Power" {
                assert!(
                    !md.contains("### Power"),
                    "empty Power section should be omitted"
                );
            } else {
                assert!(md.contains(&format!("### {sec}\n\n| Field | Value |")));
            }
        }
    }

    #[test]
    fn markdown_honors_private_redaction() {
        let mut info = sample_system_info();
        crate::redact::redact_info(&mut info);

        let selection = FieldSelection {
            fields: vec![
                "host".into(),
                "user".into(),
                "public-ip".into(),
                "wifi".into(),
                "net".into(),
            ],
            custom_order: true,
        };
        let md = format_markdown(&info, &selection, Mode::Standard, false);
        assert!(!md.contains("workstation"));
        assert!(!md.contains("198.51.100.1"));
        assert!(!md.contains("HomeWiFi"));
        assert!(!md.contains("192.168.1.5"));
    }
}
