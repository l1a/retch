# NOTES.md

Standing project state for **retch**: architecture, design decisions, output strata, open gaps, and hard-won lessons.
**Not a changelog:** Per-release history lives in `git log` and GitHub Releases (pre-v0.18.1 log dropped in v0.18.1; v0.18.0–v0.23.6 log distilled here in v0.23.7). Add entries only when a change alters enduring behaviour or leaves behind a rule. Release/packaging/wiki procedures live in `docs/RELEASE.md`.

---

## 1. Project Overview
- **Name:** `retch` (`retch-cli` on crates.io; consumes standalone [`retch-sysinfo`](https://github.com/l1a/retch-sysinfo))
- **Goal:** Fast, native, Fastfetch-like system information fetcher in Rust
- **Stack:** `sysinfo`, `clap`, `serde`, `toml`, `owo-colors`, `icy_sixel`, `image`, `rusqlite`, `unicode-width`, native OS FFI (Linux procfs/sysfs/udev/EGL/Vulkan/OpenCL, macOS IOKit/CoreGraphics/CoreAudio/CoreWLAN/ObjC, Windows Win32/SetupAPI/Job/SMBIOS)
- **License / Repo:** GPL-3.0-or-later — `https://github.com/l1a/retch`

---

## 2. Codebase Architecture

```
retch/                          ← retch-cli crate (binary)
  src/
    main.rs, cli.rs, config.rs, fields.rs, introspect.rs, json.rs, markdown.rs, raw.rs,
    redact.rs, theme.rs, watch.rs
    display/                    ← terminal layout, colorization, frame composition
    logo/                       ← embedded/external logos, terminal protocol probes, renderers
  Cargo.toml / Justfile
  docs/retch.1.md               ← mandown source for committed docs/retch.1
  docs/retch.md                 ← tldr source
  docs/RELEASE.md               ← Tier 1 release, packaging, wiki & CI guide

`retch-sysinfo` lives in its own repository: [`https://github.com/l1a/retch-sysinfo`](https://github.com/l1a/retch-sysinfo) (extracted at `c9231be`, consumed from crates.io as `retch-sysinfo = "0.4.7"` with `default-features = false, features = ["packages"]`).
```

---

## 3. Specific Development Guidelines
- **Purity & Testing:** Split every probe into a pure parser/formatter (tested with captured real fixtures) + thin OS I/O wrapper. Document `pub` items with `///` and `unsafe` blocks with `// SAFETY:`. Guard new CLI flags and config keys end-to-end (`--help`, `default_config_content()`, `--merge-config`, `KNOWN_CONFIG_KEYS`/`KNOWN_CUSTOM_THEME_KEYS` reflection tests, `CANONICAL_DISPLAY_ORDER` section contiguity, man page, README, wiki).
- **Benchmarks (`just bench` / `just bench-cli` / `just bench-compare`):** Fastfetch comparisons always run `benches/fastfetch/<mode>.jsonc` (derived from `src/fields.rs` via `just fastfetch-configs`). **If retch is slower than fastfetch in any mode, treat it as a blocking issue** (unmount slow FUSE/cryfs mounts before blaming retch).
- **Cross-machine `target/` via Syncthing:** `~/Sync/git/retch` syncs `.git` and `target/`. Runtime `SIGILL` across machines means stale host-tuned artifacts (`cargo clean`). Note the repo tracks no `.cargo/config.toml` (only `.cargo/audit.toml`).
- **Releases & Packaging:** See `docs/RELEASE.md` (and `~/.agents/docs/ops/rust-ci-packaging.md`). Never run `just install`/`just install-tag` for local updates; never edit `docs/retch.1` manually; never call `gh pr create` directly (`just open-pr`).

---

## Current State (v0.38.1)

`main` carries **`retch-cli` 0.38.1** (newest released tag `v0.37.9`, `54c4fec`), consuming standalone [`retch-sysinfo` `0.4.7`](https://github.com/l1a/retch-sysinfo) from crates.io (`default-features = false, features = ["packages"]`, skipping the unused `live` telemetry module while picking up `v0.4.7`'s Linux `--short`/`Standard` fast paths, `v0.4.6`'s native zero-subprocess cross-platform Wi-Fi link telemetry with channel width and raw dBm signal strength, `v0.4.4`'s macOS 26+ Bluetooth radio power-state detection fix, and `v0.3.11`'s `nvmlDeviceGetMemoryInfo_v2` GSP VRAM fix). `v0.38.1` pairs `retch-sysinfo` `0.4.7`'s four Linux fast paths — inline execution via `MaybeAsync<T>` without `std::thread::scope` when no scoped probe is active, pre-sized `/proc/cpuinfo` + SMT core-group representative `openat` `cpufreq` scan + Intel PMU `cpu_core`/`cpu_atom` fast path (improving hybrid P/E detection on Turbo Boost Max 3.0 favored-core CPUs, Meteor Lake LP E-cores under `cpu_atom`, and hybrid hosts without `cpufreq`), direct `/proc/meminfo` + single `uname(2)` making `sysinfo::System` lazy, and single-`statvfs` disk selection (reversing equal-depth candidates to preserve top-mount tie-break parity) plus zero-alloc route/`if_inet6`/`MSG_TRUNC` Netlink/`openat` net reads — with `retch` ThinLTO (`lto = "thin"`, `codegen-units = 1`), `Cli::parse_fast()` hot-path parsing bypassing `clap` for common flag-only invocations, and `Cow<'_, SystemInfo>` borrowing in `render_output_frame` when `!private`. `wifi` is in default `Mode::Standard` (20 fields) and `WATCH_DEFAULT_FIELDS` (24 fields), showing only the concise `Wi-Fi Link` line in Standard/Short modes (and bare `--watch`) while reserving the `Wi-Fi` adapter hardware line for `--long`/`--full`. `split_wifi_line` splits on `"] - "` (matching `redact_wifi`) so SSIDs containing `" - "` stay intact, and `redact_wifi` uses balanced trailing-parenthesis matching with strict `is_valid_wifi_metrics` validation so parenthesized/nested-paren SSIDs fail closed while macOS `802.11ax (Wi-Fi 6)` tags preserve link metrics.

Key enduring behaviours and architecture (see `git log` for per-release history):
- **Cross-platform parity & native fast paths:** Fastfetch feature gap (§6) is closed across Linux, macOS, and Windows (aside from deliberate exclusions in §6a/§6c). Linux reads `/run/udev/data/+dmi:id` (`phys-mem`), `/run/udev/data/+pci:<slot>` (`gpu`), `/sys/class/accel/accel*` (`npu` via `vbnv`, PCI table, udev, and Device Tree; `npu-usage` via `intel_vpu` sysfs `npu_busy_time_us`, `amdxdna` DRM `fdinfo` `drm-engine-npu`, or `amdgpu` `gpu_metrics` v3.0 `average_ipu_activity[8]` fallback), `/sys/bus/hdaudio` (`audio`), `/proc` directly (`proc_tree.rs` for `procs`/`audio`/`shell`/`terminal`/`top` without loading `sysinfo`'s process table), unprivileged `/proc/self/mountinfo` + `dm/uuid` + `slaves/*` (LUKS/dm-crypt in `security`), DRM sysfs / runtime-suspend-safe NVML (`gpu-usage`), ACPI `platform_profile` (`power-profile`), and `EGL_PLATFORM_SURFACELESS_MESA` (`opengl`). Both `weather` (`wttr.in`) and `public-ip` (`ipinfo.io/ip`) share `http.rs` (in-process plain HTTP/1.1 with `AF_INET`-first DNS resolution to avoid container dual-stack UDP races, keeping `curl` fallback for proxies/redirects). macOS reads IOKit/CoreGraphics/CoreAudio/CoreWLAN/ObjC directly without `system_profiler`/`diskutil` on Apple Silicon (including `NSProcessInfo.isLowPowerModeEnabled`, `IOAccelerator` `PerformanceStatistics`, `H11ANEIn` Apple Neural Engine, unprivileged `IOReport` `RTBuddy(ANE)` residency for `npu-usage`, `IODeviceTree:/arm-io/pmgr` DVFS tables for `cpu-freq` ranges, `PMU tcal` calibration sensor filtering, APFS `/System/Volumes/Data` deduplication against `/`, and `CGGetOnlineDisplayList` + `IOMobileFramebuffer` / `IOPMrootDomain` `AppleClamshellState` fallbacks when `CGGetActiveDisplayList` returns no displays) and queries `libproc` (`proc_listallpids`, `PROC_PIDTBSDINFO`, `PROC_PIDTASKALLINFO`, `proc_pidpath`) directly for `procs`/`shell`/`terminal`/`wm`/`top` without `sysinfo`'s `KERN_PROCARGS2` process scans. Windows reads `GetIfTable2` + `GetUnicastIpAddressTable`, SetupAPI (`keyboard`/`mouse`/`npu` via `GUID_DEVCLASS_COMPUTEACCELERATOR`), `\\.\LCD`, `Tbsi_GetDeviceInfo`, SMBIOS Type 4 (`cpu-freq`), `RelationCache`, native WDDM `D3DKMT` via `gdi32.dll` (`gpu`/`gpu-usage`/live GPU engines, VRAM, clocks, temperature, and fan RPM — never mapping `Power` % of TDP to watts — with `D3DKMT_NODEMETADATA` packed at 78 bytes and `RunningTime` in 100-ns ticks, plus registry `REG_QWORD`/`REG_DWORD`/`REG_BINARY` fallback and optional `nvml.dll` enrichment matched by PCI bus/device for NVIDIA; plus `D3DKMTEnumAdapters3` `IncludeComputeOnly` MCDM `npu`/`npu-usage`/live NPU memory, clock, and 100-ns tick deltas with SetupAPI fallback), `PowerGetActiveScheme`/overlay (`power-profile`), native unprivileged Windows sensors (`win_sensors.rs`: `PerfLib v2` `Thermal Zone Information` ACPI temps without WMI elevation, zero-access `StorageDeviceTemperatureProperty = 52` NVMe/storage temps rejecting `-274`/`i16::MIN` sentinels, `D3DKMT` GPU temp/limits/fan RPMs, and `GUID_DEVICE_ENERGY_METER` V1/V2 RAPL energy-delta watts at `0.036 W/(pWh/100ns-tick)`), `IOCTL_BATTERY_QUERY_STATUS` + `CycleCount` battery electricals and `NotCharging` classification, and Win32 Job Objects (`own_cpu_time`). `SystemInfo` derives `Clone` so `--watch` can cache an unredacted base across ticks, and `SystemInfo::collect_with_state` carries cross-tick `CollectState` baselines (CPU, `top`, `disk-io`, `net-io`, `npu-usage`) across refreshes for full-interval averages without repeated baseline waits.
- **Config, Color, Formats & Visuals:** Supports `include` / `include_optional` (depth <= 8, 1 MiB cap, required < optional < main), `color` (`auto`/`always`/`never`), `TERM=dumb` suppression, `-m/--mode` + `config.mode`, `--format <text|json|jsonl|markdown|raw>` + `config.format` (`--json`, `--markdown`, and `--raw` shorthands, sanitized GFM tables skipping `colors`, compact single-line NDJSON, bare unstyled line-per-value raw mode, frozen Draft 2020-12 schema in `docs/json-schema.json`), `--print-config` & `--check-config` (include/optional trace, effective settings, non-intrusive logo resolution, and strict config/field/theme/path validation), typed `weather_unit` / `--weather-unit` (`fahrenheit`/`f` default, `celsius`/`c`, case-insensitive), `--completions powershell` (alias `power-shell`), full symmetric negating boolean flags (`--show-logo`, `--no-ascii-logo`, `--no-chafa-logo`, `--no-bars`, `--no-sections`, `--online`/`--no-offline`, `--no-private`/`--no-redact`), `--sections` / `config.sections` (10 contiguous sections matching `CANONICAL_DISPLAY_ORDER` with `wifi`/`bluetooth` in `Network`), non-fatal Levenshtein stderr warnings for unknown `--fields`/`--exclude-fields` and `config.toml`/`[custom_theme]` keys, `--exclude-fields` + `exclude_fields`, `--fields` / `config.fields` preserving explicit ordering (while modes keep canonical order and detail granularity), `--list-fields`, `--timing`, `--offline` / `offline`, `--private` / `--redact` / `private` (consistent terminal, Markdown, JSON, and NDJSON redaction), `-w/--watch [SECS]` live refresh (bare `--watch` defaults to the 24-field `telemetry` live preset with cached factual `host`/`os`/`cpu`/`gpu`/`npu` context, cycles live-only presets `telemetry` -> `detailed` -> `compact` via `m`, clips frames to the terminal viewport with interactive scrolling `↑`/`↓`/`j`/`k`/`PgUp`/`PgDn`/`Space`/`b`/`u`/`d`/`Home`/`End`/`g`/`G` and `SIGWINCH` reflow, deletes Kitty placements when scrolling off graphical logos, carries cross-tick `CollectState` counter baselines across ticks, wraps frames in DEC Mode 2026 synchronized flicker-free TTY updates, displays a single-line truncated status footer with `lines X-Y/Z` when overflowing, supports `p`/`r`/`q`/`Q` alongside `Ctrl+C`/`SIGTERM`, inline progress bars and rolling 8-sample Unicode sparklines enabled by default in `--watch` (disable with `--no-bars` or `show_bars = false`), clean `BrokenPipe` (`EPIPE`) / closed Unix stdout FIFO exit handling across `--watch` and one-shot output, NDJSON streaming under `--json`/`jsonl`), hardware `temp_unit` / `--temp-unit`, `ascii_only` config, 16 built-in themes (`auto`/semantic + Catppuccin/Solarized/Nord/Dracula/Gruvbox/Tokyo Night/Rosé Pine/Everforest), semantic ANSI colorization + optional `--bars`/`show_bars` percentage progress bars, `colors` palette field (`Mode::Full`), `--logo-path`/`logo_path` (custom PNG/image or ASCII `.txt/.asc/.ansi`), `--logo-position`/`logo_position` (`right`/`left`/`top`), 28 built-in logos including `retch`, per-distro XDG/platform logo directory overrides & extensions (`$XDG_DATA_HOME/retch/logos`, `$XDG_DATA_DIRS`, `~/Library/Application Support/retch/logos`, `%APPDATA%\retch\logos`, `%PROGRAMDATA%\retch\logos` supporting images, raw ANSI, and Fastfetch `${1}`..`${9}` placeholders, surfaced in `--list-distros`/`--print-logos` and `/etc/os-release` `VARIANT_ID` candidate matching), and Zellij 0.46+ Kitty graphics (`a=q` + DA1 `/dev/tty` probe) + KDL font/theme parsing.
- **`retch-sysinfo` 0.4.x Public API Surface:** Kept at `0.x` as `retch-cli` prepares for `1.0` (`retch` disables the unused `live` feature via `default-features = false, features = ["packages"]`); exposes 8 curated public modules (`battery`, `fetch`, `gpu`, `gpu_api`, `live`, `media`, `network`, `weather`) with root re-exports (`CollectOptions::new()` + builders, `SystemInfo: Default`, `NetworkInterface::new()` + `Default`, serde-enabled `WeatherUnit` with `c`/`f` aliases and `as_str()`, serde-enabled `BatteryState` with `Default` + `NotCharging`, and `GpuInfo`), `#[non_exhaustive]` on public structs/enums, 4 `#[doc(hidden)] pub` compatibility modules (`audio`, `camera`, `display`, `gamepad`), and internal OS probe modules scoped `pub(crate)` with target-OS + `test` `#[cfg]` guards. Cargo features `default = ["packages", "live"]`: `packages` gates optional `rusqlite` RPM SQLite counting so live-telemetry consumers can build pure Rust via `default-features = false, features = ["live"]`, and `live` exposes `StaticHardware`, `LiveCollector`, `LiveMask`, `LiveOptions`, numeric `serde::Serialize` snapshots for CPU (with P/E topology including Apple Silicon `IODeviceTree:/cpus` `cluster-type` mapping and live per-core E/P frequencies via `ApplePMGR` `IOReport` P-states + `pmgr` DVFS tables), memory/ZRAM (with macOS `host_statistics64` active/inactive/cached breakdown), D3cold-safe GPU (with `card*`-before-`renderD*` static max clock ordering, Intel `i915`/`xe` live clocks including RC6 `0`, DRM `fdinfo` resident/shared memory deduplication, per-device preserved `prev_fdinfo`, static `/sys/class/drm/<card>/engine/*` seeding, `util_pct` derivation from real `fdinfo` deltas, macOS vendor inference + live `AGXAccelerator` `IOReport` `GPUPH` clock MHz + structured `GpuInfo` cores/clock/type, Windows WDDM `D3DKMT` live engines/VRAM/clocks/temp/fan + optional `nvml.dll` enrichment, and per-engine `Default`-enabled `GpuEngineKind`/`GpuEngineSnapshot` breakdown via Linux DRM `fdinfo` + `amdgpu` sysfs/`gpu_metrics` v3.0, NVML encoder/decoder, macOS `IOAccelerator` `Renderer`/`Tiler`, and Windows WDDM `D3DKMT`), NPU (`LiveMask::NPU` / `NpuLiveSnapshot`), disk I/O (with macOS `IOBlockStorageDriver` IOPS/busy time) + filesystems (deduplicating matching APFS `/System/Volumes/Data` against `/`), network I/O (with Linux tunnel `operstate=unknown` + `carrier=1` `is_up`), hwmon/RAPL/NAND sensors (with Linux `BAT*` hwmon `curr1_input * in0_input` power fallback, unprivileged macOS `AppleSMC` live fan RPM and power-rail readings, unprivileged Windows `PerfLib v2` ACPI thermal zones / `StorageDeviceTemperatureProperty` NVMe temps / `D3DKMT` GPU temps & fan RPMs / `GUID_DEVICE_ENERGY_METER` RAPL watts + battery rail, `PMU tcal` calibration sensor filtering, and non-Linux `TempReading::high_c` left `None` instead of misreporting `sysinfo::Component::max()` session peaks as thermal thresholds), `Default`-enabled battery (with macOS `BatteryData` health fallback and Linux/macOS/Windows live voltage/power/cycle count), and live process table (`LiveMask::PROCESSES`, serde `Serialize + Deserialize` `ProcessState`/`ProcessSnapshot`, with macOS `proc_pid_rusage` `RUSAGE_INFO_V4` per-process disk I/O rates), on-demand PID-reuse-safe `inspect_process` / `ProcessDetail` (Linux `/proc/<pid>/*`, macOS `libproc`/`KERN_PROCARGS2`/`proc_pid_rusage`, Windows `kernel32` + single-PID `sysinfo`; env count only, never raw values), plus PID-reuse-safe `send_process_signal` (`pidfd_open`/`pidfd_send_signal` on Linux, `PROC_PIDTBSDINFO` start-id check on macOS, `GetProcessTimes` + `TerminateProcess` on Windows).
- **Build, Packaging & Feature Hygiene:** `image` uses `default-features = false` (`png,jpeg,gif,webp,bmp,ico` — drops `avif`/`exr`/`paste`), embedded `assets/logos/*.png` are lossless 8-bit optimized (`just logos` generates stripped 8-bit PNGs), `[profile.release]` sets `lto = "thin"`, `codegen-units = 1`, and `strip = "symbols"` (while `[profile.profiling]` keeps `strip = "none"` and RPM `build_rustflags` overrides strip to extract debuginfo cleanly), `chrono` was replaced with zero-dep `libc::localtime_r` / Win32 `FileTimeToSystemTime` (`boot_time`), `--no-default-features` is linted cleanly, `Cargo.toml` carries `[package.metadata.binstall]` target overrides matching GitHub Release binaries, both crates carry `[package.metadata.docs.rs]`, `#![warn(missing_docs)]`, `docs.rs` logo/favicon wiring, scoped `retch-cli` rustdoc (`#[doc(hidden)]` internals), and the `just doc-check` / CI `Rustdoc check` gate, and `packaging/winget/` holds zero-drift WinGet manifest templates guarded by `scripts/winget_check.py`.
- **CI, Benchmarks & Secrets:** Hardened `Claude Code Review` workflow (`v0.23.6`, see `docs/RELEASE.md` & `~/.agents/docs/ops/rust-ci-packaging.md`) requires `CLAUDE_CODE_OAUTH_TOKEN` synced in both Actions secrets and Dependabot secrets. `benchmark.yml` runs 5 platform legs in parallel with `comment-on-alert: false` (track `retch / fastfetch` ratios on `benches/dashboard/`).

---

## 4. Output Mode Strata

Strict supersets with increasing verbosity:

| Mode | Flag | Target | Key Notes / Additions |
|---|---|---|---|
| **Short** | `--short` | <100 ms | Fast hardware snapshot (`os`, `kernel`, `host`, `cpu`, `gpu`, `memory`, `disk`, `net`). No network, sensors, or cosmetic fields. |
| **Standard** | *(none)* | <50 ms | Daily overview (20 fields): adds `cpu-cache`, `motherboard`, `npu`, `display`, `audio`, `camera`, `phys-mem`, `swap`, `load`, `phys-disk`, `uptime`, `wifi` (native zero-subprocess `nl80211`/CoreWLAN/`wlanapi.dll`; `Wi-Fi Link` only, with the `Wi-Fi` adapter hardware line added in `--long`/`--full`). (`cpu-usage` moved to `--long` due to 200 ms sample.) |
| **Long** | `--long` | ~200–500 ms | Diagnostics: adds `cpu-usage` (first sample taken before concurrent scope; subtracts own CPU time), `bios`, consolidated `temp` (1 worst-case sensor per unit: CPU/GPU/SSD/WiFi/System), `domain` (default-route interface only), `public-ip`, `bluetooth`, `battery`, `power-adapter`, `power-profile`, `gpu-usage`, `npu-usage`, `shell`, `editor`, `terminal`, `terminal-size`, `desktop`, `wm`, `login-manager`, `brightness`, `dns`, `users`, `packages`, `locale`, `init`, `chassis`, `virtualization`, `bootmgr`, `keyboard`, `mouse`, `tpm`, `security`, `datetime`, `top` (concurrent process baseline before `scope`, zero extra sleep), `player`, `media`, `disk-io`, `net-io` (averaged over collection window, no dedicated 1s sleep). |
| **Full** | `--full` | ~5s+ | Everything slow/cosmetic: all `temp` sensors, `domain-search` (all scopes), `theme`, `icons`, `cursor`, `vulkan`, `opengl`, `opencl`, `codec` (VA-API / VideoToolbox / Media Foundation dynamic loaders), `gamepad`, `weather` (wttr.in plain HTTP, ~4s timeout), FUSE `statvfs` (`fuse.*` skipped in shorter modes). |

*(Alternative `--verbose` rejected in favor of `--full`.)*

---

## 5. Future Work / Backlog
Live items only (delete completed items rather than striking through):
- **CI/Distribution decisions:** Automating crates.io/AUR/Homebrew/Scoop publish on tag (needs 3 secrets, trades away human confirmation); `homebrew-core` submission; macOS code signing & notarization (Apple Developer membership).

---

## 6. Feature Gap with Fastfetch
Fastfetch field parity is closed on Linux, macOS, and Windows except deliberate exclusions below. (`opencl`, Windows Bluetooth LE, macOS `keyboard`/`brightness`, and Windows `disk-io` deliberately report more than fastfetch; unknown values are omitted under §7.2.)

### 6a. Windows Cross-Platform Parity
Deliberately omitted (no faithful native source): `load` (`should_probe_load()` skips `System::load_average()`, which returned `0.00` via PDH at ~185 ms cost), `editor` (`$VISUAL`/`$EDITOR` env-only), conhost `terminal-font` (only Windows Terminal has a parseable config).

### 6b. Privilege-Dependent Fields (Linux)
Diffing `sudo retch --full` against plain `retch --full` is apples-to-oranges (`sudo` `env_reset` drops user env):
- **Root-only:** `phys-mem` DMI fallback (when `/run/udev/data/+dmi:id` lacks records; `dmidecode` needs `/sys/firmware/dmi/tables/DMI` `0400 root`), `btrfs` snapshot count (`btrfs subvolume list -s`; omitted rather than shown as `0` unprivileged).
- **User-only (lost under `sudo`):** `editor`, `desktop`, `wm`, `TERM_PROGRAM` logo selection (Rio checks `TERM=xterm-rio` too, which `sudo` preserves).

### 6c. macOS Cross-Platform Parity — Open Items
- **Intel Mac internal NVMe:** Prints `[SSD]` instead of `[NVMe SSD]` (macOS spells bus `PCI-Express`; needs an Intel Mac to verify `IONVMeBlockStorageDevice` vs `IOAHCIBlockStorageDevice` IOKit class).

---

## 7. Hard-Won Lessons

### 7.1 Verification & Measurement Discipline
- **Check consumption, not just production:** `parse_criterion.py` warned and exited `0` on a stale filename for 3 months while CI dropped all `CLI execution` data. Missing expected inputs must error, and `missing_series` checks both CI and local publishers.
- **Differencing baselines hide shared constants:** Windows `--fields os` paid the same ~180–195 ms PDH init cost as `--short` (`retch --version` = 17.9 ms exposed it). Measure absolute elapsed time from process start.
- **`--fields <one>` doesn't model `--long`:** Probes run concurrently, so removing a critical-path probe (`shell` ~570 ms) hides behind serial post-scope steps. Re-measure `main` vs branch in the same sitting (`RETCH_TIMING=1` captures slow states).
- **Fastfetch benchmark hygiene:** Never compare against bare `fastfetch` (reads user config or `-c none`); always pin `benches/fastfetch/<mode>.jsonc` and verify `Public IP:` / `Weather:` lines actually ran (7 ms `--full` delta on CI meant fail-fast). Compare `retch / fastfetch` ratios across noisy CI runners rather than absolutes.
- **Window & stderr side-effects:** Overlapping `cpu-usage` with probes requires subtracting own CPU (`getrusage` / Job Object). `RETCH_TIMING` dupes stderr at `timing::start_with` before `gpu_api.rs` redirects fd 2 to `/dev/null` during driver init.
- **Measure across hardware vendors:** A fast path that skips a shared scan on one GPU vendor (e.g., AMD `amdgpu.ids`) can leave another vendor's path paying the full scan cost — verify performance fixes on more than one GPU vendor when vendor-specific paths diverge.
- **Test traps:**
  - `cargo test -q` prints dots, not `FAILED` — drop `-q` in mutation tests and assert `running 1 test`.
  - Symmetric fixtures (`4P + 4E`) hide swapped orderings — use asymmetric values (`2P + 6E`).
  - Overlapping filters hide deleted checks — test with synthetic fixtures isolating each predicate.
  - `os.walk` finding `completions/fastfetch` before `bin/fastfetch` exits 0 — pin `bin/` and verify version output.
  - A parameter `detect_audio(&sys)` kept `audio` inside the scope borrowing `sys` and triggered `needs_process_list` on macOS/Windows even after Linux stopped reading `sys`. Inspect probe bodies across all `cfg` arms.
- *(Shared oracle/shell/CI rules — `grep -c $'\r'`, `pipefail` + `grep -q`, `jq //` empty string, `gh run list --branch main`, `gh pr checks --watch` — live in `~/.agents/docs/ops/rust-ci-packaging.md`.)*

### 7.2 Testing & Design Conventions
- **`--merge-config` comment trap:** `contains_key_line` strips `#` and matches `key =`. Never write example assignments like `#   theme = "custom"` in default config comments (breaks `--merge-config`); test `DEFAULT_INCLUDE_BLOCK` explicitly.
- **Config key wiring:** Always test new keys where behavior actually changes (`ascii_only`, `color`, `TERM=dumb`) and grep every consumer of `cli.<flag>`.
- **Environment test hygiene:** Any test asserting a flag/probe is *false* must scrub or override host env vars.
- **FFI struct safety:** Guard FFI structs with `size_of` + `offset_of!` assertions.
- **Under-reporting rule:** Omit unknown fields (`Users: 0`, unclassified HID, empty OpenCL platforms) rather than guessing.
- **Deterministic output ordering:** Sort `sysinfo::Networks` results by natural interface name (`en2` < `en10`) — never rely on `HashMap` iteration order.

### 7.3 Platform Gotchas

**Windows**
- **PDH init (~185 ms):** `CpuRefreshKind::everything()` sets `frequency` and triggers PDH `get_frequencies()`; request frequency only when `cpu-freq` is selected. `System::load_average()` uses a zero-seeded PDH counter (useless -> skipped).
- **SMBIOS / SetupAPI / IOCTLs:** SMBIOS Speed is at offset `0x15` (`0x13–0x14` is Type Detail). `SP_DEVICE_INTERFACE_DETAIL_DATA_W` `cbSize` is 8 on x64 while `DevicePath` starts at offset 4. Storage IOCTLs use `FILE_ANY_ACCESS` (zero-access handle); battery IOCTLs need `GENERIC_READ`.
- **Networking (`GetIfTable2`):** Filter out `FilterInterface` (NDIS filters duplicate counters), but don't restrict to `HardwareInterface` (drops WireGuard/VPN tunnels). Never use `GetIfTable` (32-bit counters wrap at 4 GB). Note `GAA_FLAG_SKIP_DNS_SERVER` leaves `FirstDnsServerAddress` null.
- **Job Object `own_cpu_time`:** Never mix `GetProcessTimes` and Job Object time via `max()` across snapshots — prefer Job Object whenever present.
- **OpenGL / DLLs / Terminal:** Stock Windows has no headless EGL — WGL needs a hidden window + registered class cleaned up by a Drop guard. Load system DLLs (`vulkan-1.dll`, `opengl32.dll`, `OpenCL.dll`, `combase.dll`) with `LOAD_LIBRARY_SEARCH_SYSTEM32`. Windows Terminal version is in its MSIX package folder name. On NTFS, sanitize `:` in test temp filenames (`WinError 123`). `powershell -NoProfile` still takes ~880 ms on PS 5.1 (avoid spawning).

**macOS**
- **ObjC `objc_msgSend` ABI:** Declare bare symbol and `transmute` to exact non-variadic `extern "C"` signatures — C-variadic (`...`) spills args to stack on `aarch64-apple-darwin` while ObjC expects registers `x2+`.
- **Network & Alignment:** `getifaddrs` `if_data` counters wrap at 4 GiB -> use `sysctl(NET_RT_IFLIST2)` / `if_data64` (4-byte aligned -> copy fields, never borrow `&data.ifi_ibytes`, E0793).
- **Frameworks & CGL:** `dlopen` requires full `/System/Library/Frameworks/X.framework/X` paths. CGL requires core profile attribute to report OpenGL `4.1` instead of legacy `2.1`.
- **IOKit / CoreFoundation fast paths:** Use `IOBlockStorageDriver` (`Product Name`, `Medium Type`, `Physical Interconnect`) instead of `diskutil` (~0.2s/call); use `IODeviceTree:/chosen` (`dram-size`/`dram-type`/`dram-vendor`) instead of `system_profiler` (~100 ms); read `AppleARMBacklight` only when `CGDisplayIsBuiltin` is active (frozen `50%` in clamshell mode), else `IOMobileFramebuffer`.
- **Volumes & Caskroom:** Avoid `kCFURLVolumeAvailableCapacityForImportantUsageKey` (~9 ms/mount); use `statfs` `f_bavail` + CF `IsBrowsable`/`IsLocal` (`/System/Volumes/Data` has `MNT_DONTBROWSE`). Skip `.metadata`/`.DS_Store` dotfiles in `/opt/homebrew/Caskroom`.
- **Apple Silicon Cache Topology:** Top-level `hw.l*cachesize` reports Efficiency cores only -> iterate `hw.perflevel0..hw.nperflevels-1`, handling both 4-byte `CTLTYPE_INT` and 8-byte `CTLTYPE_QUAD` sysctl sizes.
- **Process Enumeration (`libproc` vs `sysinfo`):** `sysinfo`'s macOS process refresh invokes `sysctl(KERN_PROCARGS2)` (twice!) plus `proc_pidpath` for every PID even when `cmd`/`exe`/`environ` are disabled (~12–16 ms per scan). Query `proc_listallpids` + `PROC_PIDTBSDINFO` / `PROC_PIDTASKALLINFO` directly via `macos_ffi` for `procs`/`shell`/`terminal`/`wm`/`top`, calling `proc_pidpath` only on ancestor PIDs and the top N winners (~1.3 ms).
- **`/dev/tty` `poll(2)` returns `POLLNVAL`:** On macOS/XNU, `poll(2)` does not support the `/dev/tty` clone device and returns `POLLNVAL` immediately even when bytes are buffered. Wait on `/dev/tty` with `select(2)` (checking `fd < FD_SETSIZE` before writing any terminal query) and fall back to `select(2)` on `POLLNVAL` on other Unixes.
- **`IOReport` ANE residency fast path:** `IOReportCopyChannelsInGroup("ANE", "IOP State", ...)` scans all drivers (~43 ms on Apple M3 Pro); walking up from `H11ANEIn` to `RTBuddy(ANE)` and calling `IOReportCopyChannelsForDriver` takes ~0.32 ms unprivileged and exposes monotonic 24 MHz cumulative ticks (`Running` vs total). `Energy Model` `ANE` reports `0 mJ` unprivileged and `ANE Stats` fails subscription without privileges.

**Linux**
- **`/proc/diskstats`:** Counts 512-byte sectors regardless of `hw_sector_size`.
- **`resolvectl` vs `/proc/net/route`:** `Default Route: yes` in `resolvectl` marks DNS routing (can include VPNs); resolve default interface from `/proc/net/route`.
- **HID & Input:** Kernel capability bitmaps print most-significant word first (bits 0–63 are last). Logitech Unifying/Bolt receivers expose identical HID descriptors for keyboards and mice — do not guess via heuristics.
- **`udev` & `pci.ids`:** Read `/run/udev/data/+pci:<slot>` (`E:ID_MODEL_FROM_DATABASE=`) before walking 1.6 MB `pci.ids`. Read `/sys/bus/hdaudio/devices/*` before `/proc/asound/card*/codec#*` (SOF DSP codecs stall ~115 ms).
- **RPM SQLite & `wpaperd`:** `rusqlite` `Connection::open` fails on queries against `0644` rpmdb unless opened with `immutable=1`. For `wpaperd`, prefer `config.toml` (1.0) exclusively when readable over leftover pre-1.0 `wallpaper.toml`.
- **IPv4-first HTTP DNS & direct `top` sampling:** Inside Docker containers, glibc `AF_UNSPEC` `getaddrinfo` fires parallel `A`+`AAAA` UDP queries that hit `127.0.0.11` conntrack races; querying `AF_INET` first in `http.rs` (plus allowing the full connect budget for single-address targets past Linux's ~1s SYN RTO) avoids spurious multi-hundred-millisecond DNS/connect tail spikes. Reading `/proc/<pid>/stat` directly in `proc_tree.rs` replaces `sysinfo` process scans for Linux `top`.

**Cross-Platform**
- **UTF-8 URL encoding:** Iterate `s.bytes()`, never `c as u32` (`ã` -> `%C3%A3`, not `%E3`).
- **Terminal sanitization:** Plain HTTP weather replies (`wttr.in` — note `nearest_area` is nearest station, not query) are untrusted input -> reject replies with control bytes while preserving combining marks (`U+FE0F`). Strip all `ESC [ ... <final>` sequences, not just SGR `m`.
- **GPU APIs:** Vulkan < 1.2 silently ignores `pNext`; `vkEnumerateInstanceVersion` returns loader version, not device `apiVersion`; skip Mesa `llvmpipe` software device.
- **Kitty graphics:** Cells are indivisible — emit only the limiting dimension so Kitty preserves aspect ratio.

### 7.4 Release, Packaging, CI & Tooling
- **CLIs & Environment:**
  - `just bench-cli` / `cli_bench.py`: pass `--shell=none` (hyperfine 2.0+ splits backslashes POSIX-style and uses `schema_version: 2`).
  - Windows CI weather lines emit emoji: capture bytes + UTF-8 `errors="replace"` and print console-safely (cp1252 `UnicodeEncodeError`).
  - In zsh, quote `--version '=0.20.23'` (leading `=` triggers path expansion). In `Justfile`, avoid literal `{{` in recipe bodies and `@` in `#!` recipes.
  - `post-merge` hook runs hyperfine and pushes to `gh-pages` on `git pull` (`GIT_NO_BENCH=1 git pull` skips it).
  - Never test `cargo` / `target/` on tmpfs scratchpads (OOM risk); use real disk.
  - Pre-v0.19.0 benchmark series are frozen at `gh-pages:dev/bench/archive/` (mode redefinition boundary).
- **crates.io README `<picture>` banners:** `crates_io_markdown`'s `ammonia` rewriter rewrites relative `<img src>` URLs but leaves `<source srcset>` relative, so `README.md` `<picture>` banners must use absolute `https://` URLs (enforced by `scripts/metadata_check.py`).
- **COPR token (`~/.config/copr`):** Expires **2027-02-27** — renew CLI token and GitHub repo secrets together.
- **See `docs/RELEASE.md` & `~/.agents/docs/ops/rust-ci-packaging.md`** for full packaging, AUR, COPR, Homebrew, Scoop, and Claude Code Review details.

### 7.5 CI & Claude Code Review Hardening
- **Two-checkout isolation & fork guard (#346/#349):** `claude-code-review.yml` checks out the API-resolved base branch at workspace root and the PR head under `.ci-review/head/` with `persist-credentials: false` on both (narrower designs tried on #346 leaked credentials or workspace rules). Cross-repo PRs are refused before checkout, and `.ci-review/head/` is stripped of `CLAUDE*.md`, `AGENTS.md`, `.claude/`, `.claude.json`, and `.mcp.json`.
- **Tool boundary & foreground subagents (#347/#349):** Pin `--model claude-opus-5-5` (Sonnet skips subagents while still reporting clean), `--permission-mode default` with `--allowedTools` scoped solely to `mcp__github_inline_comment__create_inline_comment`, `CLAUDE_CODE_DISABLE_BACKGROUND_TASKS=1` (prevents `claude-code-action` from exiting on the first result while subagents are still running), and `use_sticky_comment: false` (clean runs post no top-level comment). Interactive `claude.yml` pins `--permission-mode acceptEdits` explicitly so `--allowedTools` remains a strict boundary.
- **Review command customizations (`.claude/commands/ci-code-review.md`, forked from `anthropics/claude-plugins-official@c905cd8`):** (1) review automated Dependabot PRs rather than skipping them; (2) post nothing on a clean review so `just merge-pr` is not tripped by a top-level Claude comment; (3) post nothing on `workflow_dispatch` runs (no inline-comment tool; findings print in the job summary); (4) skip only when Claude already reviewed the PR's *current* `HEAD` commit so pushed fixes get re-reviewed; (5) read PR metadata/diff from workflow-prepared `.ci-review/` files instead of invoking `gh`.
- **Quota resilience (`v0.36.1`):** `claude-code-review.yml` cancels superseded PR runs (`concurrency`), skips draft PRs, and sets `continue-on-error: true` on the review step so `scripts/claude_review_report.py` (reading `outcome`, not `conclusion`) downgrades verified quota/rate-limit exhaustion (`is_error: true`) to a `::warning` while failing closed on missing output, `authentication_failed`, and all non-quota errors. `just merge-pr` routes status-check failure and GraphQL review-comment checks through `scripts/cursor_quota.py` to exempt only verified Cursor quota boilerplate and matching `Request ID` check failures.

---

## 8. Dependencies (`Cargo.toml`)
- `sysinfo`, `clap`, `serde`, `toml`, `icy_sixel` (`graphics` feature, default), `image` (`default-features = false`: `png,jpeg,gif,webp,bmp,ico`), `base64`, `unicode-width`, `dirs` (direct dependency of both crates).
- **`owo-colors`:** `src/theme.rs` hardcodes ANSI sequences (`rgb_prefix`, `FG_RESET`, `ACTIVE_IFACE_PREFIX`) pinned by tests — re-verify after bumps.
- **`rusqlite`:** Bundles SQLite; verify `retch --fields packages` unprivileged (`immutable=1`) after bumps.
