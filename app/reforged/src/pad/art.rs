//! Controller pictures for the PC settings menu, chosen by the connected
//! pad's model, with where each button sits on the picture.
//!
//! The art is community-made line art, not the console makers' own: the
//! DualSense, DualSense Edge and DualShock 4 drawings come from
//! daidr/dualsense-tester (MIT), and the Xbox and Switch Pro ones from the
//! Open Joystick Display project (BSD-style, credit required). Logos are
//! taken out and the art is recoloured to the menu's bronze and gold by
//! tools/controller-art/build.py. Licences and credits are in
//! assets/controllers/CREDITS.txt.

use std::sync::{Mutex, OnceLock};

use gilrs::Button;
use gilrs::Button::*;

/// Which picture to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Model {
    /// No pad connected: the menu draws its own generic pad.
    #[default]
    None,
    DualSense,
    DualSenseEdge,
    DualShock4,
    Xbox,
    SwitchPro,
    /// A pad with no picture of its own: the generic drawing too.
    Other,
}

impl Model {
    /// The model for a pad by USB vendor / product id, falling back on the
    /// pad's layout family.
    pub fn from_ids(vendor: Option<u16>, product: Option<u16>, kind: crate::gamepad::PadKind) -> Model {
        use crate::gamepad::PadKind;
        match (vendor, product) {
            (Some(0x054c), Some(p)) => match super::sony::Model::from_product(p) {
                Some(super::sony::Model::DualSense) => Model::DualSense,
                Some(super::sony::Model::DualSenseEdge) => Model::DualSenseEdge,
                _ => Model::DualShock4,
            },
            (Some(0x045e), _) => Model::Xbox,
            (Some(0x057e), _) => Model::SwitchPro,
            _ => match kind {
                PadKind::Xbox => Model::Xbox,
                PadKind::PlayStation => Model::DualShock4,
                PadKind::Nintendo => Model::SwitchPro,
                PadKind::Other => Model::Other,
            },
        }
    }

    pub fn from_sony(m: super::sony::Model) -> Model {
        match m {
            super::sony::Model::DualSense => Model::DualSense,
            super::sony::Model::DualSenseEdge => Model::DualSenseEdge,
            _ => Model::DualShock4,
        }
    }

    fn png(self) -> Option<(&'static [u8], &'static [(Button, f32, f32, f32)])> {
        Some(match self {
            Model::DualSense => (include_bytes!("../../assets/controllers/dualsense.png"), DUALSENSE),
            Model::DualSenseEdge => (include_bytes!("../../assets/controllers/dualsense_edge.png"), DUALSENSE_EDGE),
            Model::DualShock4 => (include_bytes!("../../assets/controllers/dualshock4.png"), DUALSHOCK4),
            Model::Xbox => (include_bytes!("../../assets/controllers/xbox.png"), XBOX),
            Model::SwitchPro => (include_bytes!("../../assets/controllers/switch_pro.png"), SWITCH_PRO),
            Model::None | Model::Other => return None,
        })
    }
}

/// A picture scaled for drawing: straight-alpha RGBA.
pub struct Picture {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    anchors: &'static [(Button, f32, f32, f32)],
}

impl Picture {
    /// Where `b` sits on the picture, in its pixels: (x, y, radius).
    pub fn anchor(&self, b: Button) -> Option<(f32, f32, f32)> {
        self.anchors
            .iter()
            .find(|a| a.0 == b)
            .map(|&(_, x, y, r)| (x * self.w as f32, y * self.h as f32, r * self.w as f32))
    }
}

struct Full {
    w: u32,
    h: u32,
    rgba: Vec<u8>,
}

fn decode(bytes: &[u8]) -> Option<Full> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let n = (w * h) as usize;
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..n * 4].to_vec(),
        png::ColorType::Rgb => buf[..n * 3].chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf[..n * 2].chunks(2).flat_map(|c| [c[0], c[0], c[0], c[1]]).collect(),
        _ => return None,
    };
    Some(Full { w, h, rgba })
}

