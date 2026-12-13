use super::external::*;
use super::render::*;
use super::terminal::*;
use super::*;

#[test]
fn known_logos_match_the_shipped_logo_files() {
    // Every logo file (except the Tux fallback) must be listed, and every listed id must
    // have a file. `--list-distros` drifted from the files once; this pins both directions.
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/logos");
    let mut shipped: Vec<String> = std::fs::read_dir(&dir)
        .expect("assets/logos exists")
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            name.strip_suffix(".txt").map(str::to_string)
        })
        .filter(|id| id != "tux")
        .collect();
    shipped.sort();
    let mut listed: Vec<String> = KNOWN_LOGOS.iter().map(|(id, _)| id.to_string()).collect();
    listed.sort();
    assert_eq!(listed, shipped, "KNOWN_LOGOS vs assets/logos/*.txt");
}

#[test]
fn every_known_logo_renders_its_own_art_not_tux() {
    let tux = get_ascii_logo(None);
    for (id, _) in KNOWN_LOGOS {
        assert_ne!(get_ascii_logo(Some(id)), tux, "{id} falls back to Tux");
    }
}

#[test]
fn test_get_ascii_logo_arch() {
    let logo = get_ascii_logo(Some("arch"));
    assert!(!logo.is_empty());
    assert!(logo[0].contains("`"));
}

#[test]
fn test_get_ascii_logo_unknown() {
    let logo = get_ascii_logo(Some("unknown_distro"));
    assert!(!logo.is_empty());
    // Should fall back to Tux
    assert!(logo
        .iter()
        .any(|line| line.contains("o${2}_${3}o") || line.contains("o_o")));
}

#[test]
fn test_get_ascii_logo_none() {
    let logo = get_ascii_logo(None);
    assert!(!logo.is_empty());
}

static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

struct EnvGuard {
    _mutex_guard: std::sync::MutexGuard<'static, ()>,
    old_vars: std::collections::HashMap<&'static str, Option<String>>,
}

