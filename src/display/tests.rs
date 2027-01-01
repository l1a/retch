use super::*;

// ── net line selection ────────────────────────────────────────────────────

fn net(name: &str, is_up: bool) -> NetworkInterface {
    // The status is COLOURISED, exactly as `detect_networks` builds it, so the literal
    // "[Up]" does not appear in the line. That is not incidental detail: the bug being
    // guarded is a `line.contains("[Up]")` test that could never match, and a fixture
    // with a plain "[Up]" would let that broken predicate pass and prove nothing.
    let status = if is_up {
        "\x1b[32mUp\x1b[39m"
    } else {
        "\x1b[31mDown\x1b[39m"
    };
    NetworkInterface::new(
        name,
        is_up,
        format!("{name} (10.0.0.1) [{status}] RX: 1.0 MB TX: 1.0 MB"),
    )
}

#[test]
fn test_active_interface_is_matched_by_exact_name_not_substring() {
    // The Windows case that shipped: an NDIS filter pseudo-interface whose name has
    // the real adapter's name as a prefix. Both were previously printed as active.
    let nets = vec![
        net("Wi-Fi-Native WiFi Filter Driver-0000", true),
        net("Wi-Fi", true),
    ];
    let (active, others) = partition_net_lines(&nets, Some("Wi-Fi"));
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].name, "Wi-Fi");
    assert_eq!(others.len(), 1);
    assert_eq!(others[0].name, "Wi-Fi-Native WiFi Filter Driver-0000");
}

#[test]
fn test_active_interface_does_not_match_a_vlan_or_veth_sibling() {
    // The same defect on Linux, where it is not hidden by any filtering: a VLAN and a
    // veth pair both carry the parent's name as a prefix.
    let nets = vec![
        net("eth0", true),
        net("eth0.100", true),
        net("veth0a1b2c3", true),
    ];
    let (active, others) = partition_net_lines(&nets, Some("eth0"));
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].name, "eth0");
    assert_eq!(others.len(), 2);
}

#[test]
fn test_no_active_interface_means_no_line_is_highlighted() {
    let nets = vec![net("eth0", true), net("wlan0", true)];
    let (active, others) = partition_net_lines(&nets, None);
    assert!(active.is_empty());
    assert_eq!(others.len(), 2);
}

#[test]
fn test_standard_mode_prefers_the_active_interface() {
    let nets = vec![net("docker0", true), net("wlan0", true)];
    let chosen = choose_net_line(&nets, Some("wlan0")).expect("a line");
    assert_eq!(chosen.name, "wlan0");
}

#[test]
fn test_standard_mode_falls_back_to_the_first_up_interface() {
    // This is the branch that could never fire: it tested the rendered line for the
    // literal "[Up]", which is never present because the status is colourised. With
    // no active interface, standard mode printed NO Net line at all.
    let nets = vec![net("eth0", false), net("wlan0", true), net("eth1", true)];
    let chosen = choose_net_line(&nets, None).expect("a line, not None");
    assert_eq!(chosen.name, "wlan0");

    // Same fallback when the active interface is known but absent from the list.
    let chosen = choose_net_line(&nets, Some("ppp0")).expect("a line, not None");
    assert_eq!(chosen.name, "wlan0");
}

#[test]
fn test_standard_mode_reports_nothing_when_every_interface_is_down() {
    // Under-reporting beats asserting something false: no up interface means no line,
    // rather than presenting a down one as the connection.
    let nets = vec![net("eth0", false), net("eth1", false)];
    assert!(choose_net_line(&nets, None).is_none());
}

// ── wants_ascii_logo ──────────────────────────────────────────────────────

#[test]
fn test_ascii_only_config_selects_the_ascii_logo() {
    // The regression: `ascii_only = true` in config.toml was never read here.
    assert!(wants_ascii_logo(false, false, Some(true)));
    assert!(wants_ascii_logo(true, false, None));
    assert!(
        wants_ascii_logo(true, false, Some(false)),
        "the flag wins over a config false"
    );
    assert!(
        !wants_ascii_logo(false, true, Some(true)),
        "--no-ascii-logo overrides ascii_only = true"
    );
    assert!(!wants_ascii_logo(false, false, Some(false)));
    assert!(!wants_ascii_logo(false, false, None));
}

// ── should_show_logo ──────────────────────────────────────────────────────

#[test]
fn test_show_logo_auto_requires_tty() {
    // Auto mode (no explicit flags): logo only on a TTY.
    assert!(should_show_logo(None, false, false, false, false, true));
    assert!(!should_show_logo(None, false, false, false, false, false));
}

#[test]
fn test_show_logo_ascii_forces_without_tty() {
    // --ascii-logo forces the logo even when stdout is not a TTY (pipe / CI).
    assert!(should_show_logo(None, false, false, true, false, false));
    assert!(should_show_logo(None, false, false, true, false, true));
}

#[test]
fn test_show_logo_explicit_path_forces_without_tty() {
    // Pipe-safe ASCII --logo-path forces logo display without a TTY unless --no-logo.
    assert!(should_show_logo(None, false, false, false, true, false));
    assert!(should_show_logo(
        Some(false),
        false,
        false,
        false,
        true,
        false
    ));
    assert!(!should_show_logo(None, true, false, false, true, true));
}

#[test]
fn test_show_logo_no_logo_always_wins() {
    // --no-logo suppresses even when --ascii-logo is set or on a TTY.
    assert!(!should_show_logo(None, true, false, true, false, true));
    assert!(!should_show_logo(None, true, false, false, false, true));
}

#[test]
fn test_show_logo_config_disable() {
    // config show_logo=false suppresses in auto mode...
    assert!(!should_show_logo(
        Some(false),
        false,
        false,
        false,
        false,
        true
    ));
    // ...--show-logo overrides config false on a TTY, still TTY-gated when piped...
    assert!(should_show_logo(
        Some(false),
        false,
        true,
        false,
        false,
        true
    ));
    assert!(!should_show_logo(
        Some(false),
        false,
        true,
        false,
        false,
        false
    ));
    // ...and an explicit --ascii-logo still forces it on even when piped.
    assert!(should_show_logo(
        Some(false),
        false,
        false,
        true,
        false,
        false
    ));
}

// ── visible_len ───────────────────────────────────────────────────────────

#[test]
fn test_visible_len_strips_every_escape_form_retch_emits() {
    // owo_colors' SGR, its default-reset, chafa's private-mode cursor hide, and the
    // charset designator. `\x1b[?25l` is the one that bit a measurement harness during
    // this work: it is 6 characters and an SGR-only stripper leaves all of them.
    assert_eq!(visible_len("plain"), 5);
    assert_eq!(visible_len("\x1b[38;2;1;2;3mabc\x1b[39m"), 3);
    assert_eq!(visible_len("\x1b[?25labc"), 3);
    assert_eq!(visible_len("\x1b(Babc"), 3);
    assert_eq!(visible_len("\x1b[0m \x1b[38;2;0;0;0m\u{2582}"), 2);
}

#[test]
fn test_visible_len_counts_columns_not_characters() {
    // Regression: this returned a char count, so every wide glyph was undercounted by
    // one column. `media`/`player` (v0.8.0) surface arbitrary track metadata, so CJK and
    // Hangul are ordinary inputs.
    assert_eq!(visible_len("宇多田ヒカル"), 12); // 6 ideographs, 2 columns each
    assert_eq!(visible_len("아이유"), 6); // 3 Hangul syllables
    assert_eq!(visible_len("Media: 宇多田ヒカル - 花束を君に"), 32);
    assert_eq!(visible_len("Media: 아이유 - 밤편지"), 22);

    // Combining marks add no width: "cafe" + U+0301 renders as four columns.
    assert_eq!(visible_len("cafe\u{301}"), 4);
    // Precomposed form measures the same, so the two spellings cannot disagree.
    assert_eq!(visible_len("café"), 4);

    // A colour-wrapped wide value must measure the same as the bare one — the layout
    // sees the wrapped form.
    assert_eq!(
        visible_len("\x1b[38;2;1;2;3m宇多田\x1b[39m"),
        visible_len("宇多田")
    );
}

#[test]
fn test_visible_len_ascii_art_and_chafa_symbols_are_one_column_each() {
    // Every shipped logo is ASCII or narrow block-drawing, which is why the char-count
    // bug never showed on a logo. Pin that across all registered distros so a future
    // wide-glyph asset fails here rather than silently overflowing the right margin.
    for &(id, _) in logo::KNOWN_LOGOS {
        for line in logo::get_distro_logo_lines(Some(id)) {
            let stripped: String = strip_for_test(&line);
            assert_eq!(
                visible_len(&line),
                stripped.chars().count(),
                "{id} ASCII logo line is not one column per character: {stripped:?}"
            );
        }
    }
    for line in logo::get_distro_logo_lines(None) {
        let stripped: String = strip_for_test(&line);
        assert_eq!(
            visible_len(&line),
            stripped.chars().count(),
            "default tux ASCII logo line is not one column per character: {stripped:?}"
        );
    }
    // Chafa's half-block/quadrant symbols are all narrow.
    for sym in [
        '\u{2580}', '\u{2584}', '\u{2588}', '\u{258c}', '\u{2596}', '\u{2582}',
    ] {
        assert_eq!(visible_len(&sym.to_string()), 1, "{sym:?} is not 1 column");
    }
}