/// Box-filters `f` down (or up, by nearest) to `w` pixels wide.
fn resize(f: &Full, w: u32) -> (u32, Vec<u8>) {
    let w = w.max(1);
    let h = ((f.h as u64 * w as u64) / f.w as u64).max(1) as u32;
    let (sx, sy) = (f.w as f32 / w as f32, f.h as f32 / h as f32);
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let y0 = (y as f32 * sy) as u32;
        let y1 = (((y + 1) as f32 * sy).ceil() as u32).clamp(y0 + 1, f.h);
        for x in 0..w {
            let x0 = (x as f32 * sx) as u32;
            let x1 = (((x + 1) as f32 * sx).ceil() as u32).clamp(x0 + 1, f.w);
            // Premultiplied average, so clear pixels don't darken edges.
            let mut acc = [0f32; 4];
            for yy in y0..y1 {
                for xx in x0..x1 {
                    let o = ((yy * f.w + xx) * 4) as usize;
                    let a = f.rgba[o + 3] as f32;
                    for i in 0..3 {
                        acc[i] += f.rgba[o + i] as f32 * a;
                    }
                    acc[3] += a;
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as f32;
            let o = ((y * w + x) * 4) as usize;
            if acc[3] > 0.0 {
                for i in 0..3 {
                    out[o + i] = (acc[i] / acc[3]).round() as u8;
                }
                out[o + 3] = (acc[3] / n).round() as u8;
            }
        }
    }
    (h, out)
}

/// The picture for `model`, `width` pixels wide; `None` when the model
/// has no picture (the menu then draws its generic pad) or it failed to
/// load. The last size asked for is kept, so a still menu costs nothing.
pub fn picture(model: Model, width: u32) -> Option<std::sync::Arc<Picture>> {
    let (bytes, anchors) = model.png()?;
    static FULL: OnceLock<Mutex<Vec<(Model, Option<std::sync::Arc<Full>>)>>> = OnceLock::new();
    static SCALED: OnceLock<Mutex<Option<(Model, u32, std::sync::Arc<Picture>)>>> = OnceLock::new();
    if let Some((m, w, p)) = SCALED.get_or_init(Default::default).lock().ok()?.as_ref() {
        if *m == model && *w == width {
            return Some(p.clone());
        }
    }
    let full = {
        let mut cache = FULL.get_or_init(Default::default).lock().ok()?;
        match cache.iter().find(|c| c.0 == model) {
            Some(c) => c.1.clone(),
            None => {
                let f = decode(bytes).map(std::sync::Arc::new);
                if f.is_none() {
                    eprintln!("reforged: could not load the {model:?} controller picture");
                }
                cache.push((model, f.clone()));
                f
            }
        }
    }?;
    let (h, rgba) = resize(&full, width);
    let p = std::sync::Arc::new(Picture { w: width.max(1), h, rgba, anchors });
    *SCALED.get_or_init(Default::default).lock().ok()? = Some((model, width, p.clone()));
    Some(p)
}

/// dualsense.png, 895 x 713: (button, x, y, radius), as fractions of the width / height (radius: of the width).
const DUALSENSE: &[(Button, f32, f32, f32)] = &[
    (LeftTrigger2, 0.1735, 0.04, 0.0352),
    (RightTrigger2, 0.8269, 0.04, 0.0352),
    (LeftTrigger, 0.1736, 0.175, 0.0667),
    (RightTrigger, 0.8263, 0.1749, 0.0667),
    (DPadUp, 0.1576, 0.3302, 0.0398),
    (DPadDown, 0.1576, 0.47, 0.0394),
    (DPadLeft, 0.1021, 0.3992, 0.0394),
    (DPadRight, 0.213, 0.3992, 0.0394),
    (North, 0.8376, 0.3213, 0.0315),
    (South, 0.8376, 0.4795, 0.0315),
    (West, 0.7745, 0.4004, 0.0315),
    (East, 0.9006, 0.4004, 0.0315),
    (Select, 0.2398, 0.2501, 0.0255),
    (Start, 0.7619, 0.2501, 0.0255),
    (LeftThumb, 0.3133, 0.5931, 0.0515),
    (RightThumb, 0.684, 0.5931, 0.0515),
];

/// dualsense_edge.png, 874 x 662: (button, x, y, radius), as fractions of the width / height (radius: of the width).
const DUALSENSE_EDGE: &[(Button, f32, f32, f32)] = &[
    (LeftTrigger2, 0.2107, 0.0462, 0.0333),
    (RightTrigger2, 0.7943, 0.0462, 0.0333),
    (LeftTrigger, 0.2085, 0.1896, 0.0646),
    (RightTrigger, 0.7908, 0.1896, 0.0646),
    (DPadUp, 0.2107, 0.3393, 0.0329),
    (DPadDown, 0.2111, 0.4564, 0.0329),
    (DPadLeft, 0.1665, 0.3977, 0.0329),
    (DPadRight, 0.2555, 0.398, 0.0329),
    (North, 0.789, 0.3074, 0.0311),
    (South, 0.7894, 0.4883, 0.0311),
    (West, 0.7209, 0.3983, 0.0311),
    (East, 0.8582, 0.399, 0.0311),
    (Select, 0.2829, 0.2521, 0.0292),
    (Start, 0.7167, 0.2515, 0.0296),
    (LeftThumb, 0.3514, 0.5664, 0.0543),
    (RightThumb, 0.6478, 0.5664, 0.0543),
];

/// dualshock4.png, 824 x 626: (button, x, y, radius), as fractions of the width / height (radius: of the width).
const DUALSHOCK4: &[(Button, f32, f32, f32)] = &[
    (LeftTrigger2, 0.1937, 0.0489, 0.0354),
    (RightTrigger2, 0.8052, 0.0489, 0.0354),
    (LeftTrigger, 0.1998, 0.1997, 0.0628),
    (RightTrigger, 0.7994, 0.1997, 0.0628),
    (DPadUp, 0.1983, 0.3658, 0.0349),
    (DPadDown, 0.1983, 0.4871, 0.0349),
    (DPadLeft, 0.152, 0.4266, 0.0349),
    (DPadRight, 0.2446, 0.4263, 0.0349),
    (North, 0.8023, 0.3328, 0.0314),
    (South, 0.8022, 0.5204, 0.0314),
    (West, 0.7308, 0.4268, 0.0314),
    (East, 0.8731, 0.4272, 0.0314),
    (Select, 0.3019, 0.2995, 0.0287),
    (Start, 0.6973, 0.2995, 0.0287),
    (LeftThumb, 0.3449, 0.6003, 0.051),
    (RightThumb, 0.6544, 0.6002, 0.051),
];

/// xbox.png, 875 x 613: (button, x, y, radius), as fractions of the width / height (radius: of the width).
const XBOX: &[(Button, f32, f32, f32)] = &[
    (LeftTrigger2, 0.2565, 0.0181, 0.0288),
    (RightTrigger2, 0.7399, 0.0175, 0.0288),
    (LeftTrigger, 0.2565, 0.099, 0.0288),
    (RightTrigger, 0.7399, 0.0984, 0.0288),
    (DPadUp, 0.3683, 0.4638, 0.0206),
    (DPadDown, 0.3683, 0.6299, 0.0206),
    (DPadLeft, 0.3101, 0.5469, 0.0206),
    (DPadRight, 0.4265, 0.5469, 0.0206),
    (North, 0.769, 0.2007, 0.0342),
    (South, 0.769, 0.401, 0.0342),
    (West, 0.6993, 0.3019, 0.0342),
    (East, 0.8372, 0.3019, 0.0342),
    (Select, 0.4293, 0.299, 0.0243),
    (Start, 0.5795, 0.299, 0.0243),
    (LeftThumb, 0.2392, 0.3013, 0.0987),
    (RightThumb, 0.6383, 0.545, 0.0987),
];

/// switch_pro.png, 831 x 602: (button, x, y, radius), as fractions of the width / height (radius: of the width).
const SWITCH_PRO: &[(Button, f32, f32, f32)] = &[
    (LeftTrigger2, 0.2369, 0.0237, 0.0235),
    (RightTrigger2, 0.7584, 0.0206, 0.0235),
    (LeftTrigger, 0.2369, 0.0736, 0.0235),
    (RightTrigger, 0.7584, 0.0704, 0.0235),
    (DPadUp, 0.3469, 0.4046, 0.0118),
    (DPadDown, 0.3468, 0.5378, 0.0118),
    (DPadLeft, 0.2986, 0.4712, 0.0118),
    (DPadRight, 0.3951, 0.4712, 0.0118),
    (North, 0.7602, 0.1834, 0.0359),
    (South, 0.7602, 0.3672, 0.0359),
    (West, 0.6837, 0.2747, 0.0359),
    (East, 0.8374, 0.2769, 0.0359),
    (Select, 0.3769, 0.1823, 0.0196),
    (Start, 0.6214, 0.1828, 0.0196),
    (LeftThumb, 0.2268, 0.2824, 0.0884),
    (RightThumb, 0.6258, 0.4693, 0.0884),
];
#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Model; 5] = [Model::DualSense, Model::DualSenseEdge, Model::DualShock4, Model::Xbox, Model::SwitchPro];

    #[test]
    fn every_picture_loads_with_every_button() {
        for m in ALL {
            let p = picture(m, 420).unwrap_or_else(|| panic!("{m:?} did not load"));
            assert_eq!(p.w, 420);
            assert!(p.h > 200 && p.h < 420, "{m:?} {}", p.h);
            assert!(p.rgba.chunks(4).any(|c| c[3] > 0));
            for b in [
                South, East, North, West, LeftTrigger, LeftTrigger2, RightTrigger, RightTrigger2, Select, Start,
                LeftThumb, RightThumb, DPadUp, DPadDown, DPadLeft, DPadRight,
            ] {
                let (x, y, r) = p.anchor(b).unwrap_or_else(|| panic!("{m:?} has no {b:?}"));
                assert!((0.0..=420.0).contains(&x) && (-10.0..=p.h as f32).contains(&y) && r > 2.0, "{m:?} {b:?}");
            }
        }
        assert!(picture(Model::None, 420).is_none());
        assert!(picture(Model::Other, 420).is_none());
    }

    #[test]
    fn models_by_id() {
        use crate::gamepad::PadKind;
        assert_eq!(Model::from_ids(Some(0x054c), Some(0x0ce6), PadKind::PlayStation), Model::DualSense);
        assert_eq!(Model::from_ids(Some(0x054c), Some(0x0df2), PadKind::PlayStation), Model::DualSenseEdge);
        assert_eq!(Model::from_ids(Some(0x054c), Some(0x09cc), PadKind::PlayStation), Model::DualShock4);
        assert_eq!(Model::from_ids(Some(0x045e), Some(0x0b12), PadKind::Xbox), Model::Xbox);
        assert_eq!(Model::from_ids(Some(0x057e), Some(0x2009), PadKind::Nintendo), Model::SwitchPro);
        assert_eq!(Model::from_ids(None, None, PadKind::Other), Model::Other);
        assert_eq!(Model::from_ids(Some(0x2dc8), None, PadKind::Xbox), Model::Xbox);
    }
}
