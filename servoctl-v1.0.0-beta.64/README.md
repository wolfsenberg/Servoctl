<h1 align="center">
  <img src="assets/icon-256.png" alt="servoctl" width="128">
  <br>
  servoctl
</h1>

<p align="center">
  A small, fast controller for Feetech STS servo arms. SO-101 first.
</p>

<p align="center">
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/license-MIT-1A1916?style=flat-square&amp;labelColor=555555" alt="License: MIT" height="20"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/Rust-stable-1A1916?style=flat-square&amp;logo=rust&amp;logoColor=white&amp;labelColor=555555" alt="Rust stable" height="20"></a>
  <a href="Cargo.toml"><img src="https://img.shields.io/badge/egui-0.29-1A1916?style=flat-square&amp;labelColor=555555" alt="egui 0.29" height="20"></a>
  <a href="../.github/workflows/build.yml"><img src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows-1A1916?style=flat-square&amp;labelColor=555555" alt="Platform: Linux and Windows" height="20"></a>
  <a href="CHANGELOG.md"><img src="https://img.shields.io/badge/stage-1.0.0--beta.64-C2361C?style=flat-square&amp;labelColor=555555" alt="Stage: 1.0.0-beta.64" height="20"></a>
</p>

servoctl sets up and calibrates each servo of a Feetech STS arm (LeRobot SO-101 and the like), drives the arm from the keyboard, or mirrors a leader arm onto a follower. It is one executable for Linux and Windows, with no runtime to install.

The engine was rebuilt for the 1.0 betas. It is tested against a simulated servo that lags, sags and stalls like a real one, and over a real serial port against a servo emulator. It has not yet been validated on a physical arm: the first thing to do with one is **Setup → Hardware report**.

## Features

