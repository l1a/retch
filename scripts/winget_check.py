#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 l1a
"""Assert packaging/winget/* are still zero-drift templates recording no release.

WHY THIS EXISTS
---------------
`packaging/winget/` holds the WinGet multi-file manifest templates for `l1a.retch`
(version, installer, defaultLocale). Like `packaging/scoop/retch.json`, they record
no released version and no installer checksums in the repository: `scripts/render_packaging.py`
fills `@VERSION@`, `@SHA256_X86_64@` and `@SHA256_ARM64@` (uppercase hex per WinGet schema)
at release time from the published GitHub Release `.exe` assets.

WHAT IT CHECKS
--------------
All offline, deterministic and free (Python stdlib only — no third-party YAML dependency):

  1. All three manifest files exist under `packaging/winget/` (`l1a.retch.yaml`,
     `l1a.retch.installer.yaml`, `l1a.retch.locale.en-US.yaml`), use schema `1.28.0`,
     and declare `PackageIdentifier: l1a.retch`, `PackageVersion: @VERSION@`, and
     `ManifestVersion: 1.28.0`.
  2. The installer manifest declares `InstallerType: portable`, `Commands` containing
     `retch`, and `x64` / `arm64` entries carrying the exact sentinel URLs
     (`.../releases/download/v@VERSION@/retch-windows-{x86_64,arm64}.exe`) and sentinel
     hashes (`@SHA256_X86_64@`, `@SHA256_ARM64@`).
  3. The locale manifest declares `PackageLocale: en-US`, `PackageName: retch`, and
     `ReleaseNotesUrl: https://github.com/l1a/retch/releases/tag/v@VERSION@`.
  4. No 64-hex SHA256 digest appears anywhere, and no semver `X.Y.Z` string appears on
     any line other than the schema header (`1.28.0.schema.json`) or `ManifestVersion: 1.28.0`.
"""

from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

TEMPLATE_VERSION = 1

REPO = Path(__file__).resolve().parent.parent
WINGET_DIR = REPO / "packaging" / "winget"

FILES = {
    "version": "l1a.retch.yaml",
    "installer": "l1a.retch.installer.yaml",
    "locale": "l1a.retch.locale.en-US.yaml",
}

PKG_ID = "l1a.retch"
SCHEMA_VER = "1.28.0"

EXPECTED_URL_X64 = (
    "https://github.com/l1a/retch/releases/download/v@VERSION@/retch-windows-x86_64.exe"
)
EXPECTED_URL_ARM64 = (
    "https://github.com/l1a/retch/releases/download/v@VERSION@/retch-windows-arm64.exe"
)
EXPECTED_RELEASE_NOTES = "https://github.com/l1a/retch/releases/tag/v@VERSION@"

SHA256_RE = re.compile(r"\b[0-9a-fA-F]{64}\b")
VERSIONISH_RE = re.compile(r"\b[0-9]+\.[0-9]+\.[0-9]+\b")


def _schema_line(kind: str) -> str:
    return (
        f"# yaml-language-server: $schema=https://aka.ms/winget-manifest.{kind}.{SCHEMA_VER}.schema.json"
    )


def _check_common(label: str, text: str, kind: str, problems: list[str]) -> None:
    lines = text.splitlines()
    want_schema = _schema_line(kind)
    if not lines or lines[0].strip() != want_schema:
        problems.append(f"{label}: line 1 is not {want_schema!r}")

    required = [
        f"PackageIdentifier: {PKG_ID}",
        "PackageVersion: @VERSION@",
        f"ManifestType: {kind}",
        f"ManifestVersion: {SCHEMA_VER}",
    ]
    stripped = [l.strip() for l in lines]
    for item in required:
        if item not in stripped:
            problems.append(f"{label}: missing required line {item!r}")

    for line in lines:
        m_sha = SHA256_RE.search(line)
        if m_sha:
            problems.append(f"{label}: records a sha256 digest ({m_sha.group(0)}): {line.strip()!r}")
        # Schema header URL and ManifestVersion intentionally carry SCHEMA_VER (`1.28.0`).
        s = line.strip()
        if s == want_schema or s == f"ManifestVersion: {SCHEMA_VER}":
            continue
        m_ver = VERSIONISH_RE.search(line)
        if m_ver:
            problems.append(f"{label}: records a version number ({m_ver.group(0)}): {s!r}")


