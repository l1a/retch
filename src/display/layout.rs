// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Terminal layout planning, line wrapping, SGR state carry, and side-by-side frame composition.

use crate::cli::LogoPosition;

/// Gap in terminal columns between a left-aligned logo and the info block.
pub(super) const LEFT_LOGO_GAP: usize = 3;

/// Result of [`plan_layout_with_position`]: whether the logo sits beside the text, the width
/// the info lines beside the logo wrap to, the column the logo itself starts at, and (for
/// [`LogoPosition::Left`]) the column where info lines begin.
///
/// `text_column_width` and `logo_column` are deliberately **separate**. The first bounds how
/// wide a beside-logo info line may grow; the second is where the logo block starts. Folding
/// them into one value is what let the logo drift inward: the text column is clamped to 65
/// columns, so on a wide terminal the logo was drawn at column 65 with the rest of the
/// terminal left empty.
pub(super) struct LayoutPlan {
    pub(super) side_by_side: bool,
    pub(super) text_column_width: usize,
    pub(super) logo_column: usize,
    pub(super) info_column: usize,
}

/// Decide side-by-side vs. stacked layout, and column geometry, from the info widths, active
/// logo dimensions, terminal width, and requested [`LogoPosition`].
///
/// Only the info lines that actually sit **beside** the logo — the first `logo_height` rows —
/// constrain the layout. In `--long`/`--full` the widest lines (Wi-Fi, Network, Battery) fall
/// *below* the logo, where nothing overlaps them, so they must neither widen the text column
/// nor force a stacked layout. Basing the decision on every line (the previous behaviour) let
/// a single 150+ char Wi-Fi line push the logo above the text on any normal-width terminal.
///
/// This is logo-type-agnostic: `logo_height`/`logo_width` are supplied by the caller from the
/// active logo, so it works identically for ASCII art, Chafa (both rendered as text lines),
/// and the graphical image protocols (Kitty/iTerm2/Sixel, whose cell footprint comes from
/// [`logo::fit_logo_cells`] — the *same* call the emitters use to size the image, so the
/// reserved area and the drawn area cannot disagree).
///
/// In [`LogoPosition::Right`] side-by-side mode the logo is **flush against the right margin**
/// (`logo_column = term_width - logo_width`), not butted up against the end of the text
/// column. In [`LogoPosition::Left`] side-by-side mode the logo sits at column `0` and all
/// info rows align at `info_column = logo_width + LEFT_LOGO_GAP`. In [`LogoPosition::Top`]
/// the logo always stacks above the info block.
///
/// `info_widths` are the ANSI-stripped visible widths of the info lines, in render order.
pub(super) fn plan_layout_with_position(
    info_widths: &[usize],
    logo_height: usize,
    logo_width: usize,
    term_width: usize,
    show_logo: bool,
    position: LogoPosition,
) -> LayoutPlan {
    let beside_count = info_widths.len().min(logo_height);
    let max_beside_width = info_widths[..beside_count]
        .iter()
        .copied()
        .max()
        .unwrap_or(0);

    match position {
        LogoPosition::Top => LayoutPlan {
            side_by_side: false,
            text_column_width: std::cmp::max(max_beside_width + 4, 45),
            logo_column: 0,
            info_column: 0,
        },
        LogoPosition::Left => {
            let info_column = logo_width.saturating_add(LEFT_LOGO_GAP);
            let text_column_width = term_width.saturating_sub(info_column);
            let side_by_side = show_logo
                && logo_height > 0
                && logo_width > 0
                && term_width >= 95
                && term_width >= info_column + 45;
            LayoutPlan {
                side_by_side,
                text_column_width,
                logo_column: 0,
                info_column,
            }
        }
        LogoPosition::Right => {
            let text_column_width = if term_width >= 95 {
                (term_width.saturating_sub(logo_width + 4))
                    .min(std::cmp::max(max_beside_width + 4, 45))
                    .clamp(45, 65)
            } else {
                std::cmp::max(max_beside_width + 4, 45)
            };
            let side_by_side =
                show_logo && term_width >= 95 && term_width >= text_column_width + logo_width;
            // Flush right. The `max(text_column_width)` floor is belt-and-braces: the
            // `side_by_side` condition above already guarantees it, and unused when stacked.
            let logo_column = term_width.saturating_sub(logo_width).max(text_column_width);
            LayoutPlan {
                side_by_side,
                text_column_width,
                logo_column,
                info_column: 0,
            }
        }
    }
}

