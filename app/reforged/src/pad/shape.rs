//! Stick and trigger shaping: dead zones, response curves, anti-dead zone
//! and trigger press points. Everything here runs on the host before the
//! values become the PS2 pad's bytes, so the game itself is unchanged.

/// How the dead zone is measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// On the stick's distance from centre: smooth in every direction (the
    /// default, and what most modern games do).
    Radial,
    /// On each axis by itself: easy to hold a straight line, but diagonals
    /// start later.
    Axial,
}

/// How tilt maps to output past the dead zone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Curve {
    /// Output follows tilt.
    Linear,
    /// Gentle near centre, full at the edge (tilt to the power 1.5).
    Smooth,
    /// Fine control near centre (power 2).
    Precise,
    /// Quick off the centre (power 0.6).
    Aggressive,
    /// Any power, 0.3 to 4.
    Custom(f32),
}

impl Curve {
    pub fn power(self) -> f32 {
        match self {
            Curve::Linear => 1.0,
            Curve::Smooth => 1.5,
            Curve::Precise => 2.0,
            Curve::Aggressive => 0.6,
            Curve::Custom(p) => p.clamp(0.3, 4.0),
        }
    }

    pub fn apply(self, v: f32) -> f32 {
        let p = self.power();
        if p == 1.0 {
            v
        } else {
            v.max(0.0).powf(p)
        }
    }

    pub const NAMES: [&'static str; 5] = ["Linear", "Smooth", "Precise", "Aggressive", "Custom"];

    pub fn index(self) -> usize {
        match self {
            Curve::Linear => 0,
            Curve::Smooth => 1,
            Curve::Precise => 2,
            Curve::Aggressive => 3,
            Curve::Custom(_) => 4,
        }
    }

    pub fn from_index(i: usize, custom: f32) -> Curve {
        match i {
            1 => Curve::Smooth,
            2 => Curve::Precise,
            3 => Curve::Aggressive,
            4 => Curve::Custom(custom),
            _ => Curve::Linear,
        }
    }

    pub fn name(self) -> String {
        match self {
            Curve::Custom(p) => format!("{:.2}", p),
            c => Curve::NAMES[c.index()].to_ascii_lowercase(),
        }
    }

    pub fn parse(s: &str) -> Option<Curve> {
        let s = s.trim().to_ascii_lowercase();
        Some(match s.as_str() {
            "linear" => Curve::Linear,
            "smooth" => Curve::Smooth,
            "precise" => Curve::Precise,
            "aggressive" => Curve::Aggressive,
            _ => Curve::Custom(s.parse::<f32>().ok().filter(|p| p.is_finite())?),
        })
    }
}

/// One stick's settings.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stick {
    /// Tilt (0..1) below which the stick reads centred.
    pub inner: f32,
    /// Tilt above which it reads fully tilted.
    pub outer: f32,
    pub shape: Shape,
    pub curve: Curve,
    /// The smallest non-zero output (0..0.9): steps past a dead zone the
    /// game adds of its own, so the slightest push already moves.
    pub anti: f32,
}

impl Default for Stick {
    fn default() -> Self {
        Stick { inner: 0.15, outer: 0.95, shape: Shape::Radial, curve: Curve::Linear, anti: 0.0 }
    }
}

impl Stick {
    /// Shapes a raw reading (-1..1 each axis). The direction is kept; the
    /// result's length is at most 1 on the radial shape.
    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        match self.shape {
            Shape::Radial => {
                let m = (x * x + y * y).sqrt();
                if m <= self.inner || m == 0.0 {
                    return (0.0, 0.0);
                }
                let out = self.out(m);
                (x / m * out, y / m * out)
            }
            Shape::Axial => (self.axis(x), self.axis(y)),
        }
    }

    fn axis(&self, v: f32) -> f32 {
        let a = v.abs();
        if a <= self.inner {
            0.0
        } else {
            self.out(a).copysign(v)
        }
    }

    /// Output size for a tilt past the inner dead zone.
    fn out(&self, m: f32) -> f32 {
        let span = (self.outer - self.inner).max(0.01);
        let t = ((m - self.inner) / span).clamp(0.0, 1.0);
        let c = self.curve.apply(t);
        let anti = self.anti.clamp(0.0, 0.9);
        (anti + (1.0 - anti) * c).min(1.0)
    }
}

/// An analog trigger's press point.
pub fn trigger_pressed(value: f32, threshold: f32) -> bool {
    value >= threshold.clamp(0.02, 1.0)
}

/// 0..1 to a DualShock 2 pressure byte (0 = released, 255 = full).
pub fn pressure(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn radial_rescales_and_keeps_direction() {
        let s = Stick::default();
        assert_eq!(s.apply(0.1, 0.0), (0.0, 0.0));
        let (x, _) = s.apply(0.95, 0.0);
        assert!(close(x, 1.0));
        let (x, y) = s.apply(0.0, -0.55);
        assert_eq!(x, 0.0);
        assert!(close(y, -0.5));
        // The default matches the old radial dead zone exactly.
        let old = crate::gamepad::radial(0.3, 0.4, 0.15, 0.95);
        let new = s.apply(0.3, 0.4);
        assert!(close(old.0, new.0) && close(old.1, new.1));
    }

    #[test]
    fn axial_works_per_axis() {
        let s = Stick { shape: Shape::Axial, ..Stick::default() };
        // A near-straight push keeps no sideways drift.
        let (x, y) = s.apply(0.1, -0.9);
        assert_eq!(x, 0.0);
        assert!(y < -0.9);
    }

    #[test]
    fn curves_and_anti_dead_zone() {
        let s = Stick { curve: Curve::Precise, ..Stick::default() };
        let (x, _) = s.apply(0.55, 0.0); // half way
        assert!(close(x, 0.25));
        let s = Stick { anti: 0.2, ..Stick::default() };
        let (x, _) = s.apply(0.16, 0.0); // just past the dead zone
        assert!(x >= 0.2 && x < 0.22);
        let (x, _) = s.apply(1.0, 0.0);
        assert!(close(x, 1.0));
        assert_eq!(Curve::parse("1.7"), Some(Curve::Custom(1.7)));
        assert_eq!(Curve::parse("smooth"), Some(Curve::Smooth));
        assert_eq!(Curve::parse(Curve::Aggressive.name().as_str()), Some(Curve::Aggressive));
    }

    #[test]
    fn triggers() {
        assert!(!trigger_pressed(0.2, 0.25));
        assert!(trigger_pressed(0.25, 0.25));
        assert_eq!(pressure(0.0), 0);
        assert_eq!(pressure(1.0), 255);
    }
}
