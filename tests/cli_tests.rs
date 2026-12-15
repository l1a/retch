// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs;
use std::process::Command;

// Helper to run retch with arguments and return output/status
fn run_retch(args: &[&str]) -> (String, String, bool) {
    let bin_path = env!("CARGO_BIN_EXE_retch");
    let output = Command::new(bin_path)
        .args(args)
        .output()
        .expect("Failed to execute retch binary");

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (stdout, stderr, output.status.success())
}

#[test]
fn test_cli_help() {
    let (stdout, stderr, success) = run_retch(&["--help"]);
    assert!(success);
    assert!(stderr.is_empty());
    assert!(stdout.contains("Usage:"));
    assert!(stdout.contains("Options:"));
    assert!(stdout.contains("--theme"));
    assert!(stdout.contains("--logo"));
    assert!(stdout.contains("-s, --short"));
    assert!(stdout.contains("-l, --long"));
    assert!(stdout.contains("-f, --full"));
}

#[test]
fn test_cli_mode_missing_arg() {
    let (_, stderr, success) = run_retch(&["--mode"]);
    assert!(!success);
    assert!(stderr.contains("error: a value is required for '--mode <MODE>' but none was supplied"));
}

#[test]
fn test_cli_version() {
    let (stdout, stderr, success) = run_retch(&["--version"]);
    assert!(success);
    assert!(stderr.is_empty());
    let current_version = env!("CARGO_PKG_VERSION");
    assert!(stdout.contains(current_version));
}

#[test]
fn test_cli_list_themes() {
    let (stdout, stderr, success) = run_retch(&["--list-themes"]);
    assert!(success);
    assert!(stderr.is_empty());
    for expected in [
        "neutral",
        "dark",
        "light",
        "catppuccin-mocha",
        "nord",
        "dracula",
        "gruvbox-dark",
        "gruvbox-light",
        "tokyo-night",
        "rose-pine",
        "everforest",
    ] {
        assert!(
            stdout.contains(expected),
            "expected {expected:?} in --list-themes output: {stdout:?}"
        );
    }
}

#[test]
fn test_cli_print_logos() {
    let (stdout, stderr, success) = run_retch(&["--print-logos"]);
    assert!(success);
    assert!(stderr.is_empty());
    for expected in [
        "AlmaLinux",
        "Alpine Linux",
        "Arch",
        "Bazzite",
        "CachyOS",
        "Debian",
        "Fedora",
        "FreeBSD",
        "Gentoo",
        "MX Linux",
        "Linux Mint",
        "Kali Linux",
        "Fedora Kinoite",
        "Rocky Linux",
        "Fedora Silverblue",
        "SteamOS",
        "Void Linux",
        "Zorin OS",
        "Garuda Linux",
        "macOS",
        "Windows",
        "Tux",
    ] {
        assert!(
            stdout.contains(expected),
            "expected {expected:?} in --print-logos output"
        );
    }
}

#[test]
fn test_cli_generate_config() {
    let (stdout, stderr, success) = run_retch(&["--generate-config"]);
    assert!(success);
    assert!(stderr.is_empty());
    assert!(stdout.contains("# Theme to use"));
    assert!(stdout.contains("# include_optional = \"themes/noctalia.toml\""));
    assert!(stdout.contains("# color = \"auto\""));
    assert!(stdout.contains("# show_logo = true"));
}

#[test]
fn test_cli_write_config_temp() {
    let temp_dir = std::env::temp_dir();
    let temp_file = temp_dir.join(format!("retch_test_config_{}.toml", std::process::id()));

    // Ensure file doesn't exist yet
    if temp_file.exists() {
        let _ = fs::remove_file(&temp_file);
    }

    let path_str = temp_file.to_str().unwrap();
    let (stdout, stderr, success) = run_retch(&["--write-config", path_str]);
    assert!(success);
    assert!(stderr.is_empty());
    assert!(stdout.contains("Wrote default config to"));

    // Verify file was written and is not empty
    assert!(temp_file.exists());
    let content = fs::read_to_string(&temp_file).unwrap();
    assert!(content.contains("# Theme to use"));

    // Clean up
    let _ = fs::remove_file(&temp_file);
}

#[test]
fn test_cli_fields_terminal_size() {
    let (stdout, stderr, success) = run_retch(&["--fields", "terminal-size"]);
    assert!(success, "stderr: {}", stderr);
    assert!(stderr.is_empty());
    // Terminal size is empty when there is no TTY (e.g. in CI/test runner).
    assert!(
        stdout.contains("Terminal Size") || stdout.trim().is_empty(),
        "unexpected output: {}",
        stdout
    );
}

#[test]
fn test_cli_fields_dns() {
    let (stdout, stderr, success) = run_retch(&["--fields", "dns"]);
    assert!(success, "stderr: {}", stderr);
    assert!(stderr.is_empty());
    assert!(
        stdout.contains("DNS"),
        "expected 'DNS' in output: {}",
        stdout
    );
}

#[test]
fn test_cli_fields_wm() {
    let (stdout, stderr, success) = run_retch(&["--fields", "wm"]);
    assert!(success, "stderr: {}", stderr);
    assert!(stderr.is_empty());
    // WM may be empty on headless CI; just verify the binary ran cleanly.
    assert!(
        stdout.contains("WM") || stdout.trim().is_empty(),
        "unexpected output: {}",
        stdout
    );
}

#[test]
fn test_cli_full_mode() {
    let (stdout, stderr, success) = run_retch(&["--full", "--no-logo"]);
    assert!(success, "stderr: {}", stderr);
    assert!(stderr.is_empty());
    // --full should always contain at minimum the OS line
    assert!(
        stdout.contains("OS"),
        "expected 'OS' in --full output: {}",
        stdout
    );
}

#[test]
fn test_cli_piped_output_no_graphical_logo() {
    // run_retch uses Command::output() which pipes stdout, so is_terminal() == false.
    // No Kitty/iTerm2/Sixel escape sequences should appear.
    let (stdout, stderr, success) = run_retch(&[]);
    assert!(success, "stderr: {}", stderr);
    assert!(
        !stdout.contains("\x1b_G"),
        "Kitty escape sequence found in piped output"
    );
    assert!(
        !stdout.contains("\x1b]1337"),
        "iTerm2 escape sequence found in piped output"
    );
}

