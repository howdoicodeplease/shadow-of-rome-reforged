//! The Shadow of Rome icon for the game, launcher and viewer windows (title
//! bar, taskbar, Alt+Tab). On Windows it is the exe's own icon (group 1,
//! put there by build.rs from assets/shadow-of-rome.ico), so Windows picks
//! the sharp size for each place. Elsewhere: a 64x64 picture of it.

use winit::window::{Icon, WindowAttributes};

/// `attrs` with the Shadow of Rome window and taskbar icons set.
pub fn with_icon(attrs: WindowAttributes) -> WindowAttributes {
    #[cfg(windows)]
    {
        use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
        let small = Icon::from_resource(1, Some(winit::dpi::PhysicalSize::new(16, 16))).ok();
        let big = Icon::from_resource(1, None).ok();
        if small.is_some() || big.is_some() {
            return attrs.with_window_icon(small.or(big.clone())).with_taskbar_icon(big);
        }
    }
    attrs.with_window_icon(png_icon())
}

fn png_icon() -> Option<Icon> {
    let bytes: &[u8] = include_bytes!("../assets/shadow-of-rome-64.png");
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND);
    let mut reader = dec.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return None;
    }
    buf.truncate(info.buffer_size());
    Icon::from_rgba(buf, info.width, info.height).ok()
}

#[cfg(test)]
mod tests {
    #[test]
    fn png_icon_decodes() {
        assert!(super::png_icon().is_some());
    }
}
