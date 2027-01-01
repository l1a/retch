# NAME

retch - a fast, feature-rich system information fetcher

# SYNOPSIS

**retch** [*OPTIONS*]

# DESCRIPTION

**retch** is a fast system information tool written in Rust. It displays detailed information about your system including OS, CPU, memory, audio, disks, network, native Wi-Fi link telemetry (channel width and dBm/percentage signal strength; default Standard mode and bare `--watch` show only `Wi-Fi Link`, while `--long`/`--full` also include the `Wi-Fi` adapter hardware line), Bluetooth, and more, with support for high-quality ASCII and graphical logos.

# OPTIONS

**-h, --help**
:   Show help information.

**-V, --version**
:   Print version information.

**-m, --mode** *MODE*
:   Select output mode (`short`, `standard` / `default`, `long`, or `full`). Conflicts with `--short`, `--long`, and `--full`.

**-c, --config** *FILE*
:   Path to a custom configuration file instead of the default.

**--ascii-logo**
:   Force ASCII logo output, disabling graphical and Chafa rendering. Conflicts with `--no-ascii-logo`.

**--no-ascii-logo**
:   Disable forced ASCII logo output (overrides `ascii_only = true` in *config.toml*). Conflicts with `--ascii-logo`.

**--chafa-logo**
:   Force Chafa symbols output, disabling high-res graphical protocols (Kitty, Sixel, iTerm2). Conflicts with `--no-chafa-logo`.

**--no-chafa-logo**
:   Disable forced Chafa logo output (overrides `chafa = true` in *config.toml*). Conflicts with `--chafa-logo`.

**--bars**
:   Show inline percentage progress bars on `memory`, `swap`, `disk`, `battery`, `cpu-usage`, `gpu-usage`, and `npu-usage` (enabled by default alongside rolling 8-sample Unicode history sparklines on percentage fields, `disk-io`, and `net-io` when combined with `--watch`). Conflicts with `--no-bars`.

**--no-bars**
:   Disable inline progress bars and watch sparklines (overrides the `--watch` default and `show_bars = true` in *config.toml*). Conflicts with `--bars`.

**--show-logo**
:   Show the logo (overrides `show_logo = false` in *config.toml*; still TTY-gated). Conflicts with `--no-logo`.

**--no-logo**
:   Disable the logo entirely. Conflicts with `--show-logo`.

**--color** *WHEN*
:   When to use colour: `auto`, `always` or `never` (default: `color` in *config.toml*, or `auto`). Under `auto`, colour is enabled only when stdout is a terminal, `NO_COLOR` is unset or empty, and `TERM` is not `dumb`. See **COLOR**.

**--logo** *LOGO*
:   Force a specific distribution logo by name/ID (e.g. `pop`, `manjaro`, `endeavouros`, `opensuse`, `ubuntu`, `fedora`, `alpine`, `freebsd`, `macos`, `windows`), or any custom logo stem present in your logo data directories (see **LOGOS**).

**--logo-path** *PATH*
:   Path to a custom logo file (PNG/image or ASCII `.txt`/`.asc`/`.ansi`). Overrides `--logo` and detected distro; ASCII `.txt`/`.asc`/`.ansi` files also display when stdout is piped unless `--no-logo` is set, while image files remain TTY-gated.

**--logo-position** *POSITION*
:   Logo placement relative to system information: `right` (default), `left`, or `top`. Overrides `logo_position` in *config.toml*.

**--theme** *THEME*
:   Use a specific theme (e.g. `default`, `dark`, `light`, or community themes). Any value other than `custom` ignores `[custom_theme]` overrides from config files.

**--list-themes**
:   List all available built-in themes.

**--print-theme-template**
:   Print an example custom theme template to stdout.

**--print-logos**
:   Print all available logos (including overrides and custom logos discovered in data directories).

**--list-distros**
:   List known supported distributions, noting any data-directory overrides and custom logos.

**--completions** *SHELL*
:   Generate shell completion scripts for the specified shell. Supported shells are: `bash`, `elvish`, `fish`, `powershell` (alias `power-shell`), `zsh`, `nushell`.

**--generate-config**
:   Print a default configuration file to stdout.

**--write-config** [*PATH*]
:   Write the default configuration to a file (uses the default path, see CONFIGURATION, if no path is given).

**--merge-config**
:   Merge default configuration settings (as comments) into an existing config file at the default path (or custom path if `--config` is supplied).

**--print-config**
:   Print the resolved merged configuration, include/include_optional chain, logo resolution, and any warnings without running system probes (supports `--json` / `--format jsonl`). Conflicts with `--check-config`.

**--check-config**
:   Validate configuration files, keys, field names, theme, `[custom_theme]` colors, `weather_unit`, and `logo_path`, exiting non-zero if any warning is detected (supports `--json` / `--format jsonl`). Conflicts with `--print-config`.

**--fields** *FIELDS*
:   Comma-separated list of fields to display, overriding *config.toml*'s default list and preserving the given order. Filters `--short`, `--long`, `--full`, and `--mode` output to the listed fields while preserving their expanded detail formatting, and ignores *config.toml*'s `exclude_fields` (only CLI `--exclude-fields` applies).

**--exclude-fields** *FIELDS*
:   Comma-separated list of fields to omit from the active mode or field list.