#[cfg(test)]
pub(super) fn plan_layout(
    info_widths: &[usize],
    logo_height: usize,
    logo_width: usize,
    term_width: usize,
    show_logo: bool,
) -> LayoutPlan {
    plan_layout_with_position(
        info_widths,
        logo_height,
        logo_width,
        term_width,
        show_logo,
        LogoPosition::Right,
    )
}

/// Strip ANSI escape sequences and return the string's width in **terminal columns**.
///
/// Not a character count. A CJK ideograph or a Hangul syllable occupies two columns, a
/// combining mark occupies none, and an emoji followed by the variation selector U+FE0F
/// (`☀️`) is two columns even though its base character alone would be one — none of which a
/// `chars().count()` can express.
///
/// This matters because every layout decision in this module is denominated in columns: the
/// padding that positions the logo, the wrap width for beside-logo lines, and the logo's own
/// measured width. Counting characters undercounted `Media: 宇多田ヒカル - 花束を君に` by 11
/// columns, so the line overran its column and pushed the logo out of alignment on that row.
/// `media`/`player` (v0.8.0) read arbitrary track metadata, so non-Latin text is an ordinary
/// input here, not an exotic one.
///
/// Escape handling is unchanged: `\x1b` opens a sequence that ends at the first ASCII letter,
/// which covers the CSI (`\x1b[…m`), charset (`\x1b(B`) and private (`\x1b[?25l`) forms that
/// `owo_colors` and `chafa` emit.
///
/// The visible characters are measured as one run rather than summed per character, because
/// width is not a per-character property: variation-selector and zero-width-joiner sequences
/// are only correct when the whole grapheme is measured together.
pub fn visible_len(s: &str) -> usize {
    use unicode_width::UnicodeWidthStr;

    let mut visible = String::with_capacity(s.len());
    let mut in_esc = false;
    for c in s.chars() {
        if c == '\x1b' {
            in_esc = true;
        } else if in_esc {
            if c.is_ascii_alphabetic() {
                in_esc = false;
            }
        } else {
            visible.push(c);
        }
    }
    visible.width()
}

/// Truncate a plain (escape-free) string to at most `max_width` terminal columns.
pub(super) fn truncate_visible(s: &str, max_width: usize) -> String {
    use unicode_width::UnicodeWidthChar;

    if max_width == 0 {
        return String::new();
    }
    let mut out = String::with_capacity(s.len().min(max_width.saturating_mul(4)));
    let mut used = 0usize;
    for ch in s.chars() {
        let w = ch.width().unwrap_or(0);
        if used + w > max_width {
            break;
        }
        out.push(ch);
        used += w;
    }
    out
}