/// Test-only escape stripper, deliberately independent of [`visible_len`] so the test
/// above compares two different implementations rather than one against itself.
fn strip_for_test(s: &str) -> String {
    let mut out = String::new();
    let mut in_esc = false;
    for c in s.chars() {
        if c == '\x1b' {
            in_esc = true;
        } else if in_esc {
            if c.is_ascii_alphabetic() {
                in_esc = false;
            }
        } else {
            out.push(c);
        }
    }
    out
}

// ── wrap_info_line: separator retention and colour carry ──────────────────

/// The shape `Theme::color_value` produces: `<SGR>value<reset>`.
const CYAN: &str = "\x1b[38;2;0;255;255m";
const RESET: &str = "\x1b[39m";

#[test]
fn test_wrap_keeps_the_comma_it_split_on() {
    // Regression: the comma was dropped at the break, so a wrapped
    // `American Megatrends International, LLC.` read as two separate values. That is a
    // change to the data, not to its presentation.
    let out = wrap_info_line(
        "BIOS: American Megatrends International, LLC. HN7306EAC.310 (8//20/07/0)",
        40,
    );
    assert!(out.len() > 1, "expected a wrap, got {out:?}");
    assert!(
        out[0].ends_with(','),
        "separator lost at the break: {:?}",
        out[0]
    );
    // And nothing is invented or dropped: rejoining recovers the original text.
    let rejoined: String = out
        .iter()
        .map(|l| l.trim_start().to_string())
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(
        rejoined,
        "BIOS: American Megatrends International, LLC. HN7306EAC.310 (8//20/07/0)"
    );
}

#[test]
fn test_wrap_reopens_the_colour_on_every_continuation_line() {
    // Reported symptom: a wrapped BIOS value rendered its second line in the terminal
    // default because the opening SGR stayed on line 1 and the closing reset landed on
    // the last line.
    let line = format!("BIOS: {CYAN}American Megatrends International, LLC. HN7306EAC.310{RESET}");
    let out = wrap_info_line(&line, 40);
    assert!(out.len() > 1, "expected a wrap, got {out:?}");
    for (i, l) in out.iter().enumerate().skip(1) {
        assert!(
            l.contains(CYAN),
            "continuation line {i} has no colour: {l:?}"
        );
    }
    // Every line that opens a colour also closes it, so none can bleed into the logo.
    for l in &out {
        if l.contains(CYAN) {
            assert!(l.ends_with(RESET), "colour left open on {l:?}");
        }
    }
}

#[test]
fn test_wrap_colour_carry_does_not_change_visible_width() {
    // The escapes added must be zero-width, or every layout number computed from these
    // lines would be wrong.
    let plain = "BIOS: American Megatrends International, LLC. HN7306EAC.310";
    let coloured =
        format!("BIOS: {CYAN}American Megatrends International, LLC. HN7306EAC.310{RESET}");
    let a = wrap_info_line(plain, 40);
    let b = wrap_info_line(&coloured, 40);
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b.iter()) {
        assert_eq!(visible_len(x), visible_len(y), "{x:?} vs {y:?}");
    }
}

#[test]
fn test_wrap_uncoloured_line_is_untouched_by_the_carry() {
    let out = wrap_info_line("Disk: aaaa, bbbb, cccc, dddd, eeee, ffff, gggg, hhhh", 24);
    assert!(out.len() > 1);
    assert!(
        out.iter().all(|l| !l.contains('\x1b')),
        "carry injected escapes into an uncoloured line: {out:?}"
    );
}

#[test]
fn test_active_sgr_after_tracks_open_and_reset() {
    assert_eq!(active_sgr_after("plain", None), None);
    assert_eq!(active_sgr_after(CYAN, None), Some(CYAN.to_string()));
    assert_eq!(active_sgr_after(&format!("{CYAN}x{RESET}"), None), None);
    assert_eq!(active_sgr_after("\x1b[0m", Some(CYAN.into())), None);
    // Carried in from the previous line and never reset here.
    assert_eq!(
        active_sgr_after("more text", Some(CYAN.into())),
        Some(CYAN.to_string())
    );
    // A non-`m` sequence (chafa's cursor hide) must not disturb the colour state.
    assert_eq!(
        active_sgr_after("\x1b[?25l", Some(CYAN.into())),
        Some(CYAN.to_string())
    );
}

#[test]
fn test_active_sgr_after_takes_the_last_colour_when_nested() {
    // The `Net` line embeds a green Up inside the value colour (v0.5.1). Whatever the
    // nesting, the state at end-of-line is simply the last sequence seen.
    let green = "\x1b[32m";
    let s = format!("{CYAN}[{green}Up{RESET}] RX: 1 MB");
    assert_eq!(active_sgr_after(&s, None), None); // last was the reset
    let s2 = format!("{CYAN}[{green}Up{RESET}]{CYAN} RX: 1 MB");
    assert_eq!(active_sgr_after(&s2, None), Some(CYAN.to_string()));
}

// ── compose_side_by_side_row ──────────────────────────────────────────────

#[test]
fn test_row_places_the_logo_at_the_logo_column() {
    let row = compose_side_by_side_row("OS: Fedora", "###", 20);
    assert_eq!(row, format!("OS: Fedora{}###", " ".repeat(10)));
    assert_eq!(visible_len(&row), 23);
}

#[test]
fn test_row_aligns_wide_characters_by_column_not_character_count() {
    // The regression that hid behind a shadowed `visible_len`: the layout measured
    // characters while the module function measured columns, so a CJK value pushed the
    // logo right by one column per wide glyph. Both rows below must put the logo at
    // exactly the same column.
    let latin = compose_side_by_side_row("Locale: en_US.UTF-8", "###", 40);
    let cjk = compose_side_by_side_row("Locale: ja_JP.宇多田ヒカル", "###", 40);
    assert_eq!(visible_len(&latin), 43);
    assert_eq!(
        visible_len(&cjk),
        43,
        "a wide-character info line must not shift the logo column"
    );
    // And the logo really is at column 40 in both, not merely the same total width.
    assert!(latin.ends_with("   ###") && cjk.ends_with("  ###"));
}

#[test]
fn test_row_without_a_logo_gets_no_trailing_padding() {
    // Lines below the logo would otherwise carry ~90 trailing spaces each.
    assert_eq!(compose_side_by_side_row("Net: eth0", "", 40), "Net: eth0");
}

#[test]
fn test_row_with_overlong_info_does_not_underflow() {
    // An info line wider than the logo column must not panic on the subtraction.
    let row = compose_side_by_side_row("x".repeat(50).as_str(), "###", 40);
    assert_eq!(row, format!("{}###", "x".repeat(50)));
}

#[test]
fn test_row_ignores_ansi_colour_when_measuring() {
    let plain = compose_side_by_side_row("abc", "###", 10);
    let coloured = compose_side_by_side_row("\x1b[31mabc\x1b[39m", "###", 10);
    assert_eq!(visible_len(&plain), visible_len(&coloured));
}

// ── plan_layout ───────────────────────────────────────────────────────────

// A ~20-row logo with the widest beside-logo line = 54 (e.g. the CPU line), then a very
// long Wi-Fi line (158) far below it — the real --full shape on this hardware.
fn realistic_full_widths() -> Vec<usize> {
    let mut w = vec![40; 20]; // rows 0..20 sit beside the logo
    w[13] = 54; // CPU line, still beside the logo
    w.extend([158, 91, 79, 60, 45, 62]); // Wi-Fi/Net/Battery/etc., all BELOW the logo
    w
}

#[test]
fn test_layout_long_line_below_logo_stays_side_by_side() {
    // The 158-wide Wi-Fi line is below the 20-row logo, so it must NOT force a stack.
    let p = plan_layout(&realistic_full_widths(), 20, 40, 120, true);
    assert!(p.side_by_side);
    // Text column is driven by the widest BESIDE-logo line (54), not the 158 below it.
    assert_eq!(p.text_column_width, 58); // 54 + 4
}

#[test]
fn test_layout_old_behavior_would_have_stacked() {
    // Sanity: the pre-fix rule (widest of ALL lines) would need 158+4+40 = 202 cols and
    // stack at 120. Confirm the *new* rule does not, on the same inputs.
    let widths = realistic_full_widths();
    let old_text_col = std::cmp::max(widths.iter().copied().max().unwrap() + 4, 45);
    assert!(120 < old_text_col + 40); // old rule: stacked
    assert!(plan_layout(&widths, 20, 40, 120, true).side_by_side); // new rule: side-by-side
}

#[test]
fn test_layout_long_line_within_logo_wraps_and_stays_side_by_side() {
    // A 158-wide line among the first `logo_height` rows no longer breaks side-by-side layout
    // because text_column_width is clamped and the line is wrapped.
    let mut w = vec![40; 20];
    w[5] = 158;
    let p = plan_layout(&w, 20, 40, 120, true);
    assert!(p.side_by_side);
    assert_eq!(p.text_column_width, 65);
}

#[test]
fn test_layout_narrow_terminal_stacks() {
    assert!(!plan_layout(&[40; 30], 20, 40, 94, true).side_by_side); // < 95 hard floor
    assert!(!plan_layout(&[40; 30], 20, 40, 80, true).side_by_side);
}

#[test]
fn test_layout_show_logo_false_stacks() {
    assert!(!plan_layout(&[40; 30], 20, 40, 200, false).side_by_side);
}

#[test]
fn test_layout_column_floor_and_graphical_width() {
    // Tiny lines → text column floored at 45; graphical logo width (40) still applies.
    let p = plan_layout(&[10; 25], 20, 40, 100, true);
    assert!(p.side_by_side);
    assert_eq!(p.text_column_width, 45); // max(10+4, 45)
}