**--json**
:   Emit machine-readable pretty-printed JSON for the active fields (no logo or ANSI escapes), matching the Draft 2020-12 schema in *docs/json-schema.json*. Conflicts with `--markdown`, `--raw`, and `--format`.

**--markdown**
:   Emit a GitHub-Flavored Markdown table (`| Field | Value |`) suitable for bug reports and notes. Strips ANSI escapes and control characters, escapes literal pipe characters (`|`), omits color swatches (`colors`), and honors `--private` and `--sections`. Conflicts with `--json`, `--raw`, and `--format`.

**--raw**
:   Emit bare unstyled field values (one line per value, without labels, logos, or ANSI sequences), suitable for scripts and status bars. Conflicts with `--json`, `--markdown`, and `--format`.

**--format** *FORMAT*
:   Select output format: `text` (default), `json` (pretty JSON), `jsonl` (compact single-line JSON / NDJSON; each line matches *docs/json-schema.json*), `markdown`, or `raw`. Overrides `format` in *config.toml* and conflicts with `--json`, `--markdown`, and `--raw`.

**--sections**
:   Group output fields under themed section headers (`System`, `Hardware`, `Peripherals`, `Power`, `Memory`, `Processes`, `Storage`, `Sensors`, `Network`, `Environment`), omitting any section with no emitted fields. In Markdown output, emits `### <Section>` headings above each section's table. Conflicts with `--no-sections`.

**--no-sections**
:   Disable section headers (overrides `sections = true` in *config.toml*). Conflicts with `--sections`.

**--list-fields**
:   List all supported field keys and their minimum default output mode.

**--timing**
:   Print per-probe timing offsets and durations to stderr (equivalent to `RETCH_TIMING=1`).

**--offline**
:   Skip network probes (`public-ip` and `weather`). Conflicts with `--online`.

**--online, --no-offline**
:   Enable network probes (overrides `offline = true` in *config.toml*). Conflicts with `--offline`.

**--private, --redact**
:   Omit `public-ip`, `domain`, `domain-search`, and `dns`, and mask `host`, `user`, local interface IPs in `net`, Wi-Fi SSID in `wifi`, location in `weather`, and home usernames in `wallpaper` paths across terminal and JSON output. Conflicts with `--no-private`.

**--no-private, --no-redact**
:   Disable redaction (overrides `private = true` in *config.toml*). Conflicts with `--private`.

**-w, --watch** [*SECS*]
:   Continuously refresh output every *SECS* seconds (default: `2`, minimum: `0.5`). When invoked without an explicit mode or field list (`--fields`, `--short`/`--long`/`--full`/`--mode`, `config.fields`, or `config.mode`), defaults to the 24-field `telemetry` live preset (`host`, `os`, `cpu`, `gpu`, `npu` factual context cached after tick 1 plus live-updating telemetry including `wifi`), while still honoring `--exclude-fields` and `config.exclude_fields`. Caches static hardware and network fields (`weather`, `public-ip`) across ticks and carries CPU, process (`top`), disk-I/O, network-I/O, and NPU-usage counter baselines from tick to tick for full-interval averages without repeated baseline waits. Enables inline percentage progress bars and rolling 8-sample Unicode sparklines by default (disable with `--no-bars` or `show_bars = false`). When stdout is a TTY in text mode, enters the alternate terminal screen, clips output to the terminal height with viewport scrolling (`↑`/`↓`, `j`/`k`, `PgUp`/`PgDn`, `Space`/`b`/`u`/`d`, `Home`/`End`, `g`/`G`) and `SIGWINCH` reflow, wraps updates in DEC Mode 2026 synchronized output, displays a status footer (including `lines X-Y/Z` when taller than the viewport), and handles interactive keys on stdin: `p` (pause/resume), `r` (force full refresh), `m` (cycle live-only presets: `telemetry` → `detailed` → `compact`, keeping any explicit initial mode or `--fields` in the loop), and `q`/`Q`/`Ctrl+C` (quit), restoring cursor, screen, and input state on exit. In Markdown TTY mode, uses synchronized alternate-screen updates with `q`/`Q`/`Ctrl+C` exit. With `--json` or `--format jsonl`, streams one compact NDJSON line per tick without alternate-screen switching.

**--temp-unit** *UNIT*
:   Unit for hardware sensor temperatures: `celsius` (`c`, default) or `fahrenheit` (`f`, case-insensitive). Overrides `temp_unit` in *config.toml*.

**--weather-unit** *UNIT*
:   Temperature unit for weather: `fahrenheit` (`f`, default) or `celsius` (`c`, case-insensitive). Overrides `weather_unit` in *config.toml*.

**-s, --short**
:   Short output mode. Equivalent to `--mode short`. Shows: OS, Kernel, Host, CPU, GPU, Memory, Disk, Net.

**-l, --long**
:   Long output mode. Shows diagnostics fields — CPU usage, firmware, thermals (consolidated: one reading per physical unit), shell, desktop, network, Bluetooth, battery, packages, and more. Does not include cosmetic or slow-running fields (use `--full` for those).

**-f, --full**
:   Full output mode. Shows everything in `--long` plus slow and cosmetic fields: UI theme, icons, cursor, weather (requires network), and FUSE mounts. Its runtime is mostly network requests (weather, public IP).

# CONFIGURATION

retch reads *config.toml* from a *retch* folder in the platform's config directory.

