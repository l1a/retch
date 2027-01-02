#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Ken Tobias
"""Run the retch-vs-fastfetch CLI benchmarks: one hyperfine comparison per output mode.

THE ONE PLACE THE PAIRS ARE DEFINED. Until v0.19.0 the hyperfine command lines were written
out seven times -- three per job in all five jobs of `.github/workflows/benchmark.yml`, again
in `scripts/upload_local_bench.py`, and again in `just bench-compare` -- and they had already
drifted in meaning (see scripts/fastfetch_configs.py for what they actually measured). Now the
workflow, `just bench-upload` and `just bench-compare` all call this.

Each mode pairs `retch [--<mode>]` with `fastfetch -c benches/fastfetch/<mode>.jsonc`, a
config generated from src/fields.rs that asks fastfetch for the same fields. The config path
is RELATIVE and the commands run from the repository root, so the command strings -- and
therefore the dashboard labels derived from them in bench_labels.py -- are identical on every
machine.

Usage (from anywhere; it runs hyperfine from the repository root):
  cli_bench.py [--warmup N] [--runs N] [--out-dir DIR] [--no-fastfetch]
  cli_bench.py --self-test

Writes `hyperfine_<mode>.json` per mode into --out-dir (default: the current directory),
which is the glob `parse_criterion.py` collects.

Before timing `--long` / `--full`, each command is run once and must print the network
fields that mode claims to measure (Public IP; Weather too on `--full`). A module that
fails fast is not the same work, and the CI `--full` gap against fastfetch was unreadable
until that was checked (NOTES §5, §7.1).
"""

import argparse
import os
import platform
import re
import shlex
import shutil
import subprocess
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from fastfetch_configs import MODES, REPO_ROOT  # noqa: E402

MODE_NAMES = tuple(mode for mode, _ in MODES)

# The order the pairs RUN in, which is deliberately not MODE_NAMES' order. Whatever runs first
# runs straight after the build, on a runner that is still cold, and the workflow before
# v0.19.0 always started with the default mode. v0.19.0 switched to MODE_NAMES order, putting
# `--short` first, and the first run afterwards raised a macOS `--short` Performance Alert
# (24.4 -> 52.4 ms) for a commit that changed no `--short` code. Running default first again
# takes that variable out. Reorder here, never MODES: that tuple also drives config
# generation and the strata logic in fastfetch_configs.py. Series are keyed by command, not
# position, so the order does not affect the dashboard.
RUN_ORDER = ("default", "short", "long", "full")


def retch_binary(system=None):
    """The release binary, spelled the way the dashboard labels expect.

    Forward slashes on Windows too. hyperfine runs these with no shell (see SHELL_ARGS), and
    then splits each command with POSIX rules, where a backslash is an escape: hyperfine 2.0
    turned `.\\target\\release\\retch.exe` into `.targetreleaseretch.exe` and failed with
    "program not found" (Windows x64 CI, 2026-10-11). Labels key on the flags, not the path,
    so the spelling does not fork a dashboard series.
    """
    if (system or platform.system()) == "Windows":
        return "./target/release/retch.exe"
    return "./target/release/retch"


def retch_command(mode, system=None):
    binary = retch_binary(system)
    return binary if mode == "default" else f"{binary} --{mode}"


def fastfetch_command(mode):
    # Forward slashes on every platform: Windows file APIs accept them, and one spelling
    # keeps the command string (and so the series label) the same everywhere.
    return f"fastfetch -c benches/fastfetch/{mode}.jsonc"


def export_name(mode):
    return f"hyperfine_{mode}.json"


# Always run the commands directly, never through a shell. hyperfine 2.0 made that the
# default, while 1.x ran them through `sh -c` / `cmd.exe /C`, so without this flag what was
# measured depended on which hyperfine a runner's package manager handed out (CI got 1.x from
# apt, dnf, brew and choco, but 2.0 from `cargo install`). `--shell=none` exists since 1.13.
SHELL_ARGS = ("--shell=none",)

# Labels as both tools print them. `--long` already does the public-IP lookup; `--full`
# adds weather. default/short have no network modules, so they are not checked.
NETWORK_FIELDS = {
    "long": ("Public IP",),
    "full": ("Public IP", "Weather"),
}

ANSI = re.compile(r"\x1b\[[0-9;]*[A-Za-z]")


def strip_ansi(text):
    """Remove CSI sequences so a colourised `Weather:` still matches."""
    return ANSI.sub("", text)