/// Wrap a formatted info line (key: value) at logical boundaries to fit within `max_width`.
///
/// Continuation lines are indented to align with the start of the value portion.
/// Prefers splitting on logical delimiters (e.g. `, `, ` - `) over arbitrary space boundaries,
/// keeping atomic pairs (like `RX: ... TX: ...`) on the same line.
pub fn wrap_info_line(line: &str, max_width: usize) -> Vec<String> {
    let vis_len = visible_len(line);
    if vis_len <= max_width || max_width < 20 {
        return vec![line.to_string()];
    }

    let prefix_len = if let Some(idx) = line.find(':') {
        let prefix_sub = &line[..=idx];
        let extra_space = if line[idx + 1..].starts_with(' ') {
            1
        } else {
            0
        };
        visible_len(prefix_sub) + extra_space
    } else {
        4
    };

    let indent = " ".repeat(prefix_len.min(max_width / 2));

    // Try logical splitting by comma (", ") if present
    if line.contains(", ") {
        let parts: Vec<&str> = line.split(", ").collect();
        let mut lines = Vec::new();
        let mut current = String::new();

        for (i, part) in parts.iter().enumerate() {
            let item = if i == 0 {
                part.to_string()
            } else {
                format!(", {}", part)
            };
            let item_vis = visible_len(&item);

            if current.is_empty() || visible_len(&current) + item_vis <= max_width {
                current.push_str(&item);
            } else {
                // Keep the separator we split on. Dropping it changed the *data*, not just
                // its appearance: `American Megatrends International, LLC.` wrapped to
                // `…International` / `LLC.`, which reads as two values rather than one
                // company name. The comma stays on the preceding line, as in prose.
                lines.push(format!("{current},"));
                current = format!("{}{}", indent, part);
            }
        }
        if !current.is_empty() {
            lines.push(current);
        }
        if lines.iter().all(|l| visible_len(l) <= max_width + 10) {
            return carry_sgr_across_lines(lines);
        }
    }

    // Whitespace splitting fallback: group RX/TX headers with their values
    let raw_words: Vec<&str> = line.split_whitespace().collect();
    let mut words: Vec<String> = Vec::new();
    let mut idx = 0;
    while idx < raw_words.len() {
        if raw_words[idx] == "RX:"
            && idx + 3 < raw_words.len()
            && raw_words.iter().skip(idx).any(|&w| w == "TX:")
        {
            let rx_tx = format!(
                "{} {} {} {} {} {}",
                raw_words[idx],
                raw_words[idx + 1],
                raw_words[idx + 2],
                raw_words[idx + 3],
                raw_words.get(idx + 4).copied().unwrap_or(""),
                raw_words.get(idx + 5).copied().unwrap_or("")
            );
            words.push(rx_tx.trim().to_string());
            idx += if idx + 5 < raw_words.len() { 6 } else { 4 };
            continue;
        }
        words.push(raw_words[idx].to_string());
        idx += 1;
    }

    let mut lines = Vec::new();
    let mut current = String::new();

    for word in words {
        let word_vis = visible_len(&word);
        if current.is_empty() {
            current.push_str(&word);
        } else if visible_len(&current) + 1 + word_vis <= max_width {
            current.push(' ');
            current.push_str(&word);
        } else {
            lines.push(current);
            current = format!("{}{}", indent, word);
        }
    }
    if !current.is_empty() {
        lines.push(current);
    }

    if lines.is_empty() {
        vec![line.to_string()]
    } else {
        // No separator to retain here — this branch breaks on whitespace, and a space at a
        // line break needs no visible marker the way a comma does.
        carry_sgr_across_lines(lines)
    }
}

/// The foreground-colour SGR sequence still in effect at the end of `s`, given the sequence
/// `entry` that was in effect when it started.
///
/// Only foreground colour is tracked, because that is all `Theme`/`owo_colors` emit here.
/// A reset — `\x1b[0m` or `\x1b[39m` — clears it; any other `…m` sequence becomes the new
/// state. Non-`m` sequences (cursor moves, chafa's `\x1b[?25l`) are ignored.
pub(super) fn active_sgr_after(s: &str, entry: Option<String>) -> Option<String> {
    let mut active = entry;
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != 0x1b {
            i += 1;
            continue;
        }
        let start = i;
        i += 1;
        while i < bytes.len() && !bytes[i].is_ascii_alphabetic() {
            i += 1;
        }
        if i < bytes.len() {
            let seq = &s[start..=i];
            if seq.ends_with('m') {
                active = if seq == "\x1b[0m" || seq == "\x1b[39m" {
                    None
                } else {
                    Some(seq.to_string())
                };
            }
            i += 1;
        }
    }
    active
}

/// Re-open the active colour on every continuation line, and close it at each line end.
///
/// Info lines are colourised **before** they are wrapped, so a value split across lines has
/// its opening SGR on the first line and its closing `\x1b[39m` on the last: every line in
/// between renders in the terminal's default colour. Reported against a wrapped `BIOS:` value,
/// whose second line came out uncoloured while the first was cyan.
///
/// Fixing it at the wrap step rather than by colourising after wrapping is deliberate — the
/// wrap points are chosen from *visible* width, so wrapping has to see the escapes anyway.
///
/// Only zero-width escape sequences are added, so [`visible_len`] of every line is unchanged
/// and the widths the layout already computed still hold.
pub(super) fn carry_sgr_across_lines(lines: Vec<String>) -> Vec<String> {
    let mut active: Option<String> = None;
    let mut out = Vec::with_capacity(lines.len());
    for line in lines {
        let reopened = match &active {
            Some(sgr) => format!("{sgr}{line}"),
            None => line.clone(),
        };
        let end_state = active_sgr_after(&line, active.clone());
        active = end_state.clone();
        out.push(match end_state {
            // Close the colour at the line end so it cannot bleed into the logo column.
            Some(_) => format!("{reopened}\x1b[39m"),
            None => reopened,
        });
    }
    out
}

