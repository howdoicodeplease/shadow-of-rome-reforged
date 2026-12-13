//! The menu's "Export textures and models": runs `sor_extract` on a
//! background thread into the `extracted` folder, with its progress for
//! the menu's help line.

use std::sync::Mutex;

struct State {
    running: bool,
    text: String,
    generation: u64,
}

static STATE: Mutex<State> = Mutex::new(State { running: false, text: String::new(), generation: 0 });

fn set(running: bool, text: String) {
    if let Ok(mut s) = STATE.lock() {
        if s.text != text || s.running != running {
            s.running = running;
            s.text = text;
            s.generation += 1;
        }
    }
}

/// True while an export runs.
pub fn running() -> bool {
    STATE.lock().map(|s| s.running).unwrap_or(false)
}

/// The latest status line (empty before the first export) and a counter
/// that changes with it (to repaint the menu).
pub fn status() -> (u64, String) {
    STATE.lock().map(|s| (s.generation, s.text.clone())).unwrap_or_default()
}

/// Starts an export of everything unless one is running.
pub fn start() {
    if running() {
        return;
    }
    let game = crate::launcher::data_dir();
    let out = crate::launcher::extract_dir();
    set(true, "Starting…".into());
    let r = std::thread::Builder::new().name("asset export".into()).spawn(move || {
        let what = sor_extract::What { textures: true, models: true };
        let r = sor_extract::export_all(&game, &out, what, &mut |stage, done, total| {
            set(true, format!("{stage}: {}%", done * 100 / total.max(1)));
        });
        match r {
            Ok(d) => set(false, format!("Done: {} textures and {} models in {}. See README.txt there.", d.textures, d.models, out.display())),
            Err(e) => set(false, format!("Export failed: {e}")),
        }
    });
    if let Err(e) = r {
        set(false, format!("Export failed: {e}"));
    }
}
