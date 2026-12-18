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
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        // (The Direct3D library says something for every frame it draws: only its warnings.)
        .filter_module("wgpu_core", log::LevelFilter::Warn)
        .filter_module("wgpu_hal", log::LevelFilter::Warn)
        .filter_module("naga", log::LevelFilter::Warn)
        .init();
    let args: Vec<String> = std::env::args().skip(1).collect();
    // (Windows: the 32-bit program, on a 64-bit Windows 10 or 11, hands over to the 64-bit
    // one beside it. See `os::handed_over`.)
    #[cfg(all(windows, target_pointer_width = "32"))]
    if os::handed_over(&args) {
        return Ok(());
    }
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
    // `--direct3d` (Windows): draw with Direct3D, not OpenGL. The program asks this of itself
    // when OpenGL cannot be had (see below); it can be asked for by hand too.
    let direct3d = cfg!(windows) && args.iter().any(|a| a == "--direct3d");
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
        .expect("the embedded icon is a valid PNG");
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions {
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
    // (With two ways to draw built in, the window library would pick Direct3D by itself.
    // OpenGL is the one this program has always used, and stays the first choice.)
    #[cfg(windows)]
    {
        options.renderer = eframe::Renderer::Glow;
    }
    #[cfg(windows)]
    if direct3d {
        // Direct3D 12: a graphics card's own if its driver has it, and if not, Windows' own in
        // software (WARP, the "Microsoft Basic Render Driver"), which every Windows 10 and 11
        // has whatever its graphics driver. (WGPU_BACKEND in the environment names another
        // way to draw, for trying one out.) Not held back for the display's refresh here
        // either.
        options.renderer = eframe::Renderer::Wgpu;
        options.wgpu_options.supported_backends =
            eframe::wgpu::util::backend_bits_from_env().unwrap_or(eframe::wgpu::Backends::DX12);
        options.wgpu_options.present_mode = eframe::wgpu::PresentMode::AutoNoVsync;
        options.wgpu_options.power_preference = eframe::wgpu::PowerPreference::LowPower;
    }
    // (The window is up once the program is asked to make what is in it. Only then is the arm
    // looked for: a program that cannot open its window talks to no servo.)
    let up = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let came_up = std::sync::Arc::clone(&up);
    let ran = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        eframe::run_native(
            "servoctl",
            options,
            Box::new(move |cc| {
                came_up.store(true, std::sync::atomic::Ordering::Relaxed);
                let (shared, tx) = controller::start(mock);
                Ok(Box::new(app::App::new(
                    cc, shared, tx, mock, port, start_full, direct3d,
                )))
            }),
        )
    }));
    let up = up.load(std::sync::atomic::Ordering::Relaxed);
    let ran = match ran {
        Ok(ran) => ran,
        // (Something gave way before there was a window: that is the graphics, and is dealt
        // with as a window that could not be opened is. After, it is whatever it was.)
        Err(panic) if !up => {
            let why = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_else(|| "the graphics driver gave way".to_string());
            Err(eframe::Error::AppCreation(why.into()))
        }
        Err(panic) => std::panic::resume_unwind(panic),
    };
    // (Linux: said plainly in the terminal it was started from.)
    #[cfg(not(windows))]
    if let Err(why) = &ran {
        eprintln!(
            "servoctl could not open its window: {why}\n\
             It needs a desktop (X11 or Wayland) and OpenGL 2 or later. Over SSH, or on a \
             computer without a screen, there is no desktop to open a window on; on a desktop, \
             the graphics libraries (Mesa) may be missing: install your system's package for \
             them (libgl1 and libegl1 on Debian and Ubuntu, mesa-libGL on Fedora)."
        );
    }
    #[cfg(windows)]
    if let Err(why) = &ran {
        // OpenGL comes with the graphics driver, and not every computer's has it: Windows'
        // basic display driver, an old graphics chip and Remote Desktop give OpenGL 1.1, and
        // the window needs 2.0. The program then starts itself again drawing with Direct3D,
        // which every Windows 10 and 11 has, in software if need be.
        if !up && !direct3d {
            let again = std::env::current_exe().and_then(|me| {
                std::process::Command::new(me)
                    .args(&args)
                    .arg("--direct3d")
                    .spawn()
            });
            if again.is_ok() {
                return Ok(());
            }
        }
        // On Windows the program has no console: if its window could not be opened, a
        // double-click would otherwise do nothing at all, and nobody would know why.
        say(&format!(
            "servoctl could not open its window on this computer.\n\n\
             It tried to draw with OpenGL and with Direct3D, and this computer gave it \
             neither. This usually means the driver for its graphics card is not installed \
             and this Windows is older than Windows 10.\n\n\
             What to do: install the graphics driver (Settings, Windows Update, Advanced \
             options, Optional updates, Driver updates; or from the computer maker's \
             site).\n\nWhat Windows said: {why}"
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
