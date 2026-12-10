#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 l1a
"""Assert every channel's description and licence agree with packaging/metadata.toml.

WHY THIS EXISTS
---------------
Each channel shows users a description and a licence, and until v0.17.9 each one was written
separately and checked by nothing. The v0.17.9 review found four of them wrong at once:

  * the Nix derivation declared `licenses.gpl3Only` for a GPL-3.0-**or-later** project;
  * the AUR PKGBUILD still used the legacy `GPL3` rather than the SPDX identifier;
  * `flake.nix` and the GitHub About box both advertised "short/long output modes", two of
    the four modes that exist;
  * the COPR project page quoted one machine's benchmark numbers from an old release.

The last two are the telling ones: they live on services, not in any file a release
publishes, so no release step had ever touched them. `packaging/metadata.toml` is now the one
place the text is written, this script fails when a channel's copy drifts from it, and the two
service-side copies are pushed at release time (`copr.yml` on the tag; `--sync-github`, via
`just github-metadata`).

WHAT IT CHECKS
--------------
All offline, deterministic and free:

  1. retch-cli's Cargo.toml `description` BEGINS with `summary`; the PKGBUILD `pkgdesc`, the
     spec's `Summary:`, and the Scoop manifest's `description` EQUAL it.
  2. The Homebrew formula's `desc` equals `brew_desc`, and `brew_desc` obeys `brew audit`'s
     rules (no leading article, no formula name, no trailing full stop, at most 80 chars).
  3. Every licence field names `license`, in its channel's vocabulary.
  4. The GitHub description and topics are within GitHub's limits.
  5. The COPR project-page files exist, are non-empty and LF-only, and indent no paragraph line
     by 4+ spaces outside a code fence -- COPR renders Markdown, and such a line becomes a
     code block (the 2026-08-31 description bug).
  6. Long-form channel text has a single source:
     - `packaging/copr/project-description.md` equals the `<!-- BEGIN copr-description -->` ...
       `<!-- END copr-description -->` block in `README.md`, and every Markdown link in that
       block is an absolute `https://` URL (COPR renders on `copr.fedorainfracloud.org` and
       does not resolve repo-relative paths or `#anchor` fragments, whereas crates.io rewrites
       repo-relative file links in the rest of `README.md` to `blob/HEAD/...`).
     - `crates/sysinfo/src/lib.rs` includes `../README.md` via `#![doc = include_str!(...)]`
       so `docs.rs` and `crates/sysinfo/README.md` are one text.
  7. HTML `srcset` attributes in `README.md` (outside fenced code blocks and inline code spans)
     must use absolute `https://` URLs (`crates_io_markdown` / `ammonia` rewrites `<img src>`
     but leaves `<source srcset>` relative, breaking `<picture>` banners on crates.io).

Files are read as BYTES and decoded, not with `read_text()`: universal-newline decoding turns
CRLF into LF on the way in, which would make the CR check in (5) a check that cannot fail.

WHAT IT IS NOT
--------------
It does not judge whether the prose is TRUE -- a README can agree with itself and still name a
flag that does not exist, which is what the v0.17.9 review also found. That is a human review
before tagging, and docs/RELEASE.md §3 says so.
"""

from __future__ import annotations

import argparse
import json
import re
import shutil
import subprocess
import sys
import tomllib
from html.parser import HTMLParser
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
META = REPO / "packaging" / "metadata.toml"
REPO_SLUG = "l1a/retch"

FILES = {
    "cargo_cli": "Cargo.toml",
    "cargo_sysinfo": "crates/sysinfo/Cargo.toml",
    "pkgbuild": "packaging/aur/PKGBUILD",
    "spec": "packaging/copr/retch.spec",
    "deb_control": "packaging/deb/control.in",
    "deb_copyright": "packaging/deb/copyright",
    "formula": "packaging/homebrew/retch.rb",
    "scoop": "packaging/scoop/retch.json",
    "winget_locale": "packaging/winget/l1a.retch.locale.en-US.yaml",
    "readme": "README.md",
    "sysinfo_lib": "crates/sysinfo/src/lib.rs",
}