#[test]
fn test_layout_widened_logo_box_still_fits_at_the_side_by_side_threshold() {
    // The logo cell box grew from 28 to `logo::LOGO_MAX_COLS` (45) so wide-aspect logos get
    // enough rows to stay legible. That must not cost the side-by-side layout at the 95-col
    // threshold: the text column floors at 45, and 45 + 45 = 90 <= 95.
    let p = plan_layout(&[10; 25], 10, logo::LOGO_MAX_COLS, 95, true);
    assert!(
        p.side_by_side,
        "a full-width logo must still sit beside the text at 95 columns"
    );
    assert!(p.text_column_width + logo::LOGO_MAX_COLS <= 95);

    // And a wide terminal is unaffected — the text column still reaches its 65 cap.
    let wide = plan_layout(&[120; 25], 10, logo::LOGO_MAX_COLS, 169, true);
    assert!(wide.side_by_side);
    assert_eq!(wide.text_column_width, 65);
}

#[test]
fn test_layout_logo_taller_than_text() {
    // Fewer info lines than logo rows: all lines are beside the logo (no panic on slice).
    let p = plan_layout(&[50, 30, 54], 20, 40, 120, true);
    assert!(p.side_by_side);
    assert_eq!(p.text_column_width, 58); // widest of the 3 (54) + 4
}

#[test]
fn test_layout_logo_is_flush_with_the_right_margin() {
    // The drift this fixes: on a wide terminal the logo used to be drawn at
    // `text_column_width` (capped at 65), stranding everything to its right. Measured on
    // Windows 11 at 138 columns with the 49-wide Windows ASCII logo: output stopped at
    // column 103, leaving 35 dead columns.
    let p = plan_layout(&realistic_full_widths(), 20, 49, 138, true);
    assert!(p.side_by_side);
    assert_eq!(p.text_column_width, 58); // unchanged: still driven by the beside lines
    assert_eq!(p.logo_column, 138 - 49); // logo now ends exactly at the right margin
    assert!(
        p.logo_column > p.text_column_width,
        "the pre-fix behaviour was logo_column == text_column_width"
    );
}

#[test]
fn test_layout_right_anchor_never_overlaps_the_text_column() {
    // At the 95-column threshold with a full-width logo the two columns meet exactly;
    // the logo must never be pulled left of where beside-logo text can reach.
    for term_width in 95..200 {
        let p = plan_layout(&[120; 25], 10, logo::LOGO_MAX_COLS, term_width, true);
        if p.side_by_side {
            assert!(
                p.logo_column >= p.text_column_width,
                "logo_column {} < text_column_width {} at {} cols",
                p.logo_column,
                p.text_column_width,
                term_width
            );
            assert_eq!(p.logo_column + logo::LOGO_MAX_COLS, term_width);
        }
    }
}

#[test]
fn test_layout_logo_column_does_not_underflow_on_an_oversized_logo() {
    // A logo wider than the terminal stacks, and the (unused) column must not underflow.
    let p = plan_layout(&[40; 10], 10, 200, 100, true);
    assert!(!p.side_by_side);
    assert_eq!(p.logo_column, p.text_column_width);
}

// ── graphical_side_by_side_prelude ────────────────────────────────────────

#[test]
fn test_prelude_reserves_rows_before_saving_cursor() {
    // Regression for the below-the-logo bug (Rio/kitty, prompt at the bottom row): the
    // scroll-forcing reservation (newlines) and the cursor-up must both come BEFORE the
    // cursor save, so nothing between save and restore can scroll.
    let p = graphical_side_by_side_prelude(52, 3);
    assert_eq!(p, "\n\n\n\x1b[3A\x1b[52C\x1b7");
}

#[test]
fn test_prelude_v068_shape_only_differs_by_reservation() {
    // With the reservation stripped, the prelude is exactly the v0.6.8 bytes — the fresh
    // top-of-screen rendering (where no scroll happens) is unchanged.
    let p = graphical_side_by_side_prelude(45, 20);
    assert_eq!(
        p.replace(&format!("{}\x1b[20A", "\n".repeat(20)), ""),
        "\x1b[45C\x1b7"
    );
}

#[test]
fn test_prelude_zero_rows_skips_reservation_and_cursor_up() {
    // CSI 0 A still moves one row on real terminals, so logo_rows == 0 must emit
    // neither the reservation nor the cursor-up.
    let p = graphical_side_by_side_prelude(45, 0);
    assert_eq!(p, "\x1b[45C\x1b7");
}

// ── split_wifi_line ───────────────────────────────────────────────────────

#[test]
fn test_split_wifi_hardware_and_connection() {
    // The real `iw`-path shape: "{adapter} [{iface}] - {ssid} ({details})".
    let s = "MEDIATEK Corp. MT7925 802.11be [Filogic 360] [wlp194s0] - myssid (5.0 GHz ch36 [↓866 ↑866])";
    let (hw, conn) = split_wifi_line(s);
    assert_eq!(
        hw,
        "MEDIATEK Corp. MT7925 802.11be [Filogic 360] [wlp194s0]"
    );
    assert_eq!(conn, Some("myssid (5.0 GHz ch36 [↓866 ↑866])"));
}

#[test]
fn test_split_wifi_splits_on_first_separator() {
    // Only the first " - " (the hardware|connection boundary) splits; a " - " inside the
    // SSID/details stays with the connection.
    let (hw, conn) = split_wifi_line("Card X [wlan0] - Guest - 5G (5 GHz)");
    assert_eq!(hw, "Card X [wlan0]");
    assert_eq!(conn, Some("Guest - 5G (5 GHz)"));
}

#[test]
fn test_split_wifi_connection_only_fallback() {
    // Fallback detectors (nmcli/iwgetid/macOS/Windows) have no "] - " → single line, even if
    // the SSID itself contains " - ".
    let (hw, conn) = split_wifi_line("myssid (300 Mbps)");
    assert_eq!(hw, "myssid (300 Mbps)");
    assert_eq!(conn, None);

    let (hw, conn) = split_wifi_line("Guest - 5G (5 GHz)");
    assert_eq!(hw, "Guest - 5G (5 GHz)");
    assert_eq!(conn, None);
}

#[test]
fn test_wifi_emit_field_lines_respects_mode() {
    let mut info = SystemInfo::default();
    let link = "TestWiFi (802.11ax, 5 GHz ch149 160MHz, -48 dBm / 100%)";
    let adapter = "Test Adapter [wlan0]";
    info.wifi = Some(format!("{adapter} - {link}"));

    let collect = |info: &SystemInfo, mode: Mode| -> Vec<(String, String)> {
        let mut out = Vec::new();
        emit_field_lines("wifi", info, mode, &mut |label, val| {
            out.push((label.to_string(), val.to_string()));
        });
        out
    };

    for mode in [Mode::Short, Mode::Standard] {
        assert_eq!(
            collect(&info, mode),
            vec![("Wi-Fi Link".to_string(), link.to_string())],
            "mode={mode:?} must omit Wi-Fi hardware line"
        );
    }
    for mode in [Mode::Long, Mode::Full] {
        assert_eq!(
            collect(&info, mode),
            vec![
                ("Wi-Fi".to_string(), adapter.to_string()),
                ("Wi-Fi Link".to_string(), link.to_string()),
            ],
            "mode={mode:?} must include Wi-Fi hardware line"
        );
    }

    let conn_only = "Guest - 5G (802.11ax (Wi-Fi 6), 5 GHz, -50 dBm / 100%)";
    info.wifi = Some(conn_only.to_string());
    assert_eq!(
        collect(&info, Mode::Standard),
        vec![("Wi-Fi Link".to_string(), conn_only.to_string())]
    );
    assert_eq!(
        collect(&info, Mode::Long),
        vec![("Wi-Fi".to_string(), conn_only.to_string())]
    );
}

#[test]
fn test_consolidate_temps_basic() {
    let raw = vec![
        "k10temp Tctl: 83°C".to_string(),
        "amdgpu edge: 65°C".to_string(),
        "nvme Composite: 62°C".to_string(),
        "ath11k_hwmon temp1: 58°C".to_string(),
        "acpitz temp1: 77°C".to_string(),
    ];
    let result = consolidate_temps(&raw);
    assert_eq!(
        result,
        vec![
            "CPU: 83°C",
            "GPU: 65°C",
            "NVMe: 62°C",
            "WiFi: 58°C",
            "System: 77°C"
        ]
    );
}

#[test]
fn test_consolidate_temps_highest_wins() {
    let raw = vec![
        "thinkpad CPU: 83°C".to_string(),
        "k10temp Tctl: 79°C".to_string(),
        "nvme Composite: 62°C".to_string(),
        "nvme Sensor 1: 59°C".to_string(),
        "nvme Sensor 2: 56°C".to_string(),
    ];
    let result = consolidate_temps(&raw);
    assert!(result.contains(&"CPU: 83°C".to_string()));
    assert!(result.contains(&"NVMe: 62°C".to_string()));
    assert!(!result
        .iter()
        .any(|s| s.contains("79") || s.contains("59") || s.contains("56")));
}

#[test]
fn test_consolidate_temps_fahrenheit() {
    let raw = vec![
        "k10temp Tctl: 140°F".to_string(),
        "k10temp Tccd1: 181°F".to_string(),
        "nvme Composite: 113°F".to_string(),
    ];
    let result = consolidate_temps(&raw);
    assert_eq!(result, vec!["CPU: 181°F", "NVMe: 113°F"]);
}

