// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

#![doc(
    html_logo_url = "https://raw.githubusercontent.com/l1a/retch/main/assets/logos/retch.svg",
    html_favicon_url = "https://raw.githubusercontent.com/l1a/retch/main/assets/logos/retch.png"
)]
#![warn(missing_docs)]

//! # retch-cli
//!
//! **`retch`** is a fast, concurrent, cross-platform system information fetcher written in
//! Rust, in the spirit of `fastfetch` and `neofetch`.
//!
//! This crate primarily ships the `retch` command-line executable. Install it via Cargo or
//! `cargo-binstall`:
//!
//! ```sh
//! cargo install retch-cli
//! # or download a prebuilt release binary:
//! cargo binstall retch-cli
//! ```
//!
//! ## Quick CLI Usage
//!
//! ```sh
//! retch             # daily overview (standard mode)
//! retch --short     # fast hardware snapshot (no network or sensors)
//! retch --long      # diagnostics (firmware, thermals, network details)
//! retch --full      # everything, including slow/cosmetic probes
//! retch --json      # machine-readable JSON output
//! ```
//!
//! See the [repository](https://github.com/l1a/retch) and
//! [Documentation Wiki](https://github.com/l1a/retch/wiki) for configuration, theming,
//! logo protocols (Kitty, iTerm2, Sixel, `chafa`, ASCII), and distribution packages.
//!
//! ## Using as a Rust Library
//!
//! For embedding hardware and OS detection in your own Rust project without `clap` or
//! terminal-formatting dependencies, depend directly on
//! [`retch-sysinfo`](https://docs.rs/retch-sysinfo):
//!
//! ```toml
//! [dependencies]
//! retch-sysinfo = "0.1"
//! ```
//!
//! The [`fetch`], [`gpu`], and [`weather`] modules below re-export core types from
//! `retch-sysinfo`. Internal CLI modules (`cli`, `config`, `display`, `fields`, `introspect`,
//! `json`, `logo`, `markdown`, `raw`, `redact`, `theme`, `watch`) are hidden from documentation
//! and carry no semver stability guarantees.

pub mod fetch {
    //! System information gathering.
    //!
    //! This module re-exports the system information types and collection logic
    //! from the `retch-sysinfo` crate.

    pub use retch_sysinfo::fetch::{CollectOptions, CollectState, SystemInfo, TempUnit};
}

pub mod gpu {
    //! GPU detection and identification.
    //!
    //! This module re-exports the GPU detection logic from the `retch-sysinfo` crate.

    pub use retch_sysinfo::gpu::*;
}

pub mod weather {
    //! Weather formatting units re-exported from `retch-sysinfo`.

    pub use retch_sysinfo::weather::WeatherUnit;
}

#[doc(hidden)]
pub mod cli;
#[doc(hidden)]
pub mod config;
#[doc(hidden)]
pub mod display;
#[doc(hidden)]
pub mod fields;
#[doc(hidden)]
pub mod introspect;
#[doc(hidden)]
pub mod json;
#[doc(hidden)]
pub mod logo;
#[doc(hidden)]
pub mod markdown;
#[doc(hidden)]
pub mod raw;
#[doc(hidden)]
pub mod redact;
#[doc(hidden)]
pub mod theme;
#[doc(hidden)]
pub mod watch;
