//! Windows scheduling for a game: keeps the game at full speed after it
//! was in the background (alt-tab).
//!
//! Windows 11 power throttling ("EcoQoS") slows a process whose window is
//! not in front: its threads may move to efficiency cores at low clocks,
//! and its timer requests are ignored. Games opt out, as this does, so
//! nothing changes when the window comes back. The 1 ms timer makes the
//! frame cap's sleeps and the render thread's waits wake on time (the
//! default tick is 15.6 ms). `SOR_WIN_SCHED=0` leaves Windows' defaults.

/// The game exe has no console window: when started from a terminal, print
/// there. Does nothing off Windows and in the debug exe (it has its own).
pub fn attach_console() {
    #[cfg(all(windows, not(debug_assertions)))]
    rhi_dx12::sched::attach_parent_console();
}

/// Opts the process out of power throttling and asks for the 1 ms timer.
/// Call once at start; does nothing off Windows.
pub fn init() {
    if std::env::var("SOR_WIN_SCHED").as_deref() == Ok("0") {
        return;
    }
    #[cfg(windows)]
    rhi_dx12::sched::init();
}