#[test]
fn test_consolidate_temps_order() {
    let raw = vec![
        "acpitz: 60°C".to_string(),
        "nvme: 55°C".to_string(),
        "amdgpu edge: 65°C".to_string(),
        "k10temp Tctl: 80°C".to_string(),
    ];
    let result = consolidate_temps(&raw);
    let cpu_pos = result.iter().position(|s| s.starts_with("CPU"));
    let gpu_pos = result.iter().position(|s| s.starts_with("GPU"));
    let nvme_pos = result.iter().position(|s| s.starts_with("NVMe"));
    let sys_pos = result.iter().position(|s| s.starts_with("System"));
    assert!(cpu_pos < gpu_pos);
    assert!(gpu_pos < nvme_pos);
    assert!(nvme_pos < sys_pos);
}

#[test]
fn test_consolidate_temps_empty() {
    assert!(consolidate_temps(&[]).is_empty());
}

#[test]
fn test_format_uptime() {
    assert_eq!(format_uptime("60s"), "1m");
    assert_eq!(format_uptime("3600s"), "1h");
    assert_eq!(format_uptime("3661s"), "1h 1m 1s");
    assert_eq!(format_uptime("86400s"), "1d");
    assert_eq!(format_uptime("90061s"), "1d 1h 1m 1s");
    assert_eq!(format_uptime("31536000s"), "1y");
    assert_eq!(format_uptime("31626061s"), "1y 1d 1h 1m 1s");
    assert_eq!(format_uptime("0s"), "0s");
}

#[test]
fn test_wrap_info_line_short_line_unchanged() {
    let line = "Audio: Windows Audio (USB Audio Device)";
    let wrapped = wrap_info_line(line, 50);
    assert_eq!(wrapped, vec![line.to_string()]);
}

#[test]
fn test_wrap_info_line_wraps_and_indents() {
    let line = "Audio: Windows Audio (USB Audio Device, AMD High Definition Audio Device, AMD SoundWire Device)";
    let wrapped = wrap_info_line(line, 45);
    assert!(wrapped.len() > 1);
    assert!(wrapped[0].starts_with("Audio: Windows Audio"));
    assert!(wrapped[1].starts_with("       "));
}

// ── colour on/off ─────────────────────────────────────────────────────────

#[test]
fn test_should_use_color_explicit_choice_beats_everything() {
    let set = Some(std::ffi::OsStr::new("1"));
    let dumb = Some(std::ffi::OsStr::new("dumb"));
    let xterm = Some(std::ffi::OsStr::new("xterm-256color"));
    for tty in [true, false] {
        for env in [None, set] {
            for term in [None, xterm, dumb] {
                assert!(should_use_color(Some(ColorChoice::Always), env, term, tty));
                assert!(!should_use_color(Some(ColorChoice::Never), env, term, tty));
            }
        }
    }
}

#[test]
fn test_should_use_color_auto_needs_tty_and_no_no_color() {
    let xterm = Some(std::ffi::OsStr::new("xterm-256color"));
    for choice in [None, Some(ColorChoice::Auto)] {
        assert!(should_use_color(choice, None, xterm, true));
        assert!(
            !should_use_color(choice, None, xterm, false),
            "piped output"
        );
        assert!(
            !should_use_color(choice, Some(std::ffi::OsStr::new("1")), xterm, true),
            "NO_COLOR set"
        );
        // no-color.org: "present and not an empty string". An empty value is not a
        // request, so colour stays on.
        assert!(
            should_use_color(choice, Some(std::ffi::OsStr::new("")), xterm, true),
            "NO_COLOR empty"
        );
    }
}

#[test]
fn test_should_use_color_dumb_term_disables_auto_color() {
    for dumb in ["dumb", "DUMB"] {
        let term = Some(std::ffi::OsStr::new(dumb));
        for choice in [None, Some(ColorChoice::Auto)] {
            assert!(
                !should_use_color(choice, None, term, true),
                "TERM={dumb} must disable colour in auto mode"
            );
        }
        assert!(
            should_use_color(Some(ColorChoice::Always), None, term, true),
            "always overrides TERM={dumb}"
        );
    }
}

#[test]
fn test_strip_sgr_removes_every_colour_form() {
    let theme = Theme::neutral();
    // A real print_line row: truecolor label, separator and value, with the library's
    // basic-ANSI green "Up" nested inside and the bright-blue active-interface wrap.
    let net = colorize_nested(
        &format!("eth0 [{}] RX: 1 GB", "\x1b[32mUp\x1b[39m"),
        ACTIVE_IFACE_PREFIX,
    );
    let row = format!(
        "{}{} {}",
        theme.color_label("Net"),
        theme.color_separator(":"),
        theme.color_value(&net)
    );
    assert_eq!(strip_sgr(&row), "Net: eth0 [Up] RX: 1 GB");
    // The ASCII logo's forms: 256-colour, and the bare `ESC[m` / `ESC[0m` resets.
    assert_eq!(strip_sgr("\x1b[38;5;252m/\\\x1b[0m\x1b[m"), "/\\");
}

#[test]
fn test_strip_sgr_keeps_everything_that_is_not_sgr() {
    // Not colour, so not ours to remove: a cursor move, chafa's cursor-hide (the `?`
    // makes it non-SGR), and a lone ESC at the end of the string.
    for s in ["\x1b[5Cx", "\x1b[?25lx", "x\x1b", "\x1b[", "plain 宇多田"] {
        assert_eq!(strip_sgr(s), s);
    }
}

#[test]
fn test_strip_sgr_preserves_visible_width() {
    // Stripping must not move anything: the layout is computed from visible widths.
    let theme = Theme::neutral();
    let row = format!(
        "{:>10}{} {}",
        theme.color_label("Media"),
        theme.color_separator(":"),
        theme.color_value("宇多田ヒカル - 花束を君に")
    );
    assert_eq!(visible_len(&strip_sgr(&row)), visible_len(&row));
}

#[test]
fn test_sanitize_terminal_text_strips_injection_keeps_sgr() {
    // Retain valid SGR sequences (like the network interface Up/Down status).
    let sgr = "eth0 [\x1b[32mUp\x1b[39m] RX: 1.0 GB";
    assert_eq!(sanitize_terminal_text(sgr), sgr);

    // Strip OSC 52 clipboard injection and OSC window title spoofing (BEL and ST terminated).
    assert_eq!(
        sanitize_terminal_text("EvilSSID\x1b]52;c;SGVsbG8=\x07-5G"),
        "EvilSSID-5G"
    );
    assert_eq!(
        sanitize_terminal_text("Track\x1b]0;pwned\x1b\\Name"),
        "TrackName"
    );

    // Strip non-SGR CSI sequences (screen clear, cursor movement, private modes).
    assert_eq!(
        sanitize_terminal_text(" Monitor\x1b[2J\x1b[?25l\x1b[5CPro "),
        " MonitorPro "
    );

    // Strip C0/C1 control characters (CR, BS, NUL, DEL, C1 CSI).
    assert_eq!(
        sanitize_terminal_text("Host\rSpoof\x08\x00\x7f\u{009b}name"),
        "HostSpoofname"
    );
}

// ── semantic value colorization ───────────────────────────────────────────

#[test]
fn test_colorize_usage_percentages_thresholds() {
    // CPU Usage: top-level percentage (lower is better: <50 green, 50..80 yellow, >=80 red)
    assert_eq!(
        colorize_field_value("CPU Usage", "5.1% (load: 2.17, 2.03, 1.88)"),
        "\x1b[32m5.1%\x1b[39m (load: 2.17, 2.03, 1.88)"
    );
    assert_eq!(
        colorize_field_value("CPU Usage", "49.9%"),
        "\x1b[32m49.9%\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("CPU Usage", "50.0%"),
        "\x1b[33m50.0%\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("CPU Usage", "79.9%"),
        "\x1b[33m79.9%\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("CPU Usage", "80.0%"),
        "\x1b[31m80.0%\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("CPU Usage", "100%"),
        "\x1b[31m100%\x1b[39m"
    );

    // Memory Usage, Swap, Disk: parenthesized percentage only
    assert_eq!(
        colorize_field_value("Memory Usage", "12.5 / 121.5 GB (10%)"),
        "12.5 / 121.5 GB (\x1b[32m10%\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value("Swap", "0.0 / 8.0 GB (0%)"),
        "0.0 / 8.0 GB (\x1b[32m0%\x1b[39m)"
    );
    assert_eq!(colorize_field_value("Swap", "No swap"), "No swap");
    assert_eq!(
        colorize_field_value("Disk", "/ (btrfs): 405.2 GB free / 951.3 GB (57%)"),
        "/ (btrfs): 405.2 GB free / 951.3 GB (\x1b[33m57%\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value("Disk", "/var (ext4): 10.0 GB free / 100.0 GB (90%)"),
        "/var (ext4): 10.0 GB free / 100.0 GB (\x1b[31m90%\x1b[39m)"
    );
    // Top-level % in a mountpoint path must NOT be colored for Disk
    assert_eq!(
        colorize_field_value("Disk", "/mnt/100% (ext4): 80.0 GB free / 100.0 GB (20%)"),
        "/mnt/100% (ext4): 80.0 GB free / 100.0 GB (\x1b[32m20%\x1b[39m)"
    );
}

