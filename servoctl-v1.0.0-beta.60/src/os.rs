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
            fn SetProcessInformation(
                process: isize,
                class: i32,
                information: *const core::ffi::c_void,
                size: u32,
            ) -> i32;
        }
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
            // SAFETY: a plain structure of the size given, alive for the call.
            unsafe {
                SetProcessInformation(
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