def labeled_value(text, label):
    """Value after `Label:` on the first matching line, or None if absent or empty.

    The label may be preceded by a key icon (fastfetch's default key type), so the
    match is the first `Label:` on the line rather than a startswith.
    """
    prefix = label + ":"
    for raw in strip_ansi(text).splitlines():
        line = raw.strip()
        idx = line.find(prefix)
        if idx == -1:
            continue
        value = line[idx + len(prefix):].strip()
        if value:
            return value
    return None


def decode_captured(raw):
    """Decode captured stdout/stderr for the did-the-work check.

    retch/fastfetch emit UTF-8 (weather emoji included). `text=True` uses the
    process locale, and on Windows CI that is often a single-byte code page, so
    a successful weather fetch would raise UnicodeDecodeError before we could
    accept or refuse the pair. Always decode as UTF-8; replace undecodable
    bytes so a garbled reply still reaches labeled_value instead of crashing.
    """
    if raw is None:
        return ""
    if isinstance(raw, str):
        return raw
    return raw.decode("utf-8", errors="replace")


def console_safe(text):
    """Make text printable on the current stdout encoding.

    Decode alone is not enough: Windows CI stdout is often cp1252, so printing
    a weather value that contains emoji raises UnicodeEncodeError and aborts
    the bench after the pair already proved it did the work (Windows x64/arm64
    Continuous Benchmarking on 460e6fb). Replace unencodable characters so the
    diagnostic line cannot take the job down.
    """
    enc = getattr(sys.stdout, "encoding", None) or "utf-8"
    return text.encode(enc, errors="replace").decode(enc, errors="replace")


def fastfetch_error_argv(argv):
    """Return `argv` with `--show-errors` appended for fastfetch diagnostic reruns, else None."""
    if not argv:
        return None
    if os.path.basename(argv[0]) not in ("fastfetch", "fastfetch.exe"):
        return None
    if "--show-errors" in argv:
        return None
    return [*argv, "--show-errors"]


def extract_error_lines(text, labels):
    """Return trimmed output lines containing `<label>:` for any label in `labels`."""
    prefixes = tuple(f"{label}:" for label in labels)
    out = []
    for raw in strip_ansi(text).splitlines():
        line = raw.strip()
        if any(p in line for p in prefixes):
            out.append(line)
    return out


def prove_did_the_work(mode, cmds):
    """Run each command once; refuse to time a pair whose network modules skipped.

    Pure on the extractor; this function is I/O. A `--full` whose weather line is
    missing is not comparable to one that talked to wttr.in (NOTES §7.1).
    """
    labels = NETWORK_FIELDS.get(mode)
    if not labels:
        return
    for cmd in cmds:
        argv = shlex.split(cmd)
        # Bytes + decode_captured: see that helper. Do not pass text=True here.
        proc = subprocess.run(
            argv, cwd=REPO_ROOT, capture_output=True, timeout=30
        )
        out = decode_captured(proc.stdout)
        found = {label: labeled_value(out, label) for label in labels}
        shown = [
            f"{label}: {value}" if value else f"{label}: MISSING"
            for label, value in found.items()
        ]
        print(
            console_safe(f"did-the-work {mode} {cmd}: {'; '.join(shown)}"),
            flush=True,
        )
        missing = [label for label, value in found.items() if not value]
        if missing:
            diag_argv = fastfetch_error_argv(argv)
            if diag_argv is not None:
                try:
                    diag = subprocess.run(
                        diag_argv, cwd=REPO_ROOT, capture_output=True, timeout=30
                    )
                    diag_out = decode_captured(diag.stdout)
                    for line in extract_error_lines(diag_out, missing):
                        print(
                            console_safe(f"did-the-work error ({mode}): {line}"),
                            flush=True,
                        )
                    diag_err = decode_captured(diag.stderr).strip()
                    if diag_err:
                        print(
                            console_safe(f"did-the-work stderr ({mode}): {diag_err}"),
                            flush=True,
                        )
                except (OSError, subprocess.TimeoutExpired) as exc:
                    print(
                        console_safe(f"did-the-work diagnostic failed ({mode}): {exc}"),
                        flush=True,
                    )
            raise SystemExit(
                f"cli_bench: {cmd} printed no {', '.join(missing)} line "
                f"(exit {proc.returncode}, {len(out)} bytes of stdout). "
                "A network module that fails fast is not the same work."
            )