- **Control loop:** 100 Hz on its own thread. Every servo is read in one sync read and every goal sent in one sync write per tick. The path is planned here, not in the servo: each joint has a setpoint with limited acceleration, a brisker stop and a slow-down into its limits, streamed every tick. A setpoint is never more than 8° ahead of its joint.
- **Keyboard jog:** Real key press/release, with the goal on the wire a fraction of a millisecond after the key event. Several joints at once; hold Shift for a quarter of the speed.
- **Calibrated by itself:** An arm that was calibrated once, on any computer, is ready the moment it is plugged in: its zero and its travel are read out of its own motors, and nothing is measured again. A motor with no calibration in it (a new arm, a replaced motor, one more motor on the chain) is measured by the arm itself after a countdown you can put off; a motor on an ID the arm does not have is added as one more joint. Two motors on one ID still have to be renumbered by hand, one at a time.
- **Calibration:** By hand (move each joint to both ends) or automatically (each joint runs slowly and gently to both ends). Either way it is measured in the servo's own frame and stored with one verified write: 0° in the middle of the travel, limits 2° inside each end. Per-joint tools re-measure one joint, choose another pose as 0° and check or reverse its direction.
- **Hardware report:** One button writes down every register of every servo, how long the bus takes to answer, how the firmware applies a zero offset, and what each joint does on a 3° step.
- **Self-repair:** A servo that cuts out is held again (three times a minute at most, never while hot), a tripped protection is reset, and settings that would stop a servo working are repaired on connect. **Check & fix** tests every joint and gives each one word: *Works*, *Repaired* or *Needs you*.
- **Ends at rest:** Whatever goes wrong outside Dance and Spray (a motor that cuts out, a lost board, a lost leader arm), every held joint goes back to its rest pose, unhurried. Only the stop overrides it. Dance and Spray are latches: a motor that fails there is put right and they carry on.
- **Leader → follower:** A second arm, moved by hand, drives the first, joint for joint or range-mapped (trigger → jaw), on the same bus or a second serial port.
- **Rest, Dance and Spray:** One click (or `End`) takes the arm to its rest pose. Dance is a latch with five dances (Hip-hop, Disco, Waltz, Robot, Salsa) plus a slow **Full range** test. Spray paints an object hung in front of the arm (a panel 12 cm wide and 21 tall as it comes: set its width, height and thickness), one face at a time, always straight ahead: the front, then the object is turned a quarter of the way round and the arm paints the left side, then the back, then the right side, and a last quarter turn brings the front round again. While the object turns the arm stands clear and waits, for a set time or until you press **Turn object**. When an object is done the arm rests while the conveyor carries it out and brings the next of the five on the line (four seconds as it comes, or until you press **Next object**): it never sprays with no object in front of it. The program has no motor for the object or the conveyor: it keeps time with them or waits to be told. The front and the back are painted twice over, crosswise, strokes across and strokes up and down the same distance apart; a thin side gets only the few strokes up and down its width calls for. The tool never leaves the face it is painting: every stroke and every turn between strokes is over the object. **Set from the tool** takes the object's place from the arm itself: touch the tool's tip to the middle of its front and the strokes are laid where the object really hangs. Every stroke is worked out from the SO-101's published measurements; the gripper opens while it sprays and the wrist turns for the side being painted. While it sprays it keeps the tool on its mark: each joint is told ahead by as long as its servo runs late, a joint that sags under the arm's weight is corrected, and the plan waits for a joint that falls behind. The picture and the arm are one: the mark stands still for a joint that is far behind, paint appears in the picture only where the arm's spray really falls, a pass the arm cannot get to is left bare and said, and the first minutes of every spray are written to a file. An arm whose supply sags is not sent faster than it can go: the strokes and the moves are run at the share of their pace the arm keeps up with, found from the arm itself and remembered, so it makes the same strokes smoothly instead of falling behind and jolting. Each joint is told what it takes to go the way it is going (more to lift the arm than to let it down), and a joint that is asked to move and only creeps is set going at once, so a stroke does not begin with a joint standing and then leaping; and the moves between faces go by how hard the joints are pushing, not by how far a soft servo is behind its goal, so an arm with strength to spare is not held back. One wild reading of a temperature or a voltage is not believed: the middle one of the last five is. Short strokes across a narrow face are not rattled off in a fraction of a second each: a stroke with its turn has a least time (half a second at the fast pace). `Space` puts it on hold exactly where it is and `Enter` carries it on from there. If a motor or the board drops out, it waits and takes up again at the pass it was on. The Spray tab shows it live in three dimensions: the arm drawn from what its servos read, five objects going round on the conveyor, the one in the booth turning as the loop turns it, the strokes to come and what has been sprayed so far on each face of each object. Drag it round, zoom it, or give it a window of its own.
- **Servo tuning:** *Factory*, *Smooth* (the LeRobot setting, for joints that shake) or *Strong*. **Hold exactly** adds a slow integral so a joint carrying weight stands within 4° of its goal. **Fast response** (experimental) turns off the servos' own undocumented start-up delay (registers 85 and 81) and keeps it off across power dips. **Protect the gripper** gives the gripper LeRobot's overload and current protection.
- **Is it shaking? A number:** how far the joints are thrown over the speed they are asked for, set against this arm's own recordings (the runs that were let go on read 0.5 to 1.1°/s, the ones switched off for shaking 2.4 to 3.0). Shown as Steady / Rough / Shaking, logged for every object, and strokes that read as shaking are given more time by themselves.
- **Bare patches, the film, a turntable:** what the meter finds bare on a face the arm goes over itself before it leaves; the meter also keeps how thick the coat is (thin and heavy shares); and a motor on the bus can turn the object.
- **Operator mode and a production record:** with a PIN the window opens locked to what an operator needs (Spray, Rest, STOP, the meter, by hand); every object made is a line in `production.csv`.
- **A meter for the paint, and the tool by hand:** the Spray tab shows how much of the object is painted, face by face, green when a face is painted all over. If something is left bare, **By hand** (`M`) makes the program wait: the arrow keys take the tool over the face, `P` (or its button) opens and shuts the paint, `O` turns the object; `M` again and the program takes up where it was.
- **Measured, recorded, learned:** while it sprays, the tool's distance from its mark and the joints' stutters are shown per face and per object; each object's loop learns from the one before (iterative learning control); **Record this session** writes every tick to CSV. Calibration exports to LeRobot's format.
- **Health:** Load in % on each card, overload, temperature (over 60 °C) and voltage (under 4.5 V) called out, and a diagnosis on the status line for a joint that was sent somewhere and did not move.
- **Any computer, long cables:** the loop asks Windows for its fine timer and goes ahead of the drawing; the window draws only as often as the computer can afford (and leaves the 3D picture out on one that cannot draw it); a dropout is named for what it was (servo power dipping, or the data lead), and **Setup → Connection** keeps count.
- **Plug and play:** Watches for a USB serial board, connects to the one with servos, reconnects after an unplug and finds servos plugged into a bare board. On Linux it detects "Permission denied" and offers a one-click fix (udev rule + `dialout`, via `pkexec`).
- **LiDAR (simulated):** a 2D laser scanner at the foot of the arm, ten scans a second as an RPLIDAR C1 gives them, on a factory floor drawn at its real size with the arm the size of a FANUC paint robot (2.80 m reach) beside people 1.7 m tall. While anyone or anything is inside the danger zone (the arm's reach, plus how far someone walking in gets before the arm has stopped: 3.34 m round the base; 1.00 m on a real SO-101), the arm is held where it is; it goes on by itself a second after the zone is clear, and a spray or a dance carries on from where it was held. A slider sets the danger zone anywhere from 1.0 to 8.0 m to try things out, and one button puts it back to the recommended distance. The scanner is taught the empty floor, so the cabinet, the benches and the columns that stand inside the zone hold nothing up. People walk in by the doors and past, crates are put down, the scanner can be made to fail (which holds the arm too). The **LiDAR** tab shows it in 3D and from above; the Spray tab shows the same shop without the LiDAR's zones. [LIDAR.md](LIDAR.md) is the guide to fitting a real one; neither is a certified safety device.
- **Setup:** Scan the bus, renumber new servos (they all ship as ID 1), identify a servo by wiggling it, name and reorder joints. `--mock` runs everything on a simulated bus.

## Screenshots

Captured from the simulated arm. Click a preview to open the full image.

| Main screen | Calibrate |
| --- | --- |
| [<img src="docs/img/g1.png" alt="Main screen with a card per joint, load and status" width="400">](docs/img/g1.png) | [<img src="docs/img/g13.png" alt="The Calibrate tab" width="400">](docs/img/g13.png) |
| **Dance** | **Spray** |
| [<img src="docs/img/g21.png" alt="The Dance latch on, with the Dance box" width="400">](docs/img/g21.png) | [<img src="docs/img/g25.png" alt="The Spray tab" width="400">](docs/img/g25.png) |

## Getting started

There are three ways to run servoctl. Pick the first one that fits:

| Way | Best for | You need |
| --- | --- | --- |
| [Prebuilt binary](#prebuilt-binary) | Driving an arm right away | Linux or Windows |
| [Try it without an arm](#try-it-without-an-arm) | Seeing the program first | Any build |
| [From source](#build-from-source) | Changing the code | Rust, plus `libudev-dev` on Linux |

Plug the servo board in before or after opening the program; it connects by itself.

### Prebuilt binary

Download the programs from this version's release: [v1.0.0-beta.64](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.64) (`servoctl.exe` for Windows, `servoctl` for Linux). Neither needs anything installed: no Rust, no runtime, no installer. The GitHub release carries the 64-bit programs, which the GitHub Actions workflow builds from this folder's source; the 32-bit Windows program and the `servoctl-64bit.exe` pairing described below are in the release zip.

| | Runs on | Needs |
| --- | --- | --- |
| `windows/servoctl.exe` | Every Windows 10 and 11: 32-bit, 64-bit and ARM. Built to start on Windows 7 (with its updates) and 8.1 as well; not tried on those. | Nothing. It uses only what Windows itself has. Keep `servoctl-64bit.exe` beside it: on a 64-bit Windows it is the one that runs. |
| `linux/servoctl` | Any 64-bit (x86-64) desktop Linux from 2016 on: Ubuntu 16.04, Debian 9, RHEL/CentOS 7 with its updates, and anything newer. X11 or Wayland. | Nothing to install. The first time, access to the USB serial port (below). |

**What "runs on" was checked against.** The Windows programs under Wine, 32-bit and 64-bit, and their lists of Windows functions against what Windows 7 and Windows 10's first release have. The Linux program with the C library, the X11 libraries and the Mesa of Ubuntu 16.04 and of 18.04, and on Ubuntu 24.04. Not on a real Windows PC from here: say what a message says if one comes up.

**The graphics driver.** The window is drawn with OpenGL 2 or later. On Windows, a computer whose graphics driver has none (Windows' basic display driver, an old graphics chip, Remote Desktop) is drawn with Direct3D 12 instead, in software if need be: the program restarts itself that way, and says so in its log. `servoctl.exe --direct3d` asks for it outright. On Linux, Mesa draws OpenGL in software where there is no driver.

- **Windows:** double-click `servoctl.exe` (not `servoctl-64bit.exe`: that one is for 64-bit Windows only, and `servoctl.exe` starts it by itself there). If Windows shows *"Windows protected your PC"*, click **More info**, then **Run anyway** (the program is not signed with a paid certificate). The servo board's USB chip is driven by Windows itself or by a driver Windows Update fetches on its own the first time the board is plugged in.
- **Linux:** the first time, run [`linux/run.sh`](linux/run.sh) next to the binary, or start `./servoctl` and click **Fix access**. Either asks for your password once, installs the udev rule in [`linux/60-servoctl.rules`](linux/60-servoctl.rules) and adds you to `dialout`. After that, run `./servoctl`. Linux does not let a program open a serial port without this, so it cannot be skipped on a computer that has never had it.

**Taking it from computer to computer.** Make a folder called `servoctl-data` next to `README-FIRST.txt` (beside the `windows` and `linux` folders), or right beside the program. If the program finds it, it keeps its settings, the arm's calibration, the log and the recordings there instead of on the computer, so the whole folder can live on a USB stick and the arm is ready on any Windows or Linux computer it is plugged into. To carry an arm you have already calibrated, copy your `arm.json` into it. Without that folder nothing changes.

This is a beta. Do these three things first, in this order:

1. **Setup** tab, bottom: **Hardware report**. Put the arm at rest and click it; it saves a text file next to the program.
2. **Calibrate** tab: **Calibrate by hand** (or **Self-calibrate**, then **Do the rest by hand**).
3. Try the keys on each card. `Space` stops everything, always.

### Try it without an arm

```sh
servoctl --mock
```

Six simulated servos to drive without hardware. Like a new arm, they calibrate themselves the first time (a bar at the top counts down), and are remembered after that.

### Build from source

Requirements:

- Rust stable ([rustup.rs](https://rustup.rs))
- On Debian/Ubuntu: `sudo apt install libudev-dev pkg-config`
- On Windows: the Visual Studio build tools the Rust installer offers

```sh
git clone https://github.com/wolfsenberg/servoctl.git
cd servoctl/servoctl-v1.0.0-beta.64
cargo build --release
```

The binary is `target/release/servoctl` (`target\release\servoctl.exe` on Windows).

| To | Run |
| --- | --- |
| Search for a board and connect | `servoctl` |
| Stick to one port | `servoctl --port /dev/ttyACM0` (`COM7` on Windows) |
| Run on a simulated bus | `servoctl --mock` |
| Start full screen | `servoctl --fullscreen` |
| List serial ports (Linux) | `servoctl --list` |
| Verbose log | `RUST_LOG=debug servoctl` |

The arm's configuration (joint names and order, calibration, leader pairing) is saved in `~/.config/servoctl/arm.json` on Linux or `%APPDATA%\servoctl\arm.json` on Windows, with a `servoctl.log` beside it. Delete `arm.json` to start over. With a `servoctl-data` folder beside the program, everything is kept there instead (see above).

### Keys

| Key | Does |
| --- | --- |
| `Q`/`A`, `W`/`S`, `E`/`D`, `R`/`F`, `T`/`G`, `Y`/`H` | Jog joints 1–6 (+/−) while held. Chord them. |
| `↑` / `↓` | Jog the selected card. `Tab` / `Shift+Tab` select. |
| `1` `2` `3` | Speed: 30, 120, 240 °/s |
| `Shift` held | A quarter of the speed, for lining a joint up |
| `0` or `Home` | Go to the calibrated zero of every joint, coordinated, while held |
| `End` | Go to the saved rest pose, one press, coordinated; holds there |
| `Space` | **STOP**: hold every servo, refuse motion |
| `Enter` | Clear the stop. A spray that was on hold carries on from where it was. |
| `L` | Toggle leader-arm mode |
| `M` | While spraying: take the tool **by hand**, and give it back to the program |
| `←` `→` `↑` `↓` | By hand: move the tool over the face that is towards the arm (`Shift`: slowly) |
| `P` | By hand: open or shut the paint (the gripper) |
| `O` | By hand: turn the object a quarter of the way round |
| `F1` | Help window |
| `F11` | Full screen (windowed is a fixed 1280 × 800) |

### Safety

STOP holds, it does not release; *Let go of all* is a separate button that asks first. Closing the program, disconnecting or losing window focus all leave the arm holding, and a held key is let go within 300 ms when the window stops confirming it. The loop never sends a goal outside the servo's calibrated limits, and a crash in the control loop leaves the servos holding with a message to restart. None of this replaces a physical cut to servo power within reach. The LiDAR's hold (simulated for now) is a software stop too: see [LIDAR.md](LIDAR.md).

## Development

| Command | What it does |
| --- | --- |
| `cargo run -- --mock` | Run against the simulated bus |
| `cargo test --release` | Controller, motion, calibration, dance and spray tests on the simulated arm |
| `cargo build --release` | Optimised, stripped binary in `target/release/` |
| `cargo build --release --target x86_64-pc-windows-gnu` | The 64-bit Windows program, built on Linux (needs `mingw-w64` and `rustup target add x86_64-pc-windows-gnu`) |
| `cargo build --release --target i686-pc-windows-gnu` | The 32-bit Windows program, for Windows 10 and 11 (needs `gcc-mingw-w64-i686` and that target). The released one is built for `i686-win7-windows-gnu` with `-Zbuild-std`, which adds Windows 7 and 8.1 |
| `cargo zigbuild --release --target x86_64-unknown-linux-gnu.2.17` | The Linux program for old and new systems alike (needs `cargo-zigbuild` and `zig`) |

CI ([.github/workflows/build.yml](../.github/workflows/build.yml)) runs the tests and builds on Ubuntu 22.04 and Windows, then attaches the binaries to the release when this version is tagged `v1.0.0-beta.64`.

Project layout:

- `src/main.rs`, `src/app.rs`, `src/theme.rs` — entry point and the egui interface
- `src/controller.rs`, `src/motion.rs` — the 100 Hz control loop and setpoint planning
- `src/bus.rs`, `src/protocol.rs`, `src/sim.rs` — serial bus, Feetech STS protocol and the simulated servo
- `src/calib.rs`, `src/arm.rs`, `src/diag.rs` — calibration, arm model and the hardware report
- `src/plug.rs` — what happens by itself when an arm is plugged in: calibration read from the motors, new motors found, added and measured
- `src/dance.rs`, `src/spray.rs` — dances and spray paths
- `src/touch.rs` — part of the spray: how much of the object is painted, and the tool by hand
- `src/scene.rs` — the live three-dimensional picture on the Spray tab
- `linux/` — first-run helper and udev rule
- `assets/` — icon and bundled fonts
- `docs/img/` — screenshots used by the guide

## Documentation

- [GUIDE.md](GUIDE.md) — connecting, calibrating, moving the arm and using a leader arm, with pictures
- [ARCHITECTURE.md](ARCHITECTURE.md) — how it works inside
- [DESIGN.md](DESIGN.md) — why it looks and behaves the way it does
- [LIDAR.md](LIDAR.md) — the simulated LiDAR, its fields, and fitting a real one
- [AUDIT.md](AUDIT.md) — supported hardware and systems, and what has and has not been verified
- [CHANGELOG.md](CHANGELOG.md) — release history

## License

MIT, as declared in [Cargo.toml](Cargo.toml). Bundled fonts keep their own licenses: [Inter](assets/LICENSE-Inter.txt) and [JetBrains Mono](assets/LICENSE-JetBrainsMono.txt).