EXPECTED_BINSTALL_OVERRIDES = {
    "x86_64-unknown-linux-gnu": "{ repo }/releases/download/v{ version }/retch-linux-x86_64",
    "aarch64-unknown-linux-gnu": "{ repo }/releases/download/v{ version }/retch-linux-arm64",
    "aarch64-apple-darwin": "{ repo }/releases/download/v{ version }/retch-macos-arm64",
    "x86_64-pc-windows-msvc": "{ repo }/releases/download/v{ version }/retch-windows-x86_64.exe",
    "aarch64-pc-windows-msvc": "{ repo }/releases/download/v{ version }/retch-windows-arm64.exe",
}

COPR_BEGIN_RE = re.compile(r"^<!-- BEGIN copr-description\b[^>]*-->[ \t]*\n", re.M)
COPR_END_RE = re.compile(r"^<!-- END copr-description -->[ \t]*(?:\n|$)", re.M)
MD_LINK_RE = re.compile(r"!?\[[^\]]*\]\(([^)\s]+)(?:\s+[^)]*)?\)")
SYSINFO_README_DOC = '#![doc = include_str!("../README.md")]'

TOPIC_RE = re.compile(r"^[a-z0-9][a-z0-9-]{0,49}$")
GITHUB_DESCRIPTION_MAX = 350
GITHUB_TOPICS_MAX = 20
BREW_DESC_MAX = 80


class ParseError(Exception):
    """metadata.toml is malformed, or a checked file lacks a field this script needs."""


def load_meta(text: str) -> dict:
    """Parse metadata.toml and insist on every key the checks and the syncs rely on."""
    try:
        meta = tomllib.loads(text)
    except tomllib.TOMLDecodeError as exc:
        raise ParseError(f"metadata.toml: {exc}") from exc
    for key in ("summary", "brew_desc", "license"):
        if not isinstance(meta.get(key), str) or not meta[key].strip():
            raise ParseError(f"metadata.toml: `{key}` must be a non-empty string")
    github = meta.get("github")
    if (
        not isinstance(github, dict)
        or not isinstance(github.get("description"), str)
        or not isinstance(github.get("topics"), list)
    ):
        raise ParseError("metadata.toml: [github] needs `description` (string) and `topics` (list)")
    copr = meta.get("copr")
    if not isinstance(copr, dict) or not all(
        isinstance(copr.get(k), str) for k in ("description", "instructions")
    ):
        raise ParseError("metadata.toml: [copr] needs `description` and `instructions` paths")
    return meta


def _read(path: Path) -> str:
    # Bytes, then decode: `read_text()` would translate CRLF and hide it from check (5).
    return path.read_bytes().decode("utf-8")


def read_texts(meta: dict) -> dict[str, str]:
    texts = {key: _read(REPO / rel) for key, rel in FILES.items()}
    texts["copr_description"] = _read(REPO / meta["copr"]["description"])
    texts["copr_instructions"] = _read(REPO / meta["copr"]["instructions"])
    return texts


def _field(text: str, pattern: str, what: str) -> str:
    """The first match of `pattern` (one group), or ParseError naming what was missing."""
    m = re.search(pattern, text, re.M)
    if not m:
        raise ParseError(f"no {what}")
    return m.group(1).strip()


def extract_copr_description(readme_text: str) -> str:
    """Return the marked COPR description block from README.md, or raise ParseError."""
    begins = list(COPR_BEGIN_RE.finditer(readme_text))
    ends = list(COPR_END_RE.finditer(readme_text))
    if len(begins) != 1 or len(ends) != 1 or ends[0].start() < begins[0].end():
        raise ParseError(
            "README.md: expected exactly one <!-- BEGIN copr-description --> ... "
            "<!-- END copr-description --> block"
        )
    return readme_text[begins[0].end() : ends[0].start()]


def check_copr_markdown(
    text: str, label: str, *, require_https_links: bool = False
) -> list[str]:
    problems: list[str] = []
    if not text.strip():
        problems.append(f"{label} is empty")
    if "\r" in text:
        problems.append(f"{label} contains CR bytes; COPR stores exactly what is sent")
    fenced = False
    for number, line in enumerate(text.split("\n"), 1):
        if line.lstrip().startswith("```"):
            fenced = not fenced
            continue
        if not fenced and line.strip() and (line.startswith("    ") or line.startswith("\t")):
            problems.append(
                f"{label} line {number} is indented 4+ spaces outside a code fence, which "
                f"COPR's Markdown renders as a code block: {line.strip()[:60]!r}"
            )
        if not fenced and require_https_links:
            for match in MD_LINK_RE.finditer(line):
                target = match.group(1)
                if not target.startswith("https://"):
                    problems.append(
                        f"{label} line {number} links to {target!r}, not an absolute https:// "
                        f"URL (COPR renders on its own domain and will not resolve relative or "
                        f"#anchor links)"
                    )
    return problems