def check_templates(texts: dict[str, str]) -> list[str]:
    """Return a list of problems; empty means all three WinGet manifests are valid templates."""
    problems: list[str] = []

    missing = [k for k in FILES if k not in texts]
    if missing:
        return [f"missing manifest key(s): {missing}"]

    ver_text = texts["version"]
    inst_text = texts["installer"]
    loc_text = texts["locale"]

    _check_common(FILES["version"], ver_text, "version", problems)
    if "DefaultLocale: en-US" not in [l.strip() for l in ver_text.splitlines()]:
        problems.append(f"{FILES['version']}: missing 'DefaultLocale: en-US'")

    _check_common(FILES["installer"], inst_text, "installer", problems)
    inst_lines = [l.strip() for l in inst_text.splitlines()]
    if "InstallerType: portable" not in inst_lines:
        problems.append(f"{FILES['installer']}: InstallerType must be 'portable'")
    if "Commands:" not in inst_lines or "- retch" not in inst_lines:
        problems.append(f"{FILES['installer']}: missing Commands entry '- retch'")
    if f"InstallerUrl: {EXPECTED_URL_X64}" not in inst_lines:
        problems.append(f"{FILES['installer']}: missing x64 InstallerUrl {EXPECTED_URL_X64!r}")
    if "InstallerSha256: @SHA256_X86_64@" not in inst_lines:
        problems.append(f"{FILES['installer']}: missing x64 sentinel InstallerSha256 '@SHA256_X86_64@'")
    if f"InstallerUrl: {EXPECTED_URL_ARM64}" not in inst_lines:
        problems.append(f"{FILES['installer']}: missing arm64 InstallerUrl {EXPECTED_URL_ARM64!r}")
    if "InstallerSha256: @SHA256_ARM64@" not in inst_lines:
        problems.append(f"{FILES['installer']}: missing arm64 sentinel InstallerSha256 '@SHA256_ARM64@'")
    if "- Architecture: x64" not in inst_lines or "- Architecture: arm64" not in inst_lines:
        problems.append(f"{FILES['installer']}: expected both x64 and arm64 Architecture entries")

    _check_common(FILES["locale"], loc_text, "defaultLocale", problems)
    loc_lines = [l.strip() for l in loc_text.splitlines()]
    if "PackageLocale: en-US" not in loc_lines:
        problems.append(f"{FILES['locale']}: missing 'PackageLocale: en-US'")
    if "PackageName: retch" not in loc_lines:
        problems.append(f"{FILES['locale']}: missing 'PackageName: retch'")
    if f"ReleaseNotesUrl: {EXPECTED_RELEASE_NOTES}" not in loc_lines:
        problems.append(
            f"{FILES['locale']}: missing sentinel ReleaseNotesUrl {EXPECTED_RELEASE_NOTES!r}"
        )

    return problems


# ── self-test ────────────────────────────────────────────────────────────────

_GOOD = {
    "version": """\
# yaml-language-server: $schema=https://aka.ms/winget-manifest.version.1.28.0.schema.json
PackageIdentifier: l1a.retch
PackageVersion: @VERSION@
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.28.0
""",
    "installer": """\
# yaml-language-server: $schema=https://aka.ms/winget-manifest.installer.1.28.0.schema.json
PackageIdentifier: l1a.retch
PackageVersion: @VERSION@
InstallerType: portable
Commands:
  - retch
Installers:
  - Architecture: x64
    InstallerUrl: https://github.com/l1a/retch/releases/download/v@VERSION@/retch-windows-x86_64.exe
    InstallerSha256: @SHA256_X86_64@
  - Architecture: arm64
    InstallerUrl: https://github.com/l1a/retch/releases/download/v@VERSION@/retch-windows-arm64.exe
    InstallerSha256: @SHA256_ARM64@
ManifestType: installer
ManifestVersion: 1.28.0
""",
    "locale": """\
# yaml-language-server: $schema=https://aka.ms/winget-manifest.defaultLocale.1.28.0.schema.json
PackageIdentifier: l1a.retch
PackageVersion: @VERSION@
PackageLocale: en-US
Publisher: Ken Tobias
PackageName: retch
License: GPL-3.0-or-later
ShortDescription: A fast, feature-rich system information fetcher written in Rust
ReleaseNotesUrl: https://github.com/l1a/retch/releases/tag/v@VERSION@
ManifestType: defaultLocale
ManifestVersion: 1.28.0
""",
}