On Linux this follows the XDG Base Directory spec:

    $XDG_CONFIG_HOME/retch/config.toml

or, when XDG_CONFIG_HOME is unset:

    ~/.config/retch/config.toml

On macOS:

    ~/Library/Application Support/retch/config.toml

On Windows:

    %APPDATA%\retch\config.toml

No file is created automatically. Write a starting configuration, with every option, to the
default path with:

    retch --write-config

## Available Configuration Keys

- **theme**: Theme name to use. (default: `"auto"`).
- **include**: Path string or array of path strings to other TOML files merged into this config. Relative paths resolve against the including file's directory. Included tables are deep-merged left-to-right as a base; keys in the including file then overlay them. Nested includes are allowed (depth capped). Missing paths and include cycles are errors.
- **include_optional**: Like **include**, except missing paths are silently skipped instead of erroring (non-`NotFound` errors such as invalid TOML, directories, permission errors, and cycles still fail). Optional includes merge after required **include** files and before this file's own keys. Recommended for theme fragments written by external tools (e.g. a Noctalia colour template writing `themes/noctalia.toml` while `config.toml` sets `include_optional = "themes/noctalia.toml"`).
- **color**: When to use colour: `"auto"` (default), `"always"`, or `"never"`. Overrides `NO_COLOR` and `TERM=dumb`, and is overridden by `--color`. See **COLOR**.
- **show_logo**: Boolean indicating whether to show the logo (default: `true`). Overridden by `--show-logo` / `--no-logo`.
- **ascii_only**: Boolean: always draw the ASCII logo, like `--ascii-logo` (default: `false`). Overridden by `--ascii-logo` / `--no-ascii-logo`.
- **chafa**: Boolean: draw the logo as Chafa symbols, like `--chafa-logo` (default: `false`). Overridden by `--chafa-logo` / `--no-chafa-logo`.
- **logo**: Distro name/ID to force override logo detection. For a picture of your own, set **logo_path** below or put a *logo.png* in the same folder as *config.toml* (replaces the distro logo in Kitty, iTerm2, Sixel and Chafa output).
- **logo_path**: Path to a custom logo file (PNG/image or ASCII `.txt`/`.asc`/`.ansi`). Supports leading `~/` and resolves relative paths against the defining config file's directory; overrides **logo** and detected distro, and is overridden by `--logo-path`.
- **logo_position**: Logo placement relative to system information: `"right"` (default), `"left"`, or `"top"`. Overridden by `--logo-position`.
- **show_bars**: Boolean: show inline percentage progress bars on `memory`, `swap`, `disk`, `battery`, `cpu-usage`, `gpu-usage`, and `npu-usage`, plus rolling sparklines in `--watch`. Defaults to `true` in `--watch` and `false` for one-shot runs; an explicit `show_bars = false` disables bars in `--watch` too. Overridden by `--bars` / `--no-bars`.
- **weather_location**: Location for weather lookup. Accepts a city name (`"London"`, `"Thousand Oaks, CA"`), US ZIP code (`"10001"`), airport code (`"SFO"`), lat/lon coordinates (`"48.8566,2.3522"`) or a landmark (`"~Eiffel Tower"`), and is shown as written. If unset, wttr.in locates you from your outbound IP and the location is shown as city and state (US) or city and country.
- **weather_unit**: Temperature unit for the `weather` field. Accepts `"fahrenheit"` (default) or `"celsius"` (aliases `"f"`, `"c"`). Overridden by `--weather-unit` on the CLI.
- **offline**: Boolean: skip network probes (`public-ip`, `weather`) by default (`false`). Overridden by `--offline` / `--online`.
- **private**: Boolean: redact or omit identifying details by default (`false`). Overridden by `--private` / `--redact` / `--no-private`.
- **temp_unit**: Unit for hardware sensor temperatures (`temp`). Accepts `"celsius"` (default) or `"fahrenheit"`. Overridden by `--temp-unit` on the CLI.
- **mode**: Default output mode (`"short"`, `"standard"` / `"default"`, `"long"`, or `"full"`). Overridden by `--mode`, `--short`, `--long`, or `--full`.
- **format**: Default output format (`"text"`, `"json"`, `"jsonl"`, `"markdown"`, or `"raw"`). Overridden by `--format`, `--json`, `--markdown`, or `--raw`.
- **sections**: Boolean: group output fields under themed section headers (`false` by default). Overridden by `--sections` / `--no-sections`.
- **exclude_fields**: Array of field names to omit from the active mode or `fields` list (not applied when `--fields` is passed explicitly on the CLI).
- **fields**: Array of strings selecting which fields are shown and in what order (when non-empty). Omit or leave empty to use the active mode's canonical order. Available fields are:
  - `os`: Operating system name.
  - `kernel`: Kernel version.
  - `host`: System host/product name.
  - `arch`: System architecture.
  - `chassis`: Chassis type (Laptop, Desktop, Mini PC, etc.).
  - `virtualization`: Active hypervisor/VM (`KVM/QEMU`, `VMware`, `VirtualBox`, `Hyper-V`, `Parallels`, `Apple Virtualization`), WSL1/WSL2, container (`Podman`, `Docker`, `Toolbox`, `Distrobox`, `LXC`, `systemd-nspawn`), or Flatpak sandbox (alias `virt`). Omitted on bare metal outside a container/sandbox. Linux, macOS and Windows. Long mode and above.
  - `init`: PID 1 / init system (systemd, runit, launchd, etc.).
  - `locale`: System locale from `$LC_ALL` / `$LANG`.
  - `cpu`: CPU model name.
  - `cpu-freq`: CPU current/max/min frequencies.
  - `cpu-cache`: CPU L1/L2/L3 cache sizes and instance counts (e.g. `L1d: 8x32K, L1i: 8x32K, L2: 8x1M, L3: 16M`), including separate P-core and E-core tiers on hybrid CPUs (`L1d: 6x128K + 6x64K, L1i: 6x192K + 6x128K, L2: 16M + 4M`).
  - `cpu-usage`: Current CPU utilization percentage. Long mode and above: on Linux and macOS a usage figure needs two samples at least 200 ms apart, which would dominate the default mode's runtime (Windows measures across the run instead). The two samples bracket retch's own probes, so retch's own CPU time (and that of the helper processes it runs) is subtracted: the figure describes the rest of the system, not retch. To show it without `--long`, name it in the config's `fields` list or in `--fields`.
  - `gpu`: GPU model(s) and VRAM.
  - `gpu-usage`: Live GPU core utilization and/or VRAM usage per active GPU (aliases `gpuusage`, `vram`). Linux reads unprivileged sysfs DRM counters (`gpu_busy_percent`, `mem_info_vram_*`) or dynamically loads `libnvidia-ml.so.1` targeting only non-suspended (`power/runtime_status != "suspended"`) GPUs; macOS reads IOKit `IOAccelerator` `PerformanceStatistics`; Windows reads native WDDM `D3DKMT` adapter, segment, and node counters from `gdi32.dll` across AMD, Intel, NVIDIA, and Qualcomm GPUs, optionally enriching PCI-matched NVIDIA adapters via `nvml.dll`. Linux, macOS and Windows. Long mode and above.
  - `npu`: Detected Neural Processing Units (Linux `/sys/class/accel` with `vbnv`/PCI/udev/Device Tree resolution, macOS IOKit `H11ANEIn` Apple Neural Engine, and Windows MCDM `D3DKMT` compute-only adapters with `ComputeAccelerator` SetupAPI fallback; silently omitted when absent). Standard mode and above.
  - `npu-usage`: Live NPU utilization (macOS unprivileged `IOReport` `RTBuddy(ANE)` residency sampled across the collection window; Linux `intel_vpu` sysfs `npu_busy_time_us`, `amdxdna` DRM `fdinfo` `drm-engine-npu`, or `amdgpu` `gpu_metrics`; Windows MCDM `D3DKMT` node running-time deltas; silently omitted when absent or unsupported). Long mode and above.
  - `vulkan`: Vulkan API version, driver name and driver version, e.g. `1.4.354 - radv [Mesa 26.1.8]`. Linux, Windows and macOS. **On macOS this is normally absent**, and correctly so: macOS ships no Vulkan, which exists there only through MoltenVK once a user installs it, so the field reports only when the Khronos loader (`libvulkan.1.dylib`) is present. Full mode only by default.
  - `opengl`: OpenGL version string, e.g. `4.6 (Compatibility Profile) Mesa 26.1.8` on Linux or `4.1 Metal - 90.5` on macOS. Linux, Windows and macOS, each needing a different mechanism to obtain a context: Linux reads it from a headless EGL context, Windows from a WGL context on a window that is created hidden and never shown, and macOS from a CGL context that needs no window at all. macOS caps OpenGL at 4.1 and exposes it only through a core profile, which is what retch requests — the legacy profile would report 2.1 on the same machine. Full mode only by default.
  - `opencl`: OpenCL platform version, provider, and the device it exposes. Reports `no device enabled` when a platform advertises a version but exposes no usable device — the normal state for Mesa's rusticl until `RUSTICL_ENABLE` is set. Linux, Windows and macOS. Full mode only by default.
  - `codec`: Hardware-accelerated video decode and encode codec families (`H.264`, `HEVC`, `VP8`, `VP9`, `AV1`, `VVC`, `ProRes`, `MPEG-2`, `MJPEG`) loaded dynamically via VA-API on Linux (`/dev/dri/renderD*`), VideoToolbox on macOS, and Media Foundation (`MFTEnumEx`) on Windows. Full mode only by default.
  - `motherboard`: Motherboard manufacturer and model.
  - `bios`: BIOS vendor and version.
  - `bootmgr`: Second-stage bootloader (GRUB, systemd-boot, etc.).
  - `tpm`: Trusted Platform Module specification version (`2.0`, `1.2`) on Linux (`/sys/class/tpm`) and Windows (`Tbsi_GetDeviceInfo` in `tbs.dll`), or Secure Enclave presence on macOS (`AppleSEPManager`: `Apple Silicon Security` on Apple Silicon, `Apple T2 Security` on Intel Macs with a T2 chip). Omitted when no TPM or Secure Enclave is present. Linux, macOS and Windows. Long mode and above.
  - `security`: Active OS security posture indicators: UEFI Secure Boot, SELinux/AppArmor mode, and root filesystem LUKS/dm-crypt encryption on Linux, SIP (`csrutil`) and FileVault (`fdesetup`) on macOS, and Secure Boot / HVCI / BitLocker BootStatus from unprivileged registry keys on Windows. Linux, macOS and Windows. Long mode and above.
  - `display`: Connected monitor displays with refresh rates and resolution.
  - `brightness`: Current display brightness as a percentage. Linux reads `/sys/class/backlight`; macOS reads the IOKit `AppleARMBacklight` service when the built-in display is active, or `IOMobileFramebuffer` brightness for the active external display in clamshell mode (avoiding a sleeping internal panel's stale `50%` reading); Windows queries `\\.\LCD` via `IOCTL_VIDEO_QUERY_DISPLAY_BRIGHTNESS`. Linux, macOS and Windows. Long mode and above.
  - `audio`: Audio card controller and active sound servers (PipeWire, PulseAudio, ALSA, CoreAudio, Windows Audio).
  - `camera`: Connected camera/webcam names.
  - `gamepad`: Connected gamepad/controller names.
  - `keyboard`: Connected keyboard names. On Linux, from `/proc/bus/input/devices`; a device is listed only when its class is unambiguous, because peripherals paired through a Logitech Unifying/Bolt receiver are presented by the kernel with a merged capability set that is byte-identical for a keyboard and a mouse, so those are resolved via the HID++ driver's battery model name and, failing that, listed in neither `keyboard` nor `mouse` rather than guessed into the wrong one. On macOS, from IOKit `IOHIDDevice` interfaces on HID usage page 1 with usage 6; macOS publishes one interface per role, so the ambiguity Linux has to resolve does not arise, and a composite device such as an internal keyboard-and-trackpad is correctly listed under both fields. On Windows, from `SetupAPI` `GUID_DEVCLASS_KEYBOARD` devices, preferring `DEVPKEY_Device_BusReportedDeviceDesc` over generic `HID Keyboard Device` descriptions when available. Linux, macOS and Windows. Long mode and above.
  - `mouse`: Connected pointing devices — mice, touchpads, and tablets — de-duplicated by name. On Linux, from `/proc/bus/input/devices`, subject to the same ambiguity rule as `keyboard`. On macOS, from IOKit `IOHIDDevice` interfaces on HID usage page 1 with usage 2. On Windows, from `SetupAPI` `GUID_DEVCLASS_MOUSE` devices, preferring `DEVPKEY_Device_BusReportedDeviceDesc` over generic `HID-compliant mouse` descriptions when available. Linux, macOS and Windows. Long mode and above.
  - `memory`: System RAM usage and capacity.
  - `phys-mem`: Physical RAM slot details — type (DDR5, LPDDR5, etc.), speed, and per-slot capacity. On Linux, reads `/run/udev/data/+dmi:id` unprivileged first and falls back to `dmidecode` as root (`sudo`) when udev DMI memory properties are absent; shows the module's actual running speed alongside its rated speed when they differ (e.g. `4800 MT/s (rated 6000 MT/s)`, as when XMP/EXPO isn't enabled). On Windows, reads the SMBIOS table natively via `GetSystemFirmwareTable`; no PowerShell and no elevation. On macOS, reads the I/O Registry natively.
  - `swap`: System SWAP usage and capacity.
  - `uptime`: System uptime.
  - `datetime`: Current local date and time with UTC offset (e.g. `2026-12-03 09:11:28 -08:00`). Long mode and above.
  - `procs`: Active process count.
  - `load`: Average system load.
  - `top`: Top 3 processes ranked by CPU usage then resident memory (`name (pid) - CPU%, memory`), sampled over the collection window in `--long`/`--full` (or topped up to ~200 ms when requested standalone). Long mode and above.
  - `disk`: Mounted disk capacity, usage, and mountpoint. "Free" is the space an unprivileged user can write, as `df` reports it; on macOS this does not count purgeable space, so it can read lower than Finder.
  - `phys-disk`: Physical disk model, size, and type (NVMe SSD, SSD, HDD). On Windows, uses native storage IOCTLs; no PowerShell and no administrator rights. On macOS, read from IOKit; no `diskutil`.
  - `disk-io`: Per-disk read/write throughput in bytes per second, for physical whole disks only (partitions are excluded — their traffic is already counted against the parent device). On Linux, read from `/proc/diskstats` and named after the kernel device (`nvme0n1`). On Windows, read via the `IOCTL_DISK_PERFORMANCE` storage IOCTL and named after the drive index (`PhysicalDrive0`); no PowerShell and no administrator rights. On macOS, read from the `Statistics` dictionary of each IOKit `IOBlockStorageDriver` and named after the BSD device (`disk0`); this is the same source `iostat` reports from. Long mode and above. See **I/O RATES** below for how the rate is measured.
  - `btrfs`: Mounted btrfs filesystem label, subvolume, and space allocation (`btrfs filesystem show`/`usage`); one entry per mount point, so a filesystem mounted at both `/` and `/home` via separate subvolumes shows two entries. Snapshot count is shown when it can be read (`btrfs subvolume list -s`, requires root) and omitted otherwise. Linux only. Long mode and above.
  - `zpool`: Imported ZFS pool name, allocation, and health (`zpool list`). Linux and macOS with ZFS installed; empty if `zpool` is not present. Long mode and above.
  - `temp`: System temperature sensors (Linux `hwmon`, macOS `IOKit`, and unprivileged Windows `PerfLib v2` ACPI thermal zones, `D3DKMT` GPU temps, and NVMe/storage `StorageDeviceTemperatureProperty` IOCTLs with WMI fallback).
  - `net`: Active network interfaces and local/public IP addresses.
  - `net-io`: Per-interface RX/TX throughput in bytes per second, read from `/sys/class/net/<iface>/statistics` on Linux, from `GetIfTable2` on Windows (the same counters `Get-NetAdapterStatistics` reports, without the subprocess), and from `sysctl(NET_RT_IFLIST2)` on macOS (the same 64-bit counters `netstat -ib` reports). Reports the default-route interface when it is known, otherwise every non-loopback interface that moved data during the window. On Windows, the NDIS lightweight-filter instances bound to an adapter — which report that adapter's counters a second time under names like `Wi-Fi-QoS Packet Scheduler-0000` — are excluded, so each adapter is counted once. Long mode and above. See **I/O RATES** below.
  - `public-ip`: Public IP address (queried over the network). Long mode and above.
  - `wifi`: Active Wi-Fi SSID, band frequency, channel, and link rates.
  - `dns`: Configured DNS nameservers. Read from `/etc/resolv.conf` on Linux, from `GetAdaptersAddresses` on Windows (natively, with no PowerShell and no elevation; IPv4 nameservers only), and on macOS from the default route's own network service via SystemConfiguration. **On macOS `/etc/resolv.conf` is deliberately not used**: it is configd's legacy compatibility file and mirrors the *merged* resolver, so on a host with a split-tunnel VPN it names the VPN's nameserver even when the VPN is not the default route.
  - `domain`: Configured DNS domain name — the domain of the interface carrying the default route, so a split-tunnel VPN's domain is not reported unless the VPN *is* the default route. On Linux this comes from `resolvectl`, falling back to the `domain` or first `search` entry in `/etc/resolv.conf`; on macOS from the default route's own network service via SystemConfiguration, for the same reason and with the same fallback only when there is no default route at all. Long mode and above.
  - `domain-search`: DNS search domain lists, one entry per scope, formatted as `scope: a, b`. The scope is the interface name when per-interface data is available (from `resolvectl status`), or `global` when falling back to `/etc/resolv.conf`'s `search` list, which carries no interface attribution. Full mode only.
  - `bluetooth`: Bluetooth adapter details and connected device count/names.
  - `battery`: Battery capacity, vendor/model, time remaining, and health. The state is `charging`, `discharging`, `full`, or `not charging`: on AC power with the battery neither charging nor full, as when macOS holds the charge at its 80% limit, Windows reports `BATTERY_POWER_ON_LINE` without charging, or Linux reports `Not charging`. On Windows this reads the battery device directly (`IOCTL_BATTERY_QUERY_INFORMATION` and `IOCTL_BATTERY_QUERY_STATUS`) rather than via PowerShell — no subprocess and no elevation. Health is shown only when it is below 99%.
  - `power-adapter`: The attached AC power adapter. Linux reports the supply's **name** and connection state (from `/sys/class/power_supply` `Mains`); macOS reports its **wattage** (from `IOPSCopyExternalPowerAdapterDetails`, e.g. `96W (connected)`), because macOS exposes wattage but no adapter name and Linux the reverse; Windows reports `AC (connected)` / `AC (not connected)` from `GetSystemPowerStatus` when a system battery is present (and omits the field on desktop systems with no battery). On macOS the field is absent when nothing is plugged in — that call returns nothing on battery, so absence is the unplugged signal. Linux, macOS and Windows. Long mode and above.
  - `power-profile`: Active OS power profile (aliases `power`, `powerprofile`). Linux reads ACPI `platform_profile` (falling back to cpufreq `energy_performance_preference`); macOS reads `NSProcessInfo.isLowPowerModeEnabled`; Windows reads the active power scheme and effective overlay mode. Linux, macOS and Windows. Long mode and above.
  - `shell`: Currently running shell name and version (e.g. bash, zsh, fish, nu). Detected from the process tree; falls back to `$SHELL` (login shell).
  - `editor`: Default editor from `$VISUAL` / `$EDITOR`.
  - `terminal`: Terminal emulator name (e.g. kitty, WezTerm, Windows Terminal). Taken from the terminal's own environment variables, then a walk up the process tree, then `WT_SESSION` (Windows Terminal, including inside WSL), then `$TERM`. For a Store install of Windows Terminal the package version is appended (e.g. `Windows Terminal 1.24.11911.0`), read from the running `WindowsTerminal.exe`'s install folder; it is omitted for unpackaged installs, inside WSL, and when running instances disagree on the version.
  - `terminal-font`: Terminal emulator active font.
  - `terminal-size`: Terminal dimensions (columns × rows).
  - `desktop`: Desktop environment name (e.g. GNOME, KDE Plasma, XFCE).
  - `wm`: Window manager name (e.g. Mutter, KWin, Sway). Hidden when identical to Desktop.
  - `login-manager`: Active display/login manager. On Linux, resolved from the `display-manager.service` systemd unit (GDM, SDDM, LightDM, greetd, …). On macOS there is only ever one — `loginwindow` — so the field reports it with its version, e.g. `Login Window 9.0`. On Windows there is likewise only `LogonUI.exe`, reported with its file version, e.g. `Logon User Interface 10.0.26100.9549`. Linux, macOS and Windows. Long mode and above.
  - `player`: Active media player name and playback status (e.g. Spotify (Playing), VLC media player). Long mode and above.
  - `media`: Currently playing song/track title and artist. Long mode and above.
  - `wm-theme`: Window manager frame / decoration theme (e.g. Breeze, Adwaita, Yaru, Greybird, Aqua, Aero). Full mode only by default.
  - `wallpaper`: Current desktop background wallpaper file path or URI. Full mode only by default. On Linux, prefers the active DE (GNOME, KDE Plasma, XFCE, COSMIC, LXQt, LXDE) and live wallpaper daemons (Noctalia, `swww`/`awww`, `hyprpaper`, `wpaperd`, per-output `swaybg`/`wbg`/`mpvpaper`) over leftover files from another session. `wpaperd` 1.0 is read from `config.toml`; a leftover pre-1.0 `wallpaper.toml` is used only when that file is absent.
  - `terminal-theme`: Terminal emulator color scheme or palette name (Kitty, Alacritty, WezTerm, Foot, Rio, Ghostty, Zellij, Windows Terminal, Konsole, Ptyxis, iTerm2, Apple Terminal). Full mode only by default.
  - `theme`: UI Theme settings.
  - `icons`: UI icon pack.
  - `cursor`: UI mouse cursor settings.
  - `font`: UI system font.
  - `users`: Current logged in users.
  - `user`: Current logged-in username (`$USER`/`$LOGNAME` on Unix, `%USERNAME%` on Windows). Long mode and above.
  - `packages`: Installed package counts (`dpkg`, `rpm`/`rpm-ostree`, `pacman`/MSYS2, `portage`, `xbps`, `apk`, `flatpak`, `snap`, `nix`, `homebrew`/Linuxbrew, `macports`, `scoop`, `chocolatey`, `winget`, `cargo`).
  - `weather`: Current weather via wttr.in (location, condition, temperature), one plain-HTTP request, as fastfetch does. Requires network access. Full mode only by default (~4s network timeout).
  - `colors`: 16-color terminal palette swatch strip (8 standard ANSI colors `30..=37` and 8 bright ANSI colors `90..=97`). Full mode only by default.