INLINE_CODE_RE = re.compile(r"(`+)(?!`)[^\n]*?(?<!`)\1(?!`)")
FENCE_OPEN_RE = re.compile(r"^[ \t]*(`{3,}|~{3,})(.*)$")


def _strip_markdown_code(text: str) -> str:
    """Blank out fenced code blocks and inline code spans while preserving line numbers."""
    out_lines: list[str] = []
    fence_char: str | None = None
    fence_len = 0

    for line in text.split("\n"):
        stripped_cr = line.rstrip("\r")
        if fence_char is not None:
            out_lines.append("")
            if re.match(rf"^[ \t]*{re.escape(fence_char)}{{{fence_len},}}[ \t]*$", stripped_cr):
                fence_char = None
                fence_len = 0
            continue

        fence_match = FENCE_OPEN_RE.match(stripped_cr)
        if fence_match:
            marker, info = fence_match.group(1), fence_match.group(2)
            # In CommonMark, backtick fence info strings cannot contain backticks;
            # lines like ```inline``` are inline code spans on a paragraph line.
            if marker[0] == "~" or "`" not in info:
                fence_char = marker[0]
                fence_len = len(marker)
                out_lines.append("")
                continue

        out_lines.append(INLINE_CODE_RE.sub(lambda m: " " * len(m.group(0)), line))

    return "\n".join(out_lines)


def _iter_srcset_urls(value: str) -> list[str]:
    """Parse candidate URLs from an HTML srcset attribute per WHATWG srcset rules."""
    urls: list[str] = []
    n = len(value)
    pos = 0

    while pos < n:
        while pos < n and (value[pos].isspace() or value[pos] == ","):
            pos += 1
        if pos >= n:
            break

        start = pos
        while pos < n and not value[pos].isspace():
            pos += 1
        token = value[start:pos]

        if token.endswith(","):
            urls.append(token.rstrip(","))
            continue

        urls.append(token)
        while pos < n and value[pos].isspace():
            pos += 1

        paren_depth = 0
        while pos < n:
            ch = value[pos]
            if ch == "(":
                paren_depth += 1
            elif ch == ")" and paren_depth > 0:
                paren_depth -= 1
            elif ch == "," and paren_depth == 0:
                pos += 1
                break
            pos += 1

    return urls


class _SrcsetParser(HTMLParser):
    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.findings: list[tuple[int, str, str]] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        lineno = self.getpos()[0]
        for name, value in attrs:
            if name.lower() == "srcset":
                self.findings.append((lineno, tag, "" if value is None else value))


def check_readme_srcset(text: str, label: str = "README.md") -> list[str]:
    """Verify HTML srcset attributes outside Markdown code use absolute https:// URLs."""
    problems: list[str] = []
    parser = _SrcsetParser()
    parser.feed(_strip_markdown_code(text))
    parser.close()

    for lineno, tag, value in parser.findings:
        urls = _iter_srcset_urls(value)
        if not urls:
            problems.append(f"{label} line {lineno} <{tag}> has an empty srcset attribute")
            continue
        for url in urls:
            if not url.startswith("https://"):
                problems.append(
                    f"{label} line {lineno} <{tag}> srcset uses {url!r}, not an absolute "
                    f"https:// URL (crates.io does not rewrite relative srcset URLs)"
                )
    return problems


