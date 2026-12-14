#!/usr/bin/env python3
# Upload local hyperfine benchmark results to the gh-pages benchmark dashboard.
#
# Usage: python3 scripts/upload_local_bench.py [--runs N] [--warmup N]
#
# Requires: cargo (release build), hyperfine, git, gh (for auth)
# fastfetch is optional — skipped if not on PATH.

import argparse
import json
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from bench_labels import labelled_means, missing_series  # noqa: E402
import bench_meta  # noqa: E402
import cli_bench  # noqa: E402


REPO = "l1a/retch"
GH_PAGES_BRANCH = "gh-pages"
DATA_PATH = "dev/bench/data.js"
SUITE_NAME_TEMPLATE = "Local - {platform} (real hardware)"
MAX_RETRIES = 3
MAX_ENTRIES = 200


def run(cmd, **kwargs):
    return subprocess.run(cmd, check=True, **kwargs)


def run_capture(cmd):
    # Force UTF-8 decoding: git output (commit messages carry →/em-dashes in this repo) is
    # UTF-8, but Python's default text decoding is cp1252 on Windows and crashes on bytes
    # undefined there (e.g. 0x9d). Same class of fix as scripts/update_wip.py.
    return subprocess.run(
        cmd, check=True, capture_output=True, text=True, encoding="utf-8"
    ).stdout.strip()


def suite_name():
    system = platform.system()
    machine = platform.machine().lower()
    if "arm" in machine or "aarch64" in machine:
        arch = "arm64"
    elif "x86_64" in machine or "amd64" in machine:
        arch = "x64"
    else:
        arch = machine
    names = {"Darwin": "macOS", "Windows": "Windows", "Linux": "Linux"}
    return SUITE_NAME_TEMPLATE.format(platform=f"{names.get(system, system)} {arch}")


def git_commit_info():
    sha = run_capture(["git", "rev-parse", "HEAD"])
    tree = run_capture(["git", "rev-parse", "HEAD^{tree}"])
    message = run_capture(["git", "log", "-1", "--format=%B"]).strip()
    timestamp = run_capture(["git", "log", "-1", "--format=%cI"])
    author_name = run_capture(["git", "log", "-1", "--format=%an"])
    author_email = run_capture(["git", "log", "-1", "--format=%ae"])
    remote_url = run_capture(["git", "remote", "get-url", "origin"])
    # Normalise to https URL
    if remote_url.startswith("git@github.com:"):
        remote_url = "https://github.com/" + remote_url[len("git@github.com:"):]
    if remote_url.endswith(".git"):
        remote_url = remote_url[:-4]
    commit_url = f"{remote_url}/commit/{sha}"
    # gh username lookup (best-effort)
    try:
        username = run_capture(["gh", "api", "user", "--jq", ".login"])
    except Exception:
        username = author_name
    return {
        "author": {"email": author_email, "name": author_name, "username": username},
        "committer": {"email": author_email, "name": author_name, "username": username},
        "distinct": True,
        "id": sha,
        "message": message,
        "timestamp": timestamp,
        "tree_id": tree,
        "url": commit_url,
    }


def build_release():
    print("Building release binary...", flush=True)
    run(["cargo", "build", "--release"])
    # Sanity-check the binary — a Syncthing-synced binary compiled with target-cpu=native
    # on a different machine will crash with SIGILL (exit 132) during sysinfo gathering.
    # --version doesn't exercise those paths, so run without flags (suppress output).
    retch_cmd = r".\target\release\retch.exe" if platform.system() == "Windows" else "./target/release/retch"
    result = subprocess.run([retch_cmd], capture_output=True)
    if result.returncode < 0:  # killed by signal (Python subprocess uses -signal_num, e.g. -4 for SIGILL)
        print(f"Binary sanity check failed (exit {result.returncode}) — forcing clean rebuild...", flush=True)
        # Selective fingerprint deletion isn't sufficient — other cached deps compiled with a
        # different target-cpu=native may also be stale. Full clean is the safe option.
        print("Running cargo clean...", flush=True)
        run(["cargo", "clean"])
        run(["cargo", "build", "--release"])