# THEMES

retch supports multiple built-in themes as well as custom color overrides.

The following themes are available:

- **auto** (default): Automatically follows your system dark/light preference.
- **neutral**: A balanced neutral theme (cyan labels, white values).
- **dark** and **light**: Basic dark and light themes.
- Popular community themes: **catppuccin-latte**, **catppuccin-frappe**, **catppuccin-macchiato**, **catppuccin-mocha**, **solarized-light**, **solarized-dark**, **nord**, **dracula**, **gruvbox-dark** (alias **gruvbox**), **gruvbox-light**, **tokyo-night** (alias **tokyonight**), **rose-pine** (alias **rosepine**), and **everforest**.

You can also define custom colors using the `[custom_theme]` section in your configuration file.

Colors can be specified using names (e.g. `"bright_cyan"`) or hex values (e.g. `"#89b4fa"`).

Example:

    [custom_theme]
    label_color = "bright_cyan"
    value_color = "#cdd6f4"
    accent_color = "bright_green"

To keep those colors in a separate file (for example one rewritten by a desktop theme
engine), point `include_optional` (or `include` to require the file) at it and leave the
rest of `config.toml` alone:

    include_optional = "themes/noctalia.toml"

Passing `--theme <name>` on the command line (for any name other than `"custom"`) ignores
`[custom_theme]` overrides from configuration files so explicit CLI theme previews work even
when an included theme fragment is active; pass `--theme custom` to re-enable them.

