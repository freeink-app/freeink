use crate::state::{ActiveTool, FreeInkApp, PAGE_MARGIN};
use crate::ui::tour::mark;
use crate::ui::{arrow_button, bar, divider, menu_arrow, menu_title, sign_button, FOOT_HEIGHT};
use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};
use freeink_core::{line_ink, parse_rgba8, Item, ResizeHandle};
use freeink_ink::{dashes, outline, InkTool, RawSample, SmoothingLevel, StrokeStyle};
use freeink_input::{InputSource, PointerEvent, PointerPhase};
use std::time::{Duration, Instant};

mod gesture;
mod marking;
mod ruler;
mod selection;
mod text_box;
mod word_text;

use gesture::pointer_events;
pub use marking::Marking;
pub use ruler::{Ruler, Side};
use selection::SELECTED;
pub use word_text::{word_text_id, WordText};

fn paper_menu(app: &mut FreeInkApp, ui: &mut egui::Ui) {
    let current_tpl = app.current_page().template;
    let paper_label = menu_title(app.t("Paper"));
    let has_paper = app.current_page().pdf.is_none();
    let paper = |ui: &mut egui::Ui| {
        crate::ui::roomy_menu(ui);
        if let Some(paper) = crate::ui::papers(ui, app.lang, Some(current_tpl)) {
            if current_tpl != paper {
                app.push_history();
                app.current_page_mut().template = paper;
                app.mark_changed();
                app.rebuild_page();
            }
            ui.close_menu();
        }
        ui.separator();
        if ui.button(app.t("Apply to all pages")).clicked() {
            app.push_history();
            let pages = app.current_note_mut().pages.iter_mut();
            for p in pages.filter(|p| p.pdf.is_none()) {
                p.template = current_tpl;
            }
            app.mark_changed();
            app.rebuild_all_pages();
            ui.close_menu();
        }
    };
    ui.add_enabled_ui(has_paper, |ui| {
        let button = egui::Button::new(paper_label).stroke(Stroke::NONE);
        let menu = egui::menu::menu_custom_button(ui, button, paper);
        menu_arrow(ui, &menu.response);
    });
}

pub fn draw_canvas_and_status(app: &mut FreeInkApp, ctx: &egui::Context) {
    let fit = draw_status(app, ctx);
    match app.overview {
        Some(_) => crate::ui::overview::draw_overview(app, ctx),
        None => draw_canvas(app, ctx, fit),
    }
}

/// The bar below the page. Returns whether the page should fit into the window.
fn draw_status(app: &mut FreeInkApp, ctx: &egui::Context) -> bool {
    if app.is_bare() {
        return false;
    }
    let mut fit = false;
    egui::TopBottomPanel::bottom("freeink_statusbar")
        .exact_height(FOOT_HEIGHT)
        .frame(bar(ctx))
        .show(ctx, |ui| {
            mark(ui, "Pages", ui.max_rect());
            ui.horizontal_centered(|ui| {
                let compact = ui.available_width() < 630.;
                if compact {
                    ui.spacing_mut().item_spacing.x = 4.;
                    ui.spacing_mut().button_padding.x = 7.;
                }
                let total = app.current_note().pages.len();
                let cur = app.current_page_idx + 1;
                if arrow_button(ui, -1., cur > 1, app.t("Previous page")) {
                    app.turn_to_page(app.current_page_idx - 1);
                }
                let number = if compact {
                    format!("{cur} / {total}")
                } else {
                    format!("{}  {cur} / {total}", app.t("Page"))
                };
                let corners = ui.visuals().widgets.inactive.corner_radius;
                let all = egui::Button::new(number).corner_radius(corners);
                let all = all.selected(app.overview.is_some());
                let hint = format!("{}   G", app.t("Show all pages"));
                if ui.add(all).on_hover_text(hint).clicked() {
                    app.toggle_overview();
                }
                if arrow_button(ui, 1., cur < total, app.t("Next page")) {
                    app.turn_to_page(app.current_page_idx + 1);
                }
                if app.word.is_some() {
                    // The text makes its pages, and the paper is that of Word.
                } else if ui
                    .button(if compact {
                        "+".into()
                    } else {
                        format!("+  {}", app.t("Add page"))
                    })
                    .on_hover_text(app.t("Add page"))
                    .clicked()
                {
                    app.add_page();
                    app.turn_to_page(app.current_note().pages.len() - 1);
                }

                if app.overview.is_some() {
                    return; // its own bar has the rest
                }
                if app.word.is_none() {
                    divider(ui);
                    paper_menu(app, ui);
                }

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    fit = ui.button(app.t("Fit")).clicked();
                    if sign_button(ui, true, true, app.t("Zoom in")) {
                        app.set_zoom(app.zoom + 0.15);
                    }
                    if ui
                        .add(egui::Button::new(format!("{:.0}%", app.zoom * 100.)).frame(false))
                        .on_hover_text("100%")
                        .clicked()
                    {
                        app.set_zoom(1.);
                        app.pan.x = 0.;
                    }
                    if sign_button(ui, false, true, app.t("Zoom out")) {
                        app.set_zoom(app.zoom - 0.15);
                    }
                });
            });
        });
    fit
}