/// Split the Wi-Fi detail string into `(hardware, connection)` for two-line display.
///
/// The Linux `iw` path builds `"{adapter model} [{iface}] - {SSID} ({band/rate})"` — hardware
/// and connection joined by `" - "`. Splitting on the first `" - "` puts the adapter on one
/// line ("Wi-Fi") and the live connection on a second ("Wi-Fi Link"), so neither is the
/// 150+ char line that used to wrap and collide with the logo. The fallback detectors
/// (nmcli/iwgetid/macOS/Windows) return only the connection with no `" - "`, so those render
/// as a single line (`connection` is `None`).
pub(super) fn split_wifi_line(wifi: &str) -> (&str, Option<&str>) {
    match wifi.split_once(" - ") {
        Some((hardware, connection)) => (hardware, Some(connection)),
        None => (wifi, None),
    }
}

/// Compose one row of the side-by-side layout: the info line, padded out to `logo_column`,
/// followed by the logo line.
///
/// Padding goes to the **logo column** (the right margin), not merely to the end of the text
/// column. Rows with no logo content get none at all — otherwise every line below the logo
/// would carry ~90 trailing spaces.
///
/// Extracted from `display()`'s render loop deliberately. This arithmetic used to be inline
/// there, alongside a local `visible_len` closure that shadowed the module function for the
/// whole of `display()`; the shadow was a byte-for-byte copy of an older, character-counting
/// implementation, so the layout silently measured characters while the module function —
/// and its unit tests — measured columns. A free function cannot be shadowed by a local
/// binding in another function's body, so the two can no longer diverge, and this is now
/// directly testable without a pseudo-terminal.
pub(super) fn compose_side_by_side_row(
    info_line: &str,
    logo_line: &str,
    logo_column: usize,
) -> String {
    let vis_len = visible_len(info_line);
    if logo_line.is_empty() || vis_len >= logo_column {
        return format!("{info_line}{logo_line}");
    }
    format!(
        "{info_line}{}{logo_line}",
        " ".repeat(logo_column - vis_len)
    )
}

/// Compose one row of [`LogoPosition::Left`] side-by-side output: the logo line at column 0,
/// padded out to `info_column`, followed by the info line.
///
/// Below the logo (`logo_line.is_empty()`), this still pads by `info_column` so long-mode info
/// rows stay vertically aligned beneath the beside-logo block; trailing empty `info_line` rows
/// omit right padding.
pub(super) fn compose_left_side_by_side_row(
    logo_line: &str,
    info_line: &str,
    info_column: usize,
) -> String {
    if info_line.is_empty() {
        return logo_line.to_string();
    }
    let vis_len = visible_len(logo_line);
    let pad = info_column.saturating_sub(vis_len);
    format!("{logo_line}{}{info_line}", " ".repeat(pad))
}

/// Escape prelude for [`render_graphical_side_by_side`]: reserve `logo_rows` rows with
/// newlines, move back up to the image-top row, shift right to `logo_column`, and save the
/// cursor (`\x1b7`).
///
/// The reservation is the scroll-safety mechanism: printing the newlines *first* forces any
/// scrolling to happen before the cursor is saved, so nothing between the save and the
/// restore can scroll. Without it, drawing the image with the cursor near the bottom margin
/// scrolled the screen mid-draw, and `\x1b8` — which restores a *viewport-relative*
/// position — landed on the row below the image instead of beside its top (text rendered
/// under the logo; reproduced on Rio and kitty alike whenever the prompt sat near the
/// bottom of a used terminal).
///
/// `logo_rows == 0` emits no reservation and no cursor-up (`CSI 0 A` would still move one
/// row on real terminals).
pub(super) fn graphical_side_by_side_prelude(logo_column: usize, logo_rows: usize) -> String {
    let mut prelude = String::new();
    if logo_rows > 0 {
        prelude.push_str(&"\n".repeat(logo_rows));
        prelude.push_str(&format!("\x1b[{}A", logo_rows));
    }
    prelude.push_str(&format!("\x1b[{}C\x1b7", logo_column));
    prelude
}

