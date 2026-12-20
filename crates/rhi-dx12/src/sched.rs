//! Opts the game process out of Windows power throttling (EcoQoS) and asks
//! for the 1 ms timer, so it runs at full speed after being in the
//! background (alt-tab). Called by the game at start.

use windows::Win32::Media::timeBeginPeriod;
use windows::Win32::System::Threading::{
    GetCurrentProcess, ProcessPowerThrottling, SetProcessInformation, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE,
};

/// See the module doc.
pub fn init() {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        // These two are controlled by us ...
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
        // ... and both are off: never throttled.
        StateMask: 0,
    };
    // SAFETY: a valid struct of the size passed, for the current
    // process's pseudo handle.
    let r = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&state as *const PROCESS_POWER_THROTTLING_STATE).cast(),
            std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32,
        )
    };
    if let Err(e) = r {
        println!("win sched: power throttling opt-out failed: {e}");
    }
    // SAFETY: plain call; paired with the process's exit.
    unsafe { timeBeginPeriod(1) };
}
