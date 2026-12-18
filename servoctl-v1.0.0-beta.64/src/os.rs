//! What the operating system is asked for, so that the control loop keeps its time on any
//! computer, a slow one included.
//!
//! **Windows.** Since Windows 10 (2004) a program that does not ask gets the system's coarse
//! timer: a wait of 10 ms comes back after 15.6. A loop that is meant to run a hundred times a
//! second then runs sixty-four times, unevenly. So the fine timer is asked for (1 ms), Windows
//! is told not to take it away again when the window is covered or minimised, and the thread
//! that talks to the servos is put ahead of the one that draws.
//!
//! **Everywhere.** Whatever the timer, the loop does not trust it to the end: it sleeps until
//! a little before a tick is due (by as much as this computer's waits have been found to run
//! over) and watches the clock for the rest. See `Controller::run`.

/// Called once, as the program starts.
pub fn fine_timer() {
    #[cfg(windows)]
    {
        #[link(name = "winmm")]
        extern "system" {
            fn timeBeginPeriod(period_ms: u32) -> u32;
        }
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentProcess() -> isize;
        }
        // (Windows 7 has no SetProcessInformation. A program that names a function outright is
        // not started at all by a Windows that lacks it, so this one is looked up as the
        // program runs, and left alone where it is not there.)
        type SetProcessInformation =
            unsafe extern "system" fn(isize, i32, *const core::ffi::c_void, u32) -> i32;
        let set_process_information: Option<SetProcessInformation> = from_kernel32(b"SetProcessInformation\0")
            // SAFETY: the address of that function, whose signature this is.
            .map(|at| unsafe { std::mem::transmute::<*const core::ffi::c_void, SetProcessInformation>(at) });
        #[repr(C)]
        struct PowerThrottling {
            version: u32,
            control_mask: u32,
            state_mask: u32,
        }
        const PROCESS_POWER_THROTTLING: i32 = 4;
        const EXECUTION_SPEED: u32 = 0x1;
        const IGNORE_TIMER_RESOLUTION: u32 = 0x4;
        // (Both named and switched off: this program is not to be slowed or given the coarse
        // timer for being in the background. A Windows that does not know the second of them
        // refuses the call, so the first is then asked for alone.)
        let ask = |mask: u32| {
            let state = PowerThrottling {
                version: 1,
                control_mask: mask,
                state_mask: 0,
            };
            let Some(set) = set_process_information else {
                return 1;
            };
            // SAFETY: a plain structure of the size given, alive for the call.
            unsafe {
                set(
                    GetCurrentProcess(),
                    PROCESS_POWER_THROTTLING,
                    &state as *const PowerThrottling as *const core::ffi::c_void,
                    std::mem::size_of::<PowerThrottling>() as u32,
                )
            }
        };
        // SAFETY: no pointers; the period is given back by Windows when the program ends.
        unsafe {
            timeBeginPeriod(1);
        }
        if ask(EXECUTION_SPEED | IGNORE_TIMER_RESOLUTION) == 0 {
            ask(EXECUTION_SPEED);
        }
    }
}

/// Called by the thread that talks to the servos, as it starts: it goes before the drawing.
pub fn control_thread_first() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentThread() -> isize;
            fn SetThreadPriority(thread: isize, priority: i32) -> i32;
        }
        const HIGHEST: i32 = 2;
        // SAFETY: the pseudo-handle of this thread; no pointers.
        unsafe {
            SetThreadPriority(GetCurrentThread(), HIGHEST);
        }
    }
}

/// A function of Windows' kernel32 by its name (NUL-terminated), if this Windows has it.
#[cfg(windows)]
fn from_kernel32(name: &[u8]) -> Option<*const core::ffi::c_void> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleA(name: *const u8) -> isize;
        fn GetProcAddress(module: isize, name: *const u8) -> *const core::ffi::c_void;
    }
    debug_assert!(name.ends_with(&[0]));
    // SAFETY: both names are NUL-terminated and outlive the calls; kernel32 is in every
    // process and is never unloaded.
    let at = unsafe {
        let kernel32 = GetModuleHandleA(b"kernel32.dll\0".as_ptr());
        if kernel32 == 0 {
            return None;
        }
        GetProcAddress(kernel32, name.as_ptr())
    };
    (!at.is_null()).then_some(at)
}

/// The name of the 64-bit program, beside the 32-bit one.
#[cfg(all(windows, target_pointer_width = "32"))]
pub const WINDOWS_64: &str = "servoctl-64bit.exe";

/// The 32-bit program runs on every Windows, 32-bit and 64-bit. On a 64-bit Windows 10 or 11 it
/// hands over to the 64-bit program when that is beside it (the one this program has always
/// been on those), with everything it was started with, and says so: there is then nothing
/// more for this one to do. Anywhere else, or when the other is not there or does not start,
/// it carries on itself.
#[cfg(all(windows, target_pointer_width = "32"))]
pub fn handed_over(args: &[String]) -> bool {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
    }
    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(info: *mut OsVersion) -> i32;
    }
    #[repr(C)]
    struct OsVersion {
        size: u32,
        major: u32,
        minor: u32,
        build: u32,
        platform: u32,
        service_pack: [u16; 128],
    }
    if args.iter().any(|a| a == "--32bit") {
        return false;
    }
    // Is this a 64-bit Windows? (A 32-bit program there runs "on Windows 64".)
    type IsWow64Process = unsafe extern "system" fn(isize, *mut i32) -> i32;
    let Some(is_wow64) = from_kernel32(b"IsWow64Process\0") else {
        return false;
    };
    let mut on_64 = 0i32;
    // SAFETY: the address of that function, whose signature this is; the pseudo-handle of
    // this process, and a place for the answer that outlives the call.
    let asked = unsafe {
        std::mem::transmute::<*const core::ffi::c_void, IsWow64Process>(is_wow64)(GetCurrentProcess(), &mut on_64)
    };
    if asked == 0 || on_64 == 0 {
        return false;
    }
    // Windows 10 or later? (The 64-bit program needs it; this one does not.)
    let mut version = OsVersion {
        size: std::mem::size_of::<OsVersion>() as u32,
        major: 0,
        minor: 0,
        build: 0,
        platform: 0,
        service_pack: [0; 128],
    };
    // SAFETY: a structure of the size it says, alive for the call.
    if unsafe { RtlGetVersion(&mut version) } != 0 || version.major < 10 {
        return false;
    }
    let Some(other) = std::env::current_exe()
        .ok()
        .and_then(|me| me.parent().map(|folder| folder.join(WINDOWS_64)))
        .filter(|other| other.is_file())
    else {
        return false;
    };
    match std::process::Command::new(&other).args(args).spawn() {
        Ok(_) => true,
        Err(why) => {
            log::warn!("{} did not start ({why}): carrying on as the 32-bit program", other.display());
            false
        }
    }
}