def check_channels(meta: dict, texts: dict[str, str]) -> list[str]:
    """Return a list of problems; empty means every channel agrees with metadata.toml."""
    problems: list[str] = []
    summary, brew_desc, licence = meta["summary"], meta["brew_desc"], meta["license"]

    def expect(where: str, got: str | None, want: str) -> None:
        if got != want:
            problems.append(f"{where} is {got!r}, not {want!r}")

    # 1 and 3 for the two crates, read with a real TOML parser.
    try:
        cli = tomllib.loads(texts["cargo_cli"])["package"]
        sysinfo = tomllib.loads(texts["cargo_sysinfo"])["package"]
    except (tomllib.TOMLDecodeError, KeyError) as exc:
        return [f"could not read a Cargo.toml [package] table: {exc}"]
    description = cli.get("description", "")
    if not description.startswith(summary):
        problems.append(
            f"Cargo.toml description {description!r} does not begin with the summary "
            f"{summary!r} (crates.io shows it as the one-liner)"
        )
    expect("Cargo.toml license", cli.get("license"), licence)
    expect("crates/sysinfo/Cargo.toml license", sysinfo.get("license"), licence)

    binstall = cli.get("metadata", {}).get("binstall")
    if not isinstance(binstall, dict):
        problems.append("Cargo.toml missing [package.metadata.binstall] table")
    else:
        expect("Cargo.toml [package.metadata.binstall] pkg-fmt", binstall.get("pkg-fmt"), "bin")
        overrides = binstall.get("overrides")
        if not isinstance(overrides, dict):
            problems.append("Cargo.toml missing [package.metadata.binstall.overrides] table")
        else:
            for target_triple, want_url in EXPECTED_BINSTALL_OVERRIDES.items():
                entry = overrides.get(target_triple)
                if not isinstance(entry, dict):
                    problems.append(
                        f"Cargo.toml missing [package.metadata.binstall.overrides.{target_triple}]"
                    )
                else:
                    expect(
                        f"Cargo.toml binstall override {target_triple} pkg-url",
                        entry.get("pkg-url"),
                        want_url,
                    )

    # 1, 2 and 3 for the packaging files. Each is parsed independently so one missing field
    # does not hide a drift in the next file.
    fields = [
        ("PKGBUILD pkgdesc", "pkgbuild", r'^pkgdesc="([^"]*)"', summary),
        ("PKGBUILD license", "pkgbuild", r"^license=\('([^']*)'\)", licence),
        ("spec Summary", "spec", r"^Summary:\s*(.+)$", summary),
        ("spec License", "spec", r"^License:\s*(.+)$", licence),
        ("Debian control Description", "deb_control", r"^Description:\s*(.+)$", brew_desc),
        ("Debian copyright License", "deb_copyright", r"^License:\s*(.+)$", licence),
        ("formula desc", "formula", r'^\s*desc\s+"([^"]*)"', brew_desc),
        ("formula license", "formula", r'^\s*license\s+"([^"]*)"', licence),
        ("winget ShortDescription", "winget_locale", r"^ShortDescription:\s*(.+)$", summary),
        ("winget License", "winget_locale", r"^License:\s*(.+)$", licence),
    ]
    for where, key, pattern, want in fields:
        try:
            expect(where, _field(texts[key], pattern, where), want)
        except ParseError as exc:
            problems.append(str(exc))

    try:
        scoop = json.loads(texts["scoop"])
    except json.JSONDecodeError as exc:
        problems.append(f"could not parse packaging/scoop/retch.json: {exc}")
    else:
        expect("scoop description", scoop.get("description"), summary)
        expect("scoop license", scoop.get("license"), licence)

    # 2. `brew audit`'s rules for `desc`, checked here because brew only runs on macOS CI.
    if len(brew_desc) > BREW_DESC_MAX:
        problems.append(f"brew_desc is {len(brew_desc)} characters; brew audit allows {BREW_DESC_MAX}")
    if re.match(r"(?i)(a|an|the)\s", brew_desc):
        problems.append(f"brew_desc {brew_desc!r} starts with an article, which brew audit rejects")
    if "retch" in brew_desc.lower():
        problems.append(f"brew_desc {brew_desc!r} contains the formula name, which brew audit rejects")
    if brew_desc.endswith("."):
        problems.append(f"brew_desc {brew_desc!r} ends with a full stop, which brew audit rejects")

    # 4. GitHub's limits, so `--sync-github` is not the first thing to discover them.
    github_description = meta["github"]["description"]
    topics = meta["github"]["topics"]
    if not github_description.strip():
        problems.append("[github] description is empty")
    if len(github_description) > GITHUB_DESCRIPTION_MAX:
        problems.append(
            f"[github] description is {len(github_description)} characters; GitHub allows "
            f"{GITHUB_DESCRIPTION_MAX}"
        )
    if len(topics) > GITHUB_TOPICS_MAX:
        problems.append(f"[github] has {len(topics)} topics; GitHub allows {GITHUB_TOPICS_MAX}")
    if len(set(topics)) != len(topics):
        problems.append("[github] topics contain a duplicate")
    for topic in topics:
        if not isinstance(topic, str) or not TOPIC_RE.match(topic):
            problems.append(f"[github] topic {topic!r} is not lowercase letters, digits and hyphens")

    # 5. The COPR project page and single-source long-form text invariants.
    problems.extend(
        check_copr_markdown(texts["copr_description"], "COPR description", require_https_links=True)
    )
    problems.extend(check_copr_markdown(texts["copr_instructions"], "COPR instructions"))
    try:
        readme_copr = extract_copr_description(texts["readme"])
        if texts["copr_description"] != readme_copr:
            problems.append(
                "COPR description (packaging/copr/project-description.md) differs from the "
                "<!-- BEGIN copr-description --> block in README.md (run "
                "`python3 scripts/metadata_check.py --sync-copr` to sync from README.md)"
            )
    except ParseError as exc:
        problems.append(str(exc))

    sysinfo_lines = [line.strip() for line in texts["sysinfo_lib"].splitlines()]
    if SYSINFO_README_DOC not in sysinfo_lines:
        problems.append(
            f"crates/sysinfo/src/lib.rs is missing `{SYSINFO_README_DOC}` "
            f"(keeps docs.rs and crates/sysinfo/README.md as one text)"
        )
    problems.extend(check_readme_srcset(texts["readme"], "README.md"))
    return problems


