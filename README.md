<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/l1a/retch/main/assets/brand/retch-banner-dark.svg" />
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/l1a/retch/main/assets/brand/retch-banner-light.svg" />
    <img alt="retch" src="https://raw.githubusercontent.com/l1a/retch/main/assets/brand/retch-banner-dark.svg" width="520" />
  </picture>
</p>

<!-- BEGIN copr-description: synced with packaging/copr/project-description.md by scripts/metadata_check.py -->
**retch** is a fast, feature-rich system information fetcher written in Rust, in the spirit of [fastfetch](https://github.com/fastfetch-cli/fastfetch) and neofetch.

It runs its hardware and system probes **concurrently** (CPU, GPU and graphics APIs, displays, network, audio, Bluetooth, battery, packages, media and player, and more) and renders themed output beside your distribution's logo, including true graphical logos via the **Kitty**, **iTerm2** and **Sixel** protocols, with `chafa` and plain ASCII as fallbacks.

### Output modes

Four modes, each a strict superset of the last:

* **`retch --short`**: a fast hardware snapshot, with no network calls and no sensors
* **`retch`**: the daily-use system overview
* **`retch --long`**: diagnostics, including firmware, thermals and network detail
* **`retch --full`**: everything, including slow and cosmetic fields

### Performance

retch is benchmarked against fastfetch on every merge to `main`. Current numbers for Linux, macOS and Windows are on the [comparison page](https://github.com/l1a/retch/wiki/Compared-to-fastfetch-and-neofetch), rather than here, where they would go stale.

### Configuration

retch reads `~/.config/retch/config.toml` on Linux (`$XDG_CONFIG_HOME/retch/config.toml` when set), `~/Library/Application Support/retch/config.toml` on macOS, and `%APPDATA%\retch\config.toml` on Windows; `retch --write-config` creates one with every option. Themes, field selection and logo behaviour are all configurable; see the [Configuration and Theming](https://github.com/l1a/retch/wiki/Configuration-and-Theming) wiki page.

### Links

* [Source and issues](https://github.com/l1a/retch)
* [Documentation wiki](https://github.com/l1a/retch/wiki)
* Also on crates.io as [`retch-cli`](https://crates.io/crates/retch-cli), because the name `retch` was already taken there; the binary and config directory are both `retch`

Licensed **GPL-3.0-or-later**.
<!-- END copr-description -->

> **Note**: This project was 100% vibe coded using Grok, Gemini and Claude. Real programmers are welcome.

## Features

- **Concurrent Execution**: Scoped multi-threading (`std::thread::scope`) fetches slow system properties (GPUs, packages, network, displays, audio, Bluetooth, etc.) concurrently to keep execution blazing fast.
- **Cross-Platform**: First-class support for Linux (Fedora, Ubuntu, Arch, etc.), macOS (Darwin), and Windows (Win32).
- **Rich Hardware Detection**:
  - **Multi-GPU, Utilization & VRAM**: Detects multiple graphics cards (AMD, NVIDIA, Intel, Qualcomm/Adreno, Apple Silicon) plus live GPU utilization and VRAM usage (`gpu-usage`: Linux sysfs/NVML with D3cold suspend safety, macOS IOKit, Windows native WDDM `D3DKMT` with optional PCI-matched `nvml.dll` enrichment).
  - **Neural Processing Units (NPUs)**: Detects dedicated NPU accelerators (`npu`: Linux `/sys/class/accel` sysfs/udev/Device Tree, macOS Apple Neural Engine via IOKit, Windows MCDM `D3DKMT` with SetupAPI `ComputeAccelerator` fallback) plus live NPU utilization (`npu-usage`: macOS `IOReport` `RTBuddy(ANE)` residency, Linux `intel_vpu` sysfs / `amdxdna` DRM `fdinfo` / `amdgpu` `gpu_metrics`, Windows MCDM `D3DKMT`; silently omitted when absent or unsupported).
  - **Displays**: Raw EDID parser reads monitor vendor/model names, preferred resolutions, refresh rates (via Detailed Timing Descriptors), and generates unique serial ID suffixes for identical models.
  - **Motherboard & BIOS**: Parses motherboard manufacturer/model and BIOS version/vendor details.
  - **Camera/Webcam**: Queries connected webcam and camera device names.
  - **Gamepad/Controller**: Enumerates wired and wireless game controllers (Xbox, PlayStation, DualShock, DualSense, Nintendo Joy-Con, etc.).
  - **Keyboard & Mouse** (Linux, macOS, Windows): Lists connected keyboards and pointing devices, de-duplicated by name. Linux reads `/proc/bus/input/devices`; macOS enumerates IOKit `IOHIDDevice` interfaces on HID usage page 1; Windows enumerates `Keyboard` and `Mouse` PnP device classes via `SetupAPI` (preferring the USB/HID `DEVPKEY_Device_BusReportedDeviceDesc` product string over generic `HID Keyboard Device` / `HID-compliant mouse` descriptions when available). On Linux, classification is exclusive and conservative: a peripheral paired through a Logitech Unifying/Bolt receiver is presented by the kernel with a *merged* capability set that is identical for a keyboard and a mouse (same handlers, same `rel`/`key` bitmaps, same udev tags, same HID report descriptor), so retch resolves those via the HID++ driver's battery model name and otherwise lists the device in **neither** field rather than asserting the wrong one. macOS and Windows do not present that ambiguity: macOS publishes one HID interface per role and Windows separates `GUID_DEVCLASS_KEYBOARD` and `GUID_DEVCLASS_MOUSE`, so the OS states the class directly.
  - **TPM**: Reports the Trusted Platform Module specification version (`2.0`, `1.2`) from `/sys/class/tpm` (Linux) or `Tbsi_GetDeviceInfo` in `tbs.dll` (Windows), and Secure Enclave presence via `AppleSEPManager` (`Apple Silicon Security` / `Apple T2 Security`) on macOS.
  - **Virtualization**: Detects hypervisors/VMs (`KVM/QEMU`, `VMware`, `VirtualBox`, `Hyper-V`, `Parallels`, `Apple Virtualization`), WSL1/WSL2, containers (`Podman`, `Docker`, `Toolbox`, `Distrobox`, `LXC`, `systemd-nspawn`), and Flatpak sandboxes cleanly without subprocesses.
  - **Security Posture**: Reports UEFI Secure Boot, SELinux/AppArmor mode, and root LUKS/dm-crypt encryption (Linux), SIP (`csrutil`) and FileVault (`fdesetup`) (macOS), and unprivileged Secure Boot / HVCI / BitLocker BootStatus from the registry (Windows).
  - **Audio Devices**: Detects active audio servers (PipeWire, PulseAudio, ALSA on Linux; CoreAudio on macOS; Windows Audio on Windows).
  - **Disks & Temp**: Measures active disk mounts (hiding loopback/temporary volumes) and temperature sensors (Linux `hwmon`, macOS `IOKit`, and unprivileged Windows `PerfLib v2` ACPI thermal zones, `D3DKMT` GPU temps, and NVMe/storage IOCTLs).
  - **Disk & Network Throughput**: `disk-io` and `net-io` rates, measured over the run's own collection window rather than a dedicated sleep (Linux, Windows, macOS).
  - **Graphics APIs & Hardware Codecs**: Vulkan, OpenGL and OpenCL versions from the installed loaders plus hardware video decode/encode codec support (`codec`: VA-API on Linux, VideoToolbox on macOS, Media Foundation on Windows; full mode). Each is simply absent when unavailable.
  - **Physical Memory (`phys-mem`)**: Per-DIMM type, capacity, and speed unprivileged via `/run/udev/data/+dmi:id` with `dmidecode` as root fallback on Linux, the IOKit device tree on Apple Silicon (`system_profiler` on Intel Macs), or the SMBIOS table read natively (Windows, no PowerShell and no admin). On Linux, shows the module's actual running speed alongside its rated speed when they differ (e.g. `4800 MT/s (rated 6000 MT/s)`, as when XMP/EXPO isn't enabled).
- **Advanced Networking & Wireless**:
  - **Network Interfaces**: Outputs IPv4 & IPv6 addresses for active interfaces.
  - **Wi-Fi**: Details SSID, band frequency, channel, channel width (`160MHz`), link rates (RX/TX on Linux, TX-only on macOS), signal strength (`-48 dBm / 100%`), adapter hardware, and Wi-Fi 7 Multi-Link Operation (MLO) bands via native zero-subprocess probing (`nl80211` on Linux, CoreWLAN on macOS, `wlanapi.dll` on Windows). Default Standard mode (and bare `--watch`) shows the concise `Wi-Fi Link` line; `--long`/`--full` also include the `Wi-Fi` hardware adapter line.
  - **Bluetooth**: Reports adapter controller state, manufacturer/model, and connected device names/counts.
- **Battery Info**: Uses a custom, native implementation (no heavy dependencies) to extract capacity, vendor/model, time remaining, battery health, and live voltage/wattage/cycle counts (`Not charging` supported on Linux, macOS, and Windows).
- **Software & Desktop Environment**:
  - **Shell Version**: Identifies the *running* shell (process tree, not `$SHELL`) and parses versions (`bash`, `zsh`, `fish`, `nu`, `pwsh`, `elvish`, `tcsh`).
  - **Desktop Environment & WM**: Detects GNOME, KDE, macOS Aqua, Windows, etc. WM is shown separately (e.g. Mutter under GNOME) and suppressed when identical to the DE.
  - **DNS**: Reports configured nameservers: from `/etc/resolv.conf` on Linux, from the default route's network service on macOS (so a split-tunnel VPN's resolver is not reported in its place), and from the network adapters on Windows.
  - **Terminal**: Identifies the terminal emulator from its own environment variables, then the process tree. Windows Terminal is also recognised through `WT_SESSION` (including inside WSL) and reported with its Store package version, e.g. `Windows Terminal 1.24.11911.0`.
  - **Terminal Size**: Reports terminal dimensions (columns × rows).
  - **DateTime & Top Processes** (`--long`): Local timestamp with UTC offset (`datetime`) and top processes by CPU/memory (`top`, sampled concurrently across the run window with zero extra wait in `--long`/`--full`).
  - **UI Themes & Styling**: Concurrently resolves GTK2/3/4 or Qt global settings, icon packs, cursors, and system fonts (macOS/Windows/Linux-compatible).
  - **Package Counts**: Counts packages across many managers (`dpkg`, `rpm`/`rpm-ostree`, `pacman`/MSYS2, `flatpak`, `snap`, `apk`, `nix`, `homebrew`/Linuxbrew, `macports`, `scoop`, `chocolatey`, `winget`, `cargo`).
  - **Media & Player**: The active media player, its playback state and the current track, through native APIs (WinRT on Windows, a direct D-Bus connection on Linux, the Objective-C runtime on macOS) rather than `playerctl` or `osascript`.
- **Logo Rendering Modes**:
  - **ASCII art**: High-quality color ASCII art matching your distro (adapted from Fastfetch).
  - **Graphical images**: Inline image rendering support via Kitty protocol, iTerm2, and Sixel.
  - **Unicode symbols fallback**: Graphical rendering using Chafa when full image protocols are unavailable.
  - **Auto-suppressed when piped**: Logo is never printed when stdout is not a terminal (e.g. `retch | bat` or `retch > file`), unless an ASCII logo is requested via `--ascii-logo` or an ASCII `--logo-path` (`.txt`/`.asc`/`.ansi`).
  - **Custom logos & placement**: Load your own PNG/image or ASCII `.txt` logo with `--logo-path` (`logo_path`), drop per-distro overrides or new distro logos (`<id>.png`/`.txt`) in `$XDG_DATA_HOME/retch/logos/` (or system XDG / platform data dirs) for automatic detection and `--logo <NAME>`, and place it `right` (default), `left`, or `top` with `--logo-position` (`logo_position`).
  - **Interactive CLI tools**: Command flags like `--ascii-logo`, `--chafa-logo`, `--no-logo`, `--logo <NAME>` (28 built-in logos, including `retch`), `--logo-path <PATH>`, `--logo-position <POSITION>`, `--bars`, `--print-logos`, and `--list-distros`.
- **Flexible Theming**:
  - 16 built-in themes (`neutral`, `dark`, `light`, Catppuccin Latte/Frappé/Macchiato/Mocha, Solarized Light/Dark, Nord, Dracula, Gruvbox Dark/Light, Tokyo Night, Rosé Pine, Everforest) plus automatic dark/light preference detection (`--theme auto`).
  - Full hex code (`#RRGGBB`) color support for custom theme creation.
  - **Alternate output & streaming**: `--json` (pretty JSON), `--format jsonl` (compact single-line JSON / NDJSON), `--markdown` / `--format markdown` (sanitized GFM bug-report tables), `--raw` / `--format raw` (bare unstyled values for scripts and status bars), and `--sections` (group fields under themed section headers). Unknown CLI field flags and `config.toml` keys emit non-fatal stderr *"did you mean …?"* suggestions instead of failing silently.
  - **Synchronized, scrollable `--watch` updates**: Defaults bare `--watch` to a live-focused 24-field `telemetry` preset (`host`, `os`, `cpu`, `gpu`, `npu` factual context cached after tick 1 plus live-updating telemetry including `wifi`), cycles live-only presets (`telemetry` → `detailed` → `compact`) via `m`, clips frames to the terminal viewport with interactive scrolling (`↑`/`↓`, `j`/`k`, `PgUp`/`PgDn`, `Space`/`b`/`u`/`d`, `Home`/`End`, `g`/`G`) and `SIGWINCH` reflow, caches static fields while carrying CPU, `top`, `disk-io`, `net-io`, and `npu-usage` counter baselines across ticks, wraps frames in DEC Mode 2026 synchronized updates (flicker-free in text, Markdown, and Kitty/iTerm2/Sixel terminals), supports `p` (pause/resume), `r` (full refresh), and `q`/`Q`/`Ctrl+C` (quit) alongside inline progress bars and rolling 8-sample sparklines enabled by default (disable with `--no-bars`), and streams compact NDJSON lines with `--json` or `--format jsonl`.
- **Configuration Engine**: Merge logic integrates CLI parameters and nested TOML `include` / `include_optional` files, with `--print-config` and `--check-config` diagnostics for inspecting effective settings, include chains, logo resolution, and validation warnings.

## Installation

### Prebuilt `.rpm` and `.deb` packages (GitHub Releases)

Prebuilt `.rpm` packages (built on AlmaLinux 9, glibc 2.34+, `x86_64` and `aarch64`) and `.deb` packages (built on Ubuntu 22.04, glibc 2.35+, `amd64` and `arm64`) are attached to [GitHub Releases](https://github.com/l1a/retch/releases), accompanied by `SHA256SUMS`:

```sh
# Fedora, RHEL 9+, AlmaLinux, Rocky Linux
sudo dnf install ./retch-<version>-1.<arch>.rpm

# Debian 12+, Ubuntu 22.04+
sudo apt install ./retch_<version>-1_<arch>.deb
```

Both packages install `/usr/bin/retch`, the manual page (`retch.1`), shell completions (bash, zsh, fish, nushell), hicolor icons, README, and licence metadata (`LICENSE` + `NOTICE` for RPM; DEP-5 `copyright` for DEB).

### On Arch Linux (AUR)

You can install `retch` from the AUR using an AUR helper (e.g., `yay` or `paru`):

```sh
yay -S retch
```

Or build and install the same AUR package locally from a clone:

```sh
just aur-local            # needs just, python3 and makepkg
```

This renders the PKGBUILD for the last released tag and runs `makepkg -si` on it, building the same tarball as the AUR package. *(The AUR PKGBUILD lives in [packaging/aur](packaging/aur/PKGBUILD) as a **template**: its `pkgver` and `sha256sums` are filled in from the tag at publish time, so it cannot be run directly — hence the recipe above. See `scripts/render_packaging.py`.)*

### On macOS (Homebrew)

`retch` is available from a Homebrew tap:

```sh
brew trust l1a/retch    # Homebrew 6.0+ only; see the note below
brew tap l1a/retch
brew install retch
```

> [!IMPORTANT]
> **Homebrew 6.0 and later require third-party taps to be trusted before their formulae
> will load**, so `brew trust l1a/retch` must come first. Without it `brew tap` fails with
> a misleading message:
>
> ```
> Refusing to load formula l1a/retch/retch from untrusted tap l1a/retch.
> Error: Cannot tap l1a/retch: invalid syntax in tap!
> ```
>
> The syntax is not the problem — that is just how the refusal surfaces. On Homebrew 5.x
> and earlier there is no `brew trust` command; skip that line and tap directly.

> [!NOTE]
> The formula builds from source, so the first install compiles `retch` and needs Rust —
> Homebrew installs it as a build-time dependency automatically. There is deliberately no
> prebuilt bottle: a bottle has to be built, signed and uploaded per macOS version and
> architecture, which is a meaningful amount of release machinery for a small tool. It also
> installs the man page and shell completions for bash, zsh and fish.

*(The formula is maintained in [packaging/homebrew](packaging/homebrew/retch.rb) and pushed
to the tap by `just brew-publish` — the tap is never hand-edited.)*

### On Fedora (COPR)

`retch` is built for Fedora in a [COPR](https://copr.fedorainfracloud.org/coprs/kentobias/retch/)
repository:

```sh
sudo dnf copr enable kentobias/retch
sudo dnf install retch
```

> [!NOTE]
> COPR is Fedora's community build service, not an official Fedora repository — packages
> there are not reviewed by Fedora. Builds are provided for Fedora 44 and 45 on `x86_64`
> and `aarch64`.

*(The RPM spec file is available in [packaging/copr](packaging/copr/retch.spec)).*

### On Windows (Scoop)

`retch` is available for Windows (`x86_64` and `arm64`) from a [Scoop](https://scoop.sh) bucket:

```powershell
scoop bucket add l1a https://github.com/l1a/scoop-retch
scoop install retch
```

*(The Scoop manifest is maintained in [packaging/scoop](packaging/scoop/retch.json) as a template and pushed to the bucket by `just scoop-publish` — the bucket is never hand-edited. WinGet multi-file templates for `l1a.retch` also live under [packaging/winget](packaging/winget/l1a.retch.yaml) with upstream `winget-pkgs` submission staged/pending.)*

### From crates.io

```sh
cargo install retch-cli
```

Or install prebuilt release binaries directly on supported targets via [`cargo-binstall`](https://github.com/cargo-bins/cargo-binstall):

```sh
cargo binstall retch-cli
```

These install the **binary only** — no man page and no shell completions. Generate
completions from the installed binary with `retch --completions <shell>` (see
[From source](#from-source) for where each shell looks), or use one of the `just` recipes
below, which install all three.

### From source

Prefer the [`just`](https://github.com/casey/just) recipes: they install the **man page and
shell completions** as well as the binary, and keep all three at the same version. Besides
Rust they need `just` and Python 3.

```sh
git clone https://github.com/l1a/retch.git
cd retch
just install-tag "$(git describe --tags --abbrev=0)"   # the newest release
```

`just install-tag <version>` builds that release (`cargo install --git --tag`), then installs
completions generated by the binary it just installed and the man page read from the same
tag, so the three cannot disagree. It is a bash recipe, so on Windows run it from Git Bash.

To install **the current checkout** instead — unreleased changes included:

```sh
just install
```

Either recipe puts the binary in `~/.cargo/bin`, the man page in
`~/.local/share/man/man1`, and completions for bash, zsh, fish, elvish, nushell and
PowerShell in their per-user locations (honouring `XDG_DATA_HOME` / `XDG_CONFIG_HOME`).
zsh only reads completions from directories on its `fpath`; if
`~/.local/share/zsh/site-functions` is not on it, the recipe says so and prints the line to
add.

Without `just`, `cargo install --path .` works too, but installs the binary only — use
`retch --completions <shell>` for completions, and `docs/retch.1` is the man page.

## Usage

Basic usage:

```sh
retch
```

Output modes:

```sh
retch --short   # hardware snapshot: host, OS, kernel, CPU, GPU, memory, disk, network
retch           # standard: daily-use system overview (or use --mode short|standard|long|full)
retch --long    # diagnostics: CPU usage, firmware, thermals, shell, network, battery, …
retch --full    # everything: theme, gamepad, weather, FUSE mounts, all sensors
retch --short --json      # structured JSON output for the active fields
retch --format jsonl      # compact single-line JSON / NDJSON output
retch --markdown          # sanitized GitHub-Flavored Markdown table (bug reports & notes)
retch --raw --fields os   # bare unstyled values for scripts and status bars
retch --print-config      # inspect resolved settings, include chain, and logo lookup
retch --check-config      # validate config/includes/themes (non-zero exit on warnings)
retch --sections          # group fields under themed section headings
retch --long --offline    # skip network probes (public-ip, weather)
retch --long --private    # redact/omit host, user, IPs, SSID, domains, and weather location
retch --watch             # live telemetry view every 2s (min 0.5s; scroll/p/r/m/q keys)
retch --watch 2 --short   # live refresh with explicit --short fields (scroll/p/r/m/q keys)
```

Combine any mode or `--sections` with `--fields` (displaying only those fields, in that order) or `--exclude-fields` while keeping that mode's detail level (for example `retch --long --fields temp,disk,net` or `retch --long --exclude-fields public-ip,dns`), pass `--markdown --private --sections` when pasting redacted system diagnostics into issue trackers, pass `--bars` for percentage progress bars on `memory`, `swap`, `disk`, `battery`, `cpu-usage`, `gpu-usage`, and `npu-usage` (bars and rolling 8-sample sparklines are enabled by default in `--watch`; pass `--no-bars` or set `show_bars = false` to disable), and pass `--temp-unit fahrenheit` (or `celsius`) for hardware sensor readings. Typos in `--fields`, `--exclude-fields`, or `config.toml` keys emit helpful *"did you mean …?"* suggestions on stderr without aborting. Run `retch --list-fields` to list all supported field keys and their default modes.

Force the ASCII logo (even where graphical logos are supported):

```sh
retch --ascii-logo
```

Colour is used only when stdout is a terminal, `NO_COLOR` is unset or empty, and `TERM` is not `dumb` (unless overridden in `config.toml` via `color = "always"` / `"never"`), so piped or dumb-terminal output is plain.
Force it on the command line either way:

```sh
retch --color always | less -R
retch --color never
```

Override distribution logo, custom logo path, or logo placement:

```sh
retch --logo pop
retch --logo-path ~/Pictures/logo.png --logo-position left
```

List available logos:

```sh
retch --print-logos
```

List known distros:

```sh
retch --list-distros
```

Show help:

```sh
retch --help
```

See where a slow run spends its time (one line per probe on stderr: start offset and duration):

```sh
retch --timing --long >/dev/null        # or RETCH_TIMING=1 retch --long >/dev/null
```

### Running under `sudo`

`sudo retch` is not simply "retch with more fields" — it trades one set for another, because
`sudo`'s default `env_reset` clears most of the environment:

| | Field |
|---|---|
| **Root (or udev)** | `phys-mem` reads `/run/udev/data/+dmi:id` unprivileged on systemd/udev Linux, falling back to `dmidecode` (`/sys/firmware/dmi/tables/DMI`, mode `0400 root`) as root; the snapshot count in `btrfs` (`btrfs subvolume list -s`) needs root |
| **User only** | `editor` (`$VISUAL`/`$EDITOR`), `desktop` and `wm` (`XDG_CURRENT_DESKTOP` and friends) |

Everything else is identical either way, so run retch normally unless you specifically need
the `dmidecode` fallback or btrfs snapshot counts.

## Shell Completions

Generate completion scripts for your shell:

```sh
# Bash
retch --completions bash > ~/.local/share/bash-completion/completions/retch

# Zsh
retch --completions zsh > ~/.local/share/zsh/site-functions/_retch

# Fish
retch --completions fish > ~/.config/fish/completions/retch.fish
```

Supported shells: `bash`, `elvish`, `fish`, `powershell` (alias `power-shell`), `zsh`, `nushell`.

## Documentation

Retch provides standard documentation and quick-reference guides:
- **Man Page**: Display the full user manual:
  ```sh
  man retch
  ```
- **TL;DR Page**: [`docs/retch.md`](docs/retch.md) holds a page in tldr-pages format. It is not yet in the upstream tldr-pages collection, so `tldr retch` will not find it until it is.
- **JSON Schema**: [`docs/json-schema.json`](docs/json-schema.json) defines the Draft 2020-12 output schema for `--json` and `--format jsonl`.

## Configuration

retch reads `config.toml` from a `retch` folder in your platform's config directory:

| Platform | Path |
|---|---|
| Linux | `$XDG_CONFIG_HOME/retch/config.toml`, or `~/.config/retch/config.toml` when `XDG_CONFIG_HOME` is unset (the XDG Base Directory spec) |
| macOS | `~/Library/Application Support/retch/config.toml` |
| Windows | `%APPDATA%\retch\config.toml` |

No file is created on its own: `retch --write-config` writes one with every option, and
`--config <path>` reads a different file.

### Setup Commands

- **Generate config template** (prints to stdout):
  ```sh
  retch --generate-config
  ```
- **Write config directly** to the default location:
  ```sh
  retch --write-config
  ```
- **Merge defaults** into an existing configuration file (adds comments for new keys):
  ```sh
  retch --merge-config
  ```

### Configuration Structure

Here is an example of the settings you can configure in `config.toml`:

```toml
# Theme to use. Defaults to "auto" (follows system dark/light preference).
# Other options: "neutral", "dark", "light", "custom", or community schemes:
# "catppuccin-latte", "catppuccin-frappe", "catppuccin-macchiato", "catppuccin-mocha",
# "solarized-dark", "solarized-light", "nord", "dracula", "gruvbox-dark", "gruvbox-light",
# "tokyo-night", "rose-pine", "everforest".
theme = "auto"

# Merge another TOML file (string or array). Relative paths are from this file's
# directory; included tables merge first, then this file overlays them. Missing
# files fail loudly.
# include = "base.toml"

# Like include, but skips missing files silently. Useful for a theme fragment
# rewritten by an external tool (e.g. Noctalia) before its first render.
# include_optional = "themes/noctalia.toml"

# When to use colour: "auto" (default), "always", or "never".
# Overrides NO_COLOR and TERM=dumb; overridden by --color.
# color = "auto"

# Whether to show the distribution ASCII/graphical logo (CLI: --show-logo / --no-logo)
show_logo = true

# Force ASCII-only logo output (even if graphical protocols are supported) (CLI: --ascii-logo / --no-ascii-logo)
ascii_only = false

# Force Chafa (Unicode block art) logo output, like --chafa-logo (CLI: --chafa-logo / --no-chafa-logo)
chafa = false

# Override the detected distribution logo (built-in IDs, or any custom <id>.png/.txt in your
# XDG/platform retch/logos data directory). To use a single custom picture instead, set
# logo_path below or put a logo.png in the same folder as this file.
logo = "pop"

# Path to a custom logo file (PNG/image or ASCII .txt/.asc/.ansi). Overrides detected distro and --logo
# logo_path = ""

# Logo placement relative to system information: "right" (default), "left", or "top" (CLI: --logo-position)
# logo_position = "right"

# Show inline percentage progress bars on memory, swap, disk, battery, cpu-usage, gpu-usage, and npu-usage, plus rolling sparklines in --watch (defaults to on in --watch, off otherwise; CLI: --bars / --no-bars)
# show_bars = false

# Default output mode ("short", "standard"/"default", "long", or "full")
# Overridden by --mode, --short, --long, or --full on the CLI.
# mode = "standard"

# Default output format: "text" (default), "json", "jsonl", "markdown", or "raw"
# Overridden by --format, --json, --markdown, or --raw on the CLI.
# format = "text"

# Group output fields under themed section headers (CLI: --sections / --no-sections)
# sections = false

# Custom theme colors (applied if theme = "custom" or as partial overrides)
# Colors can be specified using terminal names or standard hex values (#RRGGBB)
[custom_theme]
label_color = "bright_cyan"
value_color = "#cdd6f4"
accent_color = "bright_green"
title_color = "bright_yellow"
separator_color = "bright_black"

# Location for weather lookup (city name, ZIP code, airport code, or lat/lon coordinates).
# If unset, your location is auto-detected from your IP address.
# weather_location = "London"

# Temperature unit for weather: "fahrenheit" (default) or "celsius" (aliases "f", "c") (CLI: --weather-unit)
# weather_unit = "fahrenheit"

# Which system information fields to display (explicit lists also control display order; omit or leave empty for the active mode's default set)
# Note: "phys-mem" on Linux reads /run/udev/data/+dmi:id unprivileged (falls back to dmidecode as root). On Windows, reads the SMBIOS table natively (no PowerShell).
# Note: "btrfs" snapshot counts require root on Linux; the count is omitted (not shown as 0) when it can't be read.
# Note: "editor", "desktop" and "wm" read environment variables, so they are absent under `sudo` (env_reset).
# Note: "phys-disk" on Windows uses native storage IOCTLs (no PowerShell, no admin).
# Note: "gamepad" on Windows enumerates PnP devices natively via SetupAPI (no PowerShell).
# Note: "weather" requires network access; shown in full mode only by default.
# Note: "domain-search" queries resolvectl; shown in full mode only by default.
# Note: "disk-io" and "net-io" are rates averaged over the run's own collection window
#       (Linux, Windows and macOS). They add no wall-clock in --long/--full; requesting one on its
#       own tops the window up to ~100 ms so the reading is a measurement, not sampling
#       noise. On Windows both read native counters - no PowerShell, no admin.
# Note: "vulkan", "opengl" and "opencl" work on Linux, Windows and macOS. All three are
#       full mode only, and each is simply absent when its loader is not installed - which
#       on macOS is the normal state for Vulkan, since it exists there only via MoltenVK.
#       OpenGL needs a context: Linux uses headless EGL, Windows uses WGL on a window
#       created hidden and never shown, macOS uses CGL and needs no window at all.
fields = [
    "os", "kernel", "host", "domain", "domain-search", "chassis", "virtualization", "init", "locale",
    "arch", "cpu", "cpu-freq", "cpu-cache", "cpu-usage", "gpu", "gpu-usage", "npu", "npu-usage",
    "motherboard", "bios", "bootmgr", "tpm", "security", "display", "brightness", "audio", "camera", "gamepad",
    "keyboard", "mouse",
    "memory", "phys-mem", "swap", "uptime", "datetime", "procs", "load", "top",
    "disk", "phys-disk", "disk-io", "btrfs", "zpool", "temp",
    "net", "net-io", "public-ip", "wifi", "dns", "bluetooth", "battery", "power-adapter", "power-profile",
    "shell", "editor", "terminal", "terminal-font", "terminal-size", "desktop", "wm", "login-manager",
    "player", "media",
    "vulkan", "opengl", "opencl", "codec",
    "wm-theme", "wallpaper", "terminal-theme", "theme", "icons", "cursor", "font", "users", "user", "packages", "weather", "colors"
]

# Fields to exclude from the active mode or fields list (CLI: --exclude-fields)
# exclude_fields = ["public-ip", "dns"]

# Skip network probes (public-ip, weather) by default (CLI: --offline / --online)
# offline = false

# Redact or omit identifying details (host, user, IPs, SSID, domains, weather location) (CLI: --private / --redact / --no-private)
# private = false

# Unit for hardware sensor temperatures: "celsius" (default) or "fahrenheit" (CLI: --temp-unit)
# temp_unit = "celsius"
```

## Logos

### ASCII Logos

Some ASCII logos are adapted from [Fastfetch](https://github.com/fastfetch-cli/fastfetch) (MIT licensed).

### Graphic Logos

Graphic logos are converted from official or community SVG logos. These are **not** covered by the project's GPLv3 license and remain subject to the original trademarks and licenses of their respective projects (except the `retch` project emblem and banner under `assets/brand/` and `assets/logos/retch.*`, which are part of this project under `GPL-3.0-or-later`).

See the full list of supported distros with:

```sh
retch --print-logos
```

## Architecture

`retch` (`retch-cli`) is the CLI binary handling display layout, configuration, theming, and logo rendering. All cross-platform hardware detection, system probing, and live telemetry logic lives in the standalone [`retch-sysinfo`](https://github.com/l1a/retch-sysinfo) library crate, consumed from crates.io without any dependency on `clap` or the CLI.

## License

Copyright (C) 2025 Ken Tobias. Licensed under the GNU General Public License,
version 3 or later (`GPL-3.0-or-later`). The full text is in [LICENSE](LICENSE).

[NOTICE](NOTICE) carries the licence grant for this project together with the MIT
attribution for the ASCII logos adapted from Fastfetch.

## Contributing

Contributions are welcome! Feel free to open issues or pull requests.

If you are the copyright holder of any logo and would like different attribution or removal, please open an issue.