def hyperfine_argv(warmup, runs, export_path, cmds):
    """The full hyperfine command line for one pair. Pure, so the self-test can pin it."""
    return ["hyperfine", *SHELL_ARGS, "--warmup", str(warmup), "--runs", str(runs),
            "--export-json", export_path, *cmds]


def pairs(system=None, with_fastfetch=True):
    """[(mode, [commands])] in RUN_ORDER, the order run() executes them."""
    out = []
    for mode in RUN_ORDER:
        cmds = [retch_command(mode, system)]
        if with_fastfetch:
            cmds.append(fastfetch_command(mode))
        out.append((mode, cmds))
    return out


def run(warmup, runs, out_dir, with_fastfetch=True):
    """Run every pair; return the list of JSON files written. Raises on any hyperfine failure."""
    out_dir = os.path.abspath(out_dir)
    if with_fastfetch:
        # Record WHICH fastfetch was measured; the dashboard cannot, and it changes on its own.
        version = subprocess.run(["fastfetch", "--version"], capture_output=True, text=True)
        print(f"fastfetch: {version.stdout.strip() or '(no version output)'}", flush=True)
    written = []
    for mode, cmds in pairs(with_fastfetch=with_fastfetch):
        path = os.path.join(out_dir, export_name(mode))
        print(f"\n=== {mode}: {' vs '.join(cmds)}", flush=True)
        prove_did_the_work(mode, cmds)
        subprocess.run(hyperfine_argv(warmup, runs, path, cmds), cwd=REPO_ROOT, check=True)
        written.append(path)
    return written