# ── GitHub sync ──────────────────────────────────────────────────────────────


def _gh(*args: str) -> str:
    gh = shutil.which("gh")
    if gh is None:
        raise RuntimeError("gh is not on PATH")
    result = subprocess.run([gh, *args], capture_output=True, text=True, encoding="utf-8")
    if result.returncode != 0:
        raise RuntimeError(f"`gh {' '.join(args[:3])} ...` failed: {result.stderr.strip()}")
    return result.stdout


def github_state() -> tuple[str, list[str]]:
    data = json.loads(_gh("repo", "view", REPO_SLUG, "--json", "description,repositoryTopics"))
    topics = sorted(t["name"] for t in (data.get("repositoryTopics") or []))
    return data.get("description") or "", topics


def sync_github(meta: dict, dry_run: bool) -> int:
    """Make the repository's description and topics exactly metadata.toml's, then read back."""
    want_description = meta["github"]["description"]
    want_topics = sorted(meta["github"]["topics"])
    have_description, have_topics = github_state()

    if have_description == want_description and have_topics == want_topics:
        print(f"[github-metadata] {REPO_SLUG} already matches packaging/metadata.toml")
        return 0
    if have_description != want_description:
        print(f"[github-metadata] description: {have_description!r}\n"
              f"                          -> {want_description!r}")
    if have_topics != want_topics:
        print(f"[github-metadata] topics: {have_topics} -> {want_topics}")
    if dry_run:
        print("[github-metadata] --dry-run: nothing changed")
        return 0

    if have_description != want_description:
        _gh("repo", "edit", REPO_SLUG, "--description", want_description)
    if have_topics != want_topics:
        # PUT replaces the whole list, so a topic dropped from metadata.toml is dropped here.
        args = ["api", "-X", "PUT", f"repos/{REPO_SLUG}/topics"]
        for topic in want_topics:
            args += ["-f", f"names[]={topic}"]
        _gh(*args)

    # Read back rather than trust the exit codes: the claim is that GitHub now shows this.
    got_description, got_topics = github_state()
    if got_description != want_description or got_topics != want_topics:
        print(f"[github-metadata] read-back disagrees: {got_description!r} {got_topics}",
              file=sys.stderr)
        return 1
    print(f"[github-metadata] {REPO_SLUG} updated and read back")
    return 0


# ── self-test ────────────────────────────────────────────────────────────────

_META = """\
summary = "A fast thing written in Rust"
brew_desc = "Fast thing"
license = "GPL-3.0-or-later"
[github]
description = "Fast thing."
topics = ["cli", "rust"]
[copr]
description = "d.md"
instructions = "i.md"
"""

_COPR_DESC_FIXTURE = (
    "**retch** is fast; see [repo](https://github.com/l1a/retch).\n\n"
    "* an item\n\n"
    "```\n"
    "    indented code is fine inside a fence\n"
    "```\n"
)

_BINSTALL_FIXTURE = "\n".join(
    ["[package.metadata.binstall]", 'pkg-fmt = "bin"']
    + [
        f"\n[package.metadata.binstall.overrides.{target}]\npkg-url = \"{url}\""
        for target, url in EXPECTED_BINSTALL_OVERRIDES.items()
    ]
)