/// Escape prelude for [`LogoPosition::Left`] graphical logos: reserve `logo_rows` rows up
/// front, return to the top row at column 0, and save the cursor (`\r\x1b7`).
pub(super) fn graphical_left_side_by_side_prelude(logo_rows: usize) -> String {
    let mut prelude = String::new();
    if logo_rows > 0 {
        prelude.push_str(&"\n".repeat(logo_rows));
        prelude.push_str(&format!("\x1b[{}A", logo_rows));
    }
    prelude.push_str("\r\x1b7");
    prelude
}

/// Format an info line for [`LogoPosition::Left`] graphical mode using cursor-forward (`CUF`)
/// rather than leading spaces so image pixels at columns `0..logo_width` are never erased.
pub(super) fn format_graphical_left_row(info_line: &str, info_column: usize) -> String {
    if info_line.is_empty() || info_column == 0 {
        return info_line.to_string();
    }
    format!("\x1b[{info_column}C{info_line}")
}

/// Shared scroll-safe driver for right- and left-aligned graphical side-by-side rendering.
pub(super) fn render_graphical_side_by_side_with<W: std::io::Write>(
    out: &mut W,
    prelude: String,
    info_lines: &[String],
    logo_rows: usize,
    info_column: Option<usize>,
    draw: impl FnOnce(&mut W),
) {
    let _ = write!(out, "{prelude}");
    draw(out); // emits the image escape (and may move the cursor / print a newline)
    let _ = write!(out, "\x1b8\r");
    for line in info_lines {
        match info_column {
            Some(col) => {
                let _ = writeln!(out, "{}", format_graphical_left_row(line, col));
            }
            None => {
                let _ = writeln!(out, "{line}");
            }
        }
    }
    // If the image is taller than the text block, advance past its bottom edge so a following
    // shell prompt doesn't overlap it.
    for _ in info_lines.len()..logo_rows {
        let _ = writeln!(out);
    }
}

/// Render an image-protocol logo (Kitty/iTerm2/Sixel) beside the info text on the right,
/// scroll-safely.
///
/// The logo's rows are **reserved first** (newlines, then cursor-up — see
/// [`graphical_side_by_side_prelude`]) so any scrolling happens up front; the image is then
/// drawn at the top of the logo column bracketed by save/restore (`\x1b7`/`\x1b8`), which is
/// only valid because no scroll can occur between the two. The info lines are then printed
/// top-to-bottom at column 0, so the terminal scrolls naturally and carries the cell-anchored
/// image with it.
///
/// This replaces two broken predecessors: "print all text, then `\x1b[{n}A` back up and draw"
/// (clamped at the viewport top for tall `--long`/`--full` output, drawing the image
/// mid-text) and the v0.6.8 unreserved save/draw/restore (correct on a fresh screen, but with
/// the prompt near the bottom the draw scrolled the screen and the restore landed *below* the
/// image). Residual risk: the draw can still scroll only if the image's real row count
/// exceeds `logo_rows` — the same cell-height estimate the layout already trusts.
pub(super) fn render_graphical_side_by_side<W: std::io::Write>(
    out: &mut W,
    position: LogoPosition,
    logo_column: usize,
    info_column: usize,
    info_lines: &[String],
    logo_rows: usize,
    draw: impl FnOnce(&mut W),
) {
    let (prelude, left_col) = if position == LogoPosition::Left {
        (
            graphical_left_side_by_side_prelude(logo_rows),
            Some(info_column),
        )
    } else {
        (graphical_side_by_side_prelude(logo_column, logo_rows), None)
    };
    render_graphical_side_by_side_with(out, prelude, info_lines, logo_rows, left_col, draw);
}

#[cfg(test)]
mod tests {
    use super::truncate_visible;

    #[test]
    fn test_truncate_visible_handles_zero_ascii_wide_and_fit() {
        assert_eq!(truncate_visible("hello", 0), "");
        assert_eq!(truncate_visible("hello", 10), "hello");
        assert_eq!(truncate_visible("hello", 5), "hello");
        assert_eq!(truncate_visible("hello world", 5), "hello");
        // Wide CJK chars (2 columns each): dropping the boundary char keeps width <= 3.
        assert_eq!(truncate_visible("a中b", 3), "a中");
        assert_eq!(truncate_visible("a中b", 2), "a");
        // 2-column emoji at the boundary is dropped instead of overflowing.
        assert_eq!(truncate_visible("ab🚀cd", 3), "ab");
        assert_eq!(truncate_visible("ab🚀cd", 4), "ab🚀");
    }
}