def run_hyperfine(warmup, runs, extra):
    """Run the shared CLI pairs (scripts/cli_bench.py) and return dashboard entries.

    The pairs used to be written out here as a private copy, and it had drifted in meaning:
    plain `fastfetch` loaded the developer's OWN fastfetch config, so this suite's fastfetch
    series measured that config (on Linux x64 ~75 modules, 529 ms) rather than the fields retch
    shows. cli_bench.py runs fastfetch with the generated per-mode configs instead.
    """
    has_fastfetch = shutil.which("fastfetch") is not None
    if not has_fastfetch:
        print("fastfetch not found on PATH — skipping comparison, benchmarking retch only.")

    results = []
    with tempfile.TemporaryDirectory() as tmp:
        for path in cli_bench.run(warmup, runs, tmp, with_fastfetch=has_fastfetch):
            with open(path, encoding="utf-8") as f:
                data = json.load(f)
            # Label mapping is shared with scripts/parse_criterion.py via bench_labels --
            # a dashboard series is keyed by its label, so a drift between them would
            # silently fork a series. The key ORDER here (name, unit, value) is deliberate and
            # must not change: this script writes data.js itself, and the existing local
            # suites store it that way.
            # `extra` is the version plus AC/battery (scripts/bench_meta.py): the chart plots
            # by version, and on a laptop the power state moves --short by as much as the gap
            # to fastfetch, so a point without it cannot be read against its neighbours.
            for label, val_ns in labelled_means(data):
                results.append({"name": label, "unit": "ns", "value": val_ns, "extra": extra})

    # Never publish fewer series than were run. On 2026-10-11 hyperfine 2.0's export (which
    # labelled_means could not yet read) produced none, and the post-merge hook still pushed
    # two empty points to the dashboard while every step reported success.
    missing = missing_series([r["name"] for r in results], with_fastfetch=has_fastfetch)
    if missing:
        print("ERROR: refusing to upload; these series produced no result:", file=sys.stderr)
        for label in missing:
            print(f"  {label}", file=sys.stderr)
        sys.exit(1)
    return results


def load_data_js(content):
    m = re.search(r'window\.BENCHMARK_DATA\s*=\s*(\{.*\})', content, re.DOTALL)
    if not m:
        raise ValueError("Could not find window.BENCHMARK_DATA in data.js")
    return json.loads(m.group(1))


def dump_data_js(data):
    """Serialise data.js **byte-for-byte the way github-action-benchmark does**.

    CI writes this file with JavaScript's `JSON.stringify(data, null, 2)`; this script
    rewrites the same file from a local run. Any formatting difference makes the two flip the
    whole file back and forth: a local upload used to show `1 insertion / ~22k deletions` on
    gh-pages and the next CI run showed the inverse. Nothing broke -- the dashboard parses
    either -- but every local upload buried its one real change in a whole-file diff.

    Three details, and all three are load-bearing. They were established by round-tripping a
    real CI-written data.js and comparing sha256, not by reading the action's source:

      - `indent=2` matches `JSON.stringify(..., null, 2)`.
      - `ensure_ascii=False`, because **JSON.stringify does not escape non-ASCII and Python's
        default does**. Commit subjects here carry arrow and em-dash characters, so the
        default would emit `\\u2192` where CI emits the character -- ~1000 bytes of difference
        on the current file, i.e. the churn would persist in a less obvious form.
      - **No trailing newline.** The action ends the file at the closing brace. One byte, and
        without it every alternating write still differs.

    Verified: re-dumping a CI-written file through this function reproduces it exactly
    (sha256 67e7f21e4cbee563, 1043724 bytes). The other three combinations do not.
    """
    return "window.BENCHMARK_DATA = " + json.dumps(data, indent=2, ensure_ascii=False)


def append_entry(gh_pages_dir, suite, commit_info, benches):
    data_file = os.path.join(gh_pages_dir, DATA_PATH)
    # data.js is UTF-8 (commit messages embed →/em-dashes); reading it with the Windows
    # default cp1252 crashes on bytes like 0x9d. This was the observed `just bench-upload`
    # failure. The matching write below is pinned to UTF-8 for the same reason.
    with open(data_file, encoding="utf-8") as f:
        content = f.read()

    data = load_data_js(content)
    data.setdefault("entries", {}).setdefault(suite, [])

    # Avoid duplicate entries for the same commit+suite
    existing_ids = {e["commit"]["id"] for e in data["entries"][suite]}
    if commit_info["id"] in existing_ids:
        print(f"Entry for {commit_info['id'][:8]} already exists in '{suite}' — skipping duplicate.")
        return False

    entry = {
        "commit": commit_info,
        "date": int(time.time() * 1000),
        "tool": "customSmallerIsBetter",
        "benches": benches,
    }
    data["entries"][suite].append(entry)

    # Keep at most MAX_ENTRIES per suite, the same cap as CI's max-items-in-chart. It is a
    # history by version now (every merge bumps the version), so it is kept long; the page
    # loads data.js whole, which is what bounds it.
    data["entries"][suite] = data["entries"][suite][-MAX_ENTRIES:]

    # Reorder so Local suites render first on the dashboard (Object.keys insertion order)
    local = {k: v for k, v in data["entries"].items() if k.startswith("Local")}
    ci = {k: v for k, v in data["entries"].items() if not k.startswith("Local")}
    data["entries"] = {**local, **ci}

    data["lastUpdate"] = int(time.time() * 1000)

    with open(data_file, "w", encoding="utf-8") as f:
        f.write(dump_data_js(data))

    return True


