#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
# Copyright (C) 2026 Ken Tobias
"""Publish the benchmark dashboard pages (benches/dashboard/) to gh-pages.

The HTML/JS templates live in the repository so they are reviewed like code; gh-pages receives
copies alongside SHA-256-verified Chart.js bundles extracted directly from npm release tarballs
so the dashboard never depends on third-party CDNs at runtime. github-action-benchmark writes its
stock index.html only when none exists, so a published page is never overwritten by CI.

Usage: publish_bench_page.py [--dry-run | --self-test]
  --dry-run    clone, stage pages + vendor bundles, show the diff, and stop (nothing is pushed).
  --self-test  run offline verification tests without touching git or the network.
Asks before pushing; BENCH_PAGE_CONFIRM=y answers without a terminal.
"""

import argparse
import hashlib
import html.parser
import io
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.parse
import urllib.request
from pathlib import Path

REPO_ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SOURCE = os.path.join(REPO_ROOT, "benches", "dashboard")
BRANCH = "gh-pages"
MAX_RETRIES = 3
MAX_TGZ_BYTES = 16 * 1024 * 1024
MAX_MEMBER_BYTES = 5 * 1024 * 1024

PAGE_FILES = (
    ("index.html", "dev/bench/index.html"),
    ("model.js", "dev/bench/model.js"),
    ("archive-index.html", "dev/bench/archive/index.html"),
    ("root-index.html", "index.html"),
)

VENDOR_ASSETS = (
    {
        "dest": "dev/bench/chart.umd.js",
        "url": "https://registry.npmjs.org/chart.js/-/chart.js-4.4.4.tgz",
        "member": "package/dist/chart.umd.js",
        "sha256": "fed6a739f8d0f0687174de6cd14745fc0fc7809144ab113d22908a26bf0d7fea",
    },
    {
        "dest": "dev/bench/archive/Chart.min.js",
        "url": "https://registry.npmjs.org/chart.js/-/chart.js-2.9.2.tgz",
        "member": "package/dist/Chart.min.js",
        "sha256": "6485aa93c81317de6df661c89711cbe32718bb9d881d5703884f6be566ae3631",
    },
)

