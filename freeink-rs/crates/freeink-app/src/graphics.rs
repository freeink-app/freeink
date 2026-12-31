//! What draws the window: the graphics card, or on Windows also the processor. A card with a bad
//! driver can leave the window black, so the choice is a file of its own, which support can also
//! ask for, and not a setting in the library, which opens after the window.

use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu::{Adapter, Backend, DeviceType, Surface};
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
    if cfg!(windows) || !card {
        let choose = move |all: &[Adapter], surface: Option<&Surface<'_>>| {
            let fits = |a: &&Adapter| surface.is_none_or(|surface| a.is_surface_supported(surface));
            let best = all.iter().filter(fits).min_by_key(|a| {
                let info = a.get_info();
                rank(card, info.device_type, info.backend)
            });
            best.cloned()
                .ok_or_else(|| "nothing can draw the window".into())
        };
        setup.native_adapter_selector = Some(Arc::new(choose));
    }
    setup.into()
}

/// The lowest is the best, and the first of those that are the same. Windows always has a driver
/// that needs no card. Without one, a card is better than no window, and the other way round.
///
/// Direct3D 12 tells exactly when the screen takes a frame, so ink waits for one frame at most,
/// which Vulkan does not promise on Windows. It lists the card with the main screen first: on a
/// laptop with two of them, frames of the other one are copied, and that takes longer.
fn rank(card: bool, kind: DeviceType, by: Backend) -> (bool, bool) {
    ((kind != DeviceType::Cpu) != card, by != Backend::Dx12)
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
    fn windows_draws_with_direct3d_on_the_card_of_the_screen() {
        use DeviceType::{Cpu, DiscreteGpu, IntegratedGpu};
        let laptop = [
            (DiscreteGpu, Backend::Vulkan),
            (IntegratedGpu, Backend::Vulkan),
            (Cpu, Backend::Dx12),
            (IntegratedGpu, Backend::Dx12),
            (DiscreteGpu, Backend::Dx12),
        ];
        let best = |card, all: &[(DeviceType, Backend)]| {
            let best = all.iter().min_by_key(|(kind, by)| rank(card, *kind, *by));
            *best.unwrap()
        };
        assert_eq!(best(true, &laptop), (IntegratedGpu, Backend::Dx12));
        assert_eq!(best(false, &laptop), (Cpu, Backend::Dx12));
        // An old card without Direct3D 12, and none at all.
        assert_eq!(best(true, &laptop[..3]), (DiscreteGpu, Backend::Vulkan));
        assert_eq!(best(true, &laptop[2..3]), (Cpu, Backend::Dx12));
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
            let info = all.iter().map(Adapter::get_info);
            let chosen = info.min_by_key(|a| rank(false, a.device_type, a.backend));
            let chosen = chosen.unwrap();
            assert_eq!(chosen.device_type, DeviceType::Cpu, "{chosen:?}");
        }
    }
}