# COLOR

By default (`color = "auto"` / `--color auto`) **retch** colours its output only when stdout
is a terminal, `NO_COLOR` is unset or empty (following <https://no-color.org>), and `TERM` is
not `dumb`. Setting `color = "always"` or `"never"` in *config.toml* overrides both `NO_COLOR`
and `TERM=dumb`, and passing `--color` on the command line overrides *config.toml*. `always`
keeps colour in a pipe, e.g. `retch --color always | less -R`.

With colour off, the ASCII logo is printed without colour, and a Chafa logo (whose symbols
only make sense in colour) falls back to the ASCII one. Kitty, iTerm2 and Sixel image logos
are pictures rather than coloured text, so they still appear under `--color never` or
`NO_COLOR`, whereas `TERM=dumb` suppresses graphical terminal probes and image logos
completely. `--print-logos` is a logo showcase and always prints in colour.

# LOGOS

retch supports built-in ASCII and graphical logos across 28 distributions/OSes (`alma`, `alpine`,
`arch`, `bazzite`, `cachyos`, `debian`, `endeavouros`, `fedora`, `freebsd`, `garuda`, `gentoo`,
`kali`, `kinoite`, `linuxmint`, `manjaro`, `mx`, `nixos`, `opensuse`, `pop`, `retch`, `rocky`,
`silverblue`, `steamos`, `ubuntu`, `void`, `zorin`, `macos`, `windows`, plus fallback `tux`),
as well as per-distro directory overrides and custom user-supplied logo files.

- Built-in ASCII logos are adapted from Fastfetch; graphical assets render via Kitty, iTerm2, Sixel, or Chafa when available.
- Custom logos can be loaded via `--logo-path` / `logo_path` (PNG, JPEG, GIF, WebP, BMP, ICO, or ANSI/plain ASCII `.txt`/`.asc`/`.ansi`) or placed at *logo.png* next to *config.toml*.
- Per-distro overrides and new distribution logos can be placed as `<id>.png` (or `.webp`/`.jpg`/`.jpeg`/`.gif`/`.bmp`/`.ico`) and `<id>.txt` (or `.asc`/`.ansi`) in platform logo directories, checked highest-priority first:
  - Linux / BSD: `$XDG_DATA_HOME/retch/logos` (default `~/.local/share/retch/logos`), then `$XDG_DATA_DIRS` (default `/usr/local/share/retch/logos`, `/usr/share/retch/logos`).
  - macOS: `$XDG_DATA_HOME/retch/logos` (when set to an absolute path), `~/Library/Application Support/retch/logos`, then `$XDG_DATA_DIRS` or `/Library/Application Support/retch/logos`.
  - Windows: `%APPDATA%\retch\logos`, then `%PROGRAMDATA%\retch\logos`.
- External ASCII files support plain text, raw SGR ANSI escapes (sanitized), and Fastfetch `${1}`..`${9}` / `$1`..`$9` placeholders when no raw escapes are present.
- Resolution precedence: explicit `--logo-path` / `logo_path` > legacy *logo.png* next to *config.toml* > user logo directory > system logo directories > built-in distribution logo > `tux` fallback (including any `tux.*` in data directories). A user ASCII override in a higher-priority directory is not shadowed by a lower-priority built-in PNG.
- Position the logo with `--logo-position` (`right`, `left`, or `top`).
- Built-in logos and image `--logo-path` files are automatically suppressed when stdout is not a terminal (e.g. when piped to a pager or redirected to a file); `--ascii-logo` or an ASCII `--logo-path` forces display unless `--no-logo` is set.

Use `--ascii-logo` to force text-only output. Use `--no-logo` to suppress the logo unconditionally.

# I/O RATES

The `disk-io` and `net-io` fields report throughput, and the kernel exposes only
cumulative counters — so a rate requires two samples and an interval. **retch** takes the
first sample before its concurrent probes run and the second after they finish, which
makes the run's own collection window the sampling window and costs no additional time.

Two consequences follow, and both are deliberate:

- The window varies with the output mode — roughly 0.4 seconds in `--long`, several
  seconds in `--full`. The figure is therefore an **average over the run**, not an
  instantaneous rate. A fixed window would be more comparable between runs, but only by
  sleeping on every invocation.
- Requesting one of these fields on its own (`retch --fields disk-io`) leaves almost no
  window at all, so it is topped up to approximately 100 milliseconds. This is the only
  situation in which either field adds measurable wall-clock time.

A device that appears part-way through the run — a VPN interface coming up — is omitted
rather than reported, since its lifetime counter is not a delta. Counter resets are
clamped to zero for the same reason.

Both fields are available on Linux and Windows. They are absent on other platforms rather
than reported as zero, so a missing line never reads as an idle device.

# PRIVILEGES

Running **retch** under **sudo**(8) exchanges one set of fields for another rather than
simply adding to them, because sudo's default `env_reset` clears most of the environment.

Root-privileged or enriched as root:

- `phys-mem` — reads `/run/udev/data/+dmi:id` unprivileged on systemd/udev hosts when populated; falls back to `dmidecode` (reading `/sys/firmware/dmi/tables/DMI`, mode 0400) as root when udev DMI memory properties are unavailable.
- `btrfs` — the snapshot count requires `btrfs subvolume list -s`. It is omitted, never shown as zero, when it cannot be read.

Available only as the logged-in user:

- `editor` — read from `$VISUAL` / `$EDITOR`.
- `desktop`, `wm` — read from `XDG_CURRENT_DESKTOP`, `XDG_SESSION_DESKTOP` and `GDMSESSION`.

All other fields are identical either way.

# ENVIRONMENT

**NO_COLOR**
:   When set to a non-empty value, `auto` colour produces no colour. Overridden by `color` in *config.toml* and by `--color always`. See **COLOR**.

**TERM**
:   When set to `dumb`, `auto` colour produces no colour and graphical logo protocols (Kitty, iTerm2, Sixel) and terminal queries are disabled. Colour under `TERM=dumb` can still be forced via `color = "always"` or `--color always`. See **COLOR**.

**RETCH_TIMING**
:   When set to a non-empty value other than `0` (or when `--timing` is passed), print one line per probe to standard error: the probe's name, when it started (milliseconds from the start of collection) and how long it took. Standard output is unchanged. Meant for finding where a slow run spends its time: fields are collected concurrently, so the start offsets show which probes overlapped and which ran one after another. Example: `RETCH_TIMING=1 retch --long >/dev/null` or `retch --timing --long >/dev/null`.

**XDG_DATA_HOME**
:   Base directory for user-specific data files on Unix (`$XDG_DATA_HOME/retch/logos` is searched first for custom and override logos when set to an absolute path; defaults to `~/.local/share/retch/logos` on Linux/BSD).

**XDG_DATA_DIRS**
:   Colon-separated preference-ordered list of base directories searched after user data directories for external distro logos (`<dir>/retch/logos`; defaults to `/usr/local/share:/usr/share` on Linux/BSD, or `/Library/Application Support` on macOS).

# EXIT STATUS

**retch** exits with status 0 on success, and non-zero on error.

# SEE ALSO

**fastfetch**(1), **neofetch**(1)

# AUTHORS

Maintained by the retch developers.
See the project repository for more information:

    https://github.com/l1a/retch