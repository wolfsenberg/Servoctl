# vendor

One library is kept here with a change of servoctl's own, instead of being fetched as it is.

## x11rb 0.13.2

The window library (winit) talks to an X11 desktop through x11rb, which loads the system's
`libxcb.so.1` and asks it for five functions that came into libxcb between 2014 and 2016.
On a system whose libxcb is older (Ubuntu 14.04 and 16.04, Debian 8), x11rb gave up and
servoctl did not start.

The change is in `x11rb/src/xcb_ffi/raw_ffi/ffi.rs`, marked "servoctl's change": each of the
five is looked for by itself, and where libxcb lacks one, the older function it does have
stands in for it. On a libxcb from 2016 or later, exactly the same functions are called as
before. Nothing else in x11rb is touched.

`Cargo.toml` at the top points Cargo here (`[patch.crates-io]`). When x11rb is brought up to a
newer version, make the same change to the new copy, or drop it if x11rb has stopped asking for
those functions outright.

x11rb is under the MIT or the Apache 2.0 licence (both are in its folder).