def _self_test():
    from bench_labels import EXPECTED_LABELS, label_for_command

    failures = []

    def expect(name, cond, detail=""):
        if not cond:
            failures.append(f"{name}: {detail}")

    expect("four modes, least to most verbose",
           MODE_NAMES == ("short", "default", "long", "full"), str(MODE_NAMES))
    # Pinned exactly, so the order cannot drift back to MODE_NAMES' (see RUN_ORDER), and
    # checked against what pairs() yields, since that is what run() executes.
    expect("default runs first, then the rest least to most verbose",
           RUN_ORDER == ("default", "short", "long", "full"), str(RUN_ORDER))
    expect("the run order covers every mode exactly once",
           sorted(RUN_ORDER) == sorted(MODE_NAMES), f"{RUN_ORDER} vs {MODE_NAMES}")
    expect("pairs() follows the run order",
           tuple(mode for mode, _ in pairs("Linux")) == RUN_ORDER,
           str([mode for mode, _ in pairs("Linux")]))
    for system in ("Linux", "Darwin", "Windows"):
        labels = [label_for_command(c) for _, cmds in pairs(system) for c in cmds]
        expect(f"{system}: every command maps to an expected series",
               set(labels) == set(EXPECTED_LABELS),
               f"produced {sorted(set(labels))}, expected {sorted(EXPECTED_LABELS)}")
        expect(f"{system}: no two commands share a series", len(labels) == len(set(labels)),
               str(labels))
    for mode in MODE_NAMES:
        path = os.path.join(REPO_ROOT, "benches", "fastfetch", f"{mode}.jsonc")
        expect(f"{mode} config exists", os.path.isfile(path), path)
        expect(f"{mode} export matches parse_criterion's glob",
               export_name(mode).startswith("hyperfine_") and export_name(mode).endswith(".json"))
    expect("default mode passes no flag", retch_command("default", "Linux") == "./target/release/retch")
    expect("full mode passes --full", retch_command("full", "Windows").endswith("retch.exe --full"))

    # With no shell, hyperfine splits each command with POSIX rules (shell-words), so every
    # command must come apart into exactly its space-separated words. A backslash path does
    # not: shlex, like shell-words, drops the backslashes.
    for system in ("Linux", "Darwin", "Windows"):
        for _, cmds in pairs(system):
            for c in cmds:
                expect(f"{system}: {c!r} survives POSIX splitting",
                       shlex.split(c) == c.split(" "), str(shlex.split(c)))
    argv = hyperfine_argv(3, 10, "out.json", ["a", "b"])
    expect("hyperfine runs the commands with no shell", "--shell=none" in argv, str(argv))
    expect("the commands are hyperfine's last arguments", argv[-2:] == ["a", "b"], str(argv))

    expect("long checks public IP only", NETWORK_FIELDS["long"] == ("Public IP",))
    expect("full checks public IP and weather",
           NETWORK_FIELDS["full"] == ("Public IP", "Weather"))
    expect("default and short are not network-checked",
           "default" not in NETWORK_FIELDS and "short" not in NETWORK_FIELDS)
    expect("weather line extracted",
           labeled_value("Weather: +68F - Sunny\nOS: Fedora", "Weather") == "+68F - Sunny")
    expect("public IP line extracted",
           labeled_value("Public IP: 1.2.3.4 (US)\nWeather: x", "Public IP") == "1.2.3.4 (US)")
    esc = chr(27)
    coloured = f"{esc}[32mWeather:{esc}[0m  x"
    expect("ansi stripped from a labelled line", labeled_value(coloured, "Weather") == "x")
    expect("icon before the label still matches",
           labeled_value("xx Weather: +68F", "Weather") == "+68F")
    expect("empty value is missing", labeled_value("Weather:\n", "Weather") is None)
    expect("absent label is missing", labeled_value("OS: Fedora\n", "Weather") is None)
    # Weather lines carry emoji; prove_did_the_work must not crash decoding or
    # printing them under a Windows locale (see decode_captured / console_safe).
    weather_emoji = "Weather: Des Moines, Iowa ☀️ +68°F\n".encode("utf-8")
    expect("utf-8 weather bytes decode",
           "☀️" in decode_captured(weather_emoji))
    expect("emoji weather line still extracts",
           labeled_value(decode_captured(weather_emoji), "Weather")
           == "Des Moines, Iowa ☀️ +68°F")
    expect("undecodable bytes replace, not raise",
           decode_captured(b"Weather: x\xff\n") == "Weather: x\ufffd\n")
    expect("None stdout is empty", decode_captured(None) == "")
    # Simulate cp1252 stdout: console_safe must not raise on emoji.
    class _Cp1252:
        encoding = "cp1252"
    real_out = sys.stdout
    try:
        sys.stdout = _Cp1252()
        safe = console_safe("Weather: Des Moines, Iowa ☀️ +68°F")
    finally:
        sys.stdout = real_out
    expect("console_safe does not raise on emoji under cp1252",
           "Weather: Des Moines, Iowa" in safe)
    expect("console_safe replaces unencodable emoji under cp1252",
           "☀️" not in safe)
    expect("fastfetch_error_argv appends --show-errors",
           fastfetch_error_argv(["fastfetch", "-c", "x.jsonc"])
           == ["fastfetch", "-c", "x.jsonc", "--show-errors"])
    expect("fastfetch_error_argv handles fastfetch.exe",
           fastfetch_error_argv(["/bin/fastfetch.exe"])
           == ["/bin/fastfetch.exe", "--show-errors"])
    expect("fastfetch_error_argv skips duplicate --show-errors",
           fastfetch_error_argv(["fastfetch", "--show-errors"]) is None)
    expect("fastfetch_error_argv ignores retch",
           fastfetch_error_argv(["./target/release/retch", "--long"]) is None)
    expect("extract_error_lines returns matching ansi-stripped lines",
           extract_error_lines(
               f"OS: Fedora\n{esc}[31mPublic IP:{esc}[0m connect() failed\nWeather: ok",
               ("Public IP",),
           ) == ["Public IP: connect() failed"])

    if failures:
        for f in failures:
            print(f"  FAIL {f}", file=sys.stderr)
        print(f"cli_bench.py self-test FAILED ({len(failures)})", file=sys.stderr)
        return 1
    print("cli_bench.py self-test passed")
    return 0


def main(argv):
    if argv == ["--self-test"]:
        return _self_test()
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--warmup", type=int, default=3)
    ap.add_argument("--runs", type=int, default=10)
    ap.add_argument("--out-dir", default=".")
    ap.add_argument("--no-fastfetch", action="store_true",
                    help="benchmark retch alone (fastfetch not installed)")
    args = ap.parse_args(argv)
    if not shutil.which("hyperfine"):
        print("cli_bench: hyperfine not found (cargo install hyperfine)", file=sys.stderr)
        return 1
    with_ff = not args.no_fastfetch
    if with_ff and not shutil.which("fastfetch"):
        print("cli_bench: fastfetch not found; pass --no-fastfetch to benchmark retch alone",
              file=sys.stderr)
        return 1
    run(args.warmup, args.runs, args.out_dir, with_ff)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
