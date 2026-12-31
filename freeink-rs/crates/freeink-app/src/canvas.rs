use crate::state::{ActiveTool, ButtonAction, FreeInkApp, PAGE_MARGIN};
use crate::ui::tour::mark;
use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};
use freeink_core::ResizeHandle;
use freeink_input::{Button, InputSource, PointerEvent, PointerPhase};
use std::time::{Duration, Instant};

mod cursor;
mod gesture;
mod live;
mod marking;
mod ruler;
mod selection;
mod text_box;
mod word_text;

pub use cursor::Cursor;
use gesture::{pointer_events, DOUBLE_CLICK_MS, STILL};
pub use marking::Marking;
pub use ruler::{Ruler, Side};
use selection::SELECTED;
pub use word_text::{word_text_id, WordText};

/// The page area, or all pages in its place.
pub fn draw_page_area(app: &mut FreeInkApp, ctx: &egui::Context) {
    let is_busy = match app.overview {
        Some(_) => {
            crate::ui::overview::draw_overview(app, ctx);
            false
        }
        None => draw_canvas(app, ctx),
    };
    if !is_busy && app.prepare_thumb(ctx) {
        ctx.request_repaint();
    }
}

/// Whether a touchpad reports the way of the fingers in points, as on the Mac.
fn is_way(event: &egui::Event) -> bool {
    matches!(event, egui::Event::MouseWheel { unit, .. } if *unit == egui::MouseWheelUnit::Point)
}

/// Whether a wheel turned by a part of a step. That is how Windows reports a touchpad. On the Mac it
/// is a wheel, too.
fn is_part(event: &egui::Event) -> bool {
    let egui::Event::MouseWheel { unit, delta, .. } = event else {
        return false;
    };
    let whole = delta.x.fract() == 0. && delta.y.fract() == 0.;
    *unit != egui::MouseWheelUnit::Point && !whole && !cfg!(target_os = "macos")
}