#[test]
fn test_colorize_battery_states_and_percentages() {
    // Higher is better for charge and health: >=50 green, 20..50 yellow, <20 red.
    // Also verifies "20m until full" does NOT have "full" partially colored!
    assert_eq!(
        colorize_field_value(
            "Battery",
            "79% (20m until full, charging, 97% health) [ASUSTeK ASUS Battery]"
        ),
        "\x1b[32m79%\x1b[39m (20m until full, \x1b[32mcharging\x1b[39m, \x1b[32m97%\x1b[39m health) [ASUSTeK ASUS Battery]"
    );
    assert_eq!(
        colorize_field_value("Battery", "35% (1h 10m remaining, discharging, 88% health)"),
        "\x1b[33m35%\x1b[39m (1h 10m remaining, \x1b[33mdischarging\x1b[39m, \x1b[32m88%\x1b[39m health)"
    );
    assert_eq!(
        colorize_field_value("Battery", "15% (not charging, 45% health)"),
        "\x1b[31m15%\x1b[39m (\x1b[33mnot charging\x1b[39m, \x1b[33m45%\x1b[39m health)"
    );
    assert_eq!(
        colorize_field_value("Battery", "100% (full, 19% health)"),
        "\x1b[32m100%\x1b[39m (\x1b[32mfull\x1b[39m, \x1b[31m19%\x1b[39m health)"
    );
}

#[test]
fn test_colorize_wifi_and_bluetooth_and_levels() {
    // Wi-Fi Link signal quality: higher is better, only inside parentheses
    assert_eq!(
        colorize_field_value(
            "Wi-Fi Link",
            "GT (802.11be, 6.1 GHz ch37 [↑72.0 Mbps], 66%)"
        ),
        "GT (802.11be, 6.1 GHz ch37 [↑72.0 Mbps], \x1b[32m66%\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value("Wi-Fi Link", "100% Cafe (802.11ac, 5 GHz, 35%)"),
        "100% Cafe (802.11ac, 5 GHz, \x1b[33m35%\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value("Wi-Fi", "WeakNet (802.11n, 2.4 GHz, 12%)"),
        "WeakNet (802.11n, 2.4 GHz, \x1b[31m12%\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value(
            "Wi-Fi Link",
            "TestWiFi (802.11ax, 5 GHz ch149 160MHz, ↓2402 / ↑1729 Mbps, -48 dBm / 100%)"
        ),
        "TestWiFi (802.11ax, 5 GHz ch149 160MHz, ↓2402 / ↑1729 Mbps, -48 dBm / \x1b[32m100%\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value(
            "Wi-Fi Link",
            "TestWiFi (802.11ax, 5 GHz ch149 160MHz, -75 dBm / 40%)"
        ),
        "TestWiFi (802.11ax, 5 GHz ch149 160MHz, -75 dBm / \x1b[33m40%\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value(
            "Wi-Fi Link",
            "TestWiFi (802.11ax, 5 GHz ch149 160MHz, -92 dBm / 16%)"
        ),
        "TestWiFi (802.11ax, 5 GHz ch149 160MHz, -92 dBm / \x1b[31m16%\x1b[39m)"
    );

    // Bluetooth: leading On/Off + connected device battery %
    assert_eq!(
        colorize_field_value(
            "Bluetooth",
            "On [hci0] (MediaTek Wireless_Device) - 0 connected"
        ),
        "\x1b[32mOn\x1b[39m [hci0] (MediaTek Wireless_Device) - 0 connected"
    );
    assert_eq!(
        colorize_field_value("Bluetooth", "Off (Apple Bluetooth)"),
        "\x1b[31mOff\x1b[39m (Apple Bluetooth)"
    );
    assert_eq!(
        colorize_field_value(
            "Bluetooth",
            "On (Apple BCM_4388) - 1 connected (AirPods Pro (85%))"
        ),
        "\x1b[32mOn\x1b[39m (Apple BCM_4388) - 1 connected (AirPods Pro (\x1b[32m85%\x1b[39m))"
    );

    // Brightness & Audio: level percentages in green
    assert_eq!(
        colorize_field_value("Brightness", "100%"),
        "\x1b[32m100%\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("Brightness", "80% (LG HDR 4K) [External]"),
        "\x1b[32m80%\x1b[39m (LG HDR 4K) [External]"
    );
    assert_eq!(
        colorize_field_value("Audio", "CoreAudio (Realtek USB2.0 Audio (25%) *)"),
        "CoreAudio (Realtek USB2.0 Audio (\x1b[32m25%\x1b[39m) *)"
    );
}

#[test]
fn test_colorize_temperatures_and_weather() {
    // Hardware sensor temperatures: <60 green, 60..80 yellow, >=80 red
    assert_eq!(
        colorize_field_value("Temp", "CPU: 56°C"),
        "CPU: \x1b[32m56°C\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("Temp", "amdgpu edge: 60°C"),
        "amdgpu edge: \x1b[33m60°C\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("Temp", "k10temp Tctl: 83°C"),
        "k10temp Tctl: \x1b[31m83°C\x1b[39m"
    );
    // Fahrenheit sensor temperatures convert to Celsius thresholds (131°F=55°C, 149°F=65°C, 185°F=85°C)
    assert_eq!(
        colorize_field_value("Temp", "CPU: 131°F"),
        "CPU: \x1b[32m131°F\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("Temp", "amdgpu edge: 149°F"),
        "amdgpu edge: \x1b[33m149°F\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("Temp", "k10temp Tctl: 185°F"),
        "k10temp Tctl: \x1b[31m185°F\x1b[39m"
    );

    // Weather temperatures (°C and °F)
    assert_eq!(
        colorize_field_value("Weather", "Newbury Park, California: ☀️ 79°F"),
        "Newbury Park, California: ☀️ \x1b[32m79°F\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("Weather", "London: ☁️ 15°C"),
        "London: ☁️ \x1b[32m15°C\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("Weather", "Oslo: ❄️ -5°C"),
        "Oslo: ❄️ \x1b[33m-5°C\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("Weather", "Phoenix: ☀️ 104°F"),
        "Phoenix: ☀️ \x1b[31m104°F\x1b[39m"
    );
}

#[test]
fn test_colorize_power_adapter_player_and_zpool_states() {
    // Power Adapter
    assert_eq!(
        colorize_field_value("Power Adapter", "96W USB-C Power Adapter (connected)"),
        "96W USB-C Power Adapter (\x1b[32mconnected\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value("Power Adapter", "AC Adapter (not connected)"),
        "AC Adapter (\x1b[31mnot connected\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value("Power Adapter", "connected"),
        "\x1b[32mconnected\x1b[39m"
    );
    assert_eq!(
        colorize_field_value("Power Adapter", "AC Adapter (unknown)"),
        "AC Adapter (\x1b[33munknown\x1b[39m)"
    );

    // Player
    assert_eq!(
        colorize_field_value("Player", "Spotify (Playing)"),
        "Spotify (\x1b[32mPlaying\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value("Player", "Firefox (Paused)"),
        "Firefox (\x1b[33mPaused\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value("Player", "mpv (Buffering)"),
        "mpv (\x1b[33mBuffering\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value("Player", "VLC (Stopped)"),
        "VLC (\x1b[31mStopped\x1b[39m)"
    );

    // Zpool
    assert_eq!(
        colorize_field_value("Zpool", "tank: 1.2 / 4.0 TB (ONLINE)"),
        "tank: 1.2 / 4.0 TB (\x1b[32mONLINE\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value("Zpool", "tank: 1.2 / 4.0 TB (DEGRADED)"),
        "tank: 1.2 / 4.0 TB (\x1b[33mDEGRADED\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value("Zpool", "tank: 1.2 / 4.0 TB (FAULTED)"),
        "tank: 1.2 / 4.0 TB (\x1b[31mFAULTED\x1b[39m)"
    );

    // Security
    assert_eq!(
        colorize_field_value("Security", "Secure Boot (On), SELinux (Enforcing)"),
        "Secure Boot (\x1b[32mOn\x1b[39m), SELinux (\x1b[32mEnforcing\x1b[39m)"
    );
    assert_eq!(
        colorize_field_value("Security", "Secure Boot (Off), SELinux (Permissive)"),
        "Secure Boot (\x1b[31mOff\x1b[39m), SELinux (\x1b[33mPermissive\x1b[39m)"
    );

    // Top
    assert_eq!(
        colorize_field_value("Top", "firefox (100) - 42.0% CPU, 1.2 GiB"),
        "firefox (100) - \x1b[32m42.0%\x1b[39m CPU, 1.2 GiB"
    );
}

#[test]
fn test_colorize_field_value_composes_with_theme_and_strip_sgr() {
    let theme = Theme::neutral();
    let raw = "79% (20m until full, charging, 97% health) [ASUSTeK ASUS Battery]";
    let colored = colorize_field_value("Battery", raw);
    let themed = theme.color_value(&colored);

    // Stripping SGR restores the exact original string and preserves visible column width.
    assert_eq!(strip_sgr(&themed), raw);
    assert_eq!(visible_len(&themed), visible_len(raw));

    // Every nested `\x1b[39m` inside `colored` is followed by the outer theme value prefix
    // (`\x1b[38;2;255;255;255m`) so the brackets, parens, and surrounding words stay themed.
    assert!(themed.contains("\x1b[32m79%\x1b[39m\x1b[38;2;255;255;255m (20m until full, "));
    assert!(themed.contains("\x1b[32mcharging\x1b[39m\x1b[38;2;255;255;255m, "));
    assert!(themed.contains("\x1b[32m97%\x1b[39m\x1b[38;2;255;255;255m health)"));
}