#[test]
fn test_bench_compiles() {
    let output = Command::new("cargo")
        .args(["bench", "--no-run"])
        .output()
        .expect("Failed to run cargo bench --no-run");

    assert!(
        output.status.success(),
        "Benchmark harness failed to compile: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Guardrail against field-list drift (NOTES.md §5): every field key in the
/// single registry (`src/fields.rs`) must be documented in both the README's
/// `fields = [...]` array and the man-page source. Adding a field to the
/// registry without documenting it fails here instead of drifting silently.
#[test]
fn test_docs_cover_all_registry_fields() {
    let manifest = env!("CARGO_MANIFEST_DIR");
    let readme = fs::read_to_string(format!("{manifest}/README.md")).expect("read README.md");
    let man = fs::read_to_string(format!("{manifest}/docs/retch.1.md")).expect("read retch.1.md");

    for key in retch_cli::fields::all_keys() {
        // README lists fields quoted in the `fields = [...]` array.
        assert!(
            readme.contains(&format!("\"{key}\"")),
            "README.md is missing field key {key:?} — add it to the fields array"
        );
        // The man page lists each field as a backtick-delimited term.
        assert!(
            man.contains(&format!("`{key}`")),
            "docs/retch.1.md is missing field key {key:?} — document it under FIELDS"
        );
    }
}

/// The generated default-config field block must list every registry field, so
/// `--generate-config` / `--write-config` stay in sync with the registry.
#[test]
fn test_generated_config_covers_all_registry_fields() {
    let (stdout, _stderr, success) = run_retch(&["--generate-config"]);
    assert!(success);
    for key in retch_cli::fields::all_keys() {
        assert!(
            stdout.contains(&format!("\"{key}\"")),
            "--generate-config output missing field key: {key}"
        );
    }
}

/// Strip ANSI escape sequences so field labels can be read positionally.
///
/// Deliberately matches the whole `ESC [ ... <final byte>` form rather than SGR (`m`) only:
/// chafa opens each run with `\x1b[?25l`, and an SGR-only strip silently leaves those six
/// characters on the line — the measurement bug recorded in the 2026-08-24 session, where a
/// uniform 6-column overflow was blamed on the renderer.
fn strip_ansi(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        // Consume the introducer and everything up to the final byte (0x40..=0x7E).
        if chars.next() != Some('[') {
            continue;
        }
        for f in chars.by_ref() {
            if ('\u{40}'..='\u{7E}').contains(&f) {
                break;
            }
        }
    }
    out
}

/// Run retch with `NO_COLOR` set to `no_color` (or removed, for `None`), so the test does
/// not depend on whatever the developer's own shell exports.
fn run_retch_no_color(args: &[&str], no_color: Option<&str>) -> String {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_retch"));
    cmd.args(args);
    match no_color {
        Some(v) => cmd.env("NO_COLOR", v),
        None => cmd.env_remove("NO_COLOR"),
    };
    let output = cmd.output().expect("Failed to execute retch binary");
    assert!(output.status.success(), "retch {args:?} failed");
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Colour follows `--color` and `NO_COLOR`. Stdout is a pipe here, so `auto` means off.
///
/// Every case asserts on the same `--fields os` line, and the `always` cases are the
/// controls: they prove the line would carry escapes, so the `never`/`auto` cases cannot
/// pass merely because the field printed nothing coloured.
#[test]
fn test_color_flag_and_no_color() {
    let args = |color: &'static str| vec!["--fields", "os", "--no-logo", color];
    let has_esc = |s: &str| s.contains('\x1b');

    let forced = run_retch_no_color(&args("--color=always"), None);
    assert!(has_esc(&forced), "--color=always must colour a pipe");
    assert!(
        forced.contains("OS"),
        "control produced no OS line: {forced:?}"
    );

    let piped = run_retch_no_color(&["--fields", "os", "--no-logo"], None);
    assert!(
        !has_esc(&piped),
        "piped output is plain by default: {piped:?}"
    );
    assert!(
        piped.contains("OS:"),
        "plain output lost its content: {piped:?}"
    );
    // Plain output is exactly the coloured output with the colour removed.
    assert_eq!(piped, strip_ansi(&forced));

    assert!(!has_esc(&run_retch_no_color(&args("--color=never"), None)));
    assert!(!has_esc(&run_retch_no_color(
        &args("--color=auto"),
        Some("1")
    )));
    // `always` is an explicit request and outranks the environment.
    assert!(has_esc(&run_retch_no_color(
        &args("--color=always"),
        Some("1")
    )));
}

#[test]
fn test_help_lists_color_flag() {
    let (stdout, _, success) = run_retch(&["--help"]);
    assert!(success);
    assert!(stdout.contains("--color <WHEN>"), "{stdout}");
}

/// `Host` is the first field printed, in every mode that shows it.
///
/// Display order is the `print_line` call sequence in `display.rs` — the config `fields` array
/// is a membership test and does not reorder anything — so nothing but this test pins the
/// order. It is the same shape as the v0.9.2 `logo_column` regression: a property that held
/// only by accident for six months because nothing ever asserted it.
#[test]
fn test_host_is_listed_first() {
    for args in [
        ["--short", "--no-logo"].as_slice(),
        ["--no-logo"].as_slice(),
    ] {
        let (stdout, _, success) = run_retch(args);
        assert!(success, "retch {args:?} did not exit successfully");

        let plain = strip_ansi(&stdout);
        let first = plain
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or_else(|| panic!("retch {args:?} produced no output lines"));

        // Assert Host is actually present rather than skipping when it is absent: a check
        // that quietly passes on a missing field is a check that cannot fail.
        assert!(
            first.starts_with("Host:"),
            "expected `Host` to be the first field for {args:?}, got: {first:?}"
        );

        let host = plain.find("\nHost:").expect("Host line missing");
        let os = plain.find("\nOS:").expect("OS line missing");
        assert!(
            host < os,
            "expected Host before OS for {args:?} (host at {host}, os at {os})"
        );
    }
}

#[test]
fn test_cli_fields_filters_long_and_full_modes() {
    for mode_flag in ["--long", "--full"] {
        let (stdout, stderr, success) = run_retch(&[mode_flag, "--fields", "os", "--no-logo"]);
        assert!(
            success,
            "retch {mode_flag} --fields os failed: stderr={stderr}"
        );
        let plain = strip_ansi(&stdout);
        assert!(
            plain.contains("OS:"),
            "expected OS line for {mode_flag} --fields os: {plain:?}"
        );
        assert!(
            !plain.contains("Host:") && !plain.contains("Kernel:"),
            "{mode_flag} leaked unfiltered fields with --fields os: {plain:?}"
        );
    }
}

#[test]
fn test_config_color_and_dumb_term() {
    struct TempFile(std::path::PathBuf);
    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    let always_cfg = TempFile(
        std::env::temp_dir().join(format!("retch_color_always_{}.toml", std::process::id())),
    );
    fs::write(&always_cfg.0, "color = \"always\"\n").unwrap();
    let always_path = always_cfg.0.to_str().unwrap();

    let run_with = |args: &[&str], no_color: Option<&str>, term: Option<&str>| -> String {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_retch"));
        cmd.args(args);
        match no_color {
            Some(v) => cmd.env("NO_COLOR", v),
            None => cmd.env_remove("NO_COLOR"),
        };
        match term {
            Some(v) => cmd.env("TERM", v),
            None => cmd.env_remove("TERM"),
        };
        let out = cmd.output().expect("Failed to execute retch binary");
        assert!(
            out.status.success(),
            "retch {args:?} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).into_owned()
    };

    // `color = "always"` in config.toml forces colour into a pipe and overrides NO_COLOR + TERM=dumb.
    let forced = run_with(
        &["--config", always_path, "--fields", "os", "--no-logo"],
        Some("1"),
        Some("dumb"),
    );
    assert!(
        forced.contains('\x1b'),
        "config color=always must emit ANSI escapes: {forced:?}"
    );
    assert!(forced.contains("OS"), "{forced:?}");

    // CLI `--color=never` overrides `color = "always"` in config.toml.
    let cli_never = run_with(
        &[
            "--config",
            always_path,
            "--color=never",
            "--fields",
            "os",
            "--no-logo",
        ],
        None,
        Some("xterm-256color"),
    );
    assert!(
        !cli_never.contains('\x1b'),
        "CLI --color=never must override config color=always: {cli_never:?}"
    );

    // `color = "never"` in config.toml disables colour unless CLI passes `--color=always`.
    let never_cfg = TempFile(
        std::env::temp_dir().join(format!("retch_color_never_{}.toml", std::process::id())),
    );
    fs::write(&never_cfg.0, "color = \"never\"\n").unwrap();
    let never_path = never_cfg.0.to_str().unwrap();

    let cfg_never = run_with(
        &["--config", never_path, "--fields", "os", "--no-logo"],
        None,
        Some("xterm-256color"),
    );
    assert!(!cfg_never.contains('\x1b'), "{cfg_never:?}");

    let cli_always = run_with(
        &[
            "--config",
            never_path,
            "--color=always",
            "--fields",
            "os",
            "--no-logo",
        ],
        Some("1"),
        Some("dumb"),
    );
    assert!(
        cli_always.contains('\x1b'),
        "CLI --color=always must override config color=never: {cli_always:?}"
    );
}

#[test]
fn test_cli_include_optional_and_theme_override() {
    struct TempDir(std::path::PathBuf);
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    let dir =
        TempDir(std::env::temp_dir().join(format!("retch_cli_include_opt_{}", std::process::id())));
    let _ = fs::remove_dir_all(&dir.0);
    fs::create_dir_all(dir.0.join("themes")).unwrap();

    let cfg_path = dir.0.join("config.toml");
    let theme_path = dir.0.join("themes/noctalia.toml");
    fs::write(&cfg_path, "include_optional = \"themes/noctalia.toml\"\n").unwrap();
    fs::write(
        &theme_path,
        "theme = \"custom\"\n[custom_theme]\nlabel_color = \"#123456\"\nvalue_color = \"#abcdef\"\n",
    )
    .unwrap();
    let cfg_str = cfg_path.to_str().unwrap();

    // Optional include applies custom_theme (#123456 -> 18;52;86).
    let (stdout, stderr, ok) = run_retch(&[
        "--config",
        cfg_str,
        "--color=always",
        "--fields",
        "os",
        "--no-logo",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(
        stdout.contains("\x1b[38;2;18;52;86m"),
        "expected custom label color #123456 in {stdout:?}"
    );

    // Explicit --theme solarized-dark overrides [custom_theme] (#268bd2 -> 38;139;210).
    let (stdout, stderr, ok) = run_retch(&[
        "--config",
        cfg_str,
        "--theme",
        "solarized-dark",
        "--color=always",
        "--fields",
        "os",
        "--no-logo",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(
        stdout.contains("\x1b[38;2;38;139;210m"),
        "expected solarized-dark label color #268bd2 in {stdout:?}"
    );
    assert!(
        !stdout.contains("\x1b[38;2;18;52;86m"),
        "custom_theme should not clobber --theme solarized-dark: {stdout:?}"
    );

    // Explicit --theme custom still uses included [custom_theme].
    let (stdout, stderr, ok) = run_retch(&[
        "--config",
        cfg_str,
        "--theme",
        "custom",
        "--color=always",
        "--fields",
        "os",
        "--no-logo",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(
        stdout.contains("\x1b[38;2;18;52;86m"),
        "expected --theme custom to retain custom label color: {stdout:?}"
    );

    // Removing the optional include file falls back cleanly without errors.
    fs::remove_file(&theme_path).unwrap();
    let (stdout, stderr, ok) = run_retch(&[
        "--config",
        cfg_str,
        "--color=always",
        "--fields",
        "os",
        "--no-logo",
    ]);
    assert!(
        ok,
        "missing optional include should succeed, stderr: {stderr}"
    );
    assert!(stderr.is_empty(), "expected empty stderr, got: {stderr}");
    assert!(
        !stdout.contains("\x1b[38;2;18;52;86m"),
        "deleted optional include color should not appear: {stdout:?}"
    );

    // Missing required include fails loudly and names the missing path.
    let req_cfg = dir.0.join("req_config.toml");
    fs::write(&req_cfg, "include = \"missing_required.toml\"\n").unwrap();
    let (_, stderr, ok) = run_retch(&[
        "--config",
        req_cfg.to_str().unwrap(),
        "--fields",
        "os",
        "--no-logo",
    ]);
    assert!(!ok, "missing required include must fail");
    assert!(
        stderr.contains("missing_required.toml"),
        "expected missing path in stderr, got: {stderr}"
    );
}

#[test]
fn test_cli_mode_flags_conflicts_and_config_override() {
    struct TempFile(std::path::PathBuf);
    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    // --mode short matches --short output fields.
    let (short_out, stderr, ok) = run_retch(&["--short", "--no-logo"]);
    assert!(ok, "stderr: {stderr}");
    let (mode_short_out, stderr, ok) = run_retch(&["--mode", "short", "--no-logo"]);
    assert!(ok, "stderr: {stderr}");
    assert!(mode_short_out.contains("Host:") && mode_short_out.contains("OS:"));
    assert!(!mode_short_out.contains("Motherboard:"));
    assert_eq!(short_out.lines().count(), mode_short_out.lines().count());

    // --mode default behaves like standard mode (includes Motherboard, excludes BIOS).
    let (mode_default_out, stderr, ok) = run_retch(&["--mode", "default", "--no-logo"]);
    assert!(ok, "stderr: {stderr}");
    assert!(mode_default_out.contains("CPU Cache:") || mode_default_out.contains("Uptime:"));
    assert!(!mode_default_out.contains("BIOS:"));

    // Invalid --mode fails cleanly.
    let (_, _, ok) = run_retch(&["--mode", "bogus"]);
    assert!(!ok);

    // --mode conflicts with --short/--long/--full.
    let (_, _, ok) = run_retch(&["--mode", "short", "--long"]);
    assert!(!ok);

    // Config `mode = "short"` applies by default and is overridden by CLI `--mode standard`.
    let cfg =
        TempFile(std::env::temp_dir().join(format!("retch_cli_mode_{}.toml", std::process::id())));
    fs::write(&cfg.0, "mode = \"short\"\n").unwrap();
    let cfg_path = cfg.0.to_str().unwrap();

    let (cfg_short_out, stderr, ok) = run_retch(&["--config", cfg_path, "--no-logo"]);
    assert!(ok, "stderr: {stderr}");
    assert!(!cfg_short_out.contains("Uptime:"));

    let (cli_override_out, stderr, ok) =
        run_retch(&["--config", cfg_path, "--mode", "standard", "--no-logo"]);
    assert!(ok, "stderr: {stderr}");
    assert!(cli_override_out.contains("Uptime:"));
}

#[test]
fn test_cli_exclude_fields_and_config_exclude_fields() {
    struct TempFile(std::path::PathBuf);
    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    let (stdout, stderr, ok) =
        run_retch(&["--short", "--exclude-fields", "net,disk,host", "--no-logo"]);
    assert!(ok, "stderr: {stderr}");
    let plain = strip_ansi(&stdout);
    assert!(plain.contains("OS:"));
    assert!(!plain.contains("Host:"));
    assert!(!plain.contains("Disk:"));
    assert!(!plain.contains("Net:"));

    // Config exclude_fields filters mode output, but explicit CLI --fields ignores config.exclude_fields.
    let cfg = TempFile(
        std::env::temp_dir().join(format!("retch_cli_exclude_{}.toml", std::process::id())),
    );
    fs::write(
        &cfg.0,
        "mode = \"short\"\nexclude_fields = [\"host\", \"disk\"]\n",
    )
    .unwrap();
    let cfg_path = cfg.0.to_str().unwrap();

    let (cfg_out, stderr, ok) = run_retch(&["--config", cfg_path, "--no-logo"]);
    assert!(ok, "stderr: {stderr}");
    let plain_cfg = strip_ansi(&cfg_out);
    assert!(!plain_cfg.contains("Host:"));
    assert!(!plain_cfg.contains("Disk:"));
    assert!(plain_cfg.contains("OS:"));

    let (explicit_out, stderr, ok) =
        run_retch(&["--config", cfg_path, "--fields", "os,host", "--no-logo"]);
    assert!(ok, "stderr: {stderr}");
    let plain_explicit = strip_ansi(&explicit_out);
    assert!(plain_explicit.contains("OS:"));
    assert!(plain_explicit.contains("Host:"));
}

#[test]
fn test_cli_and_config_custom_field_order() {
    struct TempFile(std::path::PathBuf);
    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    let (stdout, stderr, ok) = run_retch(&["--fields", "os,host", "--no-logo"]);
    assert!(ok, "stderr: {stderr}");
    let plain = strip_ansi(&stdout);
    let os_idx = plain.find("OS:").expect("OS missing");
    let host_idx = plain.find("Host:").expect("Host missing");
    assert!(
        os_idx < host_idx,
        "expected OS before Host in --fields os,host: {plain:?}"
    );

    let cfg =
        TempFile(std::env::temp_dir().join(format!("retch_cli_order_{}.toml", std::process::id())));
    fs::write(&cfg.0, "fields = [\"os\", \"host\"]\n").unwrap();
    let (cfg_out, stderr, ok) = run_retch(&["--config", cfg.0.to_str().unwrap(), "--no-logo"]);
    assert!(ok, "stderr: {stderr}");
    let plain_cfg = strip_ansi(&cfg_out);
    let os_idx = plain_cfg.find("OS:").expect("OS missing");
    let host_idx = plain_cfg.find("Host:").expect("Host missing");
    assert!(
        os_idx < host_idx,
        "expected OS before Host in config fields: {plain_cfg:?}"
    );
}

#[test]
fn test_cli_json_output_and_filtering() {
    let (stdout, stderr, ok) = run_retch(&[
        "--short",
        "--json",
        "--color=always",
        "--exclude-fields",
        "disk",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stderr.is_empty());
    assert!(
        !stdout.contains('\x1b'),
        "ANSI escapes must not appear in --json output: {stdout:?}"
    );

    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    let obj = parsed.as_object().expect("top-level JSON object");
    assert!(obj.contains_key("os"));
    assert!(obj.contains_key("cpu"));
    assert!(!obj.contains_key("disk"));
    assert!(!obj.contains_key("bios"));

    // Custom --fields filtering + user field + preserved JSON key order.
    let output = Command::new(env!("CARGO_BIN_EXE_retch"))
        .env("USER", "ci_test_user")
        .env("USERNAME", "ci_test_user")
        .env("LOGNAME", "ci_test_user")
        .args(["--json", "--fields", "os,user"])
        .output()
        .expect("Failed to execute retch binary");
    assert!(output.status.success());
    let json_os_first = String::from_utf8(output.stdout).expect("valid UTF-8");
    let os_idx = json_os_first.find("\"os\":").expect("os key missing");
    let user_idx = json_os_first.find("\"user\":").expect("user key missing");
    assert!(
        os_idx < user_idx,
        "expected \"os\" before \"user\" in --json --fields os,user: {json_os_first}"
    );
    let parsed: serde_json::Value =
        serde_json::from_str(&json_os_first).expect("valid JSON with --fields");
    let obj = parsed.as_object().unwrap();
    assert_eq!(
        obj.get("user").and_then(|v| v.as_str()),
        Some("ci_test_user")
    );
    assert!(obj.contains_key("os"));
    assert_eq!(obj.len(), 2);

    let rev_output = Command::new(env!("CARGO_BIN_EXE_retch"))
        .env("USER", "ci_test_user")
        .env("USERNAME", "ci_test_user")
        .env("LOGNAME", "ci_test_user")
        .args(["--json", "--fields", "user,os"])
        .output()
        .expect("Failed to execute retch binary");
    assert!(rev_output.status.success());
    let json_user_first = String::from_utf8(rev_output.stdout).expect("valid UTF-8");
    let user_idx = json_user_first.find("\"user\":").expect("user key missing");
    let os_idx = json_user_first.find("\"os\":").expect("os key missing");
    assert!(
        user_idx < os_idx,
        "expected \"user\" before \"os\" in --json --fields user,os: {json_user_first}"
    );
}

#[test]
fn test_cli_list_fields_covers_registry() {
    let (stdout, stderr, ok) = run_retch(&["--list-fields"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stderr.is_empty());
    for key in retch_cli::fields::all_keys() {
        assert!(
            stdout.contains(key),
            "--list-fields output missing key {key:?}"
        );
    }
}

#[test]
fn test_cli_timing_flag_emits_without_env() {
    let output = Command::new(env!("CARGO_BIN_EXE_retch"))
        .env_remove("RETCH_TIMING")
        .args(["--timing", "--fields", "os", "--no-logo"])
        .output()
        .expect("Failed to execute retch binary");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stdout.contains("OS:"));
    assert!(
        stderr.contains("retch-timing"),
        "expected retch-timing on stderr, got: {stderr:?}"
    );
}

struct TempPhase2Config(std::path::PathBuf);

impl TempPhase2Config {
    fn write(stem: &str, contents: &str) -> Self {
        let path = std::env::temp_dir().join(format!("{stem}_{}.toml", std::process::id()));
        fs::write(&path, contents).expect("write temp config");
        Self(path)
    }

    fn as_str(&self) -> &str {
        self.0.to_str().expect("valid UTF-8 config path")
    }
}

impl Drop for TempPhase2Config {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn assert_offline_json_output(stdout: &str) {
    let parsed: serde_json::Value = serde_json::from_str(stdout).expect("valid JSON");
    let obj = parsed.as_object().unwrap();
    assert!(obj.contains_key("os"));
    assert!(!obj.contains_key("public-ip"));
    assert!(!obj.contains_key("weather"));
}

fn assert_private_json_with_args(args: &[&str], context: &str) {
    let output = Command::new(env!("CARGO_BIN_EXE_retch"))
        .env("USER", "ci_test_user")
        .env("USERNAME", "ci_test_user")
        .env("LOGNAME", "ci_test_user")
        .args(args)
        .output()
        .expect("Failed to execute retch binary");
    assert!(
        output.status.success(),
        "retch ({context}) failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        output.stderr.is_empty(),
        "unexpected stderr under {context}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let parsed: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("valid redacted JSON");
    let obj = parsed.as_object().unwrap();
    assert_eq!(obj.get("host").and_then(|v| v.as_str()), Some("<redacted>"));
    assert_eq!(obj.get("user").and_then(|v| v.as_str()), Some("<redacted>"));
    assert!(!obj.contains_key("public-ip"));
    assert!(!obj.contains_key("dns"));
    assert!(!obj.contains_key("domain"));
    assert!(obj.contains_key("os"));
    if let Some(nets) = obj.get("net").and_then(|v| v.as_array()) {
        for entry in nets {
            let line = entry["line"].as_str().unwrap();
            assert!(
                line.contains("(<redacted>)") || !line.contains(" ("),
                "unredacted IP in net line under {context}: {line:?}"
            );
        }
    }
}

#[test]
fn test_cli_offline_skips_network_fields() {
    let (stdout, stderr, ok) = run_retch(&[
        "--offline",
        "--full",
        "--fields",
        "os,public-ip,weather",
        "--json",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stderr.is_empty());
    assert_offline_json_output(&stdout);
}

#[test]
fn test_cli_offline_config_file() {
    let cfg = TempPhase2Config::write("retch_cli_offline_cfg", "offline = true\n");
    let (stdout, stderr, ok) = run_retch(&[
        "--config",
        cfg.as_str(),
        "--full",
        "--fields",
        "os,public-ip,weather",
        "--json",
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stderr.is_empty());
    assert_offline_json_output(&stdout);
}

#[test]
fn test_cli_private_and_redact_alias() {
    for flag in ["--private", "--redact"] {
        assert_private_json_with_args(
            &[
                flag,
                "--json",
                "--fields",
                "host,user,net,public-ip,dns,domain,os",
            ],
            flag,
        );
    }
}

#[test]
fn test_cli_private_config_file() {
    let cfg = TempPhase2Config::write("retch_cli_private_cfg", "private = true\n");
    assert_private_json_with_args(
        &[
            "--config",
            cfg.as_str(),
            "--json",
            "--fields",
            "host,user,net,public-ip,dns,domain,os",
        ],
        "config private = true",
    );
}

#[test]
fn test_cli_temp_unit_and_config() {
    struct TempFile(std::path::PathBuf);
    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    let (stdout, stderr, ok) =
        run_retch(&["--temp-unit", "fahrenheit", "--fields", "temp", "--json"]);
    assert!(ok, "stderr: {stderr}");
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    if let Some(temps) = parsed.get("temp").and_then(|v| v.as_array()) {
        for item in temps {
            let s = item.as_str().unwrap();
            assert!(s.ends_with("°F"), "expected °F reading, got: {s:?}");
            assert!(!s.ends_with("°C"), "unexpected °C reading: {s:?}");
        }
    }

    let cfg = TempFile(
        std::env::temp_dir().join(format!("retch_cli_temp_unit_{}.toml", std::process::id())),
    );
    fs::write(&cfg.0, "temp_unit = \"fahrenheit\"\n").unwrap();
    let (cfg_out, stderr, ok) = run_retch(&[
        "--config",
        cfg.0.to_str().unwrap(),
        "--fields",
        "temp",
        "--json",
    ]);
    assert!(ok, "stderr: {stderr}");
    let cfg_parsed: serde_json::Value = serde_json::from_str(&cfg_out).expect("valid config JSON");
    if let Some(temps) = cfg_parsed.get("temp").and_then(|v| v.as_array()) {
        for item in temps {
            let s = item.as_str().unwrap();
            assert!(s.ends_with("°F"), "expected config °F reading, got: {s:?}");
        }
    }

    let (_, _, ok) = run_retch(&["--temp-unit", "kelvin"]);
    assert!(!ok, "invalid --temp-unit should fail");
}

#[test]
fn test_cli_watch_rejects_invalid_intervals() {
    for bad in ["0", "-1", "0.1", "1e20"] {
        let (_, stderr, ok) = run_retch(&["--watch", bad]);
        assert!(!ok, "--watch {bad} should fail");
        assert!(
            stderr.contains("watch interval must be"),
            "expected interval error for --watch {bad}, got: {stderr:?}"
        );
    }
}

#[test]
fn test_cli_colors_field_terminal_and_json() {
    let (stdout, stderr, ok) = run_retch(&["--fields", "colors", "--color", "always", "--no-logo"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stderr.is_empty(), "unexpected stderr: {stderr:?}");
    assert!(
        stdout.contains("Colors"),
        "missing Colors label: {stdout:?}"
    );
    assert!(
        stdout.contains("\x1b[30m███") && stdout.contains("\x1b[97m███"),
        "missing ANSI swatch sequences: {stdout:?}"
    );

    let (plain, plain_err, plain_ok) =
        run_retch(&["--fields", "colors", "--color", "never", "--no-logo"]);
    assert!(plain_ok, "stderr: {plain_err}");
    assert!(
        plain.contains("Colors: ███"),
        "missing stripped Colors row: {plain:?}"
    );

    let (json_out, json_err, json_ok) = run_retch(&["--fields", "colors", "--json"]);
    assert!(json_ok, "stderr: {json_err}");
    let parsed: serde_json::Value = serde_json::from_str(&json_out).expect("valid colors JSON");
    let colors = parsed
        .get("colors")
        .and_then(|v| v.as_array())
        .expect("expected colors array in JSON output");
    assert_eq!(colors.len(), 16);
}

#[test]
fn test_cli_bars_flag_and_config() {
    let (stdout, stderr, ok) = run_retch(&["--fields", "memory,cpu-usage", "--bars", "--no-logo"]);
    assert!(ok, "stderr: {stderr}");
    assert!(stderr.is_empty(), "unexpected stderr: {stderr:?}");
    assert!(
        stdout.contains('[') && (stdout.contains('█') || stdout.contains('░')),
        "expected progress bar glyphs with --bars: {stdout:?}"
    );

    let cfg = TempPhase2Config::write("retch_cli_bars_cfg", "show_bars = true\n");
    let (cfg_out, cfg_err, cfg_ok) = run_retch(&[
        "--config",
        cfg.as_str(),
        "--fields",
        "memory,cpu-usage",
        "--no-logo",
    ]);
    assert!(cfg_ok, "stderr: {cfg_err}");
    assert!(
        cfg_out.contains('[') && (cfg_out.contains('█') || cfg_out.contains('░')),
        "expected progress bar glyphs with config show_bars = true: {cfg_out:?}"
    );
}

#[test]
fn test_cli_custom_logo_path_and_errors() {
    struct TempLogoDir(std::path::PathBuf);
    impl Drop for TempLogoDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    let dir = TempLogoDir(
        std::env::temp_dir().join(format!("retch_cli_custom_logo_dir_{}", std::process::id())),
    );
    let _ = fs::remove_dir_all(&dir.0);
    fs::create_dir_all(&dir.0).expect("create temp logo dir");

    let logo_path = dir.0.join("custom.txt");
    fs::write(&logo_path, "CUSTOM_CLI_LINE_1\nCUSTOM_CLI_LINE_2\n").expect("write custom logo");
    let logo_str = logo_path.to_str().expect("valid UTF-8 logo path");

    // Passing ASCII --logo-path on CLI displays custom ASCII art even without --ascii-logo or TTY.
    let (stdout, stderr, ok) = run_retch(&["--short", "--fields", "os", "--logo-path", logo_str]);
    assert!(ok, "stderr: {stderr}");
    assert!(
        stdout.contains("CUSTOM_CLI_LINE_1") && stdout.contains("CUSTOM_CLI_LINE_2"),
        "expected custom ASCII logo output: {stdout:?}"
    );

    // Relative logo_path in config resolves against the config file's directory, not CWD.
    let cfg_path = dir.0.join("config.toml");
    fs::write(&cfg_path, "logo_path = 'custom.txt'\n").expect("write config");
    let (cfg_out, cfg_err, cfg_ok) = run_retch(&[
        "--config",
        cfg_path.to_str().unwrap(),
        "--short",
        "--fields",
        "os",
        "--ascii-logo",
    ]);
    assert!(cfg_ok, "stderr: {cfg_err}");
    assert!(
        cfg_out.contains("CUSTOM_CLI_LINE_1"),
        "expected config-relative custom ASCII logo output: {cfg_out:?}"
    );

    // Non-existent ASCII --logo-path must fail cleanly rather than falling back silently.
    let missing = dir.0.join("missing.txt");
    let (_, missing_err, missing_ok) = run_retch(&[
        "--short",
        "--fields",
        "os",
        "--logo-path",
        missing.to_str().unwrap(),
    ]);
    assert!(!missing_ok, "missing ASCII --logo-path should fail");
    assert!(!missing_err.is_empty(), "expected error message on stderr");

    // Piped image --logo-path must stay TTY-gated and never dump Kitty/image escapes.
    let png_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/logos/alpine.png");
    let output = Command::new(env!("CARGO_BIN_EXE_retch"))
        .env("KITTY_WINDOW_ID", "1")
        .env("TERM", "xterm-kitty")
        .args([
            "--short",
            "--fields",
            "os",
            "--logo-path",
            png_path.to_str().unwrap(),
        ])
        .output()
        .expect("run piped image logo_path");
    assert!(
        output.status.success(),
        "piped image --logo-path failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let piped_stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        !piped_stdout.contains("\x1b_G"),
        "piped image --logo-path leaked Kitty graphics escape sequences: {piped_stdout:?}"
    );

    // ASCII mode (--ascii-logo) must ignore a configured custom image logo_path rather than
    // failing on missing/unreadable image files, falling back to the ASCII distro logo cleanly.
    let missing_img_cfg = dir.0.join("missing_img_cfg.toml");
    fs::write(&missing_img_cfg, "logo_path = 'missing.png'\n").expect("write missing image cfg");
    let (ascii_out, ascii_err, ascii_ok) = run_retch(&[
        "--config",
        missing_img_cfg.to_str().unwrap(),
        "--short",
        "--fields",
        "os",
        "--ascii-logo",
        "--logo",
        "alpine",
    ]);
    assert!(
        ascii_ok,
        "ASCII mode with missing image logo_path failed: {ascii_err}"
    );
    assert!(
        ascii_out.contains("OS:"),
        "expected ASCII fallback output: {ascii_out:?}"
    );
}

#[test]
fn test_cli_logo_position_flag_and_config() {
    for pos in ["left", "top"] {
        let (stdout, stderr, ok) = run_retch(&[
            "--short",
            "--ascii-logo",
            "--logo",
            "alpine",
            "--logo-position",
            pos,
        ]);
        assert!(ok, "--logo-position {pos} failed: {stderr}");
        assert!(
            stdout.contains("OS:"),
            "missing system info output for --logo-position {pos}: {stdout:?}"
        );
    }

    let cfg = TempPhase2Config::write("retch_cli_logo_pos_cfg", "logo_position = \"top\"\n");
    let (cfg_out, cfg_err, cfg_ok) = run_retch(&[
        "--config",
        cfg.as_str(),
        "--short",
        "--ascii-logo",
        "--logo",
        "alpine",
    ]);
    assert!(cfg_ok, "config logo_position failed: {cfg_err}");
    assert!(cfg_out.contains("OS:"), "missing output: {cfg_out:?}");

    let (_, bad_err, bad_ok) = run_retch(&["--logo-position", "bottom"]);
    assert!(!bad_ok, "invalid --logo-position should fail");
    assert!(!bad_err.is_empty());
}

#[test]
fn test_cli_virtualization_security_and_silverblue_logo() {
    let (stdout, stderr, ok) = run_retch(&["--fields", "os,virt,security", "--json"]);
    assert!(ok, "--fields os,virt,security --json failed: {stderr}");
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    assert!(
        parsed.get("os").is_some(),
        "missing os key in JSON: {stdout}"
    );

    let (sb_out, sb_err, sb_ok) = run_retch(&[
        "--short",
        "--fields",
        "os",
        "--ascii-logo",
        "--logo",
        "silverblue",
    ]);
    assert!(sb_ok, "silverblue logo failed: {sb_err}");
    assert!(
        sb_out.contains("XXXXX"),
        "expected distinct ostree tree art in silverblue ASCII logo: {sb_out:?}"
    );
}

#[test]
fn test_cli_kinoite_logo_and_list_distros() {
    let (list_out, list_err, list_ok) = run_retch(&["--list-distros"]);
    assert!(list_ok, "--list-distros failed: {list_err}");
    assert!(list_err.is_empty());
    assert!(
        list_out.contains("kinoite (Fedora Kinoite)"),
        "missing kinoite in --list-distros: {list_out:?}"
    );
    assert!(
        list_out.contains("silverblue (Fedora Silverblue)"),
        "missing silverblue in --list-distros: {list_out:?}"
    );

    let (kn_out, kn_err, kn_ok) = run_retch(&[
        "--short",
        "--fields",
        "os",
        "--ascii-logo",
        "--logo",
        "kinoite",
    ]);
    assert!(kn_ok, "kinoite logo failed: {kn_err}");
    assert!(
        kn_out.contains("looooool"),
        "expected Kinoite ASCII art in --logo kinoite output: {kn_out:?}"
    );

    let (alias_out, alias_err, alias_ok) = run_retch(&[
        "--short",
        "--fields",
        "os",
        "--ascii-logo",
        "--logo",
        "fedora-kinoite",
    ]);
    assert!(alias_ok, "fedora-kinoite logo failed: {alias_err}");
    assert_eq!(alias_out, kn_out, "fedora-kinoite alias output mismatch");
}

#[test]
fn test_cli_datetime_top_codec_and_retch_logo() {
    let (stdout, stderr, ok) = run_retch(&["--fields", "os,datetime,top,codec", "--json"]);
    assert!(ok, "--fields os,datetime,top,codec --json failed: {stderr}");
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    assert!(
        parsed.get("os").is_some(),
        "missing os key in JSON: {stdout}"
    );
    let dt = parsed
        .get("datetime")
        .and_then(|v| v.as_str())
        .expect("missing datetime string in JSON");
    assert!(
        dt.len() >= 19 && dt.contains('-') && dt.contains(':'),
        "unexpected datetime format: {dt:?}"
    );

    let (retch_out, retch_err, retch_ok) = run_retch(&[
        "--short",
        "--fields",
        "os",
        "--ascii-logo",
        "--logo",
        "retch",
    ]);
    assert!(retch_ok, "retch logo failed: {retch_err}");
    assert!(
        retch_out.contains("#############"),
        "expected retch brand ASCII art in --logo retch output: {retch_out:?}"
    );
}

#[test]
fn test_tldr_page_conforms_to_tldr_pages_style() {
    let raw = std::fs::read("docs/retch.md").expect("read docs/retch.md");
    assert!(
        !raw.contains(&b'\r'),
        "docs/retch.md must use pure LF line endings"
    );
    let content = std::str::from_utf8(&raw).expect("docs/retch.md must be valid UTF-8");
    let lines: Vec<&str> = content.lines().collect();
    assert_eq!(lines.first().copied(), Some("# retch"));
    assert_eq!(lines.get(1).copied(), Some(""));

    let mut header_end = 2usize;
    while header_end < lines.len() && lines[header_end].starts_with("> ") {
        let line = lines[header_end];
        assert!(
            line.ends_with('.'),
            "tldr header line must end with a period: {line:?}"
        );
        header_end += 1;
    }
    assert!(
        header_end >= 4
            && lines[header_end - 1] == "> More information: <https://github.com/l1a/retch>.",
        "missing canonical More information blockquote in docs/retch.md"
    );

    let mut idx = header_end;
    let mut examples = 0usize;
    while idx < lines.len() {
        assert_eq!(
            lines[idx],
            "",
            "expected blank line before example at line {}: {:?}",
            idx + 1,
            lines[idx]
        );
        let desc = lines.get(idx + 1).expect("expected example description");
        assert!(
            desc.starts_with("- ") && desc.ends_with(':'),
            "tldr example description must start with '- ' and end with ':': {desc:?}"
        );
        let first_char = desc[2..].chars().next().expect("non-empty description");
        assert!(
            first_char.is_ascii_uppercase(),
            "tldr example description must start with uppercase: {desc:?}"
        );
        assert_eq!(
            lines.get(idx + 2).copied(),
            Some(""),
            "expected blank line between description and command at line {}",
            idx + 3
        );
        let cmd = lines.get(idx + 3).expect("expected example command");
        assert!(
            cmd.starts_with('`') && cmd.ends_with('`') && cmd.len() > 2,
            "tldr command must be wrapped in single backticks: {cmd:?}"
        );
        examples += 1;
        idx += 4;
    }

    assert!(
        (1..=8).contains(&examples),
        "tldr-pages allows 1..=8 examples, found {examples}"
    );
}

#[test]
fn test_cli_power_profile_and_gpu_usage() {
    let (stdout, stderr, ok) = run_retch(&["--fields", "os,power,vram", "--json"]);
    assert!(ok, "--fields os,power,vram --json failed: {stderr}");
    assert!(stderr.is_empty(), "unexpected stderr: {stderr:?}");
    let parsed: serde_json::Value = serde_json::from_str(&stdout).expect("valid JSON");
    assert!(
        parsed.get("os").is_some(),
        "missing os key in JSON: {stdout}"
    );

    let (bars_out, bars_err, bars_ok) = run_retch(&[
        "--fields",
        "os,gpu-usage,power-profile",
        "--bars",
        "--no-logo",
    ]);
    assert!(
        bars_ok,
        "--fields gpu-usage,power-profile failed: {bars_err}"
    );
    assert!(bars_out.contains("OS:"), "missing OS line: {bars_out:?}");
}

#[test]
fn test_cli_markdown_jsonl_and_sections_output() {
    let (md_out, md_err, md_ok) = run_retch(&["--markdown", "--short", "--sections", "--private"]);
    assert!(md_ok, "--markdown failed: {md_err}");
    assert!(md_err.is_empty(), "unexpected stderr: {md_err:?}");
    assert!(!md_out.contains('\x1b'), "ANSI escape in markdown output");
    assert!(md_out.contains("### System\n\n| Field | Value |\n| --- | --- |"));
    assert!(md_out.contains("| OS |"));

    let (jsonl_out, jsonl_err, jsonl_ok) = run_retch(&["--format", "jsonl", "--short"]);
    assert!(jsonl_ok, "--format jsonl failed: {jsonl_err}");
    assert!(jsonl_err.is_empty(), "unexpected stderr: {jsonl_err:?}");
    let trimmed = jsonl_out.trim_end_matches('\n');
    assert!(
        !trimmed.contains('\n'),
        "--format jsonl must be single-line: {jsonl_out:?}"
    );
    let parsed: serde_json::Value = serde_json::from_str(trimmed).expect("valid compact JSON");
    assert!(parsed.get("os").is_some());

    let (sec_out, sec_err, sec_ok) =
        run_retch(&["--short", "--sections", "--no-logo", "--color=never"]);
    assert!(sec_ok, "--sections failed: {sec_err}");
    assert!(sec_err.is_empty(), "unexpected stderr: {sec_err:?}");
    assert!(sec_out.contains("── System ──"));
    assert!(sec_out.contains("── Hardware ──"));
    assert!(!sec_out.contains("── Power ──"));
}

#[test]
fn test_cli_config_format_and_sections_keys() {
    struct TempFile(std::path::PathBuf);
    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    let md_cfg = TempFile(
        std::env::temp_dir().join(format!("retch_cfg_fmt_md_{}.toml", std::process::id())),
    );
    fs::write(&md_cfg.0, "format = \"markdown\"\nsections = true\n").unwrap();
    let cfg_path = md_cfg.0.to_str().unwrap();

    // Config sets both `format = "markdown"` and `sections = true`.
    let (md_out, md_err, md_ok) = run_retch(&["--config", cfg_path, "--short"]);
    assert!(md_ok, "config format=markdown failed: {md_err}");
    assert!(md_err.is_empty(), "unexpected stderr: {md_err:?}");
    assert!(md_out.contains("### System\n\n| Field | Value |\n| --- | --- |"));
    assert!(md_out.contains("| OS |"));

    // CLI `--format jsonl` overrides `config.format`.
    let (jsonl_out, jsonl_err, jsonl_ok) =
        run_retch(&["--config", cfg_path, "--format", "jsonl", "--short"]);
    assert!(jsonl_ok, "--format jsonl override failed: {jsonl_err}");
    assert!(jsonl_err.is_empty(), "unexpected stderr: {jsonl_err:?}");
    let trimmed = jsonl_out.trim_end_matches('\n');
    assert!(!trimmed.contains('\n'), "expected single-line JSONL");
    let parsed: serde_json::Value = serde_json::from_str(trimmed).expect("valid compact JSON");
    assert!(parsed.get("os").is_some());

    // Config `sections = true` alone enables section dividers in text output.
    let text_cfg = TempFile(
        std::env::temp_dir().join(format!("retch_cfg_sec_text_{}.toml", std::process::id())),
    );
    fs::write(&text_cfg.0, "sections = true\n").unwrap();
    let (sec_out, sec_err, sec_ok) = run_retch(&[
        "--config",
        text_cfg.0.to_str().unwrap(),
        "--short",
        "--no-logo",
        "--color=never",
    ]);
    assert!(sec_ok, "config sections=true text failed: {sec_err}");
    assert!(sec_err.is_empty(), "unexpected stderr: {sec_err:?}");
    assert!(sec_out.contains("── System ──"));
    assert!(sec_out.contains("── Hardware ──"));
}

#[test]
fn test_cli_unknown_field_and_config_key_warnings_are_nonfatal() {
    struct TempFile(std::path::PathBuf);
    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    let cfg =
        TempFile(std::env::temp_dir().join(format!("retch_warn_test_{}.toml", std::process::id())));
    fs::write(
        &cfg.0,
        "them = \"neutral\"\nfields = [\"kernal\"]\n\n[custom_theme]\nlabel_colr = \"cyan\"\n",
    )
    .unwrap();

    let (out, err, ok) = run_retch(&[
        "--config",
        cfg.0.to_str().unwrap(),
        "--fields",
        "cpy,os",
        "--exclude-fields",
        "memry",
        "--json",
    ]);
    assert!(ok, "warnings must remain non-fatal; stderr: {err}");
    let parsed: serde_json::Value = serde_json::from_str(&out).expect("valid JSON on stdout");
    assert!(parsed.get("os").is_some());
    assert!(err.contains("unknown config key \"them\" (did you mean 'theme'?)"));
    assert!(err.contains("unknown [custom_theme] key \"label_colr\" (did you mean 'label_color'?)"));
    assert!(err.contains("unknown field \"cpy\" in --fields (did you mean 'cpu'?)"));
    assert!(err.contains("unknown field \"memry\" in --exclude-fields (did you mean 'memory'?)"));
    assert!(err.contains("unknown field \"kernal\" in config.fields (did you mean 'kernel'?)"));
    // `--fields` values must not be re-warned as `config.fields`.
    assert!(!err.contains("\"cpy\" in config.fields"));
}

#[test]
fn test_cli_xdg_logo_discovery_and_overrides() {
    struct TempDir(std::path::PathBuf);
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    let root =
        TempDir(std::env::temp_dir().join(format!("retch_cli_xdg_logos_{}", std::process::id())));
    let _ = fs::remove_dir_all(&root.0);

    #[cfg(unix)]
    let (user_logos, sys_logos, env_pairs): (
        std::path::PathBuf,
        std::path::PathBuf,
        Vec<(&str, std::path::PathBuf)>,
    ) = {
        let user_data = root.0.join("user_data");
        let sys_data = root.0.join("sys_data");
        let user_logos = user_data.join("retch").join("logos");
        let sys_logos = sys_data.join("retch").join("logos");
        fs::create_dir_all(&user_logos).unwrap();
        fs::create_dir_all(&sys_logos).unwrap();
        (
            user_logos,
            sys_logos,
            vec![("XDG_DATA_HOME", user_data), ("XDG_DATA_DIRS", sys_data)],
        )
    };

    #[cfg(windows)]
    let (user_logos, sys_logos, env_pairs): (
        std::path::PathBuf,
        std::path::PathBuf,
        Vec<(&str, std::path::PathBuf)>,
    ) = {
        let prog_data = root.0.join("program_data");
        let logos = prog_data.join("retch").join("logos");
        fs::create_dir_all(&logos).unwrap();
        (logos.clone(), logos, vec![("PROGRAMDATA", prog_data)])
    };

    fs::write(user_logos.join("nobara.txt"), "CUSTOM_NOBARA_LINE\n").unwrap();
    if sys_logos != user_logos {
        fs::write(sys_logos.join("fedora.txt"), "CUSTOM_FEDORA_SYS_OVERRIDE\n").unwrap();
    }
    fs::write(
        user_logos.join("fedora.txt"),
        "CUSTOM_FEDORA_USER_OVERRIDE\n",
    )
    .unwrap();

    let run_with_xdg = |args: &[&str]| -> (String, String, bool) {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_retch"));
        cmd.args(args);
        for (k, v) in &env_pairs {
            cmd.env(k, v);
        }
        let output = cmd.output().expect("Failed to execute retch binary");
        (
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
            output.status.success(),
        )
    };

    let (list_out, list_err, list_ok) = run_with_xdg(&["--list-distros"]);
    assert!(list_ok, "--list-distros failed: {list_err}");
    assert!(
        list_out.contains("fedora (Fedora) [override:"),
        "expected fedora override in --list-distros: {list_out:?}"
    );
    assert!(
        list_out.contains("Custom logos (from data directories):") && list_out.contains("nobara ("),
        "expected custom nobara logo in --list-distros: {list_out:?}"
    );

    let (print_out, print_err, print_ok) = run_with_xdg(&["--print-logos", "--ascii-logo"]);
    assert!(print_ok, "--print-logos failed: {print_err}");
    assert!(
        print_out.contains("nobara (custom):") && print_out.contains("CUSTOM_NOBARA_LINE"),
        "expected custom nobara logo in --print-logos: {print_out:?}"
    );
    assert!(
        print_out.contains("CUSTOM_FEDORA_USER_OVERRIDE")
            && !print_out.contains("CUSTOM_FEDORA_SYS_OVERRIDE"),
        "expected user fedora override to beat system override in --print-logos: {print_out:?}"
    );

    let (nobara_out, nobara_err, nobara_ok) = run_with_xdg(&[
        "--short",
        "--fields",
        "os",
        "--ascii-logo",
        "--logo",
        "nobara",
    ]);
    assert!(nobara_ok, "--logo nobara failed: {nobara_err}");
    assert!(
        nobara_out.contains("CUSTOM_NOBARA_LINE"),
        "expected CUSTOM_NOBARA_LINE in --logo nobara output: {nobara_out:?}"
    );

    let (fedora_out, fedora_err, fedora_ok) = run_with_xdg(&[
        "--short",
        "--fields",
        "os",
        "--ascii-logo",
        "--logo",
        "fedora",
    ]);
    assert!(fedora_ok, "--logo fedora failed: {fedora_err}");
    assert!(
        fedora_out.contains("CUSTOM_FEDORA_USER_OVERRIDE")
            && !fedora_out.contains("CUSTOM_FEDORA_SYS_OVERRIDE"),
        "expected user fedora override in --logo fedora output: {fedora_out:?}"
    );

    let (trav_out, trav_err, trav_ok) = run_with_xdg(&[
        "--short",
        "--fields",
        "os",
        "--ascii-logo",
        "--logo",
        "../nobara",
    ]);
    assert!(trav_ok, "traversal --logo failed: {trav_err}");
    assert!(
        !trav_out.contains("CUSTOM_NOBARA_LINE") && trav_out.contains("o_o"),
        "traversal --logo must fall back to Tux: {trav_out:?}"
    );
}

#[cfg(all(unix, feature = "graphics"))]
#[test]
fn test_zellij_kitty_probe_consumes_reply_in_pty() {
    use std::ffi::CStr;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    struct TempFileGuard(std::path::PathBuf);
    impl Drop for TempFileGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[allow(clippy::unnecessary_cast)]
    const MAX_SELECT_FD: libc::c_int = libc::FD_SETSIZE as libc::c_int;

    fn run_in_pty(config_path: &std::path::Path, mock_reply: &[u8]) -> (Vec<u8>, bool, i32) {
        // SAFETY: `posix_openpt` takes valid open flags and returns a new PTY master fd or -1.
        let master_raw = unsafe { libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY) };
        assert!(master_raw >= 0, "posix_openpt failed");
        // SAFETY: `master_raw` is a newly opened, uniquely owned file descriptor.
        let master = unsafe { OwnedFd::from_raw_fd(master_raw) };

        // SAFETY: `master` is a valid PTY master descriptor.
        assert_eq!(unsafe { libc::grantpt(master.as_raw_fd()) }, 0);
        // SAFETY: `master` is a valid PTY master descriptor.
        assert_eq!(unsafe { libc::unlockpt(master.as_raw_fd()) }, 0);

        // SAFETY: `ptsname` returns a pointer to a static buffer for valid `master` fd; we copy it
        // immediately and run subcases sequentially with no concurrent `ptsname` callers.
        let slave_path = unsafe {
            let ptr = libc::ptsname(master.as_raw_fd());
            assert!(!ptr.is_null(), "ptsname returned null");
            CStr::from_ptr(ptr).to_owned()
        };

        // SAFETY: `slave_path` is a valid NUL-terminated slave PTY path.
        let slave_raw = unsafe { libc::open(slave_path.as_ptr(), libc::O_RDWR | libc::O_NOCTTY) };
        assert!(slave_raw >= 0, "open(slave) failed");
        // SAFETY: `slave_raw` is a newly opened, uniquely owned file descriptor.
        let slave = unsafe { OwnedFd::from_raw_fd(slave_raw) };

        let ws = libc::winsize {
            ws_row: 30,
            ws_col: 120,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        // SAFETY: `master` is an open PTY master descriptor and `ws` is a valid initialized struct.
        assert_eq!(
            unsafe { libc::ioctl(master.as_raw_fd(), libc::TIOCSWINSZ, &ws) },
            0
        );

        let stdin_fd = slave.try_clone().expect("clone slave stdin");
        let stdout_fd = slave.try_clone().expect("clone slave stdout");
        let stderr_fd = slave.try_clone().expect("clone slave stderr");

        let mut cmd = Command::new(env!("CARGO_BIN_EXE_retch"));
        cmd.args(["--short", "--fields", "host", "--logo", "macos", "--config"])
            .arg(config_path)
            .env("TERM", "xterm-256color")
            .env("ZELLIJ", "0")
            .env("ZELLIJ_SESSION_NAME", "test")
            .env("ZELLIJ_PANE_ID", "0")
            .env_remove("TERM_PROGRAM")
            .env_remove("TERMINAL_EMULATOR")
            .env_remove("ZELLIJ_DESKTOP_TERMINAL")
            .env_remove("NO_COLOR")
            .stdin(Stdio::from(stdin_fd))
            .stdout(Stdio::from(stdout_fd))
            .stderr(Stdio::from(stderr_fd));

        // SAFETY: `setsid` and `ioctl(TIOCSCTTY)` are async-signal-safe and attach the child's
        // duplicated slave PTY (`STDIN_FILENO`) as its controlling terminal before `exec`.
        unsafe {
            cmd.pre_exec(|| {
                if libc::setsid() < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                let arg: libc::c_int = 0;
                #[allow(clippy::unnecessary_cast)]
                if libc::ioctl(libc::STDIN_FILENO, libc::TIOCSCTTY as _, arg) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }

        let mut child = cmd.spawn().expect("spawn retch in PTY");
        drop(slave);

        let master_fd = master.as_raw_fd();
        assert!(
            (0..MAX_SELECT_FD).contains(&master_fd),
            "master fd {master_fd} out of FD_SETSIZE bounds"
        );

        let mut output = Vec::new();
        let mut replied = false;
        let deadline = Instant::now() + Duration::from_secs(5);
        let query_prefix = b"\x1b_Ga=q,i=31";

        while Instant::now() < deadline {
            // SAFETY: `rfds` is zeroed and initialized via `FD_ZERO`/`FD_SET` with `0 <= master_fd < MAX_SELECT_FD`.
            let mut rfds: libc::fd_set = unsafe { std::mem::MaybeUninit::zeroed().assume_init() };
            // SAFETY: `rfds` is valid stack storage and `master_fd` is bounds-checked above.
            unsafe {
                libc::FD_ZERO(&mut rfds);
                libc::FD_SET(master_fd, &mut rfds);
            }
            let mut tv = libc::timeval {
                tv_sec: 0,
                tv_usec: 50_000,
            };
            // SAFETY: `master_fd + 1` matches `rfds`, `tv` is valid, and null sets are ignored.
            let ready = unsafe {
                libc::select(
                    master_fd + 1,
                    &mut rfds,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    &mut tv,
                )
            };
            if ready < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                panic!("select(master) failed: {err}");
            }
            if ready == 0 {
                if child.try_wait().expect("try_wait").is_some() {
                    break;
                }
                continue;
            }

            let mut buf = [0u8; 4096];
            // SAFETY: `master_fd` is open and `buf` is valid writable storage.
            let n = unsafe { libc::read(master_fd, buf.as_mut_ptr().cast(), buf.len()) };
            if n == 0 {
                break;
            }
            if n < 0 {
                let err = std::io::Error::last_os_error();
                if err.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                if err.raw_os_error() == Some(libc::EIO) {
                    break;
                }
                panic!("read(master) failed: {err}");
            }

            output.extend_from_slice(&buf[..n as usize]);
            if !replied
                && output
                    .windows(query_prefix.len())
                    .any(|w| w == query_prefix)
            {
                replied = true;
                std::thread::sleep(Duration::from_millis(5));
                let mut written = 0usize;
                while written < mock_reply.len() {
                    let rem = &mock_reply[written..];
                    // SAFETY: `master_fd` is open and `rem` points to readable reply bytes.
                    let w = unsafe { libc::write(master_fd, rem.as_ptr().cast(), rem.len()) };
                    if w < 0 {
                        let err = std::io::Error::last_os_error();
                        if err.kind() == std::io::ErrorKind::Interrupted {
                            continue;
                        }
                        panic!("write(master) failed: {err}");
                    }
                    written += w as usize;
                }
            }
        }

        let status = child.wait().expect("wait retch child");
        (output, replied, status.code().unwrap_or(-1))
    }

    let cfg_guard = TempFileGuard(
        std::env::temp_dir().join(format!("retch_pty_probe_empty_{}.toml", std::process::id())),
    );
    fs::write(&cfg_guard.0, "").expect("write temp config");

    // 1. Positive Zellij Kitty support reply + trailing DA1 barrier:
    //    must be drained cleanly (no echoed reply bytes) and select Kitty graphics (`f=100`).
    let (ok_out, ok_replied, ok_code) =
        run_in_pty(&cfg_guard.0, b"\x1b_Gi=31;OK\x1b\\\x1b[?62;4;52c");
    assert_eq!(ok_code, 0, "retch failed with Kitty OK reply");
    assert!(ok_replied, "expected retch to send Kitty query to PTY");
    assert!(
        !ok_out.windows(7).any(|w| w == b"i=31;OK"),
        "Kitty reply echoed/leaked to PTY: {:?}",
        String::from_utf8_lossy(&ok_out)
    );
    assert!(
        !ok_out.windows(8).any(|w| w == b"62;4;52c"),
        "DA1 barrier leaked to PTY: {:?}",
        String::from_utf8_lossy(&ok_out)
    );
    assert!(
        ok_out.windows(8).any(|w| w == b"\x1b_Gf=100"),
        "expected Kitty PNG logo transmission after OK reply: {:?}",
        String::from_utf8_lossy(&ok_out)
    );

    // 2. Negative Zellij Kitty reply + trailing DA1 barrier:
    //    must drain both sequences without leaking and avoid emitting Kitty PNG graphics.
    let (no_out, no_replied, no_code) = run_in_pty(
        &cfg_guard.0,
        b"\x1b_Gi=31;ENOTSUPPORTED:kitty graphics not supported\x1b\\\x1b[?62;4;52c",
    );
    assert_eq!(no_code, 0, "retch failed with ENOTSUPPORTED reply");
    assert!(no_replied, "expected retch to send Kitty query to PTY");
    assert!(
        !no_out.windows(13).any(|w| w == b"ENOTSUPPORTED"),
        "ENOTSUPPORTED reply leaked to PTY: {:?}",
        String::from_utf8_lossy(&no_out)
    );
    assert!(
        !no_out.windows(8).any(|w| w == b"62;4;52c"),
        "DA1 barrier leaked to PTY: {:?}",
        String::from_utf8_lossy(&no_out)
    );
    assert!(
        !no_out.windows(8).any(|w| w == b"\x1b_Gf=100"),
        "must not emit Kitty PNG logo after ENOTSUPPORTED: {:?}",
        String::from_utf8_lossy(&no_out)
    );
}

#[test]
fn test_cli_npu_field_and_list_fields() {
    let (list_out, list_err, list_ok) = run_retch(&["--list-fields"]);
    assert!(list_ok, "--list-fields failed: {list_err}");
    assert!(
        list_out
            .lines()
            .any(|line| line.split_whitespace().next() == Some("npu")),
        "expected npu in --list-fields output:\n{list_out}"
    );
    assert!(
        list_out
            .lines()
            .any(|line| line.split_whitespace().next() == Some("npu-usage")),
        "expected npu-usage in --list-fields output:\n{list_out}"
    );

    let (text_out, text_err, text_ok) =
        run_retch(&["--fields", "os,npu,npu-usage", "--bars", "--no-logo"]);
    assert!(text_ok, "--fields os,npu,npu-usage failed: {text_err}");
    assert!(text_err.is_empty(), "unexpected stderr: {text_err:?}");
    assert!(
        text_out.contains("OS:"),
        "expected OS line in --fields os,npu,npu-usage output:\n{text_out}"
    );

    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../docs/json-schema.json")).expect("valid schema");
    let (json_out, json_err, json_ok) = run_retch(&["--fields", "os,npu,npu-usage", "--json"]);
    assert!(
        json_ok,
        "--fields os,npu,npu-usage --json failed: {json_err}"
    );
    assert!(json_err.is_empty(), "unexpected stderr: {json_err:?}");
    let parsed: serde_json::Value = serde_json::from_str(&json_out).expect("valid JSON");
    validate_json_against_schema(&schema, &schema, &parsed, "$");
    assert!(parsed.get("os").is_some(), "missing os key in {json_out}");
    if let Some(npu) = parsed.get("npu") {
        assert!(npu.is_array(), "npu JSON value must be an array: {npu}");
    }
    if let Some(npu_usage) = parsed.get("npu-usage") {
        assert!(
            npu_usage.is_array(),
            "npu-usage JSON value must be an array: {npu_usage}"
        );
    }
}

#[test]
fn test_cli_raw_format_and_shorthand() {
    let (raw_out, raw_err, raw_ok) = run_retch(&["--fields", "os", "--raw"]);
    assert!(raw_ok, "--fields os --raw failed: {raw_err}");
    assert!(raw_err.is_empty(), "unexpected stderr: {raw_err:?}");
    assert!(!raw_out.contains('\x1b'), "ANSI escape in raw output");
    assert!(
        !raw_out.contains("OS:"),
        "label leaked in raw output: {raw_out:?}"
    );
    assert_eq!(raw_out.lines().count(), 1, "expected 1 line: {raw_out:?}");

    let (fmt_out, fmt_err, fmt_ok) =
        run_retch(&["--fields", "os,arch", "--format", "raw", "--private"]);
    assert!(fmt_ok, "--format raw failed: {fmt_err}");
    assert!(fmt_err.is_empty(), "unexpected stderr: {fmt_err:?}");
    assert_eq!(fmt_out.lines().count(), 2, "expected 2 lines: {fmt_out:?}");

    // `colors` produces no textual lines, so raw mode returns empty stdout without a trailing newline.
    let (empty_out, empty_err, empty_ok) = run_retch(&["--fields", "colors", "--raw"]);
    assert!(empty_ok, "--fields colors --raw failed: {empty_err}");
    assert_eq!(empty_out, "");

    for conflict in [
        ["--raw", "--json"].as_slice(),
        ["--raw", "--markdown"].as_slice(),
        ["--raw", "--format", "text"].as_slice(),
    ] {
        let (_, _, ok) = run_retch(conflict);
        assert!(!ok, "expected conflict failure for {conflict:?}");
    }
}

#[test]
fn test_cli_print_config_and_check_config() {
    let dir = std::env::temp_dir().join(format!("retch_cli_cfg_introspect_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    let logo_file = dir.join("custom.txt");
    fs::write(&logo_file, "CUSTOM").unwrap();
    let base = dir.join("base.toml");
    fs::write(&base, "theme = \"nord\"\nsections = true\n").unwrap();
    let opt = dir.join("opt.toml");
    fs::write(&opt, "show_bars = true\n").unwrap();
    let valid_cfg = dir.join("valid.toml");
    fs::write(
        &valid_cfg,
        "include = \"base.toml\"\ninclude_optional = [\"opt.toml\", \"absent.toml\"]\nlogo_path = \"custom.txt\"\n",
    )
    .unwrap();

    let valid_path = valid_cfg.to_str().unwrap();
    let (print_out, print_err, print_ok) = run_retch(&["--config", valid_path, "--print-config"]);
    assert!(print_ok, "--print-config failed: {print_err}");
    assert!(print_err.is_empty(), "unexpected stderr: {print_err:?}");
    assert!(print_out.contains("Include chain:"));
    assert!(print_out.contains("[include]"));
    assert!(print_out.contains("[include_optional]"));
    assert!(print_out.contains("(skipped (missing))"));
    assert!(print_out.contains("show_bars:     true"));
    assert!(print_out.contains("Logo resolution:"));

    let (json_out, json_err, json_ok) =
        run_retch(&["--config", valid_path, "--print-config", "--json"]);
    assert!(json_ok, "--print-config --json failed: {json_err}");
    assert!(json_err.is_empty());
    let parsed: serde_json::Value = serde_json::from_str(&json_out).expect("valid JSON report");
    assert_eq!(parsed["source_exists"], true);
    assert_eq!(parsed["include_chain"].as_array().unwrap().len(), 4);
    assert_eq!(parsed["effective"]["theme"], "nord");
    assert_eq!(parsed["effective"]["show_bars"], true);

    let (check_out, check_err, check_ok) = run_retch(&["--config", valid_path, "--check-config"]);
    assert!(check_ok, "--check-config failed: {check_err}");
    assert!(check_err.is_empty());
    assert!(check_out.contains("Configuration OK"));

    let bad_cfg = dir.join("bad.toml");
    let bad_path = bad_cfg.to_str().unwrap();
    for (label, contents, expected_warn) in [
        ("unknown key", "bogus_key = true\n", "unknown config key"),
        (
            "unknown field",
            "fields = [\"os\", \"not_a_field\"]\n",
            "unknown field",
        ),
        (
            "invalid theme",
            "theme = \"does-not-exist\"\n",
            "unknown theme",
        ),
        (
            "invalid custom_theme color",
            "[custom_theme]\nlabel_color = \"nope\"\n",
            "invalid [custom_theme].label_color",
        ),
        (
            "invalid weather_unit",
            "weather_unit = \"kelvin\"\n",
            "Failed to parse config",
        ),
        (
            "missing logo_path",
            "logo_path = \"./does-not-exist.png\"\n",
            "logo_path",
        ),
    ] {
        fs::write(&bad_cfg, contents).unwrap();
        let (_, err, ok) = run_retch(&["--config", bad_path, "--check-config"]);
        assert!(!ok, "expected --check-config failure for {label}");
        assert!(
            err.contains(expected_warn),
            "expected {expected_warn:?} in stderr for {label}, got:\n{err}"
        );
    }

    let missing_cfg = dir.join("definitely-missing.toml");
    let (_, missing_err, missing_ok) =
        run_retch(&["--config", missing_cfg.to_str().unwrap(), "--check-config"]);
    assert!(!missing_ok, "expected failure for missing --config");
    assert!(missing_err.contains("does not exist"), "{missing_err}");

    // Saved `format = "json"` must not change diagnostic output unless `--json`/`--format` is passed on CLI.
    let saved_json_cfg = dir.join("saved_json.toml");
    fs::write(&saved_json_cfg, "format = \"json\"\n").unwrap();
    let saved_json_path = saved_json_cfg.to_str().unwrap();
    let (sj_text, sj_err, sj_ok) = run_retch(&["--config", saved_json_path, "--print-config"]);
    assert!(
        sj_ok,
        "--print-config with saved format=json failed: {sj_err}"
    );
    assert!(sj_text.contains("Effective settings:"));
    assert!(sj_text.contains("format:        json"));
    assert!(serde_json::from_str::<serde_json::Value>(&sj_text).is_err());

    let (sj_chk, sj_chk_err, sj_chk_ok) =
        run_retch(&["--config", saved_json_path, "--check-config"]);
    assert!(
        sj_chk_ok,
        "--check-config with saved format=json failed: {sj_chk_err}"
    );
    assert!(sj_chk.contains("Configuration OK"));

    let (sj_jsonl, sj_jsonl_err, sj_jsonl_ok) = run_retch(&[
        "--config",
        saved_json_path,
        "--print-config",
        "--format",
        "jsonl",
    ]);
    assert!(
        sj_jsonl_ok,
        "--print-config --format jsonl failed: {sj_jsonl_err}"
    );
    assert!(!sj_jsonl.trim_end().contains('\n'));
    let sj_parsed: serde_json::Value = serde_json::from_str(&sj_jsonl).expect("valid JSONL report");
    assert_eq!(sj_parsed["effective"]["format"], "jsonl");

    let (_, _, conflict_ok) = run_retch(&["--print-config", "--check-config"]);
    assert!(!conflict_ok);

    let _ = fs::remove_dir_all(&dir);
}

fn validate_json_against_schema(
    root: &serde_json::Value,
    schema: &serde_json::Value,
    value: &serde_json::Value,
    path: &str,
) {
    if let Some(ref_path) = schema.get("$ref").and_then(serde_json::Value::as_str) {
        let def_name = ref_path
            .strip_prefix("#/$defs/")
            .unwrap_or_else(|| panic!("{path}: unsupported $ref {ref_path}"));
        let target = &root["$defs"][def_name];
        assert!(!target.is_null(), "{path}: missing $defs.{def_name}");
        validate_json_against_schema(root, target, value, path);
        return;
    }

    if let Some(expected_type) = schema.get("type").and_then(serde_json::Value::as_str) {
        match expected_type {
            "object" => {
                let obj = value
                    .as_object()
                    .unwrap_or_else(|| panic!("{path}: expected object, got {value}"));
                if let Some(req) = schema.get("required").and_then(serde_json::Value::as_array) {
                    for r in req {
                        let name = r.as_str().unwrap();
                        assert!(
                            obj.contains_key(name),
                            "{path}: missing required key {name:?}"
                        );
                    }
                }
                let props = schema
                    .get("properties")
                    .and_then(serde_json::Value::as_object);
                let forbid_extra = schema
                    .get("additionalProperties")
                    .and_then(serde_json::Value::as_bool)
                    == Some(false);
                for (k, v) in obj {
                    if let Some(prop_schema) = props.and_then(|p| p.get(k)) {
                        validate_json_against_schema(root, prop_schema, v, &format!("{path}.{k}"));
                    } else if forbid_extra {
                        panic!("{path}: unexpected additional property {k:?}");
                    }
                }
            }
            "array" => {
                let arr = value
                    .as_array()
                    .unwrap_or_else(|| panic!("{path}: expected array, got {value}"));
                if let Some(min_items) = schema.get("minItems").and_then(serde_json::Value::as_u64)
                {
                    assert!(
                        arr.len() as u64 >= min_items,
                        "{path}: len {} < minItems {min_items}",
                        arr.len()
                    );
                }
                if let Some(max_items) = schema.get("maxItems").and_then(serde_json::Value::as_u64)
                {
                    assert!(
                        arr.len() as u64 <= max_items,
                        "{path}: len {} > maxItems {max_items}",
                        arr.len()
                    );
                }
                if let Some(item_schema) = schema.get("items") {
                    for (i, item) in arr.iter().enumerate() {
                        validate_json_against_schema(
                            root,
                            item_schema,
                            item,
                            &format!("{path}[{i}]"),
                        );
                    }
                }
            }
            "string" => {
                let s = value
                    .as_str()
                    .unwrap_or_else(|| panic!("{path}: expected string, got {value}"));
                if let Some(min_len) = schema.get("minLength").and_then(serde_json::Value::as_u64) {
                    assert!(
                        s.chars().count() as u64 >= min_len,
                        "{path}: string shorter than minLength {min_len}: {s:?}"
                    );
                }
                if let Some(enum_vals) = schema.get("enum").and_then(serde_json::Value::as_array) {
                    assert!(
                        enum_vals.iter().any(|e| e.as_str() == Some(s)),
                        "{path}: value {s:?} not in enum"
                    );
                }
            }
            "integer" => {
                let n = value
                    .as_i64()
                    .unwrap_or_else(|| panic!("{path}: expected integer, got {value}"));
                if let Some(min) = schema.get("minimum").and_then(serde_json::Value::as_i64) {
                    assert!(n >= min, "{path}: integer {n} < minimum {min}");
                }
            }
            "boolean" => {
                assert!(value.is_boolean(), "{path}: expected boolean, got {value}");
            }
            other => panic!("{path}: unsupported schema type {other:?}"),
        }
    }
}

#[test]
fn test_cli_weather_unit_powershell_and_negating_flags() {
    let dir = std::env::temp_dir().join(format!("retch_cli_v1_ergo_{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

    // --weather-unit accepts case-insensitive full names and c/f aliases.
    for (arg, expected) in [
        ("c", "celsius"),
        ("f", "fahrenheit"),
        ("C", "celsius"),
        ("celsius", "celsius"),
        ("fahrenheit", "fahrenheit"),
    ] {
        let (out, err, ok) = run_retch(&["--weather-unit", arg, "--print-config", "--json"]);
        assert!(ok, "--weather-unit {arg} failed: {err}");
        let parsed: serde_json::Value = serde_json::from_str(&out).expect("valid JSON report");
        assert_eq!(parsed["effective"]["weather_unit"], expected);
    }
    let (_, _, bad_unit_ok) = run_retch(&["--weather-unit", "kelvin", "--print-config"]);
    assert!(!bad_unit_ok, "expected --weather-unit kelvin to fail");

    // Config weather_unit accepts aliases and rejects unknown variants.
    let cfg = dir.join("weather.toml");
    let cfg_path = cfg.to_str().unwrap();
    fs::write(&cfg, "weather_unit = \"c\"\n").unwrap();
    let (out, err, ok) = run_retch(&["--config", cfg_path, "--print-config", "--json"]);
    assert!(ok, "weather_unit = \"c\" failed: {err}");
    let parsed: serde_json::Value = serde_json::from_str(&out).expect("valid JSON report");
    assert_eq!(parsed["effective"]["weather_unit"], "celsius");

    fs::write(&cfg, "weather_unit = \"kelvin\"\n").unwrap();
    let (_, _, bad_cfg_ok) = run_retch(&["--config", cfg_path, "--check-config"]);
    assert!(
        !bad_cfg_ok,
        "expected weather_unit = \"kelvin\" in config to fail"
    );

    // --completions powershell and legacy alias power-shell emit identical non-empty output.
    let (ps_out, ps_err, ps_ok) = run_retch(&["--completions", "powershell"]);
    let (legacy_out, legacy_err, legacy_ok) = run_retch(&["--completions", "power-shell"]);
    assert!(ps_ok, "--completions powershell failed: {ps_err}");
    assert!(legacy_ok, "--completions power-shell failed: {legacy_err}");
    assert!(!ps_out.trim().is_empty());
    assert_eq!(ps_out, legacy_out);

    // All 7 negating boolean flags (and aliases) override opposite config values.
    let neg_cfg = dir.join("negate.toml");
    let neg_path = neg_cfg.to_str().unwrap();
    fs::write(
        &neg_cfg,
        concat!(
            "show_logo = false\n",
            "ascii_only = true\n",
            "chafa = true\n",
            "show_bars = true\n",
            "sections = true\n",
            "offline = true\n",
            "private = true\n",
        ),
    )
    .unwrap();

    let (eff_out, eff_err, eff_ok) = run_retch(&[
        "--config",
        neg_path,
        "--show-logo",
        "--no-ascii-logo",
        "--no-chafa-logo",
        "--no-bars",
        "--no-sections",
        "--online",
        "--no-private",
        "--print-config",
        "--json",
    ]);
    assert!(eff_ok, "negating flags --print-config failed: {eff_err}");
    let eff: serde_json::Value = serde_json::from_str(&eff_out).expect("valid JSON report");
    assert_eq!(eff["effective"]["show_logo"], true);
    assert_eq!(eff["effective"]["ascii_only"], false);
    assert_eq!(eff["effective"]["chafa"], false);
    assert_eq!(eff["effective"]["show_bars"], false);
    assert_eq!(eff["effective"]["sections"], false);
    assert_eq!(eff["effective"]["offline"], false);
    assert_eq!(eff["effective"]["private"], false);

    // Aliases --no-offline and --no-redact override config too.
    let (alias_out, alias_err, alias_ok) = run_retch(&[
        "--config",
        neg_path,
        "--no-offline",
        "--no-redact",
        "--print-config",
        "--json",
    ]);
    assert!(alias_ok, "alias negating flags failed: {alias_err}");
    let alias_eff: serde_json::Value = serde_json::from_str(&alias_out).expect("valid JSON report");
    assert_eq!(alias_eff["effective"]["offline"], false);
    assert_eq!(alias_eff["effective"]["private"], false);

    // Live behavior checks for --no-bars, --no-sections, and --no-private.
    let (bars_on, bars_on_err, bars_on_ok) =
        run_retch(&["--config", neg_path, "--fields", "memory", "--no-logo"]);
    assert!(bars_on_ok, "bars on run failed: {bars_on_err}");
    assert!(
        bars_on.contains('█') || bars_on.contains('░'),
        "expected progress bar with show_bars = true, got:\n{bars_on}"
    );
    let (bars_off, bars_off_err, bars_off_ok) = run_retch(&[
        "--config",
        neg_path,
        "--fields",
        "memory",
        "--no-bars",
        "--no-logo",
    ]);
    assert!(bars_off_ok, "--no-bars run failed: {bars_off_err}");
    assert!(
        !bars_off.contains('█') && !bars_off.contains('░'),
        "expected no progress bar with --no-bars, got:\n{bars_off}"
    );

    let (sec_on, sec_on_err, sec_on_ok) =
        run_retch(&["--config", neg_path, "--fields", "os", "--no-logo"]);
    assert!(sec_on_ok, "sections on run failed: {sec_on_err}");
    assert!(
        sec_on.contains("System"),
        "expected System section header with sections = true, got:\n{sec_on}"
    );
    let (sec_off, sec_off_err, sec_off_ok) = run_retch(&[
        "--config",
        neg_path,
        "--fields",
        "os",
        "--no-sections",
        "--no-logo",
    ]);
    assert!(sec_off_ok, "--no-sections run failed: {sec_off_err}");
    assert!(
        !sec_off.contains("System"),
        "expected no System section header with --no-sections, got:\n{sec_off}"
    );

    let (priv_on, priv_on_err, priv_on_ok) =
        run_retch(&["--config", neg_path, "--fields", "host", "--no-logo"]);
    assert!(priv_on_ok, "private on run failed: {priv_on_err}");
    assert!(
        priv_on.contains("<redacted>"),
        "expected redacted host with private = true, got:\n{priv_on}"
    );
    let (priv_off, priv_off_err, priv_off_ok) = run_retch(&[
        "--config",
        neg_path,
        "--fields",
        "host",
        "--no-private",
        "--no-logo",
    ]);
    assert!(priv_off_ok, "--no-private run failed: {priv_off_err}");
    assert!(
        !priv_off.contains("<redacted>"),
        "expected unredacted host with --no-private, got:\n{priv_off}"
    );

    // All 7 pairs conflict mutually.
    for conflict in [
        ["--show-logo", "--no-logo"],
        ["--ascii-logo", "--no-ascii-logo"],
        ["--chafa-logo", "--no-chafa-logo"],
        ["--bars", "--no-bars"],
        ["--sections", "--no-sections"],
        ["--offline", "--online"],
        ["--private", "--no-private"],
    ] {
        let (_, _, ok) = run_retch(&conflict);
        assert!(!ok, "expected conflict failure for {conflict:?}");
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn test_cli_json_and_jsonl_match_schema() {
    let schema: serde_json::Value =
        serde_json::from_str(include_str!("../docs/json-schema.json")).expect("valid schema");

    let (short_json, short_err, short_ok) = run_retch(&["--short", "--json"]);
    assert!(short_ok, "--short --json failed: {short_err}");
    let parsed_short: serde_json::Value =
        serde_json::from_str(&short_json).expect("valid --short --json output");
    validate_json_against_schema(&schema, &schema, &parsed_short, "$");

    let (short_jsonl, jsonl_err, jsonl_ok) = run_retch(&["--short", "--format", "jsonl"]);
    assert!(jsonl_ok, "--short --format jsonl failed: {jsonl_err}");
    let line = short_jsonl.strip_suffix('\n').unwrap_or(&short_jsonl);
    let line = line.strip_suffix('\r').unwrap_or(line);
    assert!(
        !line.contains('\n') && !line.contains('\r'),
        "expected single-line JSONL, got:\n{short_jsonl}"
    );
    let parsed_jsonl: serde_json::Value =
        serde_json::from_str(line).expect("valid --short --format jsonl output");
    validate_json_against_schema(&schema, &schema, &parsed_jsonl, "$");

    let (fields_json, fields_err, fields_ok) =
        run_retch(&["--fields", "host,os,procs,net,colors", "--json"]);
    assert!(fields_ok, "--fields ... --json failed: {fields_err}");
    let parsed_fields: serde_json::Value =
        serde_json::from_str(&fields_json).expect("valid --fields --json output");
    validate_json_against_schema(&schema, &schema, &parsed_fields, "$");
}

#[test]
fn test_cli_watch_bars_default_and_overrides() {
    let empty_cfg = TempPhase2Config::write("retch_cli_watch_bars_empty", "");
    let off_cfg = TempPhase2Config::write("retch_cli_watch_bars_off", "show_bars = false\n");

    let cases: &[(&[&str], bool)] = &[
        (
            &["--config", empty_cfg.as_str(), "--print-config", "--json"],
            false,
        ),
        (
            &[
                "--config",
                empty_cfg.as_str(),
                "--watch",
                "--print-config",
                "--json",
            ],
            true,
        ),
        (
            &[
                "--config",
                empty_cfg.as_str(),
                "--watch",
                "--no-bars",
                "--print-config",
                "--json",
            ],
            false,
        ),
        (
            &[
                "--config",
                off_cfg.as_str(),
                "--watch",
                "--print-config",
                "--json",
            ],
            false,
        ),
        (
            &[
                "--config",
                off_cfg.as_str(),
                "--watch",
                "--bars",
                "--print-config",
                "--json",
            ],
            true,
        ),
    ];

    for &(args, expected) in cases {
        let (stdout, stderr, ok) = run_retch(args);
        assert!(ok, "args {args:?} failed: {stderr}");
        let parsed: serde_json::Value =
            serde_json::from_str(&stdout).expect("valid --print-config --json output");
        assert_eq!(
            parsed["effective"]["show_bars"], expected,
            "unexpected effective.show_bars for args={args:?}"
        );
    }
}

#[test]
fn test_cli_watch_jsonl_exits_cleanly_on_broken_pipe() {
    use std::io::{BufRead, BufReader, Read};
    use std::process::Stdio;
    use std::time::{Duration, Instant};

    let bin_path = env!("CARGO_BIN_EXE_retch");
    let mut child = Command::new(bin_path)
        .args([
            "--watch",
            "0.5",
            "--format",
            "jsonl",
            "--fields",
            "os,datetime",
            "--no-logo",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("Failed to spawn retch --watch");

    let mut stdout = BufReader::new(child.stdout.take().expect("piped stdout"));
    let mut first_line = String::new();
    let bytes_read = stdout
        .read_line(&mut first_line)
        .expect("Failed to read first JSONL line");
    assert!(bytes_read > 0, "expected at least one JSONL tick");
    let parsed: serde_json::Value =
        serde_json::from_str(&first_line).expect("first JSONL line should be valid JSON");
    assert!(
        parsed.get("os").is_some(),
        "expected 'os' field in JSONL tick: {parsed}"
    );
    drop(stdout);

    let deadline = Instant::now() + Duration::from_secs(5);
    let status = loop {
        if let Some(status) = child.try_wait().expect("Failed to poll child") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("retch --watch did not exit within 5s after stdout pipe closed");
        }
        std::thread::sleep(Duration::from_millis(25));
    };

    let mut stderr = String::new();
    if let Some(mut err_pipe) = child.stderr.take() {
        err_pipe
            .read_to_string(&mut stderr)
            .expect("Failed to read stderr");
    }
    assert!(
        status.success(),
        "expected clean exit status on BrokenPipe, got {status:?}, stderr: {stderr:?}"
    );
    assert!(
        stderr.is_empty(),
        "expected empty stderr on BrokenPipe, got: {stderr:?}"
    );
}