impl EnvGuard {
    fn new(vars_to_mock: &[&'static str]) -> Self {
        let guard = ENV_LOCK.lock().unwrap();
        let mut old_vars = std::collections::HashMap::new();
        for var in vars_to_mock {
            old_vars.insert(*var, std::env::var(var).ok());
        }
        EnvGuard {
            _mutex_guard: guard,
            old_vars,
        }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        for (var, value) in &self.old_vars {
            if let Some(val) = value {
                std::env::set_var(var, val);
            } else {
                std::env::remove_var(var);
            }
        }
    }
}

#[test]
fn test_supports_kitty_heuristics() {
    // Guard and clear all Zellij session variables alongside TERM* so running `cargo test`
    // inside `zellij terminal` never leaks the host session or probes `/dev/tty`.
    let _guard = EnvGuard::new(&[
        "TERM",
        "TERMINAL_EMULATOR",
        "TERM_PROGRAM",
        "ZELLIJ",
        "ZELLIJ_SESSION_NAME",
        "ZELLIJ_PANE_ID",
        "ZELLIJ_DESKTOP_TERMINAL",
    ]);
    std::env::remove_var("ZELLIJ");
    std::env::remove_var("ZELLIJ_SESSION_NAME");
    std::env::remove_var("ZELLIJ_PANE_ID");
    std::env::remove_var("ZELLIJ_DESKTOP_TERMINAL");

    // Test TERM=xterm-kitty
    std::env::set_var("TERM", "xterm-kitty");
    std::env::remove_var("TERMINAL_EMULATOR");
    std::env::remove_var("TERM_PROGRAM");
    assert!(supports_kitty());

    // Test TERMINAL_EMULATOR=iterm-kitty
    std::env::remove_var("TERM");
    std::env::set_var("TERMINAL_EMULATOR", "iterm-kitty");
    assert!(supports_kitty());

    // Test TERMINAL_EMULATOR=iTerm.app
    std::env::set_var("TERMINAL_EMULATOR", "iTerm.app");
    assert!(supports_kitty());

    // Test TERM_PROGRAM=rio
    std::env::remove_var("TERMINAL_EMULATOR");
    std::env::set_var("TERM_PROGRAM", "rio");
    assert!(supports_kitty());

    // Test ZELLIJ_DESKTOP_TERMINAL=1 vs 0/empty
    std::env::remove_var("TERM_PROGRAM");
    std::env::set_var("ZELLIJ_DESKTOP_TERMINAL", "1");
    assert!(supports_kitty());
    std::env::set_var("ZELLIJ_DESKTOP_TERMINAL", "0");
    assert!(!supports_kitty());
    std::env::set_var("ZELLIJ_DESKTOP_TERMINAL", "");
    assert!(!supports_kitty());

    // Test clear env -> false
    std::env::remove_var("ZELLIJ_DESKTOP_TERMINAL");
    assert!(!supports_kitty());
}

#[test]
fn test_in_zellij_session_env_detection() {
    let _guard = EnvGuard::new(&["ZELLIJ", "ZELLIJ_SESSION_NAME", "ZELLIJ_PANE_ID"]);
    std::env::remove_var("ZELLIJ");
    std::env::remove_var("ZELLIJ_SESSION_NAME");
    std::env::remove_var("ZELLIJ_PANE_ID");
    assert!(!in_zellij_session());

    // `zellij terminal` sets ZELLIJ_SESSION_NAME on server spawn and ZELLIJ=0 in panes.
    std::env::set_var("ZELLIJ", "0");
    assert!(in_zellij_session());

    std::env::remove_var("ZELLIJ");
    std::env::set_var("ZELLIJ_SESSION_NAME", "worthy-llama");
    assert!(in_zellij_session());

    std::env::remove_var("ZELLIJ_SESSION_NAME");
    std::env::set_var("ZELLIJ_PANE_ID", "0");
    assert!(in_zellij_session());
}

#[test]
fn test_parse_kitty_query_response_waits_for_da1_barrier() {
    // Incomplete: Kitty OK arrived, but Primary DA1 `\x1b[?...c` has not yet arrived.
    // Returning `Some(true)` here would leak `62;4;52c` onto the shell prompt.
    let partial_ok = b"\x1b_Gi=31;OK\x1b\\";
    assert_eq!(parse_kitty_query_response(partial_ok), None);

    let partial_da1 = b"\x1b_Gi=31;OK\x1b\\\x1b[?62;4";
    assert_eq!(parse_kitty_query_response(partial_da1), None);

    // Complete: `zellij terminal` 0.46+ / Kitty-backed Zellij 0.45+ reply + DA1.
    let zellij_ok = b"\x1b_Gi=31;OK\x1b\\\x1b[?62;4;52c";
    assert_eq!(parse_kitty_query_response(zellij_ok), Some(true));

    // BEL-terminated APC reply + DA1.
    let bel_ok = b"\x1b_Gi=31;OK\x07\x1b[?62;52c";
    assert_eq!(parse_kitty_query_response(bel_ok), Some(true));

    // Zellij running inside a non-Kitty terminal (e.g. Foot / Alacritty).
    let not_supported =
        b"\x1b_Gi=31;ENOTSUPPORTED:kitty graphics not supported by host terminal\x1b\\\x1b[?62;4;52c";
    assert_eq!(parse_kitty_query_response(not_supported), Some(false));

    // Older Zellij or `support_kitty_graphics_protocol false`: APC ignored, DA1 answered.
    let da1_only = b"\x1b[?62;4c";
    assert_eq!(parse_kitty_query_response(da1_only), Some(false));

    // Foreign APC image id (`i=1;OK`) must not be mistaken for our `i=31` query reply.
    let foreign_apc = b"\x1b_Gi=1;OK\x1b\\\x1b[?62;4c";
    assert_eq!(parse_kitty_query_response(foreign_apc), Some(false));

    // A stale DA1 arriving *before* our `i=31;OK` reply must NOT satisfy the trailing barrier;
    // `parse_kitty_query_response` must keep waiting (`None`) until DA1 arrives *after* `i=31`.
    let stale_da1_then_ok = b"\x1b[?62;4c\x1b_Gi=31;OK\x1b\\";
    assert_eq!(parse_kitty_query_response(stale_da1_then_ok), None);
    let stale_da1_then_ok_and_real_da1 = b"\x1b[?62;4c\x1b_Gi=31;OK\x1b\\\x1b[?62;4;52c";
    assert_eq!(
        parse_kitty_query_response(stale_da1_then_ok_and_real_da1),
        Some(true)
    );
}

#[test]
fn test_collect_kitty_query_reply_drains_da1_and_rejects_missing_barrier() {
    use std::cell::Cell;
    use std::time::Duration;

    let initial = Duration::from_millis(100);
    let drain = Duration::from_millis(150);

    // 1. Regression for `Timeout skips DA1 drain`: Kitty `OK` arrives at 98ms (right before
    // `initial` expires) and Primary DA1 arrives at 115ms. The collector must extend its
    // deadline by `drain` upon seeing `0x1b`, read through DA1, and return `true`.
    let clock = Cell::new(Duration::ZERO);
    let mut call = 0usize;
    let mut observed_timeouts = Vec::new();
    let ok_then_late_da1 = collect_kitty_query_reply(
        initial,
        drain,
        4096,
        || clock.get(),
        |remaining, dst| {
            observed_timeouts.push(remaining);
            call += 1;
            match call {
                1 => {
                    clock.set(Duration::from_millis(98));
                    let bytes = b"\x1b_Gi=31;OK\x1b\\";
                    dst[..bytes.len()].copy_from_slice(bytes);
                    TtyPollStep::Data(bytes.len())
                }
                2 => {
                    clock.set(Duration::from_millis(115));
                    let bytes = b"\x1b[?62;4;52c";
                    dst[..bytes.len()].copy_from_slice(bytes);
                    TtyPollStep::Data(bytes.len())
                }
                _ => TtyPollStep::Closed,
            }
        },
    );
    assert!(ok_then_late_da1);
    assert_eq!(
        observed_timeouts,
        vec![Duration::from_millis(100), Duration::from_millis(150)]
    );

    // 2. If `OK` arrives without a trailing DA1 before timeout or EOF, the collector must
    // attempt to drain for the full `drain` window and still return `false`.
    let clock = Cell::new(Duration::ZERO);
    let mut call = 0usize;
    let mut drain_poll_seen = false;
    let ok_without_da1 = collect_kitty_query_reply(
        initial,
        drain,
        4096,
        || clock.get(),
        |remaining, dst| {
            call += 1;
            match call {
                1 => {
                    clock.set(Duration::from_millis(40));
                    let bytes = b"\x1b_Gi=31;OK\x1b\\";
                    dst[..bytes.len()].copy_from_slice(bytes);
                    TtyPollStep::Data(bytes.len())
                }
                2 => {
                    drain_poll_seen = remaining == drain;
                    clock.set(Duration::from_millis(190));
                    TtyPollStep::TimedOut
                }
                _ => TtyPollStep::Closed,
            }
        },
    );
    assert!(drain_poll_seen, "expected extended drain poll after 0x1b");
    assert!(!ok_without_da1);

    // 3. Non-answering terminal (no `0x1b` received) stops after `initial` without extending.
    let clock = Cell::new(Duration::ZERO);
    let mut polls = 0usize;
    let silent = collect_kitty_query_reply(
        initial,
        drain,
        4096,
        || clock.get(),
        |remaining, _dst| {
            polls += 1;
            assert_eq!(remaining, initial);
            clock.set(initial);
            TtyPollStep::TimedOut
        },
    );
    assert!(!silent);
    assert_eq!(polls, 1);
}

#[cfg(unix)]
#[test]
fn test_wait_fd_readable_select_and_poll_on_pipe() {
    use std::time::Duration;

    struct PipeGuard {
        fds: [libc::c_int; 2],
    }

    impl Drop for PipeGuard {
        fn drop(&mut self) {
            // SAFETY: `self.fds` were opened by `libc::pipe` and have not been closed yet.
            unsafe {
                let _ = libc::close(self.fds[0]);
                let _ = libc::close(self.fds[1]);
            }
        }
    }

    let mut fds: [libc::c_int; 2] = [-1, -1];
    // SAFETY: `fds` is a valid 2-element array for `pipe(2)`.
    assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
    let pipe = PipeGuard { fds };

    assert_eq!(
        wait_fd_readable_select(pipe.fds[0], Duration::from_millis(15)),
        TtyWaitOutcome::TimedOut
    );
    assert_eq!(
        wait_fd_readable_poll(pipe.fds[0], Duration::from_millis(15)),
        TtyWaitOutcome::TimedOut
    );

    let byte = *b"x";
    // SAFETY: `pipe.fds[1]` is the open write end of `pipe` and `byte` points to 1 readable byte.
    let written = unsafe { libc::write(pipe.fds[1], byte.as_ptr().cast(), byte.len()) };
    assert_eq!(written, 1);

    assert_eq!(
        wait_fd_readable_select(pipe.fds[0], Duration::from_millis(50)),
        TtyWaitOutcome::Ready
    );
    assert_eq!(
        wait_fd_readable_poll(pipe.fds[0], Duration::from_millis(50)),
        TtyWaitOutcome::Ready
    );

    assert_eq!(
        wait_fd_readable_select(-1, Duration::from_millis(5)),
        TtyWaitOutcome::Closed
    );
    assert_eq!(
        wait_fd_readable_select(MAX_SELECT_FD, Duration::from_millis(5)),
        TtyWaitOutcome::Closed
    );
}

#[test]
fn test_format_kitty_escape_chunks() {
    // Small payload (<= 4096 bytes): single chunk, no `m=` key.
    let single = format_kitty_escape_chunks("QUJDRA==", "f=100,q=2,C=1,c=45,a=T");
    assert_eq!(single, "\x1b_Gf=100,q=2,C=1,c=45,a=T;QUJDRA==\x1b\\");

    // Exact 4096-byte boundary: still a single chunk.
    let exact = "A".repeat(KITTY_MAX_CHUNK_BYTES);
    let exact_out = format_kitty_escape_chunks(&exact, "f=100,q=2,a=T");
    assert_eq!(exact_out, format!("\x1b_Gf=100,q=2,a=T;{exact}\x1b\\"));

    // Multi-chunk payload (> 4096 bytes): `m=1` on first and middle chunks, `m=0` on last.
    let payload = format!(
        "{}{}{}",
        "A".repeat(KITTY_MAX_CHUNK_BYTES),
        "B".repeat(KITTY_MAX_CHUNK_BYTES),
        "CCCC"
    );
    let chunked = format_kitty_escape_chunks(&payload, "f=100,q=2,C=1,s=384,v=108,c=45,a=T");
    let expected = format!(
        "\x1b_Gf=100,q=2,C=1,s=384,v=108,c=45,a=T,m=1;{}\x1b\\\x1b_Gm=1;{}\x1b\\\x1b_Gm=0;CCCC\x1b\\",
        "A".repeat(KITTY_MAX_CHUNK_BYTES),
        "B".repeat(KITTY_MAX_CHUNK_BYTES),
    );
    assert_eq!(chunked, expected);
}

#[test]
fn test_supports_iterm2_heuristics() {
    // TERM must be guarded and cleared as well as TERM_PROGRAM: `supports_iterm2` consults
    // it via `is_rio_terminal`, so without this the *host's* TERM leaks in and the negative
    // assertions below fail on a Rio box while passing everywhere else.
    let _guard = EnvGuard::new(&["TERM", "TERM_PROGRAM"]);
    std::env::remove_var("TERM");

    // Test TERM_PROGRAM=iTerm.app
    std::env::set_var("TERM_PROGRAM", "iTerm.app");
    assert!(supports_iterm2());

    // Test TERM_PROGRAM=WezTerm
    std::env::set_var("TERM_PROGRAM", "WezTerm");
    assert!(supports_iterm2());

    // Test TERM_PROGRAM=rio
    std::env::set_var("TERM_PROGRAM", "rio");
    assert!(supports_iterm2());

    // Test TERM_PROGRAM=Apple_Terminal
    std::env::set_var("TERM_PROGRAM", "Apple_Terminal");
    assert!(!supports_iterm2());

    // Test clear env -> false
    std::env::remove_var("TERM_PROGRAM");
    assert!(!supports_iterm2());
}

#[test]
fn test_supports_sixel_heuristics() {
    let _guard = EnvGuard::new(&["TERM", "TERM_PROGRAM", "WT_SESSION"]);

    // Clear all to start fresh
    std::env::remove_var("TERM");
    std::env::remove_var("TERM_PROGRAM");
    std::env::remove_var("WT_SESSION");
    assert!(!supports_sixel());

    // Test TERM=xterm-sixel
    std::env::set_var("TERM", "xterm-sixel");
    assert!(supports_sixel());

    // Test TERM=foot
    std::env::set_var("TERM", "foot");
    assert!(supports_sixel());

    // Test TERM=mlterm (case variations)
    std::env::set_var("TERM", "MLTerm");
    assert!(supports_sixel());

    // Reset TERM, test TERM_PROGRAM=WezTerm
    std::env::remove_var("TERM");
    std::env::set_var("TERM_PROGRAM", "WezTerm");
    assert!(supports_sixel());

    // Test TERM_PROGRAM=iTerm.app
    std::env::set_var("TERM_PROGRAM", "iTerm.app");
    assert!(supports_sixel());

    // Test TERM_PROGRAM=rio
    std::env::set_var("TERM_PROGRAM", "rio");
    assert!(supports_sixel());

    // Reset TERM_PROGRAM, test WT_SESSION
    std::env::remove_var("TERM_PROGRAM");
    std::env::set_var("WT_SESSION", "active");
    assert!(supports_sixel());
}

#[test]
fn test_get_embedded_logo() {
    let logo = get_embedded_logo(Some("arch"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("pop"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("manjaro"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("endeavouros"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("opensuse"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("opensuse-leap"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("opensuse-tumbleweed"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("mx"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("linuxmint"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("kali"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("zorin"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("garuda"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("macos"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(Some("windows"));
    assert!(logo.is_some());
    let logo = get_embedded_logo(None);
    assert!(logo.is_some());
}

#[cfg(feature = "graphics")]
#[test]
fn test_embedded_logos_decode_with_configured_image_features() {
    for (id, _) in KNOWN_LOGOS {
        let bytes = get_embedded_logo(Some(id)).expect("embedded logo bytes present");
        let img = image::load_from_memory(bytes)
            .unwrap_or_else(|e| panic!("failed to decode embedded logo for {id}: {e}"));
        assert!(img.width() > 0 && img.height() > 0, "{id} decoded to 0x0");
    }
    let tux = get_embedded_logo(None).expect("tux fallback bytes present");
    let img = image::load_from_memory(tux).expect("failed to decode tux fallback PNG");
    assert!(img.width() > 0 && img.height() > 0);
}

#[test]
fn test_get_ascii_logo_new_distros() {
    let pop = get_ascii_logo(Some("pop"));
    assert!(!pop.is_empty());
    assert!(pop.iter().any(|line| line.contains("767")));

    let manjaro = get_ascii_logo(Some("manjaro"));
    assert!(!manjaro.is_empty());
    assert!(manjaro.iter().any(|line| line.contains("████████")));

    let endeavouros = get_ascii_logo(Some("endeavouros"));
    assert!(!endeavouros.is_empty());
    assert!(endeavouros.iter().any(|line| line.contains("ssso")));

    let opensuse = get_ascii_logo(Some("opensuse"));
    assert!(!opensuse.is_empty());
    assert!(opensuse.iter().any(|line| line.contains("O0000Ok")));

    let macos = get_ascii_logo(Some("macos"));
    assert!(!macos.is_empty());
    assert!(macos
        .iter()
        .any(|line| line.contains("cKMMMMMMMMMMNWMMMMMMMMMM0")));

    let windows = get_ascii_logo(Some("windows"));
    assert!(!windows.is_empty());
    assert!(windows
        .iter()
        .any(|line| line.contains("AEEEtttt::::ztF") || line.contains("tt:::tt333EE3")));

    let mx = get_ascii_logo(Some("mx"));
    assert!(!mx.is_empty());
    assert!(mx
        .iter()
        .any(|line| line.contains("MMMMMMMMMMMMMMMMMMMMMMMMMMMMMMNMMMMMMMMM")));

    let linuxmint = get_ascii_logo(Some("linuxmint"));
    assert!(!linuxmint.is_empty());
    assert!(linuxmint.iter().any(|line| line.contains("oOOOOOOOOOOo")));

    let kali = get_ascii_logo(Some("kali"));
    assert!(!kali.is_empty());
    assert!(kali.iter().any(|line| line.contains(":ccc")));

    let zorin = get_ascii_logo(Some("zorin"));
    assert!(!zorin.is_empty());
    assert!(zorin
        .iter()
        .any(|line| line.contains("osssssssssssssssssssso")));

    let garuda = get_ascii_logo(Some("garuda"));
    assert!(!garuda.is_empty());
    assert!(garuda.iter().any(|line| line.contains("888:8898898")));
}

// ── Rio detection (TERM as well as TERM_PROGRAM) ──────────────────────────

#[test]
fn test_rio_detected_from_term_when_term_program_is_absent() {
    // The sudo case: `env_reset` keeps TERM but drops TERM_PROGRAM, which used to cost
    // Rio all graphics support and fall through to Chafa.
    let _guard = EnvGuard::new(&["TERM", "TERMINAL_EMULATOR", "TERM_PROGRAM"]);
    std::env::remove_var("TERM_PROGRAM");
    std::env::remove_var("TERMINAL_EMULATOR");
    std::env::set_var("TERM", "xterm-rio");

    assert!(is_rio_terminal());
    assert!(supports_kitty());
    assert!(supports_iterm2());
    assert!(supports_sixel());
}

#[test]
fn test_rio_still_detected_from_term_program() {
    // The pre-existing path must keep working when TERM says nothing useful.
    let _guard = EnvGuard::new(&["TERM", "TERMINAL_EMULATOR", "TERM_PROGRAM"]);
    std::env::remove_var("TERMINAL_EMULATOR");
    std::env::set_var("TERM", "xterm-256color");
    std::env::set_var("TERM_PROGRAM", "rio");

    assert!(is_rio_terminal());
    assert!(supports_kitty());
}

#[test]
fn test_non_rio_term_is_not_matched() {
    // Guard against a loose substring match: these must not be taken for Rio.
    let _guard = EnvGuard::new(&["TERM", "TERMINAL_EMULATOR", "TERM_PROGRAM"]);
    std::env::remove_var("TERM_PROGRAM");
    std::env::remove_var("TERMINAL_EMULATOR");
    for term in ["xterm-256color", "screen", "linux", "rioja"] {
        std::env::set_var("TERM", term);
        assert!(!is_rio_terminal(), "{term} should not be detected as Rio");
    }
}

// ── fit_logo_cells ────────────────────────────────────────────────────────

#[test]
fn test_fit_logo_cells_preserves_aspect_for_wide_image() {
    // fedora.png is 384x108 (3.56:1). In 10x20px cells a 45x10 box is 450x200px, so the
    // image is width-limited: 450px wide -> 450*108/384 = 126px tall -> 7 rows.
    // The old hardcoded c=26,r=10 forced it into 260x200px, a ~3x vertical stretch.
    let fit = fit_logo_cells(384, 108, 10, 20, 45, 10);
    assert_eq!(fit.cols, 45);
    assert_eq!(fit.rows, 7);
    assert!(fit.width_limited);
    // A wide image is pinned by width, so Kitty is told the width and derives the height.
    assert_eq!(kitty_placement_spec(fit), "c=45");
}

#[test]
fn test_fit_logo_cells_preserves_aspect_for_tall_image() {
    // debian.png is 291x384 (0.76:1) — height-limited, so it must not claim the full width.
    let fit = fit_logo_cells(291, 384, 10, 20, 45, 10);
    assert_eq!(fit.rows, 10);
    assert!(
        fit.cols < 45,
        "tall image should not fill the width, got {}",
        fit.cols
    );
    assert!(!fit.width_limited);
    assert_eq!(kitty_placement_spec(fit), "r=10");
}

#[test]
fn test_fit_logo_cells_accounts_for_non_square_cells() {
    // A square image in 1:2 cells must come back twice as wide as it is tall, otherwise
    // it renders visibly squashed. Same image, square cells, stays square.
    let fit = fit_logo_cells(256, 256, 10, 20, 45, 10);
    assert_eq!((fit.cols, fit.rows), (20, 10));
    let sq = fit_logo_cells(256, 256, 10, 10, 45, 10);
    assert_eq!((sq.cols, sq.rows), (10, 10));
}

#[test]
fn test_fit_logo_cells_never_exceeds_the_box() {
    // Whatever the aspect, the result must fit the budget plan_layout was given.
    for (w, h) in [(384, 108), (291, 384), (256, 256), (4000, 3), (3, 4000)] {
        let fit = fit_logo_cells(w, h, 10, 20, 45, 10);
        assert!((1..=45).contains(&fit.cols), "{w}x{h} -> {} cols", fit.cols);
        assert!((1..=10).contains(&fit.rows), "{w}x{h} -> {} rows", fit.rows);
    }
}

/// Every logo asset shipped in `assets/logos/`, as `(width, height)` pixels.
///
/// Hardcoded rather than read from disk so the test is a pure function of the numbers —
/// the aspect ratios are what matter, and a fixture that reads PNGs would fail for
/// filesystem reasons rather than arithmetic ones.
const SHIPPED_ASSET_DIMENSIONS: &[(u32, u32)] = &[
    (384, 117), // arch
    (291, 384), // debian
    (384, 384), // endeavouros, manjaro, opensuse, pop, windows
    (384, 108), // fedora
    (256, 256), // garuda, linuxmint, silverblue
    (256, 150), // kali
    (210, 210), // kinoite
    (313, 384), // macos
    (256, 232), // mx      <- 220.69 px wide: the truncation case
    (384, 121), // nixos
    (384, 163), // tux
    (384, 135), // ubuntu
    (256, 222), // zorin   <- 230.63 px wide: the other truncation case
];

#[test]
fn test_fit_logo_cells_reservation_is_never_smaller_than_the_drawn_image() {
    // The invariant `fit_logo_cells` documents, asserted exactly (cross-multiplied, so
    // there is no floating point and no rounding of our own).
    //
    // Regression for a sub-pixel breach: the display size was computed with truncating
    // integer division *before* the cell count was `div_ceil`ed, so a true size sitting
    // just above a cell boundary truncated onto it and reserved one pixel too few.
    // `mx.png` and `zorin.png` both did this (0.07 cells over). It was invisible while the
    // logo sat mid-screen; right-anchored, the overflow is at the terminal's edge.
    for &(w, h) in SHIPPED_ASSET_DIMENSIONS {
        for (cell_w, cell_h) in [(10usize, 20usize), (7, 15), (22, 51), (9, 18)] {
            let fit = fit_logo_cells(w, h, cell_w, cell_h, LOGO_MAX_COLS, LOGO_MAX_ROWS);
            let (box_w, box_h) = (
                (LOGO_MAX_COLS * cell_w) as u64,
                (LOGO_MAX_ROWS * cell_h) as u64,
            );
            let (w, h) = (u64::from(w), u64::from(h));
            let (res_w, res_h) = ((fit.cols * cell_w) as u64, (fit.rows * cell_h) as u64);
            if fit.width_limited {
                // Drawn size is box_w x (box_w * h / w). Assert res_h >= that, exactly.
                assert!(
                    res_w >= box_w,
                    "{w}x{h} cells {cell_w}x{cell_h}: width short"
                );
                // Print the drawn size as a real number — reporting it with the same
                // truncating division the bug is about would render the message
                // self-contradicting ("reserved 220px < drawn 220px").
                assert!(
                    res_h * w >= box_w * h,
                    "{w}x{h} cells {cell_w}x{cell_h}: reserved {res_h}px < drawn {:.2}px",
                    (box_w * h) as f64 / w as f64
                );
            } else {
                // Drawn size is (box_h * w / h) x box_h.
                assert!(
                    res_h >= box_h,
                    "{w}x{h} cells {cell_w}x{cell_h}: height short"
                );
                assert!(
                    res_w * h >= box_h * w,
                    "{w}x{h} cells {cell_w}x{cell_h}: reserved {res_w}px < drawn {:.2}px",
                    (box_h * w) as f64 / h as f64
                );
            }
        }
    }
}

#[test]
fn test_fit_logo_cells_handles_degenerate_input() {
    // Unreadable image dimensions or a terminal reporting zero-size cells must not panic
    // or divide by zero.
    for fit in [
        fit_logo_cells(0, 0, 10, 20, 45, 10),
        fit_logo_cells(384, 108, 0, 20, 45, 10),
        fit_logo_cells(384, 108, 10, 0, 45, 10),
    ] {
        assert_eq!((fit.cols, fit.rows), (45, 10));
    }
}

#[test]
fn test_chafa_size_arg_matches_the_shared_box() {
    // Chafa and the graphical protocols must budget the same footprint.
    assert_eq!(chafa_size_arg(), format!("{LOGO_MAX_COLS}x{LOGO_MAX_ROWS}"));
    assert_eq!(chafa_size_arg(), "45x10");
}

#[test]
fn test_is_dumb_term() {
    use std::ffi::OsStr;
    assert!(is_dumb_term(Some(OsStr::new("dumb"))));
    assert!(is_dumb_term(Some(OsStr::new("DUMB"))));
    assert!(!is_dumb_term(Some(OsStr::new("xterm-256color"))));
    assert!(!is_dumb_term(Some(OsStr::new(""))));
    assert!(!is_dumb_term(None));
}

#[test]
fn test_dumb_term_disables_graphics_protocols() {
    let _guard = EnvGuard::new(&[
        "TERM",
        "TERMINAL_EMULATOR",
        "TERM_PROGRAM",
        "WT_SESSION",
        "ZELLIJ",
        "ZELLIJ_SESSION_NAME",
        "ZELLIJ_PANE_ID",
        "ZELLIJ_DESKTOP_TERMINAL",
    ]);
    std::env::set_var("TERM", "dumb");
    std::env::set_var("TERM_PROGRAM", "rio");
    std::env::set_var("TERMINAL_EMULATOR", "iterm-kitty");
    std::env::set_var("WT_SESSION", "active");
    std::env::set_var("ZELLIJ_DESKTOP_TERMINAL", "1");

    assert!(!supports_kitty());
    assert!(!supports_iterm2());
    assert!(!supports_sixel());
}

#[test]
fn test_parse_os_release_distro_and_aliases() {
    let sb = "NAME=\"Fedora Linux\"\nID=fedora\nVARIANT_ID=\"silverblue\"\n";
    assert_eq!(parse_os_release_distro(sb).as_deref(), Some("silverblue"));

    let kinoite = "NAME=\"Fedora Linux\"\nID=fedora\nVARIANT_ID=\"kinoite\"\n";
    assert_eq!(parse_os_release_distro(kinoite).as_deref(), Some("kinoite"));

    let workstation = "NAME=\"Fedora Linux\"\nID=fedora\nVARIANT_ID=workstation\n";
    assert_eq!(
        parse_os_release_distro(workstation).as_deref(),
        Some("fedora")
    );

    let alpine = "ID='alpine'\nVERSION_ID=3.21.0\n";
    assert_eq!(parse_os_release_distro(alpine).as_deref(), Some("alpine"));

    assert_eq!(parse_os_release_distro("# empty\n"), None);

    assert_eq!(
        get_ascii_logo(Some("almalinux")),
        get_ascii_logo(Some("alma"))
    );
    assert_eq!(
        get_ascii_logo(Some("rockylinux")),
        get_ascii_logo(Some("rocky"))
    );
    assert_eq!(
        get_ascii_logo(Some("fedora-silverblue")),
        get_ascii_logo(Some("silverblue"))
    );
    assert_eq!(
        get_ascii_logo(Some("fedora-kinoite")),
        get_ascii_logo(Some("kinoite"))
    );
    assert_eq!(
        get_distro_colors(Some("fedora-kinoite")),
        get_distro_colors(Some("kinoite"))
    );
    let kinoite_lines = get_distro_logo_lines(Some("kinoite"));
    assert!(
        kinoite_lines
            .last()
            .is_some_and(|line| line.contains("\x1b[34m''''")),
        "expected Kinoite trailing line to render in blue: {kinoite_lines:?}"
    );
    assert_eq!(
        get_ascii_logo(Some("voidlinux")),
        get_ascii_logo(Some("void"))
    );
    let retch_logo = get_ascii_logo(Some("retch"));
    assert!(!retch_logo.is_empty());
    assert_ne!(retch_logo, get_ascii_logo(None));

    for (id, _) in KNOWN_LOGOS {
        assert!(
            !get_distro_colors(Some(id)).is_empty(),
            "{id} has no distro colors"
        );
    }
}

#[cfg(feature = "graphics")]
#[test]
fn test_fedora_atomic_embedded_logos_match_official_marks() {
    let approx = |px: &[u8; 4], target: [u8; 3], tol: u8| -> bool {
        px[3] > 200
            && px[0].abs_diff(target[0]) <= tol
            && px[1].abs_diff(target[1]) <= tol
            && px[2].abs_diff(target[2]) <= tol
    };

    let tux_bytes = get_embedded_logo(None).expect("tux bytes");
    let fedora_bytes = get_embedded_logo(Some("fedora")).expect("fedora bytes");

    let sb_bytes = get_embedded_logo(Some("silverblue")).expect("silverblue bytes");
    assert!(sb_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(
        sb_bytes,
        get_embedded_logo(Some("fedora-silverblue")).expect("fedora-silverblue bytes")
    );
    assert_ne!(sb_bytes, tux_bytes);
    assert_ne!(sb_bytes, fedora_bytes);

    let sb_img = image::load_from_memory(sb_bytes).expect("decode silverblue PNG");
    assert_eq!((sb_img.width(), sb_img.height()), (256, 256));
    let sb_rgba = sb_img.to_rgba8();
    let sb_mid_blue = sb_rgba
        .pixels()
        .filter(|p| approx(&p.0, [72, 145, 195], 6))
        .count();
    let sb_light_blue = sb_rgba
        .pixels()
        .filter(|p| approx(&p.0, [102, 171, 218], 6))
        .count();
    let sb_fedora_blue = sb_rgba
        .pixels()
        .filter(|p| approx(&p.0, [81, 162, 218], 6))
        .count();
    let sb_bright_blue = sb_rgba
        .pixels()
        .filter(|p| approx(&p.0, [65, 156, 218], 6))
        .count();
    let sb_white = sb_rgba
        .pixels()
        .filter(|p| approx(&p.0, [255, 255, 255], 6))
        .count();
    let sb_old_slate = sb_rgba
        .pixels()
        .filter(|p| approx(&p.0, [141, 159, 180], 8))
        .count();
    let sb_old_uprongs = sb_rgba
        .pixels()
        .filter(|p| approx(&p.0, [45, 92, 165], 8))
        .count();
    assert!(
        sb_mid_blue > 12_000,
        "unexpected silverblue mid-blue count: {sb_mid_blue}"
    );
    assert!(
        sb_light_blue > 12_000,
        "unexpected silverblue light-blue count: {sb_light_blue}"
    );
    assert!(
        sb_fedora_blue > 5_000,
        "unexpected silverblue fedora-blue count: {sb_fedora_blue}"
    );
    assert!(
        sb_bright_blue > 4_000,
        "unexpected silverblue bright-blue count: {sb_bright_blue}"
    );
    assert!(
        sb_white > 8_000,
        "unexpected silverblue white count: {sb_white}"
    );
    assert_eq!(
        sb_old_slate, 0,
        "silverblue PNG still contains old 2018 slate pixels"
    );
    assert_eq!(
        sb_old_uprongs, 0,
        "silverblue PNG still contains old wrong U-prong pixels"
    );

    let kn_bytes = get_embedded_logo(Some("kinoite")).expect("kinoite bytes");
    assert!(kn_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));
    assert_eq!(
        kn_bytes,
        get_embedded_logo(Some("fedora-kinoite")).expect("fedora-kinoite bytes")
    );
    assert_ne!(kn_bytes, tux_bytes);
    assert_ne!(kn_bytes, fedora_bytes);
    assert_ne!(kn_bytes, sb_bytes);

    let kn_img = image::load_from_memory(kn_bytes).expect("decode kinoite PNG");
    assert_eq!((kn_img.width(), kn_img.height()), (210, 210));
    let kn_rgba = kn_img.to_rgba8();
    let kn_light_blue = kn_rgba
        .pixels()
        .filter(|p| approx(&p.0, [75, 161, 203], 10))
        .count();
    let kn_blue = kn_rgba
        .pixels()
        .filter(|p| approx(&p.0, [60, 109, 179], 10))
        .count();
    assert!(
        kn_light_blue > 8_000,
        "unexpected kinoite light-blue count: {kn_light_blue}"
    );
    assert!(kn_blue > 14_000, "unexpected kinoite blue count: {kn_blue}");
}

#[test]
fn test_custom_logo_helpers_and_loaders() {
    assert!(is_ascii_logo_path(std::path::Path::new("banner.TXT")));
    assert!(is_ascii_logo_path(std::path::Path::new("/tmp/logo.asc")));
    assert!(is_ascii_logo_path(std::path::Path::new("logo.ansi")));
    assert!(!is_ascii_logo_path(std::path::Path::new("logo.png")));
    assert!(!is_ascii_logo_path(std::path::Path::new("no_ext")));

    let expanded = expand_tilde("~/Pictures/logo.png");
    if let Some(home) = dirs::home_dir() {
        assert_eq!(expanded, home.join("Pictures/logo.png"));
    }
    assert_eq!(
        expand_tilde("/abs/path/logo.png"),
        std::path::PathBuf::from("/abs/path/logo.png")
    );

    let dir = std::env::temp_dir().join(format!("retch_custom_logo_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let txt_path = dir.join("custom.txt");
    std::fs::write(&txt_path, "\x1b[36mHello\x1b]0;title\x07\nWorld\n").unwrap();
    let lines = load_custom_ascii_logo(&txt_path).unwrap();
    assert_eq!(lines, vec!["\x1b[36mHello\x1b[0m", "World"]);

    let empty_txt = dir.join("empty.txt");
    std::fs::write(&empty_txt, "").unwrap();
    assert!(load_custom_ascii_logo(&empty_txt).is_err());

    let missing = dir.join("missing.png");
    assert!(load_custom_image_logo(&missing).is_err());

    let png_path = dir.join("tux.png");
    std::fs::write(&png_path, get_embedded_logo(None).unwrap()).unwrap();
    let loaded = load_custom_image_logo(&png_path).unwrap();
    assert!(loaded.starts_with(b"\x89PNG\r\n\x1a\n"));

    let _ = std::fs::remove_dir_all(&dir);
}

struct TempLogoDir(std::path::PathBuf);
impl TempLogoDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}
impl Drop for TempLogoDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn test_canonical_builtin_id_covers_all_known_logos_and_aliases() {
    for (id, _) in KNOWN_LOGOS {
        assert_eq!(canonical_builtin_id(id), Some(*id));
        assert_eq!(canonical_builtin_id(&id.to_uppercase()), Some(*id));
    }
    for (alias, expected) in [
        ("almalinux", "alma"),
        ("fedora-kinoite", "kinoite"),
        ("fedora-silverblue", "silverblue"),
        ("opensuse-leap", "opensuse"),
        ("opensuse-tumbleweed", "opensuse"),
        ("rockylinux", "rocky"),
        ("voidlinux", "void"),
    ] {
        assert_eq!(canonical_builtin_id(alias), Some(expected));
    }
    assert_eq!(canonical_builtin_id("nobara"), None);
    assert_eq!(canonical_builtin_id("tux"), None);
}

#[test]
fn test_is_valid_logo_id_accepts_safe_and_rejects_traversal() {
    for ok in [
        "arch",
        "nobara",
        "fedora-sway-atomic",
        "pop_os",
        "nixos-24.11",
        "a",
    ] {
        assert!(is_valid_logo_id(ok), "{ok:?} should be valid");
    }
    let too_long = "a".repeat(65);
    for bad in [
        "",
        ".hidden",
        "..",
        "../etc/passwd",
        "a..b",
        "a/b",
        "a\\b",
        "Fedora",
        "my distro",
        "bad:id",
        &too_long,
    ] {
        assert!(!is_valid_logo_id(bad), "{bad:?} must be rejected");
    }
}

#[test]
fn test_parse_os_release_candidates_variants() {
    assert_eq!(
        parse_os_release_candidates("ID=fedora\nVARIANT_ID=\"silverblue\"\n"),
        vec!["fedora-silverblue", "silverblue", "fedora"]
    );
    assert_eq!(
        parse_os_release_candidates("ID=fedora\nVARIANT_ID=\"kinoite\"\n"),
        vec!["fedora-kinoite", "kinoite", "fedora"]
    );
    assert_eq!(
        parse_os_release_candidates("ID=fedora\nVARIANT_ID=sway-atomic\n"),
        vec!["fedora-sway-atomic", "sway-atomic", "fedora"]
    );
    assert_eq!(
        parse_os_release_candidates("ID=fedora\nVARIANT_ID=fedora-workstation\n"),
        vec!["fedora-workstation", "fedora"]
    );
    assert_eq!(parse_os_release_candidates("ID=nobara\n"), vec!["nobara"]);
    assert_eq!(
        parse_os_release_candidates("ID=\"../bad\"\nVARIANT_ID=\"ok-variant\"\n"),
        vec!["ok-variant"]
    );
}

#[test]
fn test_logo_search_dirs_from_precedence_and_relative_rejection() {
    let abs = |name: &str| {
        if cfg!(windows) {
            std::path::PathBuf::from(format!("C:\\{name}"))
        } else {
            std::path::PathBuf::from(format!("/{name}"))
        }
    };

    let user_xdg = abs("xdg_home");
    let user_data = abs("user_data");
    let sys1 = abs("sys1");
    let sys2 = abs("sys2");
    let prog_data = abs("prog_data");
    let def_sys = abs("default_sys");
    let def_sys_str = def_sys.to_string_lossy().into_owned();

    let data_dirs_joined = std::env::join_paths([
        sys1.as_path(),
        std::path::Path::new("rel/ignored"),
        sys2.as_path(),
    ])
    .unwrap();

    let dirs = logo_search_dirs_from(
        Some(user_xdg.as_os_str()),
        Some(user_xdg.clone()),
        Some(data_dirs_joined.as_os_str()),
        &[&def_sys_str],
        Some(prog_data.as_os_str()),
    );
    assert_eq!(
        dirs,
        vec![
            user_xdg.join("retch").join("logos"),
            sys1.join("retch").join("logos"),
            sys2.join("retch").join("logos"),
            prog_data.join("retch").join("logos"),
        ]
    );

    // Relative XDG_DATA_HOME and empty XDG_DATA_DIRS fall back cleanly.
    let dirs_fallback = logo_search_dirs_from(
        Some(std::ffi::OsStr::new("relative/home")),
        Some(user_data.clone()),
        Some(std::ffi::OsStr::new("")),
        &[&def_sys_str],
        None,
    );
    assert_eq!(
        dirs_fallback,
        vec![
            user_data.join("retch").join("logos"),
            def_sys.join("retch").join("logos"),
        ]
    );
}

#[test]
fn test_format_external_ascii_logo_raw_ansi_plain_and_placeholders() {
    // Plain text stays untouched.
    assert_eq!(
        format_external_ascii_logo("line1\nline2\n", Some("nobara")),
        vec!["line1", "line2"]
    );

    // Raw ANSI is sanitized (OSC stripped) and sealed without expanding `$1`.
    assert_eq!(
        format_external_ascii_logo("\x1b[36mPrice $1\x1b]0;spoof\x07\n", Some("fedora")),
        vec!["\x1b[36mPrice $1\x1b[0m"]
    );

    // Fastfetch placeholders on built-in override use built-in palette (fedora: blue, white).
    let fedora_ph = format_external_ascii_logo("${1}blue ${2}white\n", Some("fedora"));
    assert_eq!(fedora_ph, vec!["\x1b[34m\x1b[34mblue \x1b[37mwhite\x1b[0m"]);

    // Fastfetch placeholders on unknown distro use default custom palette.
    let nobara_ph = format_external_ascii_logo("$1one $2two\n", Some("nobara"));
    assert_eq!(nobara_ph, vec!["\x1b[36m\x1b[36mone \x1b[37mtwo\x1b[0m"]);
}

#[test]
fn test_resolve_distro_logo_in_precedence_and_fallbacks() {
    let root = TempLogoDir::new("retch_xdg_resolve");
    let user_dir = root.0.join("user");
    let sys_dir = root.0.join("sys");
    std::fs::create_dir_all(&user_dir).unwrap();
    std::fs::create_dir_all(&sys_dir).unwrap();
    let search = vec![user_dir.clone(), sys_dir.clone()];

    // 1. User ASCII override beats built-in fedora.png even when allow_images == true.
    std::fs::write(user_dir.join("fedora.txt"), "USER_FEDORA_ASCII\n").unwrap();
    assert_eq!(
        resolve_distro_logo_in(&["fedora".to_string()], &search, false, true),
        ResolvedLogo::Ascii(vec!["USER_FEDORA_ASCII".to_string()])
    );

    // 2. Unlisted distro ASCII is NOT shadowed by built-in tux.png when allow_images == true.
    std::fs::write(user_dir.join("nobara.txt"), "NOBARA_ASCII\n").unwrap();
    assert_eq!(
        resolve_distro_logo_in(&["nobara".to_string()], &search, false, true),
        ResolvedLogo::Ascii(vec!["NOBARA_ASCII".to_string()])
    );

    // 3. User image beats user ASCII when allow_images == true, while want_ascii or
    //    !allow_images selects user ASCII.
    let valid_png = get_embedded_logo(None).unwrap();
    std::fs::write(user_dir.join("fedora.png"), valid_png).unwrap();
    assert_eq!(
        resolve_distro_logo_in(&["fedora".to_string()], &search, false, true),
        ResolvedLogo::Image(valid_png.to_vec())
    );
    assert_eq!(
        resolve_distro_logo_in(&["fedora".to_string()], &search, true, true),
        ResolvedLogo::Ascii(vec!["USER_FEDORA_ASCII".to_string()])
    );
    assert_eq!(
        resolve_distro_logo_in(&["fedora".to_string()], &search, false, false),
        ResolvedLogo::Ascii(vec!["USER_FEDORA_ASCII".to_string()])
    );

    // 4. User dir beats system dir; alias `--logo almalinux` finds `alma.txt`;
    //    exact alias `opensuse-tumbleweed.txt` beats `opensuse.txt`.
    std::fs::write(sys_dir.join("alma.txt"), "SYS_ALMA\n").unwrap();
    std::fs::write(user_dir.join("alma.txt"), "USER_ALMA\n").unwrap();
    assert_eq!(
        resolve_distro_logo_in(&["almalinux".to_string()], &search, true, false),
        ResolvedLogo::Ascii(vec!["USER_ALMA".to_string()])
    );
    std::fs::write(user_dir.join("opensuse.txt"), "USER_OPENSUSE\n").unwrap();
    std::fs::write(user_dir.join("opensuse-tumbleweed.txt"), "USER_TW\n").unwrap();
    assert_eq!(
        resolve_distro_logo_in(&["opensuse-tumbleweed".to_string()], &search, true, false),
        ResolvedLogo::Ascii(vec!["USER_TW".to_string()])
    );

    // 5. Corrupt PNG skips cleanly and falls back to ASCII in the same tier (with `graphics`).
    #[cfg(feature = "graphics")]
    {
        std::fs::write(user_dir.join("badpng.png"), b"not a valid png").unwrap();
        std::fs::write(user_dir.join("badpng.txt"), "BADPNG_ASCII\n").unwrap();
        assert_eq!(
            resolve_distro_logo_in(&["badpng".to_string()], &search, false, true),
            ResolvedLogo::Ascii(vec!["BADPNG_ASCII".to_string()])
        );
    }

    // 6. Traversal ID skips XDG completely and falls back to built-in Tux.
    assert_eq!(
        resolve_distro_logo_in(&["../user/nobara".to_string()], &search, true, false),
        ResolvedLogo::Ascii(get_distro_logo_lines(None))
    );

    // 7. XDG `tux.txt` overrides built-in Tux fallback.
    std::fs::write(sys_dir.join("tux.txt"), "SYS_TUX\n").unwrap();
    assert_eq!(
        resolve_distro_logo_in(&["unknown-distro".to_string()], &search, true, false),
        ResolvedLogo::Ascii(vec!["SYS_TUX".to_string()])
    );
}

#[test]
fn test_discover_external_logos_in_priority_and_filtering() {
    let root = TempLogoDir::new("retch_xdg_discover");
    let user_dir = root.0.join("user");
    let sys_dir = root.0.join("sys");
    std::fs::create_dir_all(&user_dir).unwrap();
    std::fs::create_dir_all(&sys_dir).unwrap();
    std::fs::create_dir_all(user_dir.join("subdir.txt")).unwrap();

    let valid_png = get_embedded_logo(None).unwrap();
    std::fs::write(user_dir.join("nobara.txt"), "USER_TXT\n").unwrap();
    std::fs::write(user_dir.join("nobara.ansi"), "USER_ANSI\n").unwrap();
    std::fs::write(user_dir.join("nobara.webp"), valid_png).unwrap();
    std::fs::write(user_dir.join("nobara.png"), valid_png).unwrap();
    std::fs::write(sys_dir.join("nobara.asc"), "SYS_ASC\n").unwrap();
    std::fs::write(sys_dir.join("guix.asc"), "GUIX_ASC\n").unwrap();
    std::fs::write(user_dir.join("ignore.md"), "ignored").unwrap();
    std::fs::write(user_dir.join(".hidden.txt"), "ignored").unwrap();

    let found = discover_external_logos_in(&[user_dir.clone(), sys_dir.clone()]);
    assert_eq!(found.len(), 2);
    assert_eq!(
        found.get("nobara"),
        Some(&ExternalLogoEntry {
            image: Some(user_dir.join("nobara.png")),
            ascii: Some(user_dir.join("nobara.txt")),
        })
    );
    assert_eq!(
        found.get("guix"),
        Some(&ExternalLogoEntry {
            image: None,
            ascii: Some(sys_dir.join("guix.asc")),
        })
    );
}

#[test]
fn test_resolve_distro_logo_in_checks_later_candidates_before_builtin() {
    let root = TempLogoDir::new("retch_xdg_later_candidates");
    let user_dir = root.0.join("user");
    std::fs::create_dir_all(&user_dir).unwrap();
    let search = vec![user_dir.clone()];

    // 1. With no external files, `fedora-silverblue` selects built-in Silverblue (not Fedora).
    let sb_candidates = vec![
        "fedora-silverblue".to_string(),
        "silverblue".to_string(),
        "fedora".to_string(),
    ];
    assert_eq!(
        resolve_distro_logo_in(&sb_candidates, &search, true, false),
        ResolvedLogo::Ascii(get_distro_logo_lines(Some("silverblue")))
    );

    // 2. A base `fedora.txt` override in `user_dir` must beat the earlier built-in alias
    //    `fedora-silverblue` -> `silverblue`.
    std::fs::write(user_dir.join("fedora.txt"), "BASE_FEDORA_OVERRIDE\n").unwrap();
    assert_eq!(
        resolve_distro_logo_in(&sb_candidates, &search, true, false),
        ResolvedLogo::Ascii(vec!["BASE_FEDORA_OVERRIDE".to_string()])
    );

    // 3. Variant-only `leap.txt` in `user_dir` must not be shadowed by earlier built-in alias
    //    `opensuse-leap` -> `opensuse`, even when `opensuse.txt` also exists in `user_dir`.
    std::fs::write(user_dir.join("leap.txt"), "VARIANT_LEAP_OVERRIDE\n").unwrap();
    std::fs::write(user_dir.join("opensuse.txt"), "BASE_OPENSUSE_OVERRIDE\n").unwrap();
    let leap_candidates = vec![
        "opensuse-leap".to_string(),
        "leap".to_string(),
        "opensuse".to_string(),
    ];
    assert_eq!(
        resolve_distro_logo_in(&leap_candidates, &search, true, false),
        ResolvedLogo::Ascii(vec!["VARIANT_LEAP_OVERRIDE".to_string()])
    );
}

#[test]
fn test_should_emit_logo_warning_deduplicates_paths() {
    let mut seen = std::collections::HashSet::new();
    let path_a = std::path::Path::new("/tmp/retch/broken.png");
    let path_b = std::path::Path::new("/tmp/retch/other.txt");
    assert!(should_emit_logo_warning(&mut seen, path_a));
    assert!(!should_emit_logo_warning(&mut seen, path_a));
    assert!(should_emit_logo_warning(&mut seen, path_b));
    assert!(!should_emit_logo_warning(&mut seen, path_b));
}

#[test]
fn test_normalize_discovered_logo_name_case_handling() {
    assert_eq!(
        normalize_discovered_logo_name("fedora", "txt", true, |_| {
            panic!("exact lowercase should not re-probe filesystem")
        }),
        Some(("fedora".to_string(), "txt".to_string()))
    );
    // Case-insensitive volumes (e.g. default macOS APFS or Windows NTFS): lowercase probe hits.
    assert_eq!(
        normalize_discovered_logo_name("Fedora", "TXT", false, |name| {
            assert_eq!(name, "fedora.txt");
            true
        }),
        Some(("fedora".to_string(), "txt".to_string()))
    );
    // Case-sensitive volumes (e.g. Linux ext4 or case-sensitive APFS): lowercase probe misses.
    assert_eq!(
        normalize_discovered_logo_name("Fedora", "txt", false, |_| false),
        None
    );
    // Mixed-case sibling alongside an exact lowercase file must not shadow/duplicate it.
    assert_eq!(
        normalize_discovered_logo_name("Fedora", "txt", true, |_| true),
        None
    );
    assert_eq!(
        normalize_discovered_logo_name("fedora", "md", false, |_| true),
        None
    );
    assert_eq!(
        normalize_discovered_logo_name(".hidden", "txt", false, |_| true),
        None
    );
}

#[test]
fn test_describe_logo_resolution_in_variants() {
    use crate::cli::{Cli, OutputFormat};
    use crate::config::Config;
    use clap::Parser;

    let dir = std::env::temp_dir().join(format!("retch_logo_desc_test_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let search_dir = dir.join("logos");
    std::fs::create_dir_all(&search_dir).unwrap();

    let cli = Cli::try_parse_from(["retch"]).unwrap();
    let detected = vec!["fedora-kinoite".to_string(), "fedora".to_string()];

    let search_dirs = std::slice::from_ref(&search_dir);

    // Non-text format disables logo rendering.
    let json_res = describe_logo_resolution_in(
        &Config::default(),
        &cli,
        OutputFormat::Json,
        &detected,
        search_dirs,
        None,
    );
    assert!(!json_res.enabled);
    assert_eq!(json_res.source, "disabled (non-text format)");

    // `show_logo = false` disables logo rendering.
    let hidden_cfg = Config {
        show_logo: Some(false),
        ..Default::default()
    };
    let hidden_res = describe_logo_resolution_in(
        &hidden_cfg,
        &cli,
        OutputFormat::Text,
        &detected,
        search_dirs,
        None,
    );
    assert!(!hidden_res.enabled);
    assert_eq!(hidden_res.source, "disabled (show_logo = false)");

    // Custom logo path detects existing vs missing.
    let custom_txt = dir.join("custom.txt");
    std::fs::write(&custom_txt, "hi").unwrap();
    let custom_cfg = Config {
        logo_path: Some(custom_txt.to_string_lossy().into_owned()),
        ..Default::default()
    };
    let custom_res = describe_logo_resolution_in(
        &custom_cfg,
        &cli,
        OutputFormat::Text,
        &detected,
        search_dirs,
        None,
    );
    assert!(custom_res.enabled);
    assert!(custom_res.source.starts_with("custom ascii path ("));
    assert!(!custom_res.source.contains("(missing)"));

    let missing_cfg = Config {
        logo_path: Some(dir.join("absent.png").to_string_lossy().into_owned()),
        ..Default::default()
    };
    let missing_res = describe_logo_resolution_in(
        &missing_cfg,
        &cli,
        OutputFormat::Text,
        &detected,
        search_dirs,
        None,
    );
    assert!(missing_res.source.ends_with("(missing)"));

    // External override wins over embedded distro.
    let ext_txt = search_dir.join("fedora.txt");
    std::fs::write(&ext_txt, "fedora ascii").unwrap();
    let ext_res = describe_logo_resolution_in(
        &Config::default(),
        &cli,
        OutputFormat::Text,
        &detected,
        search_dirs,
        None,
    );
    assert_eq!(
        ext_res.source,
        format!("external ascii override ({})", ext_txt.display())
    );

    // Clean search dir uses embedded match, or tux fallback when unknown.
    let empty_dir = dir.join("empty");
    std::fs::create_dir_all(&empty_dir).unwrap();
    let empty_dirs = std::slice::from_ref(&empty_dir);
    let emb_res = describe_logo_resolution_in(
        &Config {
            ascii_only: Some(true),
            ..Default::default()
        },
        &cli,
        OutputFormat::Text,
        &detected,
        empty_dirs,
        None,
    );
    assert_eq!(emb_res.source, "embedded kinoite ascii");

    // `ascii_only = true` with an image `logo_path` ignores the image path and uses distro ASCII.
    let img_png = dir.join("custom.png");
    std::fs::write(&img_png, "not-read").unwrap();
    let ascii_over_img = describe_logo_resolution_in(
        &Config {
            ascii_only: Some(true),
            logo_path: Some(img_png.to_string_lossy().into_owned()),
            ..Default::default()
        },
        &cli,
        OutputFormat::Text,
        &detected,
        empty_dirs,
        None,
    );
    assert!(ascii_over_img.enabled);
    assert_eq!(ascii_over_img.source, "embedded kinoite ascii");

    // `show_logo = false` is overridden by `--ascii-logo` or an ASCII `--logo-path`.
    let cli_ascii = Cli::try_parse_from(["retch", "--ascii-logo"]).unwrap();
    let forced_ascii = describe_logo_resolution_in(
        &hidden_cfg,
        &cli_ascii,
        OutputFormat::Text,
        &detected,
        empty_dirs,
        None,
    );
    assert!(forced_ascii.enabled);
    assert_eq!(forced_ascii.source, "embedded kinoite ascii");

    let cli_ascii_path =
        Cli::try_parse_from(["retch", "--logo-path", custom_txt.to_str().unwrap()]).unwrap();
    let forced_path_cfg = hidden_cfg.merge_with_cli(&cli_ascii_path);
    let forced_path = describe_logo_resolution_in(
        &forced_path_cfg,
        &cli_ascii_path,
        OutputFormat::Text,
        &detected,
        empty_dirs,
        None,
    );
    assert!(forced_path.enabled);
    assert!(forced_path.source.starts_with("custom ascii path ("));

    // `--no-logo` wins even when `show_logo` wasn't set or `--ascii-logo` is off.
    let cli_no_logo = Cli::try_parse_from(["retch", "--no-logo"]).unwrap();
    let no_logo_res = describe_logo_resolution_in(
        &cli_no_logo_cfg(&hidden_cfg, &cli_no_logo),
        &cli_no_logo,
        OutputFormat::Text,
        &detected,
        empty_dirs,
        None,
    );
    assert!(!no_logo_res.enabled);
    assert_eq!(no_logo_res.source, "disabled (--no-logo)");

    fn cli_no_logo_cfg(cfg: &Config, cli: &Cli) -> Config {
        cfg.merge_with_cli(cli)
    }

    let tux_res = describe_logo_resolution_in(
        &Config::default(),
        &cli,
        OutputFormat::Text,
        &["unknown-distro".to_string()],
        empty_dirs,
        None,
    );
    assert_eq!(tux_res.source, "embedded tux fallback");

    let _ = std::fs::remove_dir_all(&dir);
}