def push_to_gh_pages(benches, commit_info, suite, dry_run=False):
    """Clone gh-pages, append this run, push. `dry_run` does everything except the push.

    The dry run exists because until v0.18.2 there was NO way to exercise this script without
    publishing to gh-pages -- so "does `just bench-upload` still work?" could only be answered
    by importing its internals, and the post-merge hook calls it automatically after every
    merge. A path that can only be tested in production does not get tested.
    """
    origin = run_capture(["git", "remote", "get-url", "origin"])

    for attempt in range(1, MAX_RETRIES + 1):
        with tempfile.TemporaryDirectory() as tmpdir:
            clone_dir = os.path.join(tmpdir, "gh-pages")
            print(f"Cloning gh-pages (attempt {attempt}/{MAX_RETRIES})...", flush=True)
            run(["git", "clone", "--branch", GH_PAGES_BRANCH, "--single-branch",
                 "--depth", "1", origin, clone_dir])

            changed = append_entry(clone_dir, suite, commit_info, benches)
            if not changed:
                return  # duplicate, nothing to push

            run(["git", "-C", clone_dir, "add", DATA_PATH])
            if dry_run:
                # Show exactly what would land, then discard the clone with the tempdir.
                diff = run_capture(["git", "-C", clone_dir, "diff", "--cached", "--stat"])
                print("\n--- DRY RUN: not pushing. Staged change to gh-pages: ---")
                print(diff)
                print(f"    suite   : {suite}")
                print(f"    commit  : {commit_info['id'][:8]}")
                print(f"    benches : {len(benches)}")
                return
            run(["git", "-C", clone_dir, "commit", "-m",
                 f"bench: add local results for {commit_info['id'][:8]} [{suite}]"])

            try:
                run(["git", "-C", clone_dir, "push", origin,
                     f"HEAD:{GH_PAGES_BRANCH}"])
                print(f"Pushed benchmark results to gh-pages ({suite}).")
                return
            except subprocess.CalledProcessError:
                if attempt < MAX_RETRIES:
                    print("Push failed (likely a concurrent CI push) — retrying...", flush=True)
                    time.sleep(2 ** attempt)
                else:
                    print("ERROR: Could not push after retries. Run `just bench-upload` manually later.",
                          file=sys.stderr)
                    sys.exit(1)


def main():
    # Ensure prints don't crash on a cp1252 Windows console if any label ever carries
    # non-ASCII (matches scripts/update_wip.py).
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")

    parser = argparse.ArgumentParser(description="Upload local benchmarks to gh-pages dashboard.")
    parser.add_argument("--runs", type=int, default=10, help="hyperfine --runs (default 10)")
    parser.add_argument("--warmup", type=int, default=3, help="hyperfine --warmup (default 3)")
    parser.add_argument("--no-build", action="store_true", help="Skip cargo build --release")
    parser.add_argument("--dry-run", action="store_true",
                        help="Do everything except push to gh-pages (prints the staged diff)")
    args = parser.parse_args()

    if not shutil.which("hyperfine"):
        print("ERROR: hyperfine not found. Install it with: cargo install hyperfine", file=sys.stderr)
        sys.exit(1)

    if not args.no_build:
        build_release()

    extra = bench_meta.extra_for(bench_meta.repo_version(), bench_meta.power_state())
    print(f"Running benchmarks... (points tagged {extra!r})", flush=True)
    benches = run_hyperfine(args.warmup, args.runs, extra)

    print("\nResults:")
    for b in benches:
        print(f"  {b['name']}: {b['value']/1e6:.1f} ms")

    commit_info = git_commit_info()
    suite = suite_name()
    print(f"\n{'Would upload' if args.dry_run else 'Uploading'} to suite: '{suite}'")
    push_to_gh_pages(benches, commit_info, suite, dry_run=args.dry_run)


if __name__ == "__main__":
    main()