_TEXTS = {
    "cargo_cli": (
        '[package]\nname = "retch-cli"\ndescription = "A fast thing written in Rust (like others)"\nlicense = "GPL-3.0-or-later"\n\n'
        + _BINSTALL_FIXTURE
        + "\n"
    ),
    "cargo_sysinfo": '[package]\nname = "retch-sysinfo"\ndescription = "A library"\nlicense = "GPL-3.0-or-later"\n',
    "pkgbuild": "pkgname=retch\npkgdesc=\"A fast thing written in Rust\"\nlicense=('GPL-3.0-or-later')\n",
    "spec": "Name:           retch\nSummary:        A fast thing written in Rust\nLicense:        GPL-3.0-or-later\n",
    "deb_control": "Package: retch\nDescription: Fast thing\n Long desc.\n",
    "deb_copyright": "Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\nFiles: *\nLicense: GPL-3.0-or-later\n",
    "formula": 'class Retch < Formula\n  desc "Fast thing"\n  license "GPL-3.0-or-later"\nend\n',
    "scoop": '{\n  "description": "A fast thing written in Rust",\n  "license": "GPL-3.0-or-later"\n}\n',
    "winget_locale": "ShortDescription: A fast thing written in Rust\nLicense: GPL-3.0-or-later\n",
    "readme": (
        '<p align="center">\n'
        "  <picture>\n"
        '    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/l1a/retch/main/assets/brand/retch-banner-dark.svg" />\n'
        '    <source media="(prefers-color-scheme: light)" srcset="https://example.com/w_500,c_fill/banner.svg 2x" />\n'
        '    <img alt="retch" src="https://raw.githubusercontent.com/l1a/retch/main/assets/brand/retch-banner-dark.svg" width="520" />\n'
        "  </picture>\n"
        "</p>\n\n"
        "# retch\n\n"
        "<!-- BEGIN copr-description -->\n"
        + _COPR_DESC_FIXTURE
        + "<!-- END copr-description -->\n\n"
        "See [docs](docs/retch.md) outside the COPR block.\n"
        'Inline example `<source srcset="assets/inline.svg" />`.\n\n'
        "```html\n"
        '<source srcset="assets/example.svg" />\n'
        "```\n"
    ),
    "sysinfo_lib": '#![doc = include_str!("../README.md")]\npub mod fetch;\n',
    "copr_description": _COPR_DESC_FIXTURE,
    "copr_instructions": "Install:\n\n```\nsudo dnf install retch\n```\n",
}


