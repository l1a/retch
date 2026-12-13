// SPDX-FileCopyrightText: 2026 Ken Tobias
// SPDX-License-Identifier: GPL-3.0-or-later

//! Image sizing, Kitty/iTerm2/Sixel encoders, and Chafa fallback rendering.

/// Maximum width, in terminal columns, that a rendered logo may occupy.
///
/// Widened from 28 so that wide-aspect assets (the horizontal lockups — `fedora.png` is
/// 384×108, i.e. 3.56:1 — plus arch/nixos/ubuntu/tux) get enough rows to stay legible: a
/// logo is fitted *inside* this box preserving aspect, so a narrow box caps a wide image's
/// height long before [`LOGO_MAX_ROWS`] does. At 28 columns the Fedora logo collapsed to 4
/// rows of Chafa symbols and was unreadable.
pub const LOGO_MAX_COLS: usize = 45;

/// Maximum height, in terminal rows, that a rendered logo may occupy.
pub const LOGO_MAX_ROWS: usize = 10;

/// Fits an image into a cell box **preserving its aspect ratio**, returning a [`LogoFit`].
///
/// Both the image and the box are converted to pixels (via the terminal's cell dimensions)
/// so the terminal's non-square cells are accounted for — a 2:1 image in 1:2 cells is 4
/// columns per row, not 2. The result is the smallest cell rectangle that contains the
/// scaled image, clamped to `1..=max`.
///
/// This is the single source of truth for a graphical logo's footprint: the same values feed
/// the protocol escape (so the terminal does not stretch the image) and `plan_layout` (so the
/// text column is placed against the logo's real width). Previously the Kitty path hardcoded
/// `c=26,r=10` — which *forces* the image into that rectangle, ignoring aspect entirely, so
/// the 3.56:1 Fedora logo was squashed into a roughly 1:1 box and rendered ~3× too tall —
/// while the layout separately assumed a fixed 40-column width.
pub fn fit_logo_cells(
    img_w: u32,
    img_h: u32,
    cell_w: usize,
    cell_h: usize,
    max_cols: usize,
    max_rows: usize,
) -> LogoFit {
    let (max_cols, max_rows) = (max_cols.max(1), max_rows.max(1));

    // Degenerate inputs: fall back to the full box rather than dividing by zero.
    if img_w == 0 || img_h == 0 || cell_w == 0 || cell_h == 0 {
        return LogoFit {
            cols: max_cols,
            rows: max_rows,
            width_limited: true,
        };
    }

    let (img_w, img_h) = (u64::from(img_w), u64::from(img_h));
    let box_w = (max_cols * cell_w) as u64;
    let box_h = (max_rows * cell_h) as u64;

    // Compare box_w/img_w against box_h/img_h without floating point: whichever ratio is
    // smaller is the limiting dimension.
    let width_limited = box_w * img_h <= box_h * img_w;
    // `div_ceil` on the *pixel* division too, not just the cell division below. Truncating
    // here first could leave the reservation up to one pixel short of what the terminal
    // actually draws, because the truncated value can fall exactly on a cell boundary that
    // the true value sits just above: `mx.png` (256x232) scales to 220.69 px, truncated to
    // 220, which `div_ceil`s to 22 cells = 220 px — 0.69 px less than the image. Invisible
    // while the logo sat mid-screen with columns to spare; against the right margin it is
    // the difference between honouring the invariant below and merely nearly honouring it.
    let (disp_w, disp_h) = if width_limited {
        (box_w, (box_w * img_h).div_ceil(img_w)) // wide image: touches the sides first
    } else {
        ((box_h * img_w).div_ceil(img_h), box_h) // tall image: touches top and bottom first
    };

    LogoFit {
        // `div_ceil` so the reservation is never *smaller* than what gets drawn: an extra
        // blank row or column is harmless, an overlapping one corrupts the layout.
        cols: (disp_w as usize).div_ceil(cell_w).clamp(1, max_cols),
        rows: (disp_h as usize).div_ceil(cell_h).clamp(1, max_rows),
        width_limited,
    }
}

