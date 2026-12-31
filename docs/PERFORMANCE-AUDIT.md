# Performance and reliability checks

This document covers the native FreeInk app. The [Electron audit](https://github.com/freeink-app/freeink/blob/v1.1.1/PERFORMANCE-AUDIT.md) records earlier canvas, worker and IndexedDB changes. Its V8 benchmark numbers apply only to that implementation.

## Measurements

The [Performance page](https://freeink.huythedev.com/performance.html) compares released versions from 0.2.0 on. Its numbers live in one file, [`performance.json` on `gh-pages`](https://github.com/freeink-app/freeink/blob/gh-pages/performance.json), with every single result. Do not copy them into other documents.

To measure a release, on a Mac with Apple silicon, Rust, Node 22 and the GitHub CLI:

```sh
node bench/run.mjs <work folder> <checkout of gh-pages>/performance.json 1.47.0
```

It takes the versions from their tags and leaves this checkout and your own notes alone. One version needs about 5 minutes and 3 GB in the work folder. Compare only results from the same computer. The first version takes longer, because it also gets 1.0.1, whose PDF reader checks the exported text.

| File | What it does |
| --- | --- |
| [run.mjs](../bench/run.mjs) | Runs three rounds, every second one backwards, and writes the results. Measures the start, memory and idle processor of the released app, without a network so that it cannot update itself. |
| [screen.swift](../bench/screen.swift) | Makes macOS open these windows on a screen with 60 Hz, where all versions were measured. On another one, start, memory and pictures a second differ. |
| [workload.mjs](../bench/workload.mjs) | The handwriting, the worksheet and the two PDFs that every version gets. |
| [prepare.mjs](../bench/prepare.mjs) | Builds a version from its tag, together with the two files below. |
| [native.rs](../bench/native.rs) | Works in a native version with input events, frame by frame and without a window. `@since` marks what older versions do not have. |
| [live.rs](../bench/live.rs) | Scrolls and writes in the real window and counts its frames. |
| [web.mjs](../bench/web.mjs) | Does the same in the Electron versions, with real mouse, wheel and key events. |

When a change breaks `native.rs`, put the new way behind `@since` and keep the old versions working. How the times of the two kinds compare, and what they leave out, is under [How it was measured](https://freeink.huythedev.com/performance.html#method).

## Native behavior to preserve

| Area | Implementation | Regression to watch for |
| --- | --- | --- |
| [Long notebooks](../freeink-rs/crates/freeink-app/src/canvas.rs) | Keep the current page and three screens of pages centered on the predicted next frame. Look up page positions by binary search. Empty pages with matching paper share one picture until edited. | Texture memory growing with every page visited |
| [Partly erased things](../freeink-rs/crates/freeink-render/src/draw.rs) | Draw them on a layer of their own size, then put that on the page. | A layer as large as the page for each of them |
| [Eraser marks](../freeink-rs/crates/freeink-render/src/eraser.rs) | Draw each mark once and use its picture for every line that it went over. | Drawing the mark again for each line |
| [Pages full of ink](../freeink-rs/crates/freeink-render/src/bands.rs) | Cut the rows with ink into bands for all processor cores, and draw all strokes in a row at once. Pencil, highlighter and erased ink get a layer of their own size before. The cores take the next piece when they are done, because some are three times as fast as others. | One core for the whole page, or equal shares, which wait for the slowest core |
| [Pages out of view](../freeink-rs/crates/freeink-app/src/canvas.rs) | Start with the nearest page in the direction of travel. Work on one spare page for about 2 ms, or 4 ms when the next screen is less than six frames away. Skip this work in a frame that drew a visible page. | Opening a note draws its second page, too, before the first one shows |
| [Pages that scroll into view](../freeink-rs/crates/freeink-app/src/state/pages.rs) | Prepare each page once per frame. Allow 4 ms in motion or 8 ms at rest. Check the shared deadline every 64 strokes, dropping to 32 with less than 2 ms left. The next frames add the rest. After zooming, the old picture stays until the new one is whole. An edit, a new line, or a page that did not move, is drawn at once. | A part of the new picture put into the old one of another size, which ends the app; a frame that waits for a whole page: 28 ms for 1,600 strokes, twice that for two pages |
| [Notes in memory](../freeink-rs/crates/freeink-io/src/storage.rs) | A page is read while the next one comes from the disk, and its text is dropped at once. A point of ink takes 40 bytes and its list no spare room. | The text of a whole notebook in memory, or a larger `RawSample`: a full notebook of 200 pages has two million |
| [Large files](../freeink-rs/crates/freeink-io/src/) | Ink for a PDF, and the pages of a `.freeink` file, are written and checked on all cores. Linked file checks and update checks read 64 KiB at a time. | A long export on one core, or keeping the ink of closed notes in memory after a backup |
| [Mouse wheel](../freeink-rs/crates/freeink-app/src/state/pages.rs) | Carry velocity across notches with a critically damped spring. Every notch gets the same one, 90% in 150 ms: one that followed the rhythm of the hand (1.39.1 to 1.42.0) jerked, because no hand turns evenly. Move by the time that the screen shows a frame (`Beat` in `ui/motion.rs`), not by the measured one, which is up to 40% off. A frame that takes more than three turns of the screen counts with its whole time, or the page falls behind and goes on after the fingers stop. Limit late frames to 1/30 s for a wheel, but not for a touchpad, whose way is already made, and pause one frame on vertical reversal. On Windows a notch goes as many lines as its settings say, 100 points for three as in Chrome, and a part of a notch goes that part of it: it comes from a fine wheel or an older touchpad. Only with "Compatible" in the settings does it go 40 points for a notch, because a precision touchpad, which then looks the same, would run ahead of the fingers. Round the scroll offset once for all sheets so their gaps stay still at fractional display scales. The touchpad of a Mac moves the page directly. Windows reports a touchpad as parts of a step, about every 7 or 15 ms, so some frames get none and some two: the same spring with a stiffer rate evens that out, and a part that happens to be a whole step stays part of the swipe. On swipes recorded on two laptops, spreading each part evenly, playing the parts back by their own times and other rates were no better: less delay always cost more ripple. With "Direct" in the settings, the default since 1.44.1, DirectManipulation gives the way for each frame instead, and the page moves directly as on a Mac. | A gap that changes width, a speed jump at each notch, a brief step backwards or lost wheel distance |
| [Live ink](../freeink-rs/crates/freeink-render/src/surface.rs) | For a stroke covering more than 256 × 256 pixels in area, compare the previous and new ink in 64-pixel runs and upload the rectangle of changed runs. Keep the full stroke bounds for lift and cancellation. | Sending most of a page to the GPU every frame of a diagonal line, or leaving a predicted tip behind |
| [Filling strokes](../freeink-rs/crates/freeink-render/src/fill.rs) | `zeno` computes how much of each pixel the ink covers. tiny-skia looks at four lines in each pixel, which shows as steps along flat strokes. On a Mac with an M-series chip, 300 strokes take 9 ms instead of 45 ms, and 21 ms instead of 91 ms at three times the size. | A joint inside a stroke that is darker than the rest: all parts of a stroke must be put together before they get their color |
| [Graphics on Windows](../freeink-rs/crates/freeink-app/src/graphics.rs) | Direct3D 12 before Vulkan, and the card of the main screen before a faster one. Only Direct3D tells when the screen takes a frame, so just one waits. This follows from the documentation and the code of wgpu and has not been measured on a computer with a card. The window asks the card only for what it uses, and takes memory in blocks of 64 MB instead of 256: on the Windows computers of GitHub, which have no card, FreeInk keeps 336 MB for itself instead of 561. | Advanced info that names Vulkan on a computer with Direct3D 12 |
| [Frames](../freeink-rs/crates/freeink-app/src/main.rs) | Only one frame waits for the screen. On a Mac this keeps 60 frames per second, and shows ink up to 16 ms sooner than two. | A longer queue, or a frame that takes longer than the screen needs |
| [Order of a frame](../freeink-rs/vendor/egui-wgpu/README.md) | Wait for the screen first, then read the pen and draw. egui reads the pen first, so a copy of `egui-wgpu` with this change is in `vendor/`. On a Mac with 60 Hz, ink and scrolling get to the screen after 32 ms instead of 48 ms. | A new version of eframe that no longer uses the copy; a frame that was fetched but never shown, for which Direct3D waits a second |
| [Start of a frame](../freeink-rs/vendor/egui-wgpu/src/pace.rs) | Read the pen as late as the screen allows: the frame is ready after half of the time between two of them. On a Mac with 60 Hz, ink and scrolling get to the screen after 25 ms instead of 32 ms. After three late frames in a few seconds it stops for a while, and also while the page moves, because a page may come into view. Every 64th frame begins at once: only that shows that the screen is faster than the last frames were. | Less than half of the time for the graphics card and the system, a wait after a pause, when nobody knows when the screen comes again, or half of the last time between two frames without another try: after two slow frames, a screen with 120 Hz stayed at 60 frames a second in 1.39.0 |
| [Zoom](../freeink-rs/crates/freeink-app/src/state/pages.rs) | Reuse a valid page texture during zoom. After 150 ms, redraw at the new display scale within the GPU texture limit. | Rebuilding every page for every wheel event, or leaving text blurry after zoom settles |
| [Ink and undo](../freeink-rs/crates/freeink-app/src/state/notes.rs) | Share unchanged pages and items between history snapshots. After a cloud edit, match pages by ID and update only the changed pages in each step. Render the live gesture separately from finished content. | Strokes shifting on pen lift, or undo history copying every point on the page |
| [Local saves](../freeink-rs/crates/freeink-io/src/storage.rs) | Store changed pages in SQLite, one row for each. Pages behind a new or deleted one only get a new number. The text of changed pages is made on all cores, 16 pages at a time. Schedule a save about a second after editing pauses, defer it during a stroke and retry failed saves. | Lost edits on note changes, false success messages, writes during a stroke, or the text of a whole notebook in memory |
| [Small things to remember](../freeink-rs/crates/freeink-io/src/storage.rs) | Which note is open, and the tabs, are written with `remember`, which does not wait for the disk. Lists are saved in a fixed order, so that SQLite sees that nothing changed. | Opening a note waits for the disk three times, 13 ms on a fast one |
| [Word files](../freeink-rs/crates/freeink-word/src/view.rs) | Pictures are texts in the data of the engine. Look for letters only in texts that have some beyond ASCII. The content of a page that comes near takes about 6 ms on a Mac, in long and short files. Nearly all of it is spent in the engine, so only a change there makes it shorter. | Reading many MB of picture data letter by letter: 40 ms for a photo of 8 MB |
| [PDF](../freeink-rs/crates/freeink-io/src/pdf_import.rs) | Retain source pages for export and store PDF data separately from note JSON. | A rotated page exporting with misplaced ink, duplicate source data or flattened text |
| [Release build](../freeink-rs/Cargo.toml) | Compile each library as a whole. The Windows program is 7% smaller (70 instead of 75 MB) and as fast, and the compiled libraries stay in the cache. About half of its code is the Word engine. | Link-time optimization: 8% smaller instead, but 20 more minutes for each build. Other linker settings: less than 1%. A ZIP: the program must run right after the download. Packers such as UPX: the program unpacks itself at each start, and virus scanners distrust it |
| [Printing](../freeink-rs/crates/freeink-app/src/print.rs) | A worker sends the pages, and another one asks the printers. A disconnected worker clears the active job. A Word file is laid out for the printer in a worker, too. | An interrupted Windows job permanently disabling Print |

## Automated checks

Run from `freeink-rs/`. The first command covers the workspace. The remaining commands isolate common regressions.

```sh
cargo test --workspace
cargo test -p freeink-app long_notes_scroll_through_every_page
cargo test -p freeink-app wheel_
cargo test -p freeink-render a_long_stroke_updates_just_the_changed_ink
cargo test -p freeink-app edits_are_saved_after_a_pause_and_undo_shares_items
cargo test -p freeink-app linked_file_changes_are_remembered_after_restart
cargo test -p freeink-app only_the_open_note_is_in_memory
cargo test -p freeink-app page_changes_keep_the_view_and_require_a_complete_note
cargo test -p freeink-io links_and_text_move_with_their_part
cargo test -p freeink-app a_print_job_that_crashed_does_not_block_the_next
cargo test -p freeink-io --test io
cargo test -p freeink-render --test render_pixels
```

For migration issues, run `cargo test -p freeink-app notes_of_the_old_app_move_over_once` and review the [three Windows update tests](GITHUB-RELEASES.md#test-and-publish).

## Checks on real devices

Record the app version, OS, display scaling, pen model, page count and zoom. Use the same test notebook for both builds. Keep a backup and use a copy for destructive checks.

1. Scroll a long notebook from start to end and back. Repeat at high zoom. Record peak memory and memory after returning to the first page.
2. Draw dots, slow diagonal strokes and fast curves with a pen. Check pressure on and off. Cut a line in two, erase one piece, then undo.
3. Type into a note and switch notes immediately. Close and reopen the app. Verify the edit, then check that local autosave and an explicit save to a linked file have the expected results.
4. Mark a point on a rotated PDF page. Export, reopen and compare the ink position with the original. Print a range containing portrait and landscape pages, cancel, then start another job.

Attach repeatable steps and anonymized test files to a [bug report](https://github.com/freeink-app/freeink/issues). Record actual measurements separately from expected behavior.
