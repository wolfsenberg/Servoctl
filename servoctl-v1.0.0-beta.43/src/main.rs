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
mod motion;
mod protocol;
mod record;
mod scene;
mod sim;
mod theme;

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    let args: Vec<String> = std::env::args().skip(1).collect();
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
            .with_title("servoctl"),
        // Not held back for the display's refresh: a key press is handled when it arrives, not up to
        // a frame (16 ms at 60 Hz) later. The window still only redraws when something changed.
        vsync: false,
        ..Default::default()
    };
    eframe::run_native(
        "servoctl",
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(cc, shared, tx, mock, port)))),
    )
}
