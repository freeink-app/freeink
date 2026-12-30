# egui-wgpu 0.31.1, changed for FreeInk

This is the crate `egui-wgpu` 0.31.1 of [egui](https://github.com/emilk/egui) (MIT, see `LICENSE-MIT`), which shows what egui draws in the window. FreeInk uses it instead of the one from crates.io, through `[patch.crates-io]` in `freeink-rs/Cargo.toml`.

**What is different:** after a frame, `Painter::paint_and_update_textures` in `src/winit.rs` waits at once until the screen can take the next one. The original waits in the middle of the next frame, after egui has read the pen: what it draws is then as old as that wait. This copy then waits a little longer, so that the pen is read as late as possible: `src/pace.rs` says how long, and `graphics.rs` of the app tests it. The app tells it with `pace::HEAVY` when there is no time to wait. The changed places are marked with `FreeInk:`. The table `[lints]` of `Cargo.toml` is gone, everything else is the same.

**With a new version of eframe:** copy the new `egui-wgpu` here, make the same changes, and see that `cargo tree -i egui-wgpu` names this folder. Without the change, everything works, but the ink trails the pen by one or two frames more. It is no longer needed once egui does this itself: [emilk/egui#5037](https://github.com/emilk/egui/issues/5037).
