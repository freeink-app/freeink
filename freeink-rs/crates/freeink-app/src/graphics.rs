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

    /// Draws on a screen that takes a frame when the card is ready with it. Returns how many turns
    /// of the screen stayed empty, and how much later the pen was read, in ms. No wait is shorter
    /// than a `nap`. Two frames are heavy, as when a page comes into view.
    fn draw(hz: f64, work: f64, card: f64, pause_every: usize, nap: f64) -> (u32, f64) {
        let mut pace = eframe::egui_wgpu::pace::Pace::default();
        let (mut turn, mut free, mut hold, mut empty, mut held) = (0_u32, 0., 0., 0, 0.);
        let frames = 6000;
        for i in 1..=frames {
            let rests = i % pause_every == 0;
            let begin = free + hold + if rests { 0.4 } else { 0. };
            let ready = begin + work;
            let heavy = matches!(i, 600 | 601);
            let card = if heavy { 1.2 / hz } else { card };
            let next = ((ready + card) * hz).ceil() as u32;
            if !rests && !heavy {
                empty += next - turn - 1;
            }
            turn = next;
            // A Mac says that the screen is free a little later every second time.
            free = (f64::from(turn) + 0.14 * f64::from(turn % 2)) / hz;
            hold = pace.hold(ready, free, false);
            held += hold;
            if hold > 0. {
                hold = hold.max(nap);
            }
        }
        (empty, held * 1e3 / frames as f64)
    }

    #[test]
    fn the_pen_is_read_late_but_no_frame_is() {
        // A usual computer: 6 of the 17 ms between two frames are saved, also in short strokes.
        for pause_every in [usize::MAX, 40] {
            let (empty, held) = draw(60., 0.0015, 0.003, pause_every, 0.);
            assert!(empty == 0 && held > 5., "{empty} empty, held {held} ms");
        }
        // After the heavy frames the screen looks half as fast, until the next try.
        let (empty, held) = draw(144., 0.001, 0.001, usize::MAX, 0.);
        assert!(empty < 64 && held > 1.5, "{empty} empty, held {held} ms");
        // The card needs more than half of the time. It gets that after a few tries.
        let (empty, _) = draw(60., 0.0015, 0.012, usize::MAX, 0.);
        assert!((1..24).contains(&empty), "{empty} empty");
        // The same for a system that wakes up too late.
        let (empty, _) = draw(60., 0.0015, 0.003, usize::MAX, 0.016);
        assert!((1..24).contains(&empty), "{empty} empty");
        // Too slow for every turn of the screen anyway: nothing gets worse.
        let (empty, _) = draw(60., 0.0015, 0.02, usize::MAX, 0.);
        assert!(empty <= 6000, "{empty} empty");
    }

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