_REAL_SHA = "77CCF85843D24AC3216AB31D2584FF4A95869266C59DDB8BC83819425CFC2033"


def _self_test() -> int:
    failures: list[str] = []

    def check(name: str, cond: bool, detail: str = "") -> None:
        if not cond:
            failures.append(f"{name}: {detail}")

    def expect_problem(label: str, key: str, old: str, new: str, needle: str) -> None:
        texts = dict(_GOOD)
        check(f"{label} (fixture carries {old!r})", old in texts[key], "fixture changed shape")
        texts[key] = texts[key].replace(old, new)
        probs = check_templates(texts)
        check(label, any(needle in p for p in probs), f"got {probs}")

    clean = check_templates(_GOOD)
    check("template fixture clean", clean == [], f"got {clean}")

    live_paths = {k: WINGET_DIR / fname for k, fname in FILES.items()}
    if all(p.is_file() for p in live_paths.values()):
        live_texts = {k: p.read_text(encoding="utf-8") for k, p in live_paths.items()}
        live_probs = check_templates(live_texts)
        check("live templates clean", live_probs == [], f"got {live_probs}")

    expect_problem("pinned version detected", "version", "PackageVersion: @VERSION@", "PackageVersion: 0.28.1", "records a version number")
    expect_problem("wrong DefaultLocale detected", "version", "DefaultLocale: en-US", "DefaultLocale: fr-FR", "DefaultLocale")
    expect_problem("mismatched PackageIdentifier detected", "installer", "PackageIdentifier: l1a.retch", "PackageIdentifier: other.pkg", "PackageIdentifier")
    expect_problem("wrong InstallerType detected", "installer", "InstallerType: portable", "InstallerType: exe", "InstallerType must be 'portable'")
    expect_problem("missing command detected", "installer", "  - retch\n", "", "Commands entry")
    expect_problem("pinned x64 sha detected", "installer", "@SHA256_X86_64@", _REAL_SHA, "records a sha256 digest")
    expect_problem("pinned arm64 sha detected", "installer", "@SHA256_ARM64@", _REAL_SHA, "records a sha256 digest")
    expect_problem("broken x64 URL detected", "installer", "retch-windows-x86_64.exe", "retch-win64.exe", "missing x64 InstallerUrl")
    expect_problem("wrong ManifestVersion detected", "locale", "ManifestVersion: 1.28.0", "ManifestVersion: 1.10.0", "ManifestVersion")
    expect_problem("wrong schema header detected", "version", "1.28.0.schema.json", "1.10.0.schema.json", "line 1 is not")
    expect_problem("broken ReleaseNotesUrl detected", "locale", "releases/tag/v@VERSION@", "releases/latest", "ReleaseNotesUrl")

    if failures:
        for f in failures:
            print(f"  FAIL {f}", file=sys.stderr)
        print(f"winget_check.py self-test FAILED ({len(failures)})", file=sys.stderr)
        return 1
    print(f"winget_check.py self-test passed (template v{TEMPLATE_VERSION})")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--self-test", action="store_true", help="run built-in tests and exit")
    args = ap.parse_args()
    if args.self_test:
        return _self_test()

    texts: dict[str, str] = {}
    for key, fname in FILES.items():
        path = WINGET_DIR / fname
        if not path.is_file():
            print(f"error: {path} does not exist", file=sys.stderr)
            return 1
        texts[key] = path.read_text(encoding="utf-8")

    problems = check_templates(texts)
    if problems:
        for p in problems:
            print(f"[winget-check] {p}", file=sys.stderr)
        return 1
    print("[winget-check] packaging/winget/* are templates (record no version, no checksum)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