def _self_test() -> int:
    failures: list[str] = []

    def check(name: str, cond: bool, detail: str = "") -> None:
        if not cond:
            failures.append(f"{name}: {detail}")

    meta = load_meta(_META)

    def expect_problem(label: str, key: str, old: str, new: str, needle: str) -> None:
        texts = dict(_TEXTS)
        check(f"{label} (fixture carries {old!r})", old in texts[key], "fixture changed shape")
        texts[key] = texts[key].replace(old, new)
        probs = check_channels(meta, texts)
        check(label, any(needle in p for p in probs), f"got {probs}")

    clean = check_channels(meta, _TEXTS)
    check("fixture clean", clean == [], f"got {clean}")

    # The LIVE files must be clean too: one assertion coupling this self-test to the real
    # repository, so it cannot keep passing about fixtures after a real file drifted.
    if META.is_file():
        try:
            live_meta = load_meta(_read(META))
            live = check_channels(live_meta, read_texts(live_meta))
        except (ParseError, FileNotFoundError) as exc:
            live = [str(exc)]
        check("live repository clean", live == [], f"got {live}")

    # Historical v0.17.9 review defects on active channels, each as a fixture.
    expect_problem("legacy AUR GPL3 detected", "pkgbuild", "('GPL-3.0-or-later')", "('GPL3')", "PKGBUILD license")
    expect_problem("indented COPR paragraph detected", "copr_description",
                   "* an item\n", "* an item\n\n    an indented paragraph\n", "code block")

    # Every other channel copy, one drift each.
    expect_problem("pkgdesc drift detected", "pkgbuild", "A fast thing written", "A slow thing written", "PKGBUILD pkgdesc")
    expect_problem("spec Summary drift detected", "spec", "Summary:        A fast", "Summary:        A slow", "spec Summary")
    expect_problem("spec License drift detected", "spec", "License:        GPL-3.0-or-later", "License:        MIT", "spec License")
    expect_problem("deb control Description drift detected", "deb_control", "Description: Fast thing", "Description: Slow thing", "Debian control Description")
    expect_problem("deb copyright License drift detected", "deb_copyright", "License: GPL-3.0-or-later", "License: MIT", "Debian copyright License")
    expect_problem("formula desc drift detected", "formula", 'desc "Fast thing"', 'desc "Slow thing"', "formula desc")
    expect_problem("scoop description drift detected", "scoop", '"A fast thing written in Rust"', '"A slow thing"', "scoop description")
    expect_problem("scoop license drift detected", "scoop", '"GPL-3.0-or-later"', '"MIT"', "scoop license")
    expect_problem("winget ShortDescription drift detected", "winget_locale", "ShortDescription: A fast thing written in Rust", "ShortDescription: A slow thing", "winget ShortDescription")
    expect_problem("winget License drift detected", "winget_locale", "License: GPL-3.0-or-later", "License: MIT", "winget License")
    expect_problem("binstall pkg-fmt drift detected", "cargo_cli", 'pkg-fmt = "bin"', 'pkg-fmt = "tgz"', "pkg-fmt")
    expect_problem("binstall override pkg-url drift detected", "cargo_cli", "retch-windows-arm64.exe", "retch-arm64.zip", "aarch64-pc-windows-msvc pkg-url")
    expect_problem("Cargo description drift detected", "cargo_cli", '"A fast thing written in Rust (like others)"',
                   '"A fetcher"', "does not begin with the summary")
    expect_problem("sysinfo licence drift detected", "cargo_sysinfo", 'license = "GPL-3.0-or-later"',
                   'license = "MIT"', "crates/sysinfo/Cargo.toml license")
    expect_problem("CR in COPR text detected", "copr_instructions", "Install:\n", "Install:\r\n", "CR bytes")

    # 6. Long-form text single-source checks: README <-> COPR description and sysinfo lib.rs.
    expect_problem(
        "COPR description drift from README.md detected",
        "copr_description",
        "* an item\n",
        "* a different item\n",
        "differs from the <!-- BEGIN copr-description --> block in README.md",
    )
    expect_problem(
        "missing COPR marker in README.md detected",
        "readme",
        "<!-- BEGIN copr-description -->\n",
        "",
        "README.md: expected exactly one",
    )
    expect_problem(
        "duplicate COPR marker in README.md detected",
        "readme",
        "<!-- END copr-description -->\n",
        "<!-- END copr-description -->\n<!-- END copr-description -->\n",
        "README.md: expected exactly one",
    )
    for bad_link_label, bad_target in [
        ("relative link in COPR description detected", "docs/retch.md"),
        ("fragment link in COPR description detected", "#configuration"),
        ("plain http link in COPR description detected", "http://example.com"),
    ]:
        bad_copr = _COPR_DESC_FIXTURE.replace("https://github.com/l1a/retch", bad_target)
        bad_texts = {
            **_TEXTS,
            "copr_description": bad_copr,
            "readme": _TEXTS["readme"].replace("https://github.com/l1a/retch", bad_target),
        }
        probs = check_channels(meta, bad_texts)
        check(bad_link_label, any("not an absolute https:// URL" in p for p in probs), f"got {probs}")
    expect_problem(
        "sysinfo lib.rs missing include_str!(\"../README.md\") detected",
        "sysinfo_lib",
        '#![doc = include_str!("../README.md")]',
        "//! manual crate docs",
        "crates/sysinfo/src/lib.rs is missing",
    )

    for bad_srcset_label, bad_srcset, needle in [
        ("relative srcset detected", "assets/brand/retch-banner-dark.svg", "srcset uses 'assets/brand/retch-banner-dark.svg'"),
        ("root-relative srcset detected", "/assets/brand/retch-banner-dark.svg", "srcset uses '/assets/brand/retch-banner-dark.svg'"),
        ("plain http srcset detected", "http://example.com/banner.svg", "srcset uses 'http://example.com/banner.svg'"),
        ("multi-candidate relative srcset detected", "https://example.com/a.svg 1x, assets/b.svg 2x", "srcset uses 'assets/b.svg'"),
        ("comma-delimited relative srcset detected", "https://example.com/a.svg, assets/b.svg", "srcset uses 'assets/b.svg'"),
        ("paren descriptor relative srcset detected", "https://example.com/a.svg (min-width: 1px, max-width: 2px), assets/b.svg", "srcset uses 'assets/b.svg'"),
        ("empty srcset detected", "", "empty srcset attribute"),
    ]:
        expect_problem(
            bad_srcset_label,
            "readme",
            'srcset="https://raw.githubusercontent.com/l1a/retch/main/assets/brand/retch-banner-dark.svg"',
            f'srcset="{bad_srcset}"',
            needle,
        )

    line_probs = check_readme_srcset(
        "```html\n<source srcset=\"assets/fenced.svg\" />\n```\n<source srcset=\"assets/after.svg\" />\n",
        "README.md",
    )
    check(
        "srcset check preserves line numbers across fenced code",
        len(line_probs) == 1 and "README.md line 4 <source>" in line_probs[0],
        f"got {line_probs}",
    )

    # A missing field is reported, not treated as agreement.
    texts = dict(_TEXTS, pkgbuild="pkgname=retch\n")
    probs = check_channels(meta, texts)
    check("missing pkgdesc reported", any("no PKGBUILD pkgdesc" in p for p in probs), f"got {probs}")

    # brew audit's rules, and GitHub's limits.
    for label, brew, needle in [
        ("leading article", "A fast thing", "article"),
        ("formula name", "Fast retch thing", "formula name"),
        ("full stop", "Fast thing.", "full stop"),
        ("too long", "F" * 81, "characters"),
    ]:
        bad = load_meta(_META.replace('brew_desc = "Fast thing"', f'brew_desc = "{brew}"'))
        probs = check_channels(bad, dict(_TEXTS, formula=_TEXTS["formula"].replace('"Fast thing"', f'"{brew}"')))
        check(f"brew {label} detected", any(needle in p for p in probs), f"got {probs}")
    bad = load_meta(_META.replace('["cli", "rust"]', '["cli", "Rust Lang"]'))
    check("bad topic detected", any("topic" in p for p in check_channels(bad, _TEXTS)), "no topic problem")
    bad = load_meta(_META.replace('["cli", "rust"]', '["cli", "cli"]'))
    check("duplicate topic detected", any("duplicate" in p for p in check_channels(bad, _TEXTS)), "no duplicate problem")

    # A malformed metadata.toml raises rather than comparing as empty.
    try:
        load_meta('summary = ""\n')
        check("empty summary raises", False, "load_meta accepted an empty summary")
    except ParseError:
        pass

    if failures:
        for f in failures:
            print(f"  FAIL {f}", file=sys.stderr)
        print(f"metadata_check.py self-test FAILED ({len(failures)})", file=sys.stderr)
        return 1
    print("metadata_check.py self-test passed")
    return 0


