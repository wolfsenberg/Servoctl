<h1 align="center">
  <img src="servoctl-v1.0.0-beta.64/assets/icon-256.png" alt="servoctl" width="128">
  <br>
  servoctl
</h1>

<p align="center">
  A small, fast controller for Feetech STS servo arms. SO-101 first.
</p>

<p align="center">
  <a href="servoctl-v1.0.0-beta.64/Cargo.toml"><img src="https://img.shields.io/badge/license-MIT-1A1916?style=flat-square&amp;labelColor=555555" alt="License: MIT" height="20"></a>
  <a href="servoctl-v1.0.0-beta.64/Cargo.toml"><img src="https://img.shields.io/badge/Rust-stable-1A1916?style=flat-square&amp;logo=rust&amp;logoColor=white&amp;labelColor=555555" alt="Rust stable" height="20"></a>
  <a href=".github/workflows/build.yml"><img src="https://img.shields.io/badge/platform-Linux%20%7C%20Windows-1A1916?style=flat-square&amp;labelColor=555555" alt="Platform: Linux and Windows" height="20"></a>
  <a href="servoctl-v1.0.0-beta.64/"><img src="https://img.shields.io/badge/latest-1.0.0--beta.64-C2361C?style=flat-square&amp;labelColor=555555" alt="Latest: 1.0.0-beta.64" height="20"></a>
</p>

servoctl sets up and calibrates each servo of a Feetech STS arm (LeRobot SO-101 and the like), drives the arm from the keyboard, or mirrors a leader arm onto a follower. It is one executable for Linux and Windows, with no runtime to install.

This repository keeps every version of servoctl side by side. Each version lives in its own folder with its own source, docs and README, and never changes once a newer version is added. To use servoctl, pick a version below and follow that folder's README.

## Versions

| Version | Status | Folder | Download |
| --- | --- | --- | --- |
| **1.0.0-beta.64** | Latest · beta, not yet validated on a physical arm | [`servoctl-v1.0.0-beta.64/`](servoctl-v1.0.0-beta.64/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.64) |
| 1.0.0-beta.60 | Older beta | [`servoctl-v1.0.0-beta.60/`](servoctl-v1.0.0-beta.60/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.60) |
| 1.0.0-beta.56 | Older beta | [`servoctl-v1.0.0-beta.56/`](servoctl-v1.0.0-beta.56/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.56) |
| 1.0.0-beta.54 | Older beta | [`servoctl-v1.0.0-beta.54/`](servoctl-v1.0.0-beta.54/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.54) |
| 1.0.0-beta.51 | Older beta | [`servoctl-v1.0.0-beta.51/`](servoctl-v1.0.0-beta.51/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.51) |
| 1.0.0-beta.49 | Older beta | [`servoctl-v1.0.0-beta.49/`](servoctl-v1.0.0-beta.49/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.49) |
| 1.0.0-beta.43 | Older beta | [`servoctl-v1.0.0-beta.43/`](servoctl-v1.0.0-beta.43/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.43) |
| 1.0.0-beta.41 | Older beta | [`servoctl-v1.0.0-beta.41/`](servoctl-v1.0.0-beta.41/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.41) |
| 1.0.0-beta.25 | Older beta | [`servoctl-v1.0.0-beta.25/`](servoctl-v1.0.0-beta.25/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.25) |
| 1.0.0-beta.23 | Older beta | [`servoctl-v1.0.0-beta.23/`](servoctl-v1.0.0-beta.23/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.23) |
| 1.0.0-beta.21 | Older beta | [`servoctl-v1.0.0-beta.21/`](servoctl-v1.0.0-beta.21/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.21) |
| 1.0.0-beta.20 | Older beta | [`servoctl-v1.0.0-beta.20/`](servoctl-v1.0.0-beta.20/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.20) |
| 1.0.0-beta.13 | Older beta | [`servoctl-v1.0.0-beta.13/`](servoctl-v1.0.0-beta.13/) | [Release](https://github.com/wolfsenberg/servoctl/releases/tag/v1.0.0-beta.13) |

What changed between versions is in each folder's `CHANGELOG.md`.

## Getting started

1. Open the folder of the **latest** version in the table above.
2. Download the binary from that version's **Release**, or build it from the folder's source.
3. Follow that folder's `README.md` and `GUIDE.md`.

```sh
git clone https://github.com/wolfsenberg/servoctl.git
cd servoctl/servoctl-v1.0.0-beta.64
cargo build --release
```

## Repository layout

```
servoctl/
├── README.md                    this file: what servoctl is and which versions exist
├── .github/workflows/build.yml  CI for every version folder
└── servoctl-vX.Y.Z/             one self-contained version
    ├── README.md                that version's README (same format as this one)
    ├── CHANGELOG.md, GUIDE.md, ARCHITECTURE.md, DESIGN.md, AUDIT.md
    ├── Cargo.toml, Cargo.lock, src/, assets/, docs/
    ├── linux/                   udev rule and first-run script
    └── windows/                 build helper for Windows
```

## Adding a version

1. Copy the latest version folder to `servoctl-vX.Y.Z/` and make the changes there. Earlier folders stay untouched.
2. Update that folder's `README.md` and `CHANGELOG.md`.
3. Add a row to the [Versions](#versions) table above, mark it **Latest**, and point the badge and icon at the new folder.
4. Commit, then tag it: `git tag vX.Y.Z && git push origin main vX.Y.Z`. CI builds that folder and attaches the Linux and Windows binaries to the release.

Binaries are never committed to the repository; they live only on the release of the version they were built from.

## Safety

servoctl moves real hardware. Each version's README describes its stop and hold behavior. None of it replaces a physical cut to servo power within reach.

## License

MIT, as declared in each version's `Cargo.toml`. Bundled fonts keep their own licenses (see each version's `assets/`).
