//! The game's rendering systems, and the switch that says which of them
//! draw natively.
//!
//! Every system starts on [`Mode::Gs`]: its packets go through the VU1 stage
//! and the GS model exactly as today. A system moves to [`Mode::Shadow`]
//! while it is being verified (the original packets still build and are
//! still drawn by the GS path; the native items are recorded and drawn into a
//! second picture for the diff), then to [`Mode::Native`] (its packets are
//! replaced by native items in the frame).

use serde::{Deserialize, Serialize};

/// One of the game's rendering systems, in the order the plan moves them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum System {
    /// FMV movies (`cms_movie`, IPU output).
    Movie,
    /// HUD, menus, text, fades, letterbox bars: 2D sprites built on the EE.
    Hud,
    /// Characters and objects: `classMODEL` parts on VU1 model programs.
    Model,
    /// Level geometry: `classSCR` / `classMODEL_SCR` parts on VU1 stage
    /// programs.
    Stage,
    /// `classPARTICLE` on the particle program (0x40c500).
    Particles,
    /// `classEFFECT` primitives, `c_efcXX` effects and blood decals.
    Effects,
    /// `classWATER_SURFACE` on the water program (0x40c4d0).
    Water,
    /// `classSHADOW`: planar/reflect shadows and shadow maps.
    Shadows,
    /// `classSCREFC` post effects: depth of field, bloom/glare, fog, etc.
    Post,
}

impl System {
    pub const ALL: [System; 9] = [
        System::Movie,
        System::Hud,
        System::Model,
        System::Stage,
        System::Particles,
        System::Effects,
        System::Water,
        System::Shadows,
        System::Post,
    ];

    pub fn name(self) -> &'static str {
        match self {
            System::Movie => "movie",
            System::Hud => "hud",
            System::Model => "model",
            System::Stage => "stage",
            System::Particles => "particles",
            System::Effects => "effects",
            System::Water => "water",
            System::Shadows => "shadows",
            System::Post => "post",
        }
    }

    pub fn from_name(s: &str) -> Option<System> {
        System::ALL.into_iter().find(|x| x.name() == s)
    }
}

/// How one system draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Mode {
    /// Through the GS translation layer only (today's behaviour).
    #[default]
    Gs,
    /// Both: the GS path draws the frame that is shown; native items are
    /// recorded and drawn into a second picture for comparison.
    Shadow,
    /// Native items replace the system's packets.
    Native,
}

/// Per-system modes. Parsed from `SOR_NATIVE`, for example
/// `SOR_NATIVE=hud:native,model:shadow`; `all:shadow` sets every system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Switches {
    modes: [Mode; 9],
}

impl Switches {
    pub fn get(&self, s: System) -> Mode {
        self.modes[s as usize]
    }

    pub fn set(&mut self, s: System, m: Mode) {
        self.modes[s as usize] = m;
    }

    /// Any system not on the GS path?
    pub fn any(&self) -> bool {
        self.modes.iter().any(|&m| m != Mode::Gs)
    }

    pub fn parse(text: &str) -> Result<Switches, String> {
        let mut sw = Switches::default();
        for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (name, mode) = part
                .split_once(':')
                .ok_or_else(|| format!("`{part}`: expected system:mode"))?;
            let mode = match mode {
                "gs" | "off" => Mode::Gs,
                "shadow" => Mode::Shadow,
                "native" | "on" => Mode::Native,
                m => return Err(format!("`{m}`: mode is gs, shadow or native")),
            };
            if name == "all" {
                sw.modes = [mode; 9];
            } else {
                let s = System::from_name(name).ok_or_else(|| format!("`{name}`: unknown system"))?;
                sw.set(s, mode);
            }
        }
        Ok(sw)
    }

    /// `SOR_NATIVE`, or all-GS when unset. A bad value is reported and
    /// ignored, so a typo never changes what the game draws.
    pub fn from_env() -> Switches {
        match sor_fast::env::var("SOR_NATIVE") {
            Ok(v) => Switches::parse(&v).unwrap_or_else(|e| {
                eprintln!("native: SOR_NATIVE ignored: {e}");
                Switches::default()
            }),
            Err(_) => Switches::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_modes() {
        let sw = Switches::parse("all:shadow, hud:native,model:gs").unwrap();
        assert_eq!(sw.get(System::Hud), Mode::Native);
        assert_eq!(sw.get(System::Model), Mode::Gs);
        assert_eq!(sw.get(System::Post), Mode::Shadow);
        assert!(Switches::parse("hud").is_err());
        assert!(Switches::parse("nope:native").is_err());
        assert!(!Switches::default().any());
    }

    #[test]
    fn names_round_trip() {
        for s in System::ALL {
            assert_eq!(System::from_name(s.name()), Some(s));
        }
    }
}