/// Returns whether it had pages to draw.
fn draw_canvas(app: &mut FreeInkApp, ctx: &egui::Context) -> bool {
    let mut is_busy = false;
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(ctx.style().visuals.faint_bg_color))
        .show(ctx, |ui| {
            let avail = ui.available_rect_before_wrap();
            app.view_size = avail.size();
            mark(ui, "Page", avail);
            let resp = ui.allocate_rect(avail, Sense::click_and_drag());

            // Two fingers move and zoom the page. The first one may have begun to draw just before.
            let touches = ctx.multi_touch();
            let fingers = touches.filter(|t| {
                let pressed = ctx.input(|i| i.pointer.press_start_time());
                let together = pressed.is_none_or(|first| t.start_time - first < 0.3);
                app.palm.accepts_touch(t.start_time * 1000.0) && (app.drawing.is_none() || together)
            });
            if fingers.is_some() && app.drawing == Some(InputSource::Touch) {
                app.discard_gesture();
            }

            // The wheel scrolls. With Ctrl it zooms, and so do two fingers on a touchpad.
            let (mut scroll, way, part, zoom, space, pointer) = ctx.input(|i| {
                let ctrl = i.modifiers.ctrl || i.modifiers.command;
                let palm = touches.is_some() && fingers.is_none();
                (
                    if ctrl { Vec2::ZERO } else { i.raw_scroll_delta },
                    i.events.iter().any(is_way),
                    i.events.iter().any(is_part),
                    if palm { 1.0 } else { i.zoom_delta() },
                    i.key_down(egui::Key::Space),
                    i.pointer.hover_pos(),
                )
            });
            // The wheel turns the ruler below the pointer.
            let turns = zoom == 1. && fingers.is_none() && resp.contains_pointer();
            let turns = turns && pointer.is_some_and(|pos| app.on_ruler(pos, avail));
            if turns {
                app.turn_ruler(std::mem::take(&mut scroll).y);
            }
            let panning = (app.tool == ActiveTool::Hand || space) && app.drawing.is_none();
            // A button may have the hand, too. The next press is free again for the tool.
            let own_hand = app.own_tool == Some(ActiveTool::Hand);
            let grabs = panning || own_hand && ctx.input(|i| i.pointer.any_down());
            let held = zoom != 1. || ctx.input(|i| i.pointer.any_down()) || app.drawing.is_some();
            // A notch goes as far as in other programs, and so does a part of it from a fine wheel or
            // an older touchpad. Whatever follows the fingers does not.
            let touchpad = (part || app.glide.parts) && !app.wheel_is_no_touchpad;
            let is_wheel = !(held || way || touchpad);
            let notch = if is_wheel { app.notch } else { 1. };
            scroll *= notch;
            let time = app.beat.even(ctx.input(|i| i.unstable_dt));
            app.move_page_turn(ctx, time, held || scroll != Vec2::ZERO);
            let before = (app.pan, app.zoom);
            // Also over the text box, which lies on the page.
            if resp.contains_pointer() {
                let center = fingers.map(|t| t.center_pos).or(pointer);
                app.zoom_at(
                    app.zoom * zoom,
                    center.unwrap_or(avail.center()) - avail.min,
                );
                app.pan += fingers.map_or(Vec2::ZERO, |t| t.translation_delta);
            } else {
                scroll = Vec2::ZERO;
            }
            // Fingers on the touchpad of a Mac move the page as if they held it.
            let direct = held || (scroll != Vec2::ZERO && way);
            let step = app.glide(ctx, time, scroll, part, direct);
            app.pan += step;
            // At once, not only when egui is sure that this is no click.
            if grabs && resp.is_pointer_button_down_on() && fingers.is_none() {
                app.pan += ctx.input(|i| match i.pointer.any_pressed() {
                    true => Vec2::ZERO,
                    false => i.pointer.delta(),
                });
            }
            let moved = before != (app.pan, app.zoom);
            let wanted = app.pan.y;
            app.clamp_pan();
            app.glide.pan = app.pan;
            if before.1 == app.zoom && wanted != before.0.y {
                app.pull_past_end((app.pan.y.min(before.0.y) - wanted) / notch);
            }
            // The current page follows scrolling, but never while something is in progress on it.
            if moved && app.drawing.is_none() && app.text_edit.is_none() {
                app.select_page(app.page_at(avail.height() / 2.0));
                ctx.request_repaint();
            }
            app.update_word_text(ui, avail, app.tool == ActiveTool::Text);
            app.room_keys(ui);
            app.receive_pdf_pages();
            app.receive_word_pages(ctx);
            let origin = Pos2::new(
                avail.center().x + app.pan.x,
                avail.top() + PAGE_MARGIN + app.pan.y,
            );
            // Snap the scroll once so adjacent sheets always move by the same pixels.
            let pixels = ctx.pixels_per_point();
            let top = (origin.y * pixels).round();
            let rect_of = |app: &FreeInkApp, idx: usize| {
                let (width, height) = app.page_size(idx);
                let size = Vec2::new(width as f32, height as f32) * app.zoom;
                let left = ((origin.x - size.x * 0.5) * pixels).round();
                let y = top + (app.page_top(idx) * pixels).round();
                Rect::from_min_size(Pos2::new(left, y) / pixels, size)
            };

            // Pointer handling. A press that closes a menu or dialog must not draw.
            let popup_open = ctx.memory(|m| {
                m.areas()
                    .visible_layer_ids()
                    .iter()
                    .any(|l| l.order == egui::Order::Foreground)
            });
            let mut sampled = false;
            for sample in pointer_events(ctx, &app.pen_queue) {
                let accepted = app.palm.should_accept(&sample);
                let pos = Pos2::new(sample.x as f32, sample.y as f32);
                let on_page = |app: &FreeInkApp| {
                    let page = rect_of(app, app.current_page_idx).min;
                    let from = |at: f64, start: f32| (at - f64::from(start)) / f64::from(app.zoom);
                    (from(sample.x, page.x), from(sample.y, page.y))
                };
                app.last_click = (app.last_click).filter(|(at, _)| at.distance(pos) <= STILL);
                if sample.phase == PointerPhase::Down {
                    if !accepted && !app.palm.is_pen_button(&sample) {
                        continue;
                    }
                    let second = app.is_second_click(&sample, pos);
                    if second && app.click_waits {
                        app.discard_gesture(); // the first click was no dot
                    }
                    if !accepted && !second {
                        continue;
                    }
                    app.last_sample = Some(sample);
                    if app.drawing == Some(InputSource::Touch) && sample.source == InputSource::Pen
                    {
                        app.discard_gesture();
                    }
                    if app.drawing.is_some() {
                        app.finish_gesture(ctx); // its release never arrived
                    }
                    let on_canvas = avail.contains(pos)
                        && ctx
                            .layer_id_at(pos)
                            .is_none_or(|layer| layer == ui.layer_id());
                    let typing = app.text_edit.as_ref();
                    let in_text = typing.is_some_and(|t| t.rect.contains(pos));
                    let moving = panning || fingers.is_some();
                    // Two buttons and the other end of the pen have tools of their own.
                    let own = match sample.button {
                        Button::Right => Some(app.right_button),
                        Button::Middle => Some(app.middle_button),
                        Button::Main => {
                            (sample.eraser_tip).then_some(ButtonAction::Tool(app.last_eraser))
                        }
                    };
                    app.own_tool = None;
                    app.second_press = None;
                    let free = fingers.is_none() && !popup_open && on_canvas && !in_text;
                    if second && !free {
                        continue;
                    }
                    let own = if second {
                        Some(app.second_action())
                    } else {
                        own
                    };
                    let own = match own {
                        Some(action @ ButtonAction::Command(_)) => {
                            if free {
                                app.run_button(action);
                                ctx.request_repaint();
                            }
                            continue;
                        }
                        Some(ButtonAction::Tool(tool)) => Some(tool),
                        None => None,
                    };
                    if free && !second && app.on_ruler(pos, avail) {
                        app.hold_ruler(pos, avail);
                        app.drawing = Some(sample.source);
                        sampled = true;
                        continue;
                    }
                    let plain = own.is_none() && !space && fingers.is_none();
                    let caught = plain && app.moves_caught(on_page(app));
                    // A quick click may also end this frame. Pan never starts a drawing.
                    if free && plain && !caught {
                        if let Some(held) = &mut app.held_tool {
                            held.used |= held.tool == app.tool;
                        }
                    }
                    if (moving && own.is_none() && !caught) || popup_open || !on_canvas || in_text {
                        continue;
                    }
                    if second {
                        let (x, y) = on_page(app);
                        app.second_press = Some(PointerEvent { x, y, ..sample });
                    }
                    if own == Some(ActiveTool::Hand) {
                        app.own_tool = own; // it moves the page above, and nothing is drawn
                        continue;
                    }
                    if own.is_none() && !caught {
                        app.back_from_lasso = None; // this tool goes on, what was caught is let go
                    }
                    let hold = |app: &mut FreeInkApp| {
                        let text = app.tool == ActiveTool::Text && own.is_none();
                        text && app.word.is_none() && app.hold_text(pos, on_page(app))
                    };
                    // The frame of the text being typed may lie on the next page.
                    let typed = app.text_edit.is_some() && hold(app);
                    if !typed {
                        // Drawing goes to the page that was pressed.
                        app.select_page(app.page_at(pos.y - avail.top()));
                    }
                    if typed || (!caught && hold(app)) {
                        app.gesture_tool = ActiveTool::Lasso;
                        app.drawing = Some(sample.source);
                        continue;
                    }
                    app.own_tool = own;
                    let lasso = caught.then_some(ActiveTool::Lasso);
                    app.gesture_tool = own.or(lasso).unwrap_or(app.tool);
                    if app.gesture_tool == ActiveTool::Text && app.word.is_none() {
                        continue;
                    }
                    app.commit_text_edit();
                    let page = rect_of(app, app.current_page_idx).min;
                    app.ruler_side = app.side_at(pos, avail, page);
                    app.straight = ctx.input(|i| i.modifiers.shift);
                    app.adds = ctx.input(|i| i.modifiers.command);
                    app.drawing = Some(sample.source);
                    if second {
                        continue;
                    }
                }
                // Until the second press moves, it may be a quick click, which only takes the tool.
                let second = app.second_press.filter(|p| p.source == sample.source);
                if let Some(press) = second {
                    let (x, y) = on_page(app);
                    let way = (x - press.x).hypot(y - press.y) as f32 * app.zoom;
                    let up = sample.phase == PointerPhase::Up;
                    if way <= STILL && sample.phase == PointerPhase::Move {
                        continue;
                    }
                    app.second_press = None;
                    if way <= STILL && up && sample.time_ms - press.time_ms <= DOUBLE_CLICK_MS {
                        app.discard_gesture();
                        app.own_tool = None;
                        app.take_double_tool();
                        ctx.request_repaint(); // the toolbar still shows the tool before
                        continue;
                    }
                    if app.drawing.is_some() {
                        app.tool_sample(press);
                    }
                }
                if app.drawing != Some(sample.source) {
                    continue;
                }
                if app.click_waits {
                    if app.last_click.is_none() {
                        app.finish_gesture(ctx); // it went on, so that was a dot
                    }
                    continue;
                }
                if sample.phase == PointerPhase::Cancel {
                    app.discard_gesture();
                    continue;
                }
                if sample.phase == PointerPhase::Hover {
                    app.finish_gesture(ctx); // the pen left without a release
                    continue;
                }
                app.last_sample = Some(sample);
                if app.drag_ruler(pos, avail) {
                    sampled = true;
                    if sample.phase == PointerPhase::Up {
                        app.finish_gesture(ctx);
                    }
                    continue;
                }
                if let Some(drag) = &mut app.drag {
                    drag.free = ctx.input(|i| i.modifiers.shift);
                }
                let (x, y) = on_page(app);
                if app.gesture_tool == ActiveTool::Text {
                    let down = sample.phase == PointerPhase::Down;
                    let shift = ctx.input(|i| i.modifiers.shift);
                    app.word_pointer((x, y), down, sample.time_ms, shift);
                } else {
                    app.tool_sample(PointerEvent { x, y, ..sample });
                }
                sampled = true;
                if sample.phase == PointerPhase::Up {
                    app.click_waits = app.last_click.is_some();
                    if !app.click_waits {
                        app.finish_gesture(ctx);
                    }
                }
            }
            if app.click_waits {
                let now = ctx.input(|i| i.time) * 1000.;
                let left = app.last_click.map(|(_, at)| at + DOUBLE_CLICK_MS - now);
                match left.filter(|&left| left > 0.) {
                    Some(left) => {
                        ctx.request_repaint_after(Duration::from_secs_f64(left / 1000.));
                    }
                    None => app.finish_gesture(ctx),
                }
            }
            // Keep three screens of pages, centered on the next frame. Shift the window
            // instead of growing it: zoomed in, a page takes over 100 MB.
            let height = avail.height().max(0.);
            let first = app.page_at(0.);
            let last = app.page_at(height);
            let travel = if before.1 == app.zoom {
                app.pan.y - before.0.y
            } else {
                0.
            };
            let lead = (-travel).clamp(-height, height);
            let near = app.page_at(lead - height)..=app.page_at(lead + 2. * height);
            app.show_word_pages(*near.start()..near.end() + 1);
            let current = app.current_page_idx;
            app.views
                .retain(|idx, _| near.contains(idx) || *idx == current);
            let moving = moved || app.page_turn.is_some();
            if moving {
                // It may have to draw a page that comes into view.
                ctx.data_mut(|d| d.insert_temp(eframe::egui_wgpu::pace::HEAVY.into(), true));
            }
            // While scrolling, leave time for the texture upload and the next wheel event.
            let by = Instant::now()
                + if moving {
                    app.page_time / 2
                } else {
                    app.page_time
                };
            let mut drawn = app.prepare_page(ctx, current, by, moving);
            app.draw_live_ink(ctx, sampled);
            app.show_erasing(ctx);
            let page_rect = rect_of(app, app.current_page_idx);

            let hovered = resp
                .hover_pos()
                .filter(|_| app.tool == ActiveTool::Text && app.word.is_none() && !panning);
            let hold = hovered.and_then(|pos| {
                let page = app.page_at(pos.y - avail.top());
                let at = (pos - rect_of(app, page).min) / app.zoom;
                let (id, handle) = app.text_hold(page, pos, (at.x.into(), at.y.into()))?;
                Some((page, id, handle))
            });
            // The pointer of a tool that works on the page comes at the end, above everything.
            let mut own_cursor = false;
            if resp.hovered() {
                let moves = resp.hover_pos().is_some_and(|pos| {
                    let at = (pos - page_rect.min) / app.zoom;
                    let drags = app.back_from_lasso.is_some() && app.drag.is_some();
                    drags || app.drawing.is_none() && app.moves_caught((at.x.into(), at.y.into()))
                });
                ctx.set_cursor_icon(match app.tool {
                    _ if moves && !turns && !space => egui::CursorIcon::Move,
                    _ if turns || grabs => egui::CursorIcon::Grab,
                    ActiveTool::Text if hold.is_some() => {
                        use ResizeHandle::{Ne, Nw, Se, Sw, E, N, S, W};
                        match hold.as_ref().and_then(|(.., handle)| *handle) {
                            Some(Nw | Se) => egui::CursorIcon::ResizeNwSe,
                            Some(Ne | Sw) => egui::CursorIcon::ResizeNeSw,
                            Some(E | W) => egui::CursorIcon::ResizeHorizontal,
                            Some(N | S) => egui::CursorIcon::ResizeVertical,
                            None => egui::CursorIcon::Move,
                        }
                    }
                    ActiveTool::Text => egui::CursorIcon::Text,
                    _ => {
                        own_cursor = !popup_open;
                        egui::CursorIcon::Default
                    }
                });
            }

            if let Some(pos) = resp
                .interact_pointer_pos()
                .filter(|_| app.tool == ActiveTool::Text && app.word.is_none())
                .filter(|_| !panning && !sampled && resp.clicked())
            {
                let px = ((pos.x - page_rect.left()) / app.zoom) as f64;
                let py = ((pos.y - page_rect.top()) / app.zoom) as f64;
                let (width, height) = app.page_size(app.current_page_idx);
                if (0.0..=width).contains(&px) && (0.0..=height).contains(&py) {
                    app.open_text_box(ctx, px, py);
                }
            }

            let painter = ui.painter();
            let shadow = egui::epaint::Shadow {
                offset: [0, 4],
                blur: 18,
                spread: 1,
                color: Color32::from_black_alpha(30),
            };
            // Before all pages, or that of a page would lie on the one above it.
            for idx in first..=last {
                match app.simple {
                    true => crate::ui::paper_edge(painter, rect_of(app, idx)),
                    false => _ = painter.add(shadow.as_shape(rect_of(app, idx), 2.)),
                }
            }
            for idx in first..=last {
                if idx != current {
                    drawn |= app.prepare_page(ctx, idx, by, moving);
                }
                let rect = rect_of(app, idx);
                let view = &app.views[&idx];
                if let Some(tex) = &view.texture {
                    let exact = tex.size_vec2() / pixels;
                    let same = (exact - rect.size()).abs().max_elem() < 1.0;
                    painter.image(
                        tex.id(),
                        Rect::from_min_size(rect.min, if same { exact } else { rect.size() }),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
            }
            // One spare page per frame, but not in one that had to draw a page in view, and never while
            // something is drawn. A hand that moves the page needs the next one, too.
            is_busy = drawn;
            if app.drawing.is_none() {
                // Start with the nearest page in the direction of travel.
                let above = (*near.start()..first).rev();
                let below = last + 1..=*near.end();
                // Spend more of the frame if the next screen is less than six frames away.
                let fast = travel.abs() * 6. > height;
                let by = Instant::now() + Duration::from_millis(if fast { 4 } else { 2 });
                let spare = |i| i != current && app.prepare_spare_page(ctx, i, by);
                is_busy = drawn
                    || if travel > 0. {
                        above.chain(below).any(spare)
                    } else {
                        below.chain(above).any(spare)
                    };
                if is_busy {
                    ctx.request_repaint();
                }
            }

            // How far the pixel eraser reaches
            if let Some(last) = app.live_erase_pts.last() {
                let at = page_rect.left_top() + Vec2::new(last.x as f32, last.y as f32) * app.zoom;
                let edge = Stroke::new(1.5_f32, Color32::from_rgb(91, 108, 134));
                painter.circle_stroke(at, app.eraser_width as f32 * app.zoom / 2.0, edge);
            }

            app.draw_marking(&painter.with_clip_rect(avail), rect_of);

            app.draw_live_shape(painter, page_rect);

            if app.selection.is_empty() || app.back_from_lasso != Some(app.tool) {
                app.back_from_lasso = None;
            }
            let keeps_selection = match app.tool {
                _ if app.back_from_lasso.is_some() => true,
                ActiveTool::Lasso | ActiveTool::SquareLasso | ActiveTool::Hand => true,
                ActiveTool::Text => app.selected_text_item().is_some(),
                _ => false,
            };
            if !keeps_selection {
                app.selection.clear();
            }
            app.draw_selection(ctx, &painter.with_clip_rect(avail), page_rect);
            // A text under the pointer shows that it can be moved.
            let other = |(_, id, _): &(usize, String, _)| !app.selection.contains(id);
            if let Some((page, id, _)) = hold.filter(|h| app.drawing.is_none() && other(h)) {
                let mut items = app.current_note().pages[page].items.iter();
                if let Some(item) = items.find(|it| it.id() == Some(&id)) {
                    let b = app.frame_of(std::slice::from_ref(item), app.bounds(item));
                    let page = rect_of(app, page).min;
                    let at = |x: f64, y: f64| page + Vec2::new(x as f32, y as f32) * app.zoom;
                    let frame = Rect::from_min_max(at(b.x, b.y), at(b.x + b.w, b.y + b.h));
                    let line = Stroke::new(1_f32, SELECTED.gamma_multiply(0.6));
                    let outside = egui::StrokeKind::Outside;
                    let painter = painter.with_clip_rect(avail);
                    painter.rect_stroke(frame, 0., line, outside);
                }
            }

            app.draw_ruler(ui, &painter.with_clip_rect(avail), avail);

            // Lasso preview
            if app.live_lasso.len() >= 2 {
                let pts: Vec<Pos2> = app
                    .live_lasso
                    .iter()
                    .map(|(x, y)| page_rect.left_top() + Vec2::new(*x as f32, *y as f32) * app.zoom)
                    .collect();
                painter.add(egui::Shape::line(
                    pts,
                    Stroke::new(1.5_f32, Color32::from_rgb(0x32, 0x79, 0xd9)),
                ));
            }

            app.show_text_box(ui, avail, page_rect);
            app.draw_word_text(ui, rect_of);

            if let Some(at) = app.hand_at(ctx).filter(|_| own_cursor) {
                let tip = page_rect.left_top() + app.ink_tip * app.zoom;
                let at = app.live_stroke.as_ref().map_or(at, |_| tip);
                let own = app.own_tool.filter(|_| app.drawing.is_some());
                let painter = ui.painter().with_clip_rect(avail);
                let icon = app.show_cursor(&painter, own.unwrap_or(app.tool), at);
                ctx.set_cursor_icon(icon);
            }

            crate::ui::page_bar::draw_page_bar(app, ctx, avail);
            crate::ui::float::draw_float(app, ctx, avail);
            if let Some(tool) = app.passing_tool() {
                draw_tool_name(ui, tool, &app.t(tool.name()), app.hand_at(ctx), avail);
            }

            if app.show_hud {
                app.draw_info(ctx, avail.left_top() + Vec2::new(14.0, 14.0));
            }
        });
    is_busy
}

impl FreeInkApp {
    /// The tool that goes away with its key or button. Its name stands beside the pointer.
    fn passing_tool(&self) -> Option<ActiveTool> {
        let own = self.own_tool.filter(|_| self.drawing.is_some());
        own.or(self.held_tool.map(|held| held.tool))
    }

    /// Where the pen or the mouse is in the window. Not every pen moves the pointer while it draws.
    fn hand_at(&self, ctx: &egui::Context) -> Option<Pos2> {
        let pen = self.last_sample.filter(|_| self.drawing.is_some());
        pen.map(|p| Pos2::new(p.x as f32, p.y as f32))
            .or(ctx.pointer_latest_pos())
    }
}

/// The icon and the name of a tool, above the pointer or at the top of the page area.
fn draw_tool_name(ui: &egui::Ui, tool: ActiveTool, name: &str, at: Option<Pos2>, avail: Rect) {
    let painter = ui.painter().with_clip_rect(avail);
    let font = egui::FontId::proportional(13.);
    let text = painter.layout_no_wrap(name.into(), font, Color32::WHITE);
    let size = Vec2::new(text.size().x + 48., 34.);
    let corner = match at.filter(|&at| avail.contains(at)) {
        Some(at) => at + Vec2::new(18., -18. - size.y),
        None => avail.center_top() + Vec2::new(-size.x / 2., 14.),
    };
    let room = Rect::from_min_max(avail.min, (avail.max - size).max(avail.min));
    let rect = Rect::from_min_size(room.clamp(corner), size);
    painter.rect_filled(rect, 9., Color32::from_rgb(0x26, 0x39, 0x52));
    let icon = rect.left_center() + Vec2::new(8., -12.);
    crate::ui::ribbon::tool_icon(&painter, icon, Some(tool), Color32::WHITE);
    let text_at = Pos2::new(rect.left() + 38., rect.center().y - text.size().y / 2.);
    painter.galley(text_at, text, Color32::WHITE);
}

#[cfg(test)]
mod monkey;
#[cfg(test)]
mod tests;
#[cfg(test)]
pub(crate) mod word_tests;