/// The cell footprint of a logo, plus which dimension of the box it touches first.
///
/// `width_limited` matters only to the Kitty emitter — see [`kitty_placement_spec`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogoFit {
    /// Width in terminal columns.
    pub cols: usize,
    /// Height in terminal rows.
    pub rows: usize,
    /// True when the image reaches the box's width before its height (a wide image).
    pub width_limited: bool,
}

/// Builds the Kitty graphics-protocol placement keys (`c=` / `r=`) for a fitted logo.
///
/// Deliberately emits **only the limiting dimension**. Kitty derives the other from the
/// image's real aspect ratio, whereas specifying both makes it scale each axis independently
/// to fill the rectangle exactly — and because cells are indivisible, the rounded rectangle is
/// never quite the image's aspect, so passing both leaves a residual stretch even when the
/// numbers are computed correctly (measured at 9% for the Fedora logo). Passing one leaves
/// none.
///
/// The reservation [`plan_layout`](crate::display) makes is `div_ceil`-rounded and therefore
/// always covers what Kitty then draws.
pub fn kitty_placement_spec(fit: LogoFit) -> String {
    if fit.width_limited {
        format!("c={}", fit.cols)
    } else {
        format!("r={}", fit.rows)
    }
}

/// Returns the terminal cell size in pixels as `(width, height)` via `TIOCGWINSZ`.
///
/// Falls back to a 10×20 cell — the conventional default — when the terminal does not report
/// pixel dimensions (tmux, many terminals, and any non-TTY stdout).
pub fn terminal_cell_size_px() -> (usize, usize) {
    #[cfg(unix)]
    {
        use std::mem::MaybeUninit;
        let mut ws: libc::winsize = unsafe { MaybeUninit::zeroed().assume_init() };
        // SAFETY: `ws` is a live, zeroed `winsize` and TIOCGWINSZ writes exactly that type.
        let ret = unsafe { libc::ioctl(libc::STDOUT_FILENO, libc::TIOCGWINSZ, &mut ws) };
        if ret == 0 && ws.ws_row > 0 && ws.ws_col > 0 && ws.ws_xpixel > 0 && ws.ws_ypixel > 0 {
            return (
                ws.ws_xpixel as usize / ws.ws_col as usize,
                ws.ws_ypixel as usize / ws.ws_row as usize,
            );
        }
    }
    (10, 20)
}

/// Returns the cell footprint an image will occupy on the current terminal.
///
/// Thin wrapper pairing [`terminal_cell_size_px`] with the pure [`fit_logo_cells`].
pub fn logo_cells_for(img_w: u32, img_h: u32) -> LogoFit {
    let (cell_w, cell_h) = terminal_cell_size_px();
    fit_logo_cells(img_w, img_h, cell_w, cell_h, LOGO_MAX_COLS, LOGO_MAX_ROWS)
}

/// The `--size WxH` argument passed to `chafa`, derived from the shared logo cell box.
///
/// Chafa fits the image *inside* this box preserving aspect ratio, so this is a maximum in
/// both dimensions rather than a target — a wide logo comes back short, a tall one narrow.
pub fn chafa_size_arg() -> String {
    format!("{LOGO_MAX_COLS}x{LOGO_MAX_ROWS}")
}

pub(super) static CHAFA_SUPPORTS_PROBE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// Checks if the `chafa` command-line tool supports the `--probe` option.
pub fn chafa_supports_probe() -> bool {
    *CHAFA_SUPPORTS_PROBE.get_or_init(|| {
        std::process::Command::new("chafa")
            .args(["--probe", "off", "--version"])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    })
}