class _ScriptSrcParser(html.parser.HTMLParser):
    def __init__(self) -> None:
        super().__init__()
        self.srcs: list[str] = []

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        if tag.lower() == "script":
            for key, value in attrs:
                if key.lower() == "src" and value is not None:
                    self.srcs.append(value.strip())


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def _default_fetcher(url: str) -> bytes:
    parsed = urllib.parse.urlparse(url)
    if parsed.scheme != "https":
        raise ValueError(f"refusing non-HTTPS tarball URL: {url!r}")
    req = urllib.request.Request(url, headers={"User-Agent": "retch-bench-page/1"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        if urllib.parse.urlparse(resp.geturl()).scheme != "https":
            raise ValueError(f"refusing redirect to non-HTTPS URL: {resp.geturl()!r}")
        data = resp.read(MAX_TGZ_BYTES + 1)
    if len(data) > MAX_TGZ_BYTES:
        raise ValueError(f"tarball exceeds {MAX_TGZ_BYTES} bytes: {url}")
    return data


def extract_verified_tgz_member(
    tgz_bytes: bytes,
    member: str,
    expected_sha256: str,
    max_bytes: int = MAX_MEMBER_BYTES,
) -> bytes:
    """Extract a single regular-file member from a gzipped tarball and verify its SHA-256."""
    with tarfile.open(fileobj=io.BytesIO(tgz_bytes), mode="r:gz") as tf:
        try:
            info = tf.getmember(member)
        except KeyError as exc:
            raise ValueError(f"missing tarball member: {member}") from exc
        if not info.isfile():
            raise ValueError(f"tarball member is not a regular file: {member}")
        if info.size < 0 or info.size > max_bytes:
            raise ValueError(f"tarball member {member} size out of range: {info.size}")
        stream = tf.extractfile(info)
        if stream is None:
            raise ValueError(f"could not read tarball member: {member}")
        data = stream.read(max_bytes + 1)
    if len(data) > max_bytes:
        raise ValueError(f"tarball member {member} exceeded {max_bytes} bytes")
    actual = sha256_bytes(data)
    if actual != expected_sha256:
        raise ValueError(
            f"SHA-256 mismatch for {member}: expected {expected_sha256}, got {actual}"
        )
    return data


def ensure_vendor_asset(dest_path: str, spec: dict, fetcher=None) -> bool:
    """Ensure `dest_path` exists and matches `spec['sha256']`. Returns True if written."""
    path = Path(dest_path)
    if path.is_file():
        if sha256_bytes(path.read_bytes()) == spec["sha256"]:
            return False

    fetch = fetcher or _default_fetcher
    tgz_bytes = fetch(spec["url"])
    content = extract_verified_tgz_member(tgz_bytes, spec["member"], spec["sha256"])
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(content)
    return True


def validate_dashboard_sources(source_dir: str) -> list[str]:
    """Verify dashboard templates exist and load only self-hosted scripts."""
    errors: list[str] = []
    root = Path(source_dir)
    for src_name, _ in PAGE_FILES:
        if not (root / src_name).is_file():
            errors.append(f"missing dashboard source file: {src_name}")

    required_bundles = {
        "index.html": Path(VENDOR_ASSETS[0]["dest"]).name,
        "archive-index.html": Path(VENDOR_ASSETS[1]["dest"]).name,
    }
    for src_name, _ in PAGE_FILES:
        if not src_name.endswith(".html"):
            continue
        html_path = root / src_name
        if not html_path.is_file():
            continue
        text = html_path.read_text(encoding="utf-8")
        parser = _ScriptSrcParser()
        parser.feed(text)
        parser.close()
        for src in parser.srcs:
            parsed = urllib.parse.urlparse(src)
            if parsed.scheme or parsed.netloc or src.startswith("//"):
                errors.append(f"{src_name} references external script: {src}")
        expected_bundle = required_bundles.get(src_name)
        if expected_bundle and expected_bundle not in parser.srcs:
            errors.append(f"{src_name} missing local script src={expected_bundle!r}")

    root_html = root / "root-index.html"
    if root_html.is_file():
        root_text = root_html.read_text(encoding="utf-8")
        if "dev/bench/" not in root_text:
            errors.append("root-index.html does not redirect to dev/bench/")

    return errors


def git(*args, capture=False):
    return (
        subprocess.run(["git", *args], check=True, text=True, capture_output=capture).stdout
        if capture
        else subprocess.run(["git", *args], check=True)
    )


def confirm():
    answer = os.environ.get("BENCH_PAGE_CONFIRM")
    if answer is not None:
        print(
            f"Publish the dashboard page to gh-pages? [y/N] {answer}   (answered by BENCH_PAGE_CONFIRM)"
        )
    elif sys.stdin.isatty():
        answer = input("Publish the dashboard page to gh-pages? [y/N] ")
    else:
        print("No terminal to confirm on; re-run with BENCH_PAGE_CONFIRM=y.", file=sys.stderr)
        return False
    return answer.strip().lower() in ("y", "yes")


def _make_tgz(entries: list[tuple[str, bytes, int]]) -> bytes:
    buf = io.BytesIO()
    with tarfile.open(fileobj=buf, mode="w:gz") as tf:
        for name, data, typ in entries:
            ti = tarfile.TarInfo(name=name)
            ti.type = typ
            if typ == tarfile.SYMTYPE:
                ti.linkname = "/etc/passwd"
                ti.size = 0
                tf.addfile(ti)
            else:
                ti.size = len(data)
                tf.addfile(ti, io.BytesIO(data))
    return buf.getvalue()


def _self_test() -> int:
    failures: list[str] = []

    def check(name: str, cond: bool, detail: str = "") -> None:
        if not cond:
            failures.append(f"{name}: {detail}")

    sample_js = b"console.log('chart-test');\n"
    sample_sha = sha256_bytes(sample_js)
    good_tgz = _make_tgz(
        [
            ("package/dist/chart.umd.js", sample_js, tarfile.REGTYPE),
            ("package/dist/evil-link", b"", tarfile.SYMTYPE),
        ]
    )

    try:
        out = extract_verified_tgz_member(good_tgz, "package/dist/chart.umd.js", sample_sha)
        check("extract matching member", out == sample_js, f"unexpected bytes: {out!r}")
    except Exception as exc:
        failures.append(f"extract matching member raised: {exc}")

    for label, fn in (
        (
            "reject wrong sha256",
            lambda: extract_verified_tgz_member(good_tgz, "package/dist/chart.umd.js", "0" * 64),
        ),
        (
            "reject missing member",
            lambda: extract_verified_tgz_member(good_tgz, "package/dist/missing.js", sample_sha),
        ),
        (
            "reject symlink member",
            lambda: extract_verified_tgz_member(good_tgz, "package/dist/evil-link", sample_sha),
        ),
        (
            "reject oversized member",
            lambda: extract_verified_tgz_member(
                good_tgz, "package/dist/chart.umd.js", sample_sha, max_bytes=4
            ),
        ),
    ):
        try:
            fn()
            failures.append(f"{label}: expected ValueError")
        except ValueError:
            pass

    with tempfile.TemporaryDirectory() as tmp:
        dest = os.path.join(tmp, "dev", "bench", "chart.umd.js")
        spec = {
            "dest": "dev/bench/chart.umd.js",
            "url": "https://example.invalid/chart.tgz",
            "member": "package/dist/chart.umd.js",
            "sha256": sample_sha,
        }
        fetches = 0

        def fake_fetch(_url: str) -> bytes:
            nonlocal fetches
            fetches += 1
            return good_tgz

        wrote1 = ensure_vendor_asset(dest, spec, fetcher=fake_fetch)
        check("write missing asset", wrote1 and fetches == 1, f"wrote1={wrote1}, fetches={fetches}")
        wrote2 = ensure_vendor_asset(dest, spec, fetcher=fake_fetch)
        check("skip matching cached asset", not wrote2 and fetches == 1, f"wrote2={wrote2}, fetches={fetches}")
        Path(dest).write_bytes(b"corrupted")
        wrote3 = ensure_vendor_asset(dest, spec, fetcher=fake_fetch)
        check(
            "rewrite tampered asset",
            wrote3 and fetches == 2 and Path(dest).read_bytes() == sample_js,
            f"wrote3={wrote3}, fetches={fetches}",
        )

        bad_src = Path(tmp) / "bad_dash"
        shutil.copytree(SOURCE, bad_src)
        (bad_src / "index.html").write_text(
            '<script src="https://example.invalid/chart.js"></script>\n',
            encoding="utf-8",
        )
        check(
            "HTTPS external script mutation caught",
            bool(validate_dashboard_sources(str(bad_src))),
            "external HTTPS script slipped through",
        )
        (bad_src / "index.html").write_text(
            '<script src="chart.umd.js"></script><script src="//example.invalid/chart.js"></script>\n',
            encoding="utf-8",
        )
        check(
            "protocol-relative external script mutation caught",
            bool(validate_dashboard_sources(str(bad_src))),
            "protocol-relative script slipped through",
        )

    live_errs = validate_dashboard_sources(SOURCE)
    check("live dashboard sources valid", not live_errs, "; ".join(live_errs))

    if failures:
        for f in failures:
            print(f"  FAIL {f}", file=sys.stderr)
        print(f"publish_bench_page.py self-test FAILED ({len(failures)})", file=sys.stderr)
        return 1
    print("publish_bench_page.py self-test passed")
    return 0


def main(argv):
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args(argv)

    if args.self_test:
        return _self_test()

    errors = validate_dashboard_sources(SOURCE)
    if errors:
        for err in errors:
            print(f"dashboard source error: {err}", file=sys.stderr)
        return 1

    origin = git("-C", REPO_ROOT, "remote", "get-url", "origin", capture=True).strip()
    dest_paths = [dest for _, dest in PAGE_FILES] + [a["dest"] for a in VENDOR_ASSETS]

    for attempt in range(1, MAX_RETRIES + 1):
        with tempfile.TemporaryDirectory() as tmp:
            clone = os.path.join(tmp, "gh-pages")
            git(
                "clone",
                "--quiet",
                "--branch",
                BRANCH,
                "--single-branch",
                "--depth",
                "1",
                origin,
                clone,
            )
            for src_name, dest_rel in PAGE_FILES:
                dest_full = os.path.join(clone, dest_rel)
                os.makedirs(os.path.dirname(dest_full), exist_ok=True)
                shutil.copyfile(os.path.join(SOURCE, src_name), dest_full)
            for spec in VENDOR_ASSETS:
                dest_full = os.path.join(clone, spec["dest"])
                ensure_vendor_asset(dest_full, spec)
            git("-C", clone, "add", *dest_paths)
            stat = git("-C", clone, "diff", "--cached", "--stat", capture=True)
            if not stat.strip():
                print("gh-pages already has this page and bundles; nothing to publish.")
                return 0
            print(stat)
            if args.dry_run:
                print("--- DRY RUN: not pushing. ---")
                return 0
            if attempt == 1 and not confirm():
                print("Aborted.")
                return 1
            git("-C", clone, "commit", "--quiet", "-m", "bench: publish dashboard page")
            try:
                git("-C", clone, "push", "--quiet", origin, f"HEAD:{BRANCH}")
                print("Published the dashboard page to gh-pages.")
                return 0
            except subprocess.CalledProcessError:
                if attempt == MAX_RETRIES:
                    print("Push failed after retries.", file=sys.stderr)
                    return 1
                print("Push rejected (a concurrent benchmark push?) - retrying...")
                time.sleep(2 ** attempt)
    return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