fn draw_canvas(app: &mut FreeInkApp, ctx: &egui::Context, fit: bool) {
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(ctx.style().visuals.faint_bg_color))
        .show(ctx, |ui| {
            let avail = ui.available_rect_before_wrap();
            app.view_size = avail.size();
            mark(ui, "Page", avail);
            if fit {
                let (width, height) = app.page_size(app.current_page_idx);
                app.set_zoom(
                    ((avail.width() - 44.) / width as f32)
                        .min((avail.height() - 44.) / height as f32),
                );
                app.pan.x = 0.;
                app.go_to_page(app.current_page_idx);
            }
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
            let (mut scroll, zoom, space, pointer) = ctx.input(|i| {
                let ctrl = i.modifiers.ctrl || i.modifiers.command;
                let palm = touches.is_some() && fingers.is_none();
                (
                    if ctrl { Vec2::ZERO } else { i.raw_scroll_delta },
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
            let busy = scroll != Vec2::ZERO || zoom != 1. || ctx.input(|i| i.pointer.any_down());
            app.move_page_turn(ctx, busy || app.drawing.is_some());
            let before = (app.pan, app.zoom);
            // Also over the text box, which lies on the page.
            if resp.contains_pointer() {
                let center = fingers.map(|t| t.center_pos).or(pointer);
                app.zoom_at(
                    app.zoom * zoom,
                    center.unwrap_or(avail.center()) - avail.min,
                );
                app.pan += scroll + fingers.map_or(Vec2::ZERO, |t| t.translation_delta);
            }
            if panning && resp.dragged() && fingers.is_none() {
                app.pan += resp.drag_delta();
            }
            let moved = before != (app.pan, app.zoom);
            let wanted = app.pan.y;
            app.clamp_pan();
            if before.1 == app.zoom && wanted != before.0.y {
                app.pull_past_end(app.pan.y.min(before.0.y) - wanted);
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
            // Whole screen pixels keep the page texture sharp.
            let snap = |v: f32| (v * ctx.pixels_per_point()).round() / ctx.pixels_per_point();
            let rect_of = |app: &FreeInkApp, idx: usize| {
                let (width, height) = app.page_size(idx);
                let size = Vec2::new(width as f32, height as f32) * app.zoom;
                let left = snap(origin.x - size.x * 0.5);
                Rect::from_min_size(Pos2::new(left, snap(origin.y + app.page_top(idx))), size)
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
                if sample.phase == PointerPhase::Down {
                    if !accepted {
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
                    // The right button and the other end of the pen have tools of their own.
                    let own = match sample.right_button {
                        true => Some(app.right_tool),
                        false => sample.eraser_tip.then_some(app.last_eraser),
                    };
                    app.own_tool = None;
                    let free = fingers.is_none() && !popup_open && on_canvas && !in_text;
                    if free && app.on_ruler(pos, avail) {
                        app.hold_ruler(pos, avail);
                        app.drawing = Some(sample.source);
                        sampled = true;
                        continue;
                    }
                    if (moving && own.is_none()) || popup_open || !on_canvas || in_text {
                        continue;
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
                    if typed || hold(app) {
                        app.gesture_tool = ActiveTool::Lasso;
                        app.drawing = Some(sample.source);
                        continue;
                    }
                    app.own_tool = own;
                    app.gesture_tool = own.unwrap_or(app.tool);
                    if app.gesture_tool == ActiveTool::Text && app.word.is_none() {
                        continue;
                    }
                    app.commit_text_edit();
                    let page = rect_of(app, app.current_page_idx).min;
                    app.ruler_side = app.side_at(pos, avail, page);
                    app.straight = ctx.input(|i| i.modifiers.shift);
                    app.drawing = Some(sample.source);
                }
                if app.drawing != Some(sample.source) {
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
                    app.finish_gesture(ctx);
                }
            }
            let by = Instant::now() + Duration::from_millis(8);
            let moving = moved || app.page_turn.is_some();
            app.prepare_page(ctx, app.current_page_idx, by, moving);
            if let Some(buf) = app.live_stroke.as_ref().filter(|_| sampled) {
                let w_start = Instant::now();
                let pts = buf.wet_points();
                let style = StrokeStyle {
                    tool: app.live_tool,
                    width: app.width,
                    smoothing: app.smoothing,
                    dashed: app.dashes() && app.live_tool != InkTool::Highlighter,
                    ..StrokeStyle::default()
                };
                let tpl = app.current_page().template;
                if let Some(view) = app.views.get_mut(&app.current_page_idx) {
                    if let Some(rect) = view.surface.paint_wet(&pts, style, &app.color, tpl) {
                        view.upload(ctx, rect);
                    }
                }
                app.wet_draw_us = w_start.elapsed().as_micros();
            }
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
            if resp.hovered() {
                ctx.set_cursor_icon(match app.tool {
                    _ if turns || panning => egui::CursorIcon::Grab,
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
                    _ => egui::CursorIcon::Crosshair,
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

            // Render the pages in view, get those ready that are less than a screen away, and free
            // the rest: zoomed in, a page takes over 100 MB.
            let first = app.page_at(0.);
            let last = app.page_at(avail.height());
            let near = app.page_at(-avail.height())..=app.page_at(avail.height() * 2.);
            app.show_word_pages(*near.start()..near.end() + 1);
            let current = app.current_page_idx;
            app.views
                .retain(|idx, _| near.contains(idx) || *idx == current);
            let painter = ui.painter();
            let shadow = egui::epaint::Shadow {
                offset: [0, 4],
                blur: 18,
                spread: 1,
                color: Color32::from_black_alpha(30),
            };
            let mut drawn = false;
            for idx in first..=last {
                drawn |= app.prepare_page(ctx, idx, by, moving);
                let rect = rect_of(app, idx);
                painter.add(shadow.as_shape(rect, 2.));
                let view = &app.views[&idx];
                if let Some(tex) = &view.texture {
                    let exact = tex.size_vec2() / ctx.pixels_per_point();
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
            if app.drawing.is_none()
                && (drawn || near.into_iter().any(|i| app.prepare_spare_page(ctx, i)))
            {
                ctx.request_repaint();
            }

            // What the pixel eraser will take away
            if let Some(last) = app.live_erase_pts.last() {
                let at = |p: &RawSample| {
                    page_rect.left_top() + Vec2::new(p.x as f32, p.y as f32) * app.zoom
                };
                let size = app.eraser_width as f32 * app.zoom;
                let path: Vec<Pos2> = app.live_erase_pts.iter().map(at).collect();
                let shade = Color32::from_rgba_premultiplied(60, 67, 80, 110);
                painter.add(egui::Shape::line(path, Stroke::new(size, shade)));
                let edge = Stroke::new(1.5_f32, Color32::from_rgb(91, 108, 134));
                painter.circle_stroke(at(last), size / 2.0, edge);
            }

            app.draw_marking(&painter.with_clip_rect(avail), rect_of);

            // Live shape preview
            if let Some(((x, y), (x2, y2))) = app.live_shape {
                let at = |x: f64, y: f64| {
                    page_rect.left_top() + Vec2::new(x as f32, y as f32) * app.zoom
                };
                let [red, green, blue, _] = parse_rgba8(&app.color);
                let color = Color32::from_rgb(red, green, blue);
                let stroke = Stroke::new(app.width as f32 * app.zoom, color);
                let line = app.figure.line((x, y), (x2, y2), app.width);
                let mut parts = vec![line.iter().map(|&(x, y)| at(x, y)).collect()];
                let ink = line_ink(None, &line, &app.color, app.width);
                if let Item::Stroke { points, .. } = ink {
                    if app.dashes() {
                        let style = StrokeStyle {
                            width: app.width,
                            smoothing: SmoothingLevel::Off,
                            ..StrokeStyle::default()
                        };
                        let dashes = dashes(&outline(&points, &style).points, &style);
                        let dashes = dashes.iter();
                        parts = dashes
                            .map(|dash| dash.iter().map(|p| at(p.x, p.y)).collect())
                            .collect();
                    }
                }
                for part in parts {
                    painter.add(egui::Shape::line(part, stroke));
                }
            }

            let keeps_selection = match app.tool {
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

            crate::ui::float::draw_float(app, ctx, avail);
            if let Some(tool) = app.passing_tool() {
                draw_tool_name(ui, tool, &app.t(tool.name()), app.hand_at(ctx), avail);
            }

            // Performance HUD
            if app.show_hud {
                egui::Area::new(egui::Id::new("perf_hud"))
                    .fixed_pos(avail.left_top() + Vec2::new(14.0, 14.0))
                    .show(ctx, |ui| {
                        egui::Frame::popup(ui.style()).show(ui, |ui| {
                            ui.monospace(format!("Frame: {:5.2} ms", app.frame_ms));
                            ui.monospace(format!("Wet:   {:5} us", app.wet_draw_us));
                            ui.monospace(format!("Input: {:5.1} Hz", app.input_hz));
                            ui.monospace(format!("Pages: {:5}", app.views.len()));
                            if let Some(s) = app.last_sample {
                                let tip = if s.eraser_tip { " eraser" } else { "" };
                                ui.monospace(format!("From:  {:?}{tip}", s.source));
                                ui.monospace(format!("Force: {:5.2}", s.pressure));
                                ui.monospace(format!("Tilt:  {:.0}, {:.0}", s.tilt_x, s.tilt_y));
                            }
                        });
                    });
            }
        });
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
    let room = Rect::from_min_max(avail.min, avail.max - size);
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
