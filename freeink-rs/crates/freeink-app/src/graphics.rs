//! What draws the window: the graphics card, or on Windows also the processor. A card with a bad
//! driver can leave the window black, so the choice is a file of its own, which support can also
//! ask for, and not a setting in the library, which opens after the window.

use eframe::egui_wgpu::{WgpuSetup, WgpuSetupCreateNew};
use eframe::wgpu::{Adapter, Backend, DeviceDescriptor, DeviceType, Limits, MemoryHints, Surface};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

const OFF: &str = "no-hardware-acceleration";
/// How often in a row the card failed.
const FAILED: &str = "graphics-card-failed";
/// Then the processor draws. Once can also be a power cut.
const ENOUGH: u32 = 2;
/// A card that fails later than this after the start has only got a new driver, or was taken away.
const SOON: Duration = Duration::from_secs(600);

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

/// Looks whether the card can draw the window. With a bad driver, the app ends before anybody could
/// find the switch in the settings, so it turns itself. Only Windows can draw without a card.
pub struct Watch {
    dir: PathBuf,
    card: bool,
    /// How often in a row it failed before this start.
    before: u32,
    start: Instant,
    /// The card has just been turned off.
    pub gave_up: bool,
}

impl Watch {
    /// Call this right before the window opens. Until it is there, this start counts as failed.
    pub fn begin(dir: &Path) -> Self {
        let before = std::fs::read_to_string(dir.join(FAILED)).unwrap_or_default();
        let before = before.parse().unwrap_or(0);
        let gave_up = before >= ENOUGH && uses_card(dir) && use_card(dir, false).is_ok();
        let watch = Self {
            dir: dir.into(),
            card: uses_card(dir),
            before: if gave_up { 0 } else { before },
            start: Instant::now(),
            gave_up,
        };
        watch.note(watch.before + 1);
        watch
    }

    /// Returns whether the next start will know it.
    fn note(&self, failures: u32) -> bool {
        let file = self.dir.join(FAILED);
        match failures {
            1.. if self.card => std::fs::write(file, failures.to_string()).is_ok(),
            _ => std::fs::remove_file(file).is_ok(),
        }
    }

    /// The window is there.
    pub fn shown(&self) {
        self.note(self.before);
    }

    /// The app ends as it should.
    pub fn closed(&self) {
        self.note(0);
    }

    /// The window cannot be drawn any more. Returns whether to open a new one, but not again and
    /// again.
    pub fn lost(&self) -> bool {
        let soon = self.start.elapsed() < SOON;
        self.note(if soon { self.before + 1 } else { 1 }) || !soon
    }
}

/// There was no window at all. Returns whether the next start can try it with the processor.
pub fn failed(dir: &Path) -> bool {
    uses_card(dir) && std::fs::write(dir.join(FAILED), ENOUGH.to_string()).is_ok()
}

pub fn setup(card: bool) -> WgpuSetup {
    let mut setup = WgpuSetupCreateNew {
        device_descriptor: Arc::new(|a| needs(a.limits().max_texture_dimension_2d)),
        ..Default::default() // the fastest card
    };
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

/// Only what the window uses, or an old card would refuse it: with Direct3D 11.0, a shader has 2
/// storage buffers and not the usual 8, of which the window needs none.
fn needs(largest_picture: u32) -> DeviceDescriptor<'static> {
    DeviceDescriptor {
        required_limits: Limits {
            max_texture_dimension_2d: largest_picture.min(8192),
            ..Limits::downlevel_webgl2_defaults()
        },
        // The usual blocks of 256 MB are for games, and most laptops take them from their memory.
        // A page has about 15 MB.
        memory_hints: MemoryHints::Manual {
            suballocated_device_memory_block_size: 64 << 20..256 << 20,
        },
        ..Default::default()
    }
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
    fn an_old_card_is_enough_for_the_window() {
        // As Windows tells it for a card with Direct3D 11.0, and an even older one.
        let old = Limits {
            max_storage_buffers_per_shader_stage: 2,
            max_storage_textures_per_shader_stage: 2,
            ..Limits::default()
        };
        assert!(needs(16384).required_limits.check_limits(&old));
        let older = Limits {
            max_texture_dimension_2d: 4096,
            ..Limits::downlevel_webgl2_defaults()
        };
        assert!(needs(4096).required_limits.check_limits(&older));
    }

    #[test]
    fn a_card_that_fails_twice_is_not_used_any_more() {
        let dir = std::env::temp_dir().join(format!("freeink-card-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // The driver ends the app before the window is there, but the next start works.
        Watch::begin(&dir);
        let watch = Watch::begin(&dir);
        assert!(watch.card && !watch.gave_up);
        watch.shown();
        watch.closed();
        // The card is lost soon after a start, and the new window has none, either.
        let watch = Watch::begin(&dir);
        watch.shown();
        assert!(watch.lost());
        Watch::begin(&dir);
        let watch = Watch::begin(&dir);
        assert!(watch.gave_up && !uses_card(&dir));
        // The processor cannot draw it, either: no window after the other.
        assert!(!watch.lost() && !failed(&dir));
        let again = Watch::begin(&dir);
        assert!(!again.gave_up);
        // The user turns the card on, and wgpu finds none.
        use_card(&dir, true).unwrap();
        let watch = Watch::begin(&dir);
        assert!(watch.card && !watch.gave_up && failed(&dir));
        assert!(Watch::begin(&dir).gave_up);
        std::fs::remove_dir_all(dir).unwrap();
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
