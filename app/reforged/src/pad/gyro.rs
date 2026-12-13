//! Gyro aim: turns the controller's rotation into camera turn.
//!
//! Follows the usual recipe for good gyro controls: a calibrated sensor
//! with the remaining drift learned while the pad rests, a little
//! smoothing for very small motion only (so slow aiming does not shimmer
//! but fast turns have no lag), and a choice of "local" (the pad's own yaw
//! axis) or "player space" (the turn axis follows gravity, so it works
//! however the pad is held).

/// How the turn axis is chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
    /// The pad's own yaw axis.
    Local,
    /// Yaw around gravity, combining the pad's yaw and roll.
    Player,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GyroSettings {
    /// Camera degrees per degree the pad turns.
    pub sens: f32,
    /// Vertical sensitivity relative to horizontal.
    pub vertical: f32,
    pub invert_x: bool,
    pub invert_y: bool,
    pub space: Space,
    /// Below this speed (degrees a second) motion is smoothed.
    pub smooth_below: f32,
    /// Below this speed motion is scaled down to nothing (hand tremor).
    pub tighten: f32,
}

impl Default for GyroSettings {
    fn default() -> Self {
        GyroSettings {
            sens: 2.0,
            vertical: 1.0,
            invert_x: false,
            invert_y: false,
            space: Space::Player,
            smooth_below: 6.0,
            tighten: 1.0,
        }
    }
}

/// One controller's gyro state.
#[derive(Debug, Clone)]
pub struct Gyro {
    /// Learned drift (degrees a second, pitch / yaw / roll).
    drift: [f32; 3],
    /// How long the pad has been still (seconds).
    still: f32,
    /// Smoothed small motion.
    smooth: [f32; 2],
    /// Gravity direction (unit, the pad's axes), from the accelerometer.
    grav: [f32; 3],
    have_grav: bool,
}

impl Default for Gyro {
    fn default() -> Self {
        Gyro { drift: [0.0; 3], still: 0.0, smooth: [0.0; 2], grav: [0.0, 1.0, 0.0], have_grav: false }
    }
}

impl Gyro {
    /// One sample: `dps` is (pitch, yaw, roll) in degrees a second, `accel`
    /// the raw accelerometer, `dt` seconds since the last sample. Returns
    /// the camera turn for this sample in degrees (right, down positive).
    pub fn sample(&mut self, s: &GyroSettings, dps: [f32; 3], accel: [i16; 3], dt: f32) -> (f32, f32) {
        let dt = dt.clamp(0.0, 0.1);
        // Gravity, low-passed.
        let a = [accel[0] as f32, accel[1] as f32, accel[2] as f32];
        let n = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        if n > 1.0 {
            let k = if self.have_grav { (dt * 4.0).min(1.0) } else { 1.0 };
            for i in 0..3 {
                self.grav[i] += (a[i] / n - self.grav[i]) * k;
            }
            self.have_grav = true;
            let g = (self.grav.iter().map(|v| v * v).sum::<f32>()).sqrt().max(1e-6);
            for v in &mut self.grav {
                *v /= g;
            }
        }
        // Drift: while the pad is near still for a second, learn the bias.
        let raw_speed = (0..3).map(|i| (dps[i] - self.drift[i]).abs()).fold(0.0, f32::max);
        if raw_speed < 4.0 {
            self.still += dt;
            if self.still > 1.0 {
                for i in 0..3 {
                    self.drift[i] += (dps[i] - self.drift[i]) * (dt * 2.0).min(1.0);
                }
            }
        } else {
            self.still = 0.0;
        }
        let g = [dps[0] - self.drift[0], dps[1] - self.drift[1], dps[2] - self.drift[2]];
        // Yaw (turning left positive on the pad) and pitch (nose up positive).
        let yaw = match s.space {
            Space::Local => g[1],
            Space::Player => {
                let world = self.grav[1] * g[1] + self.grav[2] * g[2];
                let local = (g[1] * g[1] + g[2] * g[2]).sqrt();
                world.signum() * (world.abs() * 1.41).min(local)
            }
        };
        let pitch = g[0];
        let mut v = [-yaw, -pitch];
        // Tiered smoothing and tightening by speed.
        let speed = (v[0] * v[0] + v[1] * v[1]).sqrt();
        let direct = if s.smooth_below <= 0.0 { 1.0 } else { (speed / s.smooth_below).clamp(0.0, 1.0) };
        for i in 0..2 {
            self.smooth[i] += (v[i] - self.smooth[i]) * (dt * 30.0).min(1.0);
            v[i] = v[i] * direct + self.smooth[i] * (1.0 - direct);
        }
        if s.tighten > 0.0 && speed < s.tighten {
            let k = speed / s.tighten;
            v[0] *= k;
            v[1] *= k;
        }
        let x = v[0] * s.sens * dt * if s.invert_x { -1.0 } else { 1.0 };
        let y = v[1] * s.sens * s.vertical * dt * if s.invert_y { -1.0 } else { 1.0 };
        (x, y)
    }

    /// Forgets smoothing (after a pause or a switch of pad).
    pub fn reset_motion(&mut self) {
        self.smooth = [0.0; 2];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLAT: [i16; 3] = [0, 8192, 0];

    #[test]
    fn turning_left_turns_the_camera_left() {
        let s = GyroSettings::default();
        let mut g = Gyro::default();
        let mut x = 0.0;
        for _ in 0..250 {
            x += g.sample(&s, [0.0, 90.0, 0.0], FLAT, 0.004).0;
        }
        // One second at 90 degrees a second, sensitivity 2: about 180.
        assert!(x < -170.0 && x > -181.0, "{x}");
    }

    #[test]
    fn learns_drift_while_still() {
        let s = GyroSettings::default();
        let mut g = Gyro::default();
        let mut x = 0.0;
        for i in 0..1500 {
            let d = g.sample(&s, [0.0, 1.5, 0.0], FLAT, 0.004).0;
            if i > 1000 {
                x += d;
            }
        }
        assert!(x.abs() < 0.05, "drift left over: {x}");
    }

    #[test]
    fn player_space_uses_roll_when_the_pad_stands_up() {
        let s = GyroSettings::default();
        let mut g = Gyro::default();
        // Pad held upright: gravity along its z axis; turning around the
        // world's vertical shows up as roll.
        let up = [0, 0, 8192];
        let mut x = 0.0;
        for _ in 0..250 {
            x += g.sample(&s, [0.0, 0.0, 90.0], up, 0.004).0;
        }
        assert!(x < -170.0, "{x}");
        let local = GyroSettings { space: Space::Local, ..s };
        let mut g = Gyro::default();
        let x: f32 = (0..250).map(|_| g.sample(&local, [0.0, 0.0, 90.0], up, 0.004).0).sum();
        assert!(x.abs() < 1.0);
    }

    #[test]
    fn invert_and_tremor() {
        let s = GyroSettings { invert_x: true, ..GyroSettings::default() };
        let mut g = Gyro::default();
        let (x, _) = g.sample(&s, [0.0, 90.0, 0.0], FLAT, 0.01);
        assert!(x > 0.0);
        let mut g = Gyro::default();
        let s = GyroSettings::default();
        let (x, y) = g.sample(&s, [0.2, 0.2, 0.0], FLAT, 0.01);
        assert!(x.abs() < 1e-3 && y.abs() < 1e-3);
    }
}
