//! servoctl — a keyboard and leader/follower controller for Feetech STS servo arms (SO-101),
//! with per-servo calibration. One binary, Linux and Windows.
//!
//!     servoctl            find the board and open the window
//!     servoctl --mock     a simulated bus, for trying the interface without hardware
//!     servoctl --list     list serial ports and exit
//!     servoctl --port X   use serial port X instead of searching for the board

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod arm;
mod bus;
mod calib;
mod controller;
mod dance;
mod diag;
mod glide;
mod lidar;
mod motion;
mod os;
mod plug;
mod protocol;
mod record;
mod scene;
mod sim;
mod theme;

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    os::fine_timer();
    if args.iter().any(|a| a == "--list") {
        for p in bus::list_ports() {
            println!(
                "{}{:<16} {}",
                if p.looks_like_adapter {
                    "board? "
                } else {
                    "       "
                },
                p.name,
                p.description
            );
        }
        return Ok(());
    }
    let mock = args.iter().any(|a| a == "--mock");
    // `--port COM7` / `--port /dev/ttyUSB0`: use this port instead of searching.
    let port = args
        .iter()
        .position(|a| a == "--port")
        .and_then(|i| args.get(i + 1).cloned());
    // `--fullscreen`: fill the screen as soon as the window is up (for a cell's own screen).
    let start_full = args.iter().any(|a| a == "--fullscreen");
    let (shared, tx) = controller::start(mock);
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("the embedded icon is a valid PNG");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_icon(icon)
            .with_inner_size(app::WINDOW)
            .with_min_inner_size(app::WINDOW)
            .with_max_inner_size(app::WINDOW)
            .with_resizable(false)
            .with_maximize_button(false)
            // (Where the window's own bar is drawn by this program: see `app::OWN_TITLE_BAR`.)
            .with_decorations(!app::OWN_TITLE_BAR)
            .with_title("servoctl"),
        // Not held back for the display's refresh: a key press is handled when it arrives, not up to
        // a frame (16 ms at 60 Hz) later. The window still only redraws when something changed.
        vsync: false,
        ..Default::default()
    };
    let ran = eframe::run_native(
        "servoctl",
        options,
        Box::new(move |cc| {
            Ok(Box::new(app::App::new(
                cc, shared, tx, mock, port, start_full,
            )))
        }),
    );
    // On Windows the program has no console: if its window could not be opened, a
    // double-click would otherwise do nothing at all, and nobody would know why.
    #[cfg(windows)]
    if let Err(why) = &ran {
        say(&format!(
            "servoctl could not open its window on this computer.\n\n\
             It draws with OpenGL, which comes with the graphics driver. This usually means \
             the driver for this computer's graphics card is not installed (Windows is using \
             its basic display driver), or servoctl was started over Remote Desktop.\n\n\
             What to do: install the graphics driver (Settings, Windows Update, Advanced \
             options, Optional updates, Driver updates), or start servoctl at the computer \
             itself.\n\nWhat Windows said: {why}"
        ));
    }
    ran
}

/// A message in a box of its own (Windows): for what has to be said when there is no window
/// to say it in.
#[cfg(windows)]
fn say(text: &str) {
    use std::os::windows::ffi::OsStrExt;
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(
            window: *mut core::ffi::c_void,
            text: *const u16,
            caption: *const u16,
            kind: u32,
        ) -> i32;
    }
    let wide = |text: &str| -> Vec<u16> {
        std::ffi::OsStr::new(text)
            .encode_wide()
            .chain(Some(0))
            .collect()
    };
    const STOP_SIGN: u32 = 0x10;
    // SAFETY: both strings are NUL-terminated UTF-16 and outlive the call; no owner window.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            wide(text).as_ptr(),
            wide("servoctl").as_ptr(),
            STOP_SIGN,
        );
    }
}