/// Checks if the `chafa` command-line tool is available in the system path.
pub fn chafa_available() -> bool {
    std::process::Command::new("chafa")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// Helper to build a `chafa` command with standard arguments.
pub(super) fn build_chafa_command() -> std::process::Command {
    let mut cmd = std::process::Command::new("chafa");
    cmd.arg("--format")
        .arg("symbols")
        .arg("--size")
        .arg(chafa_size_arg());

    if chafa_supports_probe() {
        cmd.arg("--probe").arg("off");
    }
    cmd
}

/// Pipe raw image bytes to `chafa` over stdin and return its stdout if successful.
///
/// Piping bytes directly via stdin avoids creating predictable `/tmp/retch_logo_<pid>.png`
/// files in world-writable temporary directories (eliminating symlink/FIFO race conditions).
pub(super) fn run_chafa_with_bytes(bytes: &[u8]) -> std::io::Result<std::process::Output> {
    use std::io::Write;
    use std::process::Stdio;

    let mut child = build_chafa_command()
        .arg("-")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;

    if let Some(mut stdin) = child.stdin.take() {
        // Ignore broken pipe errors here; wait_with_output() will report the exit status.
        let _ = stdin.write_all(bytes);
    }

    child.wait_with_output()
}

/// Attempts to render an image file using the `chafa` utility.
///
/// Chafa renders images using high-quality Unicode symbols, providing a
/// good graphical fallback for many terminal emulators.
pub fn print_with_chafa(path: &std::path::Path) -> bool {
    let output = build_chafa_command().arg(path).output();

    match output {
        Ok(out) if out.status.success() => {
            print!("{}", String::from_utf8_lossy(&out.stdout));
            true
        }
        Ok(out) => {
            eprintln!("warning: chafa failed with status: {}", out.status);
            false
        }
        Err(e) => {
            eprintln!("warning: failed to execute chafa: {}", e);
            false
        }
    }
}

/// Attempts to render in-memory image bytes using the `chafa` utility via stdin.
pub fn print_with_chafa_bytes(bytes: &[u8]) -> bool {
    match run_chafa_with_bytes(bytes) {
        Ok(out) if out.status.success() => {
            print!("{}", String::from_utf8_lossy(&out.stdout));
            true
        }
        Ok(out) => {
            eprintln!("warning: chafa failed with status: {}", out.status);
            false
        }
        Err(e) => {
            eprintln!("warning: failed to execute chafa: {}", e);
            false
        }
    }
}

/// Attempts to get Chafa output for an image file as a list of lines.
pub fn get_chafa_logo_lines(path: &std::path::Path) -> Option<Vec<String>> {
    let output = build_chafa_command().arg(path).output().ok()?;
    if output.status.success() {
        let content = String::from_utf8_lossy(&output.stdout);
        Some(content.lines().map(|s| s.to_string()).collect())
    } else {
        None
    }
}

/// Attempts to get Chafa output for in-memory image bytes as a list of lines via stdin.
pub fn get_chafa_logo_lines_from_bytes(bytes: &[u8]) -> Option<Vec<String>> {
    let output = run_chafa_with_bytes(bytes).ok()?;
    if output.status.success() {
        let content = String::from_utf8_lossy(&output.stdout);
        Some(content.lines().map(|s| s.to_string()).collect())
    } else {
        None
    }
}

/// Renders a raw image buffer into `out` using the iTerm2 inline image protocol.
#[cfg(feature = "graphics")]
pub fn write_iterm2_logo(out: &mut impl std::io::Write, image_data: &[u8]) {
    use base64::Engine;

    let (width, height) = image::load_from_memory(image_data)
        .map(|img| (img.width(), img.height()))
        .unwrap_or((0, 0));

    let encoded = base64::engine::general_purpose::STANDARD.encode(image_data);

    // `width`/`height` are in character cells here; `preserveAspectRatio=1` makes them a
    // bounding box rather than a target, so the image is never distorted. Passing both (not
    // just `height`) keeps the drawn footprint inside the width `plan_layout` reserved.
    if width > 0 && height > 0 {
        let fit = logo_cells_for(width, height);
        let _ = write!(
            out,
            "\x1b]1337;File=inline=1;width={};height={};preserveAspectRatio=1:{}\x07",
            fit.cols, fit.rows, encoded
        );
    } else {
        let _ = write!(
            out,
            "\x1b]1337;File=inline=1;height={};preserveAspectRatio=1:{}\x07",
            LOGO_MAX_ROWS, encoded
        );
    }
    let _ = writeln!(out); // iTerm2 typically needs a newline after the logo
}

/// Renders a raw image buffer using the iTerm2 inline image protocol.
#[cfg(feature = "graphics")]
pub fn print_iterm2_logo(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_iterm2_logo(&mut stdout, image_data);
}

/// Loads an image from a file and prints it using the iTerm2 protocol.
#[cfg(feature = "graphics")]
pub fn print_iterm2_logo_from_path(path: &std::path::Path) {
    if let Ok(bytes) = std::fs::read(path) {
        print_iterm2_logo(&bytes);
    } else {
        println!("[Could not read logo for iTerm2 from {}]", path.display());
    }
}

/// Placeholder for iTerm2 logo rendering into `out` when the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
pub fn write_iterm2_logo(out: &mut impl std::io::Write, _image_data: &[u8]) {
    let _ = writeln!(out, "[iTerm2 logo support requires --features graphics]");
}

/// Placeholder for iTerm2 logo rendering when the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
pub fn print_iterm2_logo(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_iterm2_logo(&mut stdout, image_data);
}

/// Maximum base64 payload bytes per Kitty graphics protocol APC chunk.
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub(super) const KITTY_MAX_CHUNK_BYTES: usize = 4096;

/// Formats a base64-encoded Kitty graphics payload into one or more ST-terminated APC chunks.
///
/// Payloads up to [`KITTY_MAX_CHUNK_BYTES`] are emitted in a single escape sequence; larger
/// payloads use `m=1` continuation chunks terminated by a final `m=0` chunk, matching the Kitty
/// graphics protocol specification and Zellij's `KittyCommandParser`.
#[cfg_attr(not(feature = "graphics"), allow(dead_code))]
pub(super) fn format_kitty_escape_chunks(encoded: &str, params: &str) -> String {
    if encoded.len() <= KITTY_MAX_CHUNK_BYTES {
        return format!("\x1b_G{params};{encoded}\x1b\\");
    }

    let chunks: Vec<&[u8]> = encoded.as_bytes().chunks(KITTY_MAX_CHUNK_BYTES).collect();
    let last_idx = chunks.len() - 1;
    let mut out = String::with_capacity(encoded.len() + params.len() + chunks.len() * 14);

    for (idx, chunk) in chunks.into_iter().enumerate() {
        // Base64 is strictly ASCII, so splitting at any byte offset is a valid UTF-8 boundary.
        let part = std::str::from_utf8(chunk).unwrap_or("");
        if idx == 0 {
            out.push_str("\x1b_G");
            out.push_str(params);
            out.push_str(",m=1;");
        } else if idx == last_idx {
            out.push_str("\x1b_Gm=0;");
        } else {
            out.push_str("\x1b_Gm=1;");
        }
        out.push_str(part);
        out.push_str("\x1b\\");
    }
    out
}

/// Builds the Kitty graphics protocol sequence for `image_data`.
///
/// Always includes `q=2` (`quiet=2`) so terminals and multiplexers such as Zellij suppress
/// `\x1b_Gi=...;OK\x1b\` replies on the PTY. When `suppress_cursor_movement` is true (`C=1`),
/// the terminal leaves the cursor where it started instead of advancing across the placement.
#[cfg(feature = "graphics")]
pub(super) fn encode_kitty_logo(image_data: &[u8], suppress_cursor_movement: bool) -> String {
    use base64::Engine;

    let (width, height) = image::load_from_memory(image_data)
        .map(|img| (img.width(), img.height()))
        .unwrap_or((0, 0));

    let encoded = base64::engine::general_purpose::STANDARD.encode(image_data);
    let cursor_flag = if suppress_cursor_movement { ",C=1" } else { "" };

    let params = if width > 0 && height > 0 {
        // Kitty *forces* the image into whatever placement rectangle it is given, so the
        // spec carries only the limiting dimension and lets Kitty derive the other from the
        // image's aspect ratio. The old hardcoded `c=26,r=10` is what squashed the 3.56:1
        // Fedora logo into a roughly 1:1 box.
        let spec = kitty_placement_spec(logo_cells_for(width, height));
        format!("f=100,q=2{cursor_flag},s={width},v={height},{spec},a=T")
    } else {
        format!("f=100,q=2{cursor_flag},a=T")
    };

    format_kitty_escape_chunks(&encoded, &params)
}

/// Renders a raw image buffer into `out` using the Kitty graphics protocol and advances to the next line.
#[cfg(feature = "graphics")]
pub fn write_graphical_logo(out: &mut impl std::io::Write, image_data: &[u8]) {
    let _ = writeln!(out, "{}", encode_kitty_logo(image_data, false));
}

/// Renders a raw image buffer using the Kitty graphics protocol and advances to the next line.
#[cfg(feature = "graphics")]
pub fn print_graphical_logo(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_graphical_logo(&mut stdout, image_data);
}

/// Renders a raw image buffer into `out` at the current cursor position using the Kitty graphics
/// protocol with cursor movement suppressed (`C=1`) and no trailing newline.
#[cfg(feature = "graphics")]
pub fn write_graphical_logo_at_cursor(out: &mut impl std::io::Write, image_data: &[u8]) {
    let _ = write!(out, "{}", encode_kitty_logo(image_data, true));
}

/// Renders a raw image buffer at the current cursor position using the Kitty graphics protocol
/// with cursor movement suppressed (`C=1`) and no trailing newline.
///
/// Used by side-by-side rendering inside `\x1b7`..`\x1b8` where the logo reaches the terminal's
/// right margin: without `C=1` and without suppressing `println!`, terminals such as Zellij
/// advance `rows + 1` lines and scroll the viewport by a row before `\x1b8` restores the cursor.
#[cfg(feature = "graphics")]
pub fn print_graphical_logo_at_cursor(image_data: &[u8]) {
    use std::io::Write;
    let mut stdout = std::io::stdout().lock();
    write_graphical_logo_at_cursor(&mut stdout, image_data);
    let _ = stdout.flush();
}

/// Renders a raw image buffer (e.g. PNG bytes) into `out` using the Sixel graphics protocol.
#[cfg(feature = "graphics")]
pub fn write_sixel_logo(out: &mut impl std::io::Write, image_data: &[u8]) {
    if let Ok(img) = image::load_from_memory(image_data) {
        // Size the sixel to the same cell box the layout reserved, in pixels. `resize` already
        // preserves aspect ratio (it fits within the box), so this only ever shrinks the image
        // to the footprint `plan_layout` was told about.
        let fit = logo_cells_for(img.width(), img.height());
        let (cell_w, cell_h) = terminal_cell_size_px();
        let resized = img.resize(
            (fit.cols * cell_w) as u32,
            (fit.rows * cell_h) as u32,
            image::imageops::FilterType::Triangle,
        );
        let rgba = resized.to_rgba8();
        let (width, height) = rgba.dimensions();
        write_sixel_rgba(out, rgba.as_raw(), width, height);
    }
}

/// Renders a raw image buffer (e.g. PNG bytes) using the Sixel graphics protocol.
#[cfg(feature = "graphics")]
pub fn print_sixel_logo(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_sixel_logo(&mut stdout, image_data);
}

/// Renders raw RGBA pixels into `out` using the Sixel graphics protocol.
#[cfg(feature = "graphics")]
pub fn write_sixel_rgba(out: &mut impl std::io::Write, rgba: &[u8], width: u32, height: u32) {
    use icy_sixel::SixelImage;

    match SixelImage::try_from_rgba(rgba.to_vec(), width as usize, height as usize) {
        Ok(sixel_img) => match sixel_img.encode() {
            Ok(sixel_str) => {
                let _ = write!(out, "{sixel_str}");
            }
            Err(e) => eprintln!("[Sixel Encoding Error: {}]", e),
        },
        Err(e) => eprintln!("[Sixel Creation Error: {}]", e),
    }
}

/// Renders raw RGBA pixels using the Sixel graphics protocol.
#[cfg(feature = "graphics")]
pub fn print_sixel_rgba(rgba: &[u8], width: u32, height: u32) {
    let mut stdout = std::io::stdout().lock();
    write_sixel_rgba(&mut stdout, rgba, width, height);
}

/// Placeholder for graphical logo rendering into `out` when the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
pub fn write_graphical_logo(out: &mut impl std::io::Write, _image_data: &[u8]) {
    let _ = writeln!(out, "[Graphical logo support requires --features graphics]");
}

/// Placeholder for graphical logo rendering when the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
pub fn print_graphical_logo(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_graphical_logo(&mut stdout, image_data);
}

/// Placeholder for cursor-preserving graphical logo rendering into `out` when `graphics` is disabled.
#[cfg(not(feature = "graphics"))]
pub fn write_graphical_logo_at_cursor(out: &mut impl std::io::Write, _image_data: &[u8]) {
    let _ = write!(out, "[Graphical logo support requires --features graphics]");
}

/// Placeholder for cursor-preserving graphical logo rendering when `graphics` is disabled.
#[cfg(not(feature = "graphics"))]
pub fn print_graphical_logo_at_cursor(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_graphical_logo_at_cursor(&mut stdout, image_data);
}

/// Placeholder for sixel logo rendering into `out` when the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
pub fn write_sixel_logo(out: &mut impl std::io::Write, _image_data: &[u8]) {
    let _ = writeln!(out, "[Sixel logo support requires --features graphics]");
}

/// Placeholder for sixel logo rendering when the `graphics` feature is disabled.
#[cfg(not(feature = "graphics"))]
pub fn print_sixel_logo(image_data: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    write_sixel_logo(&mut stdout, image_data);
}

/// Loads an image from a file, resizes it, and prints it using the graphics protocol.
#[cfg(feature = "graphics")]
pub fn print_graphical_logo_from_path(path: &std::path::Path) {
    use image::ImageFormat;
    match image::open(path) {
        Ok(img) => {
            let resized = img.resize(128, 128, image::imageops::FilterType::Lanczos3);
            let mut png_data = Vec::new();
            if resized
                .write_to(&mut std::io::Cursor::new(&mut png_data), ImageFormat::Png)
                .is_ok()
            {
                print_graphical_logo(&png_data);
            } else {
                println!("[Failed to encode logo as PNG]");
            }
        }
        Err(_) => {
            println!("[Could not load graphical logo from {}]", path.display());
        }
    }
}

/// Loads an image from a file, resizes it, and prints it using the Sixel protocol.
#[cfg(feature = "graphics")]
pub fn print_sixel_logo_from_path(path: &std::path::Path) {
    match image::open(path) {
        Ok(img) => {
            let resized = img.resize(128, 128, image::imageops::FilterType::Lanczos3);
            let rgba = resized.to_rgba8();
            let (width, height) = rgba.dimensions();
            print_sixel_rgba(rgba.as_raw(), width, height);
        }
        Err(_) => {
            println!("[Could not load logo for Sixel from {}]", path.display());
        }
    }
}