#[test]
fn test_resolve_theme_cli_precedence_over_custom_theme() {
    use crate::config::CustomTheme;
    use owo_colors::Rgb;

    let custom_cfg = Config {
        theme: Some("custom".to_string()),
        custom_theme: Some(CustomTheme {
            label_color: Some("#123456".to_string()),
            value_color: Some("#abcdef".to_string()),
            ..Default::default()
        }),
        ..Default::default()
    };

    // Without CLI override, custom_theme applies over config theme.
    let resolved = resolve_theme(None, &custom_cfg);
    assert_eq!(resolved.label_color, Rgb(0x12, 0x34, 0x56));
    assert_eq!(resolved.value_color, Rgb(0xab, 0xcd, 0xef));

    // Partial custom_theme over a built-in config theme preserves both when CLI is omitted.
    let partial_cfg = Config {
        theme: Some("catppuccin-mocha".to_string()),
        custom_theme: Some(CustomTheme {
            label_color: Some("#123456".to_string()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let resolved_partial = resolve_theme(None, &partial_cfg);
    assert_eq!(resolved_partial.label_color, Rgb(0x12, 0x34, 0x56));
    assert_eq!(
        resolved_partial.value_color,
        Theme::catppuccin_mocha().value_color
    );

    // Passing --theme <builtin> ignores config.custom_theme so the requested theme wins.
    let solarized = resolve_theme(Some("solarized-dark"), &custom_cfg);
    let expected_solarized = Theme::solarized_dark();
    assert_eq!(solarized.label_color, expected_solarized.label_color);
    assert_eq!(solarized.value_color, expected_solarized.value_color);
    assert_eq!(
        solarized.separator_color,
        expected_solarized.separator_color
    );

    // Passing --theme custom / CUSTOM preserves config.custom_theme.
    for cli_val in ["custom", "CUSTOM"] {
        let resolved_custom = resolve_theme(Some(cli_val), &custom_cfg);
        assert_eq!(resolved_custom.label_color, Rgb(0x12, 0x34, 0x56));
        assert_eq!(resolved_custom.value_color, Rgb(0xab, 0xcd, 0xef));
    }
}

#[test]
fn test_canonical_display_order_matches_registry() {
    let mut seen = std::collections::HashSet::new();
    for &key in CANONICAL_DISPLAY_ORDER {
        assert!(
            seen.insert(key),
            "duplicate key in CANONICAL_DISPLAY_ORDER: {key}"
        );
    }
    let registry: std::collections::HashSet<&str> = fields::all_keys().into_iter().collect();
    assert_eq!(
        seen, registry,
        "CANONICAL_DISPLAY_ORDER drifted from src/fields.rs"
    );
    assert_eq!(CANONICAL_DISPLAY_ORDER[0], "host");
}

#[test]
fn test_colors_palette_rows_width_and_strip_sgr() {
    let mut rows = Vec::new();
    emit_colors_lines(&mut rows, &Theme::neutral());
    assert_eq!(rows.len(), 2);
    assert_eq!(visible_len(&rows[0]), 32);
    assert_eq!(visible_len(&rows[1]), 32);

    for code in 30..=37 {
        assert!(
            rows[0].contains(&format!("\x1b[{code}m███")),
            "missing SGR {code} swatch in row 0"
        );
    }
    for code in 90..=97 {
        assert!(
            rows[1].contains(&format!("\x1b[{code}m███")),
            "missing SGR {code} swatch in row 1"
        );
    }

    let blocks = "███".repeat(8);
    assert_eq!(strip_sgr(&rows[0]), format!("Colors: {blocks}"));
    assert_eq!(strip_sgr(&rows[1]), format!("{}{blocks}", " ".repeat(8)));
}

#[test]
fn test_progress_bar_extraction_and_rendering() {
    let mem = extract_bar_percentage("Memory Usage", "12.3 GiB / 32.0 GiB (38.4%)").unwrap();
    assert!(matches!(mem.0, PctKind::Usage));
    assert!((mem.1 - 38.4).abs() < 1e-6);

    let swap = extract_bar_percentage("Swap", "0 B / 8.0 GiB (0%)").unwrap();
    assert!((swap.1 - 0.0).abs() < 1e-6);

    let disk = extract_bar_percentage(
        "Disk",
        "/mnt/100%data (btrfs): 120.5 GiB / 950.0 GiB (12.7%)",
    )
    .unwrap();
    assert!((disk.1 - 12.7).abs() < 1e-6);

    let cpu = extract_bar_percentage("CPU Usage", "87.5% (16 cores)").unwrap();
    assert!(matches!(cpu.0, PctKind::Usage));
    assert!((cpu.1 - 87.5).abs() < 1e-6);

    let bat = extract_bar_percentage("Battery", "85% (discharging, 96% health)").unwrap();
    assert!(matches!(bat.0, PctKind::HealthOrSignal));
    assert!((bat.1 - 85.0).abs() < 1e-6);

    let gpu_u = extract_bar_percentage("GPU Usage", "42% (VRAM: 2.0 / 8.0 GiB, 25%)").unwrap();
    assert!(matches!(gpu_u.0, PctKind::Usage));
    assert!((gpu_u.1 - 42.0).abs() < 1e-6);

    let gpu_vram = extract_bar_percentage("GPU Usage", "VRAM: 2.0 / 16.0 GiB (13%)").unwrap();
    assert!(matches!(gpu_vram.0, PctKind::Usage));
    assert!((gpu_vram.1 - 13.0).abs() < 1e-6);

    assert!(extract_bar_percentage("OS", "Fedora Linux").is_none());

    for (pct, expected_stripped) in [
        (-5.0, "[░░░░░░░░░░]"),
        (0.0, "[░░░░░░░░░░]"),
        (50.0, "[█████░░░░░]"),
        (100.0, "[██████████]"),
        (120.0, "[██████████]"),
        (f64::NAN, "[░░░░░░░░░░]"),
    ] {
        let rendered = render_progress_bar(pct, PctKind::Usage);
        assert_eq!(strip_sgr(&rendered), expected_stripped);
        assert_eq!(visible_len(&rendered), 12);
    }

    assert!(render_progress_bar(20.0, PctKind::Usage).contains("\x1b[32m"));
    assert!(render_progress_bar(85.0, PctKind::Usage).contains("\x1b[31m"));
    assert!(render_progress_bar(85.0, PctKind::HealthOrSignal).contains("\x1b[32m"));
    assert!(render_progress_bar(15.0, PctKind::HealthOrSignal).contains("\x1b[31m"));

    let with_bar = append_progress_bar(
        "Memory Usage",
        "16.0 GiB / 32.0 GiB (50.0%)",
        "16.0 GiB / 32.0 GiB (50.0%)".to_string(),
    );
    assert!(strip_sgr(&with_bar).contains("[█████░░░░░]"));
    assert_eq!(
        append_progress_bar("OS", "Linux", "Linux".to_string()),
        "Linux"
    );
}

#[test]
fn test_plan_layout_with_position_variants() {
    let left = plan_layout_with_position(&[40; 10], 15, 24, 100, true, LogoPosition::Left);
    assert!(left.side_by_side);
    assert_eq!(left.logo_column, 0);
    assert_eq!(left.info_column, 27);
    assert_eq!(left.text_column_width, 73);

    let left_narrow = plan_layout_with_position(&[40; 10], 15, 24, 94, true, LogoPosition::Left);
    assert!(!left_narrow.side_by_side);

    let left_cramped = plan_layout_with_position(&[40; 10], 15, 50, 96, true, LogoPosition::Left);
    assert!(!left_cramped.side_by_side);

    let top = plan_layout_with_position(&[40; 10], 15, 24, 180, true, LogoPosition::Top);
    assert!(!top.side_by_side);
    assert_eq!(top.logo_column, 0);
    assert_eq!(top.info_column, 0);
}

#[test]
fn test_left_logo_composition_and_graphical_helpers() {
    assert_eq!(
        compose_left_side_by_side_row("\x1b[36m##\x1b[0m", "OS: Fedora", 10),
        "\x1b[36m##\x1b[0m        OS: Fedora"
    );
    assert_eq!(
        compose_left_side_by_side_row("", "Net: eth0", 10),
        "          Net: eth0"
    );
    assert_eq!(compose_left_side_by_side_row("##", "", 10), "##");

    assert_eq!(graphical_left_side_by_side_prelude(0), "\r\x1b7");
    assert_eq!(
        graphical_left_side_by_side_prelude(12),
        format!("{}\x1b[12A\r\x1b7", "\n".repeat(12))
    );

    assert_eq!(
        format_graphical_left_row("OS: Fedora", 31),
        "\x1b[31COS: Fedora"
    );
    assert_eq!(format_graphical_left_row("", 31), "");
    assert_eq!(format_graphical_left_row("OS: Fedora", 0), "OS: Fedora");
}

#[test]
fn test_canonical_display_order_sections_are_contiguous() {
    let mut seen_sections = std::collections::HashSet::new();
    let mut last_section: Option<&'static str> = None;

    for &key in CANONICAL_DISPLAY_ORDER {
        let section = fields::field_section(key);
        if last_section != Some(section) {
            assert!(
                seen_sections.insert(section),
                "section {section:?} appeared non-contiguously at key {key:?}"
            );
            last_section = Some(section);
        }
    }
}

#[test]
fn test_render_frame_sections_headers_and_empty_omission() {
    use clap::Parser;

    let mut info = crate::json::tests::sample_system_info();
    info.battery = None;
    info.power_adapter = None;
    info.power_profile = None;

    let cli = Cli::try_parse_from([
        "retch",
        "--no-logo",
        "--full",
        "--sections",
        "--color=never",
    ])
    .unwrap();
    let cfg = Config::default().merge_with_cli(&cli);
    let frame = render_frame(&info, &cli, &cfg).unwrap();
    let plain = String::from_utf8(frame.bytes).unwrap();
    assert!(!frame.is_graphical);
    assert!(!frame.is_kitty);
    assert!(!plain.contains('\x1b'));
    assert!(plain.contains("── System ──"));
    assert!(plain.contains("── Hardware ──"));
    assert!(plain.contains("── Network ──"));
    assert!(
        !plain.contains("── Power ──"),
        "empty Power section header should be omitted:\n{plain}"
    );

    let cli_color = Cli::try_parse_from([
        "retch",
        "--no-logo",
        "--short",
        "--sections",
        "--color=always",
    ])
    .unwrap();
    let cfg_color = Config::default().merge_with_cli(&cli_color);
    let colored_frame = render_frame(&info, &cli_color, &cfg_color).unwrap();
    let colored_raw = String::from_utf8(colored_frame.bytes).unwrap();
    assert!(colored_raw.contains('\x1b'));
    let stripped = strip_sgr(&colored_raw);
    assert!(stripped.contains("── System ──"));
    assert!(stripped.contains("── Memory ──"));
    assert!(!stripped.contains("── Environment ──"));
}

#[test]
fn test_render_frame_with_options_sparklines_footer_and_overrides() {
    use clap::Parser;

    let mut info = crate::json::tests::sample_system_info();
    info.memory = "8.0 GiB / 32.0 GiB (25.0%)".into();
    info.cpu_usage = Some("4%".into());
    info.npu_usage = vec!["10%".into()];
    info.disks = vec!["/home (btrfs): 180.0 GB free / 200.0 GB (10%)".into()];
    info.disk_io = vec!["nvme0n1 R: 1.0 MB/s W: 0 B/s".into()];
    info.net_io = vec!["wlan0 RX: 10.0 KB/s TX: 2.0 KB/s".into()];

    let mut history = crate::watch::WatchHistory::default();
    history.record_snapshot(&info);
    // Single snapshot must not render a 1-char sparkline yet.
    let cli_bars = Cli::try_parse_from([
        "retch",
        "--no-logo",
        "--bars",
        "--fields",
        "cpu-usage,gpu-usage,npu-usage,memory,disk,disk-io,net-io",
        "--color=always",
    ])
    .unwrap();
    let cfg_bars = Config::default().merge_with_cli(&cli_bars);
    let tick1 = render_frame_with_options(
        &info,
        &cli_bars,
        &cfg_bars,
        &RenderOptions {
            sparklines: Some(&history),
            ..Default::default()
        },
    )
    .unwrap();
    let tick1_plain = strip_sgr(&String::from_utf8(tick1.bytes).unwrap());
    for line in tick1_plain.lines() {
        assert!(
            !line
                .trim_end()
                .ends_with(|c: char| ('▁'..='█').contains(&c)),
            "single snapshot should not emit trailing sparkline: {line:?}"
        );
    }

    // Second snapshot enables sparklines on percentage and I/O lines.
    let mut info2 = info.clone();
    info2.cpu_usage = Some("84%".into());
    info2.gpu_usage = vec!["72% (VRAM: 4.0 / 8.0 GiB, 50%)".into()];
    info2.npu_usage = vec!["60%".into()];
    info2.memory = "16.0 GiB / 32.0 GiB (50.0%)".into();
    info2.disks = vec![
        "/ (btrfs): 40.0 GB free / 100.0 GB (60%)".into(),
        "/home (btrfs): 40.0 GB free / 200.0 GB (80%)".into(),
    ];
    info2.disk_io = vec!["nvme0n1 R: 4.0 MB/s W: 0 B/s".into()];
    info2.net_io = vec!["wlan0 RX: 40.0 KB/s TX: 0 B/s".into()];
    history.record_snapshot(&info2);

    let override_sel = fields::FieldSelection {
        fields: vec![
            "cpu-usage".into(),
            "gpu-usage".into(),
            "npu-usage".into(),
            "memory".into(),
            "disk".into(),
            "disk-io".into(),
            "net-io".into(),
        ],
        custom_order: true,
    };
    let footer = "watch 2s · telemetry · PAUSED · [p]resume [r]efresh [m]ode [q]uit";
    let frame_colored = render_frame_with_options(
        &info2,
        &cli_bars,
        &cfg_bars,
        &RenderOptions {
            mode_override: Some(Mode::Long),
            selection_override: Some(&override_sel),
            sparklines: Some(&history),
            footer: Some(footer),
            footer_paused: true,
            ..Default::default()
        },
    )
    .unwrap();
    let colored_str = String::from_utf8(frame_colored.bytes).unwrap();
    assert!(colored_str.contains('\x1b'));
    let stripped = strip_sgr(&colored_str);
    assert!(stripped.contains("84% [████████░░] ▁▇"), "got:\n{stripped}");
    assert!(
        stripped.contains("72% (VRAM: 4.0 / 8.0 GiB, 50%) [███████░░░] ▃▆"),
        "got:\n{stripped}"
    );
    assert!(stripped.contains("60% [██████░░░░] ▂▅"), "got:\n{stripped}");
    assert!(
        stripped.contains("16.0 GiB / 32.0 GiB (50.0%) [█████░░░░░] ▃▅"),
        "got:\n{stripped}"
    );
    assert!(
        stripped.contains("/ (btrfs): 40.0 GB free / 100.0 GB (60%) [██████░░░░]\n"),
        "single-sample mount should not gain another mount's sparkline:\n{stripped}"
    );
    assert!(
        stripped.contains("/home (btrfs): 40.0 GB free / 200.0 GB (80%) [████████░░] ▂▇"),
        "got:\n{stripped}"
    );
    assert!(
        stripped.contains("nvme0n1 R: 4.0 MB/s W: 0 B/s ▃█"),
        "got:\n{stripped}"
    );
    assert!(
        stripped.contains("wlan0 RX: 40.0 KB/s TX: 0 B/s ▃█"),
        "got:\n{stripped}"
    );
    assert!(stripped.contains(footer));

    // Plain `--color=never` strips all SGR codes cleanly and keeps sparklines/footer.
    let cli_plain = Cli::try_parse_from([
        "retch",
        "--no-logo",
        "--bars",
        "--fields",
        "cpu-usage,disk-io",
        "--color=never",
    ])
    .unwrap();
    let cfg_plain = Config::default().merge_with_cli(&cli_plain);
    let frame_plain = render_frame_with_options(
        &info2,
        &cli_plain,
        &cfg_plain,
        &RenderOptions {
            sparklines: Some(&history),
            footer: Some(footer),
            footer_paused: true,
            ..Default::default()
        },
    )
    .unwrap();
    let plain_str = String::from_utf8(frame_plain.bytes).unwrap();
    assert!(!plain_str.contains('\x1b'));
    assert!(plain_str.contains("▁▇"));
    assert!(plain_str.contains("▃█"));
    assert!(plain_str.contains(footer));

    // Without `--bars`, sparklines are omitted even when `history` is populated.
    let cli_no_bars =
        Cli::try_parse_from(["retch", "--no-logo", "--fields", "cpu-usage,disk-io"]).unwrap();
    let cfg_no_bars = Config::default().merge_with_cli(&cli_no_bars);
    let frame_no_bars = render_frame_with_options(
        &info2,
        &cli_no_bars,
        &cfg_no_bars,
        &RenderOptions {
            sparklines: Some(&history),
            ..Default::default()
        },
    )
    .unwrap();
    let no_bars_str = String::from_utf8(frame_no_bars.bytes).unwrap();
    assert!(!no_bars_str.contains("▁▇"));
    assert!(!no_bars_str.contains("▃█"));
}

#[test]
fn test_render_frame_viewport_scrolling_wrapping_and_footer() {
    use clap::Parser;
    use std::time::Duration;

    let mut info = crate::json::tests::sample_system_info();
    info.disks = (0..40)
        .map(|i| format!("/mnt/disk-{i:02} (ext4): 100.0 GB free / 200.0 GB (50%)"))
        .collect();

    let cli =
        Cli::try_parse_from(["retch", "--no-logo", "--fields", "disk", "--color=never"]).unwrap();
    let cfg = Config::default().merge_with_cli(&cli);
    let footer_spec = WatchFooterSpec {
        interval: Duration::from_secs(2),
        mode_label: "telemetry",
        paused: false,
    };

    let top = render_frame_with_options(
        &info,
        &cli,
        &cfg,
        &RenderOptions {
            viewport_height: Some(12),
            scroll_offset: 0,
            scroll_footer: Some(footer_spec),
            ..Default::default()
        },
    )
    .unwrap();
    let top_text = String::from_utf8(top.bytes).unwrap();
    assert!(!top_text.ends_with('\n'));
    assert_eq!(top_text.lines().count(), 12);
    assert_eq!(top.total_lines, 40);
    assert_eq!(top.visible_lines, 10);
    assert_eq!(top.scroll_offset, 0);
    assert!(top_text.contains("lines 1-10/40"), "got:\n{top_text}");
    assert!(top_text.contains("disk-00"));
    assert!(!top_text.contains("disk-10"));

    let mid = render_frame_with_options(
        &info,
        &cli,
        &cfg,
        &RenderOptions {
            viewport_height: Some(12),
            scroll_offset: 5,
            scroll_footer: Some(footer_spec),
            ..Default::default()
        },
    )
    .unwrap();
    let mid_text = String::from_utf8(mid.bytes).unwrap();
    assert_eq!(mid.scroll_offset, 5);
    assert!(mid_text.contains("lines 6-15/40"), "got:\n{mid_text}");
    assert!(mid_text.contains("disk-05"));
    assert!(!mid_text.contains("disk-04"));
    assert!(mid_text.contains("disk-14"));

    let end = render_frame_with_options(
        &info,
        &cli,
        &cfg,
        &RenderOptions {
            viewport_height: Some(12),
            scroll_offset: 999,
            scroll_footer: Some(footer_spec),
            ..Default::default()
        },
    )
    .unwrap();
    let end_text = String::from_utf8(end.bytes).unwrap();
    assert_eq!(end.scroll_offset, 30);
    assert!(end_text.contains("lines 31-40/40"), "got:\n{end_text}");
    assert!(end_text.contains("disk-30"));
    assert!(end_text.contains("disk-39"));

    // A short 6-line frame inside a 24-row viewport omits scroll indicators.
    let mut short_info = crate::json::tests::sample_system_info();
    short_info.disks = (0..6)
        .map(|i| format!("/mnt/s{i} (ext4): 10.0 GB free / 20.0 GB (50%)"))
        .collect();
    let short_frame = render_frame_with_options(
        &short_info,
        &cli,
        &cfg,
        &RenderOptions {
            viewport_height: Some(24),
            scroll_offset: 0,
            scroll_footer: Some(footer_spec),
            ..Default::default()
        },
    )
    .unwrap();
    let short_text = String::from_utf8(short_frame.bytes).unwrap();
    assert_eq!(short_frame.total_lines, 6);
    assert_eq!(short_frame.visible_lines, 6);
    assert_eq!(short_frame.scroll_offset, 0);
    assert!(!short_text.contains("lines "), "got:\n{short_text}");

    // Long lines wrap cleanly in --no-logo viewport mode.
    let mut wrap_info = crate::json::tests::sample_system_info();
    wrap_info.disks = vec![
        "/mnt/very-long-mount-point (ext4): alpha-segment, beta-segment, gamma-segment, delta-segment, epsilon-segment, zeta-segment".into(),
    ];
    let wrap_frame = render_frame_with_options(
        &wrap_info,
        &cli,
        &cfg,
        &RenderOptions {
            viewport_height: Some(12),
            scroll_offset: 0,
            scroll_footer: Some(footer_spec),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(
        wrap_frame.total_lines > 1,
        "expected wrapped line in viewport mode, got total_lines={}",
        wrap_frame.total_lines
    );
}

#[test]
fn test_effective_show_bars_precedence() {
    use clap::Parser;

    let cases: &[(&[&str], Option<bool>, bool)] = &[
        (&["retch"], None, false),
        (&["retch"], Some(true), true),
        (&["retch", "--bars"], Some(false), true),
        (&["retch", "--no-bars"], Some(true), false),
        (&["retch", "--watch"], None, true),
        (&["retch", "--watch"], Some(false), false),
        (&["retch", "--watch", "--bars"], Some(false), true),
        (&["retch", "--watch", "--no-bars"], None, false),
        (&["retch", "--watch", "--no-bars"], Some(true), false),
    ];

    for &(args, cfg_bars, expected) in cases {
        let cli = Cli::try_parse_from(args).unwrap();
        let raw_cfg = Config {
            show_bars: cfg_bars,
            ..Default::default()
        };
        let merged_cfg = raw_cfg.merge_with_cli(&cli);
        assert_eq!(
            effective_show_bars(&raw_cfg, &cli),
            expected,
            "raw config mismatch for args={args:?} show_bars={cfg_bars:?}"
        );
        assert_eq!(
            effective_show_bars(&merged_cfg, &cli),
            expected,
            "merged config mismatch for args={args:?} show_bars={cfg_bars:?}"
        );
    }
}

#[test]
fn test_watch_defaults_bars_and_sparklines_on_and_respects_overrides() {
    use clap::Parser;

    let mut info1 = crate::json::tests::sample_system_info();
    info1.cpu_usage = Some("4%".into());
    info1.disk_io = vec!["nvme0n1 R: 1.0 MB/s W: 0 B/s".into()];

    let mut info2 = info1.clone();
    info2.cpu_usage = Some("84%".into());
    info2.disk_io = vec!["nvme0n1 R: 4.0 MB/s W: 0 B/s".into()];

    let mut history = crate::watch::WatchHistory::default();
    history.record_snapshot(&info1);
    history.record_snapshot(&info2);

    let opts = RenderOptions {
        sparklines: Some(&history),
        ..Default::default()
    };

    // Bare --watch defaults bars and sparklines on when show_bars is unset.
    let cli_watch = Cli::try_parse_from([
        "retch",
        "--watch",
        "--no-logo",
        "--fields",
        "cpu-usage,disk-io",
        "--color=never",
    ])
    .unwrap();
    let cfg_default = Config::default().merge_with_cli(&cli_watch);
    let watch_text = String::from_utf8(
        render_frame_with_options(&info2, &cli_watch, &cfg_default, &opts)
            .unwrap()
            .bytes,
    )
    .unwrap();
    assert!(
        watch_text.contains("[████████░░]"),
        "expected progress bar in default --watch:\n{watch_text}"
    );
    assert!(
        watch_text.contains("▁▇") && watch_text.contains("▃█"),
        "expected sparklines in default --watch:\n{watch_text}"
    );

    // --no-bars suppresses both bars and sparklines in --watch.
    let cli_no_bars = Cli::try_parse_from([
        "retch",
        "--watch",
        "--no-bars",
        "--no-logo",
        "--fields",
        "cpu-usage,disk-io",
        "--color=never",
    ])
    .unwrap();
    let cfg_no_bars = Config::default().merge_with_cli(&cli_no_bars);
    let no_bars_text = String::from_utf8(
        render_frame_with_options(&info2, &cli_no_bars, &cfg_no_bars, &opts)
            .unwrap()
            .bytes,
    )
    .unwrap();
    assert!(
        !no_bars_text.contains("[████████░░]")
            && !no_bars_text.contains("▁▇")
            && !no_bars_text.contains("▃█"),
        "expected no bars or sparklines with --watch --no-bars:\n{no_bars_text}"
    );

    // Explicit show_bars = false suppresses both bars and sparklines in --watch.
    let cfg_false = Config {
        show_bars: Some(false),
        ..Default::default()
    }
    .merge_with_cli(&cli_watch);
    let cfg_false_text = String::from_utf8(
        render_frame_with_options(&info2, &cli_watch, &cfg_false, &opts)
            .unwrap()
            .bytes,
    )
    .unwrap();
    assert!(
        !cfg_false_text.contains("[████████░░]")
            && !cfg_false_text.contains("▁▇")
            && !cfg_false_text.contains("▃█"),
        "expected no bars or sparklines with show_bars = false in --watch:\n{cfg_false_text}"
    );

    // --bars restores both bars and sparklines over show_bars = false in --watch.
    let cli_bars = Cli::try_parse_from([
        "retch",
        "--watch",
        "--bars",
        "--no-logo",
        "--fields",
        "cpu-usage,disk-io",
        "--color=never",
    ])
    .unwrap();
    let cfg_override = Config {
        show_bars: Some(false),
        ..Default::default()
    }
    .merge_with_cli(&cli_bars);
    let override_text = String::from_utf8(
        render_frame_with_options(&info2, &cli_bars, &cfg_override, &opts)
            .unwrap()
            .bytes,
    )
    .unwrap();
    assert!(
        override_text.contains("[████████░░]")
            && override_text.contains("▁▇")
            && override_text.contains("▃█"),
        "expected bars and sparklines with --watch --bars over show_bars = false:\n{override_text}"
    );
}

#[test]
fn test_should_keep_graphical_side_by_side_clamps_fitting_scroll_offset() {
    // offset 0 stays graphical whenever the logo fits, whether or not info overflows.
    assert!(should_keep_graphical_side_by_side(
        true, true, 0, 10, 10, 20
    ));
    assert!(should_keep_graphical_side_by_side(
        true, true, 0, 30, 10, 20
    ));

    // Non-zero requested offset stays graphical when info already fits (clamps to 0).
    assert!(should_keep_graphical_side_by_side(
        true, true, 1, 10, 10, 20
    ));
    assert!(should_keep_graphical_side_by_side(
        true,
        true,
        usize::MAX,
        20,
        20,
        20
    ));

    // Actually scrolling overflowing info drops to text mode.
    assert!(!should_keep_graphical_side_by_side(
        true, true, 1, 21, 10, 20
    ));

    // Tall logo, non-graphical logo, or stacked layout never keeps graphical side-by-side.
    assert!(!should_keep_graphical_side_by_side(
        true, true, 0, 10, 21, 20
    ));
    assert!(!should_keep_graphical_side_by_side(
        false, true, 0, 10, 10, 20
    ));
    assert!(!should_keep_graphical_side_by_side(
        true, false, 0, 10, 10, 20
    ));
}