def sync_copr_description(meta: dict) -> int:
    """Write README.md's marked copr-description block to packaging/copr/project-description.md."""
    readme_text = _read(REPO / FILES["readme"])
    block = extract_copr_description(readme_text)
    dest = REPO / meta["copr"]["description"]
    dest.write_bytes(block.encode("utf-8"))
    print(f"[metadata-check] synced {meta['copr']['description']} from README.md")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--self-test", action="store_true", help="run the built-in assertions")
    ap.add_argument("--sync-copr", action="store_true",
                    help="write README.md's marked copr-description block to project-description.md")
    ap.add_argument("--sync-github", action="store_true",
                    help="after checking, set the GitHub description and topics from metadata.toml")
    ap.add_argument("--dry-run", action="store_true", help="with --sync-github: show, change nothing")
    args = ap.parse_args()

    if args.self_test:
        return _self_test()

    try:
        meta = load_meta(_read(META))
        if args.sync_copr:
            sync_copr_description(meta)
        problems = check_channels(meta, read_texts(meta))
    except (ParseError, FileNotFoundError) as exc:
        print(f"[metadata-check] {exc}", file=sys.stderr)
        return 1

    if problems:
        for p in problems:
            print(f"[metadata-check] {p}", file=sys.stderr)
        print("[metadata-check] packaging/metadata.toml is the source; bring the channel back "
              "in line with it (or change it there, deliberately)", file=sys.stderr)
        return 1
    print("[metadata-check] channel descriptions and licences agree with packaging/metadata.toml")

    if args.sync_github:
        try:
            return sync_github(meta, args.dry_run)
        except RuntimeError as exc:
            print(f"[github-metadata] {exc}", file=sys.stderr)
            return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
