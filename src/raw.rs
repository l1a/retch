// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bare unstyled output (`--raw` / `--format raw`) for scripts, pipes, and status bars.
//!
//! Emits each active field value on its own plain line without labels, separators, logos, or
//! terminal escape codes.

use crate::display::{emit_field_lines, for_each_selected_key, sanitize_terminal_text, strip_sgr};
use crate::fetch::SystemInfo;
use crate::fields::{FieldSelection, Mode};

/// Strips ANSI escapes/control characters and collapses multi-line values into one clean line.
fn sanitize_raw_line(value: &str) -> String {
    let single_line = value.replace("\r\n", " ").replace(['\r', '\n'], " ");
    let safe = sanitize_terminal_text(&single_line);
    strip_sgr(&safe).trim().to_string()
}

/// Format active [`SystemInfo`] fields as bare unstyled values, one value line per row.
///
/// Omits labels (`"OS: "`), `"colors"` swatches, ANSI sequences, and trailing newline (matching
/// [`crate::json::format_json`] and [`crate::markdown::format_markdown`]). Returns an empty string
/// when no selected field produces a value.
pub fn format_raw(info: &SystemInfo, selection: &FieldSelection, mode: Mode) -> String {
    let mut lines: Vec<String> = Vec::new();
    for_each_selected_key(selection, |key| {
        if key == "colors" {
            return;
        }
        emit_field_lines(key, info, mode, &mut |_label, value| {
            let line = sanitize_raw_line(value);
            if !line.is_empty() {
                lines.push(line);
            }
        });
    });
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json::tests::sample_system_info;

    #[test]
    fn raw_omits_labels_ansi_colors_and_preserves_custom_order() {
        let mut info = sample_system_info();
        info.hostname = Some("\x1b[32mworkstation\x1b[0m\x1b]52;c;YQ==\x07\nline2".to_string());
        info.gpu = vec!["GPU A (8 GiB)".to_string(), "GPU B (4 GiB)".to_string()];

        let sel = FieldSelection {
            fields: vec!["host".into(), "colors".into(), "gpu".into(), "os".into()],
            custom_order: true,
        };
        let out = format_raw(&info, &sel, Mode::Standard);

        assert!(!out.contains('\x1b'), "ANSI escape leaked into raw output");
        assert!(
            !out.ends_with('\n'),
            "format_raw must omit trailing newline"
        );
        assert_eq!(
            out,
            "workstation line2\nGPU A (8 GiB)\nGPU B (4 GiB)\nFedora Linux 45"
        );
    }

    #[test]
    fn raw_empty_when_no_emitted_values_and_honors_private_redaction() {
        let mut info = sample_system_info();
        info.npu.clear();
        let empty_sel = FieldSelection {
            fields: vec!["npu".into(), "colors".into()],
            custom_order: true,
        };
        assert_eq!(format_raw(&info, &empty_sel, Mode::Standard), "");

        crate::redact::redact_info(&mut info);
        let priv_sel = FieldSelection {
            fields: vec!["host".into(), "public-ip".into(), "net".into()],
            custom_order: true,
        };
        let out = format_raw(&info, &priv_sel, Mode::Standard);
        assert!(!out.contains("workstation"));
        assert!(!out.contains("198.51.100.1"));
        assert!(!out.contains("192.168.1.5"));
        assert!(out.contains("<redacted>"));
    }
}
