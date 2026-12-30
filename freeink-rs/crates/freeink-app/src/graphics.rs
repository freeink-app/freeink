//! What draws the window: the graphics card, or on Windows also the processor. A card with a bad
//! driver can leave the window black, so the choice is a file of its own, which support can also
//! ask for, and not a setting in the library, which opens after the window.

use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu::{Adapter, DeviceType, Surface};
use std::path::Path;
use std::sync::Arc;

const OFF: &str = "no-hardware-acceleration";

pub fn uses_card(data_dir: &Path) -> bool {
    !data_dir.join(OFF).exists()
}

/// For the next start.
pub fn use_card(data_dir: &Path, on: bool) -> std::io::Result<()> {
    let file = data_dir.join(OFF);
    match on {
        true => std::fs::remove_file(file),
        false => std::fs::write(file, ""),
    }
}

pub fn setup(card: bool) -> WgpuSetup {
    let mut setup = WgpuSetupCreateNew::default(); // the fastest card
    if !card {
        setup.native_adapter_selector = Some(Arc::new(without_card));
    }
    setup.into()
}

/// Windows always has a driver that needs no card. Without one, a card is better than no window.
fn without_card(all: &[Adapter], surface: Option<&Surface<'_>>) -> Result<Adapter, String> {
    let fits = |a: &&Adapter| surface.is_none_or(|surface| a.is_surface_supported(surface));
    let is_card = |a: &&Adapter| a.get_info().device_type != DeviceType::Cpu;
    let best = all.iter().filter(fits).min_by_key(is_card);
    best.cloned()
        .ok_or_else(|| "nothing can draw the window".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_can_do_without_the_graphics_card() {
        let dir = std::env::temp_dir().join(format!("freeink-graphics-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(uses_card(&dir));
        use_card(&dir, false).unwrap();
        assert!(!uses_card(&dir));
        use_card(&dir, true).unwrap();
        assert!(uses_card(&dir));
        std::fs::remove_dir_all(dir).unwrap();

        #[cfg(windows)]
        {
            use eframe::wgpu::{Backends, Instance};
            let all = Instance::default().enumerate_adapters(Backends::all());
            let chosen = without_card(&all, None).unwrap().get_info();
            assert_eq!(chosen.device_type, DeviceType::Cpu, "{chosen:?}");
        }
    }
}
