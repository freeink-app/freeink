use crate::state::{ActiveTool, FreeInkApp, PALETTE};
use crate::ui::tour::mark;
use crate::ui::{bar, chevron, divider, field, motion, muted};
use egui::{vec2, Align2, Button, Color32, FontId, Pos2, RichText, Sense, Stroke, Ui};
use freeink_core::{hsv_to_hex, parse_rgba8, tr, Figure, Language, ShapeKind};

pub fn draw_ribbon(app: &mut FreeInkApp, ctx: &egui::Context) {
    // The row for the text of a Word file is longer. All tools keep one height, or the page would
    // jump.
    let (one_row, names) = match app.word {
        Some(_) => (1115., 1450.),
        None => (880., 1150.),
    };
    let width = ctx.available_rect().width();
    let stacked = width < one_row;
    let labels = width >= names;
    let height = if stacked {
        98.
    } else if labels {
        78.
    } else {
        60.
    };
    let open = !app.is_compact();
    let ease = egui::emath::easing::cubic_out;
    let shown = ctx.animate_bool_with_easing(egui::Id::new("tools_shown"), open, ease);
    if shown == 0. {
        return;
    }
    egui::TopBottomPanel::top("freeink_ribbon")
        .exact_height(height * shown)
        .frame(bar(ctx))
        .show(ctx, |ui| {
            // It slides behind the bar above.
            let mut place = ui.max_rect();
            place.min.y -= height * (1. - shown);
            ui.expand_to_include_rect(ui.max_rect());
            let ui = &mut ui.new_child(egui::UiBuilder::new().max_rect(place));
            if stacked {
                ui.add_space(8.);
                ui.spacing_mut().item_spacing.y = 6.;
                ui.horizontal(|ui| tools(app, ui, false, false));
                let ink = ui.horizontal(|ui| ink_controls(app, ui));
                mark(ui, "Colors", ink.response.rect);
            } else {
                ui.horizontal_centered(|ui| {
                    ui.scope(|ui| tools(app, ui, labels, false));
                    divider(ui);
                    let ink = ui.scope(|ui| ink_controls(app, ui));
                    mark(ui, "Colors", ink.response.rect);
                });
            }
        });
}

/// All tools in the bar at the top. The colors and the width are beside them if that fits into
/// `room`, or else below a button that shows the color. Without `most`, only some tools are there.
pub fn compact_tools(app: &mut FreeInkApp, ui: &mut Ui, room: f32, most: f32) {
    const TOOLS: f32 = 9. * 42.;
    const INK: f32 = 480.;
    let whole = room >= TOOLS + INK;
    let few = most < TOOLS + 42.;
    let width = match (whole, few) {
        (true, _) => TOOLS + INK,
        (_, false) => TOOLS + 42.,
        _ if most < 5. * 42. + 42. => return, // the window is very small
        _ => 6. * 42.,
    };
    let row = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(vec2(width, ui.available_height()), row, |ui| {
        ui.scope(|ui| tools(app, ui, false, few));
        if whole {
            divider(ui);
            let ink = ui.scope(|ui| ink_controls(app, ui));
            mark(ui, "Colors", ink.response.rect);
        } else {
            ink_button(app, ui);
        }
    });
}

/// Shows the color, and opens what is beside the tools in the large toolbar.
fn ink_button(app: &mut FreeInkApp, ui: &mut Ui) {
    let [r, g, b, _] = parse_rgba8(&app.color);
    let edge = Stroke::new(1_f32, ink_edge(ui.visuals()));
    let name = app.t("Color and width");
    let button = crate::ui::icon_button(ui, true, name, |p, c, stroke| {
        p.circle(c - vec2(4., 0.), 8., Color32::from_rgb(r, g, b), edge);
        chevron(p, c + vec2(11., 0.), stroke.color);
    });
    mark(ui, "Colors", button.rect);
    if button.clicked() {
        app.ink_open = !app.ink_open;
    }
    if !app.ink_open {
        return;
    }
    let below = egui::Area::new(egui::Id::new("compact_ink"))
        .order(egui::Order::Middle)
        .pivot(Align2::CENTER_TOP)
        .fixed_pos(button.rect.center_bottom() + vec2(0., 18.))
        .constrain(true);
    below.show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style())
            .inner_margin(10.)
            .show(ui, |ui| {
                ui.set_width((ui.ctx().screen_rect().width() - 40.).min(520.));
                ui.horizontal(|ui| ink_controls(app, ui));
            });
    });
    if app.drawing.is_some() {
        app.ink_open = false; // the page is what counts now
    }
}

/// Under the `+` button that opens it. Each slider shows the colors it leads to.
fn color_window(app: &mut FreeInkApp, ctx: &egui::Context, button: egui::Rect) {
    let mut keep_open = true;
    let title = egui::RichText::new(app.t("Custom color")).font(crate::ui::bold(15.));
    egui::Window::new(title)
        .id(egui::Id::new("custom_color"))
        .open(&mut keep_open)
        .collapsible(false)
        .resizable(false)
        .pivot(Align2::CENTER_TOP)
        .default_pos(button.center_bottom() + vec2(0., 36.))
        .default_width(260.)
        .show(ctx, |ui| {
            let color = |h: f32, s: f32, v: f32| {
                let [r, g, b, _] = parse_rgba8(&hsv_to_hex(h.into(), s.into(), v.into()));
                Color32::from_rgb(r, g, b)
            };
            let names = [app.t("Hue"), app.t("Saturation"), app.t("Brightness")];
            let hex_name = app.t("Hex color");
            let picker = &mut app.color_picker;
            let (h, s, v) = (picker.h, picker.s, picker.v);
            let mut changed = false;
            let mut typed = false;
            egui::Grid::new("custom_color")
                .num_columns(2)
                .spacing([14., 10.])
                .show(ui, |ui| {
                    let [hue, saturation, brightness] = names;
                    ui.label(hue);
                    changed |= color_slider(ui, &mut picker.h, 359., |t| color(t * 359., 1., 1.));
                    ui.end_row();
                    ui.label(saturation);
                    changed |= color_slider(ui, &mut picker.s, 1., |t| color(h, t, v.max(0.4)));
                    ui.end_row();
                    ui.label(brightness);
                    changed |= color_slider(ui, &mut picker.v, 1., |t| color(h, s, t));
                    ui.end_row();
                    ui.label(hex_name);
                    ui.horizontal(|ui| {
                        let hex = egui::TextEdit::singleline(&mut picker.hex_input);
                        typed = field(ui, hex.desired_width(96.)).changed();
                        let size = vec2(ui.available_width(), 34.);
                        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
                        let line = ui.visuals().window_stroke;
                        let fill = color(picker.h, picker.s, picker.v);
                        let inside = egui::StrokeKind::Inside;
                        ui.painter().rect(rect, 8., fill, line, inside);
                    });
                    ui.end_row();
                });
            if changed {
                app.sync_picker_hex();
            }
            if typed {
                let typed = app.color_picker.hex_input.clone();
                app.set_color(&typed);
            }
        });
    if !keep_open {
        app.color_picker.open = false;
    }
}

fn color_slider(ui: &mut Ui, value: &mut f32, max: f32, color: impl Fn(f32) -> Color32) -> bool {
    ui.scope(|ui| {
        ui.spacing_mut().slider_width = 170.;
        ui.spacing_mut().slider_rail_height = 0.;
        ui.spacing_mut().interact_size.y = 22.;
        let w = &mut ui.visuals_mut().widgets;
        for w in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            w.bg_fill = Color32::WHITE;
            w.fg_stroke = Stroke::new(1.5_f32, Color32::from_rgb(35, 49, 72));
        }
        let below = ui.painter().add(egui::Shape::Noop);
        let slider = ui.add(egui::Slider::new(value, 0.0..=max).show_value(false));
        let rail = slider
            .rect
            .shrink2(vec2(5., (slider.rect.height() - 10.) / 2.));
        let mut mesh = egui::Mesh::default();
        for i in 0..=24_u32 {
            let t = i as f32 / 24.;
            let x = rail.left() + rail.width() * t;
            mesh.colored_vertex(Pos2::new(x, rail.top()), color(t));
            mesh.colored_vertex(Pos2::new(x, rail.bottom()), color(t));
            if i > 0 {
                mesh.add_triangle(2 * i - 2, 2 * i - 1, 2 * i);
                mesh.add_triangle(2 * i - 1, 2 * i, 2 * i + 1);
            }
        }
        let end = |at, t| egui::Shape::circle_filled(at, 5., color(t));
        let shapes = vec![
            end(rail.left_center(), 0.),
            end(rail.right_center(), 1.),
            mesh.into(),
        ];
        ui.painter().set(below, egui::Shape::Vec(shapes));
        slider.changed()
    })
    .inner
}

/// Not for tools without lines, and not in a Word file. Says whether it is there.
pub fn dash_button(app: &mut FreeInkApp, ui: &mut Ui) -> bool {
    let lines = matches!(
        app.tool,
        ActiveTool::Pen | ActiveTool::Pencil | ActiveTool::Shape
    );
    let lines = lines || app.tool.is_lasso() && !app.selection.is_empty();
    if !lines || app.word.is_some() {
        return false;
    }
    let dashed = app.dashed;
    let name = app.t("Dashed line");
    let mut button = Button::new("")
        .min_size(vec2(34., 34.))
        .stroke(Stroke::NONE);
    if !dashed {
        button = button.fill(Color32::TRANSPARENT);
    }
    let button = ui.add(button.selected(dashed));
    let color = match dashed {
        true => ui.visuals().hyperlink_color,
        false => ui.visuals().text_color(),
    };
    for x in [-9., -2.5, 4.] {
        let from = button.rect.center() + vec2(x, 0.);
        let line = Stroke::new(2_f32, color);
        ui.painter().line_segment([from, from + vec2(5., 0.)], line);
    }
    button.widget_info(|| {
        let kind = egui::WidgetType::Checkbox;
        egui::WidgetInfo::selected(kind, true, dashed, &name)
    });
    if button.on_hover_text(format!("{name}   D")).clicked() {
        app.toggle_dashes();
    }
    true
}

fn line_kinds(app: &mut FreeInkApp, ui: &mut Ui) {
    for (dashed, name) in [(false, "Solid line"), (true, "Dashed line")] {
        let name = app.t(name);
        if ui.selectable_label(app.dashed == dashed, name).clicked() {
            if app.dashed != dashed {
                app.toggle_dashes();
            }
            ui.close_menu();
        }
    }
}

/// A small line below the entries of a menu.
fn note(ui: &mut Ui, text: String) {
    ui.separator();
    ui.horizontal(|ui| {
        ui.add_space(10.);
        ui.label(RichText::new(text).size(12.).color(muted(ui)));
    });
}

/// The tools. `quick` is for the button that floats over the page: only those to write with.
pub fn tools(app: &mut FreeInkApp, ui: &mut Ui, labels: bool, quick: bool) {
    use ActiveTool::*;
    let (eraser, lasso) = (app.last_eraser, app.last_lasso);
    let lang = app.lang;
    ui.spacing_mut().item_spacing.x = 4.;
    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    let height = if labels { 58. } else { 38. };
    let font = FontId::proportional(12.);
    let below = ui.painter().add(egui::Shape::Noop);
    let mut first = None;
    for (tool, name, shortcut) in [
        (Some(Pen), "Pen", "P"),
        (Some(Pencil), "Pencil", "K"),
        (Some(Highlighter), "Highlighter", "H"),
        (Some(eraser), "Eraser", "E"),
        (Some(lasso), "Lasso", "L"),
        (Some(Shape), "Shapes", "S"),
        (Some(Text), "Text", "T"),
        (Some(Hand), "Pan", "V"),
        (None, "Ruler", "R"),
    ] {
        if quick && matches!(tool, None | Some(Shape | Text | Hand)) {
            continue;
        }
        let label = app.t(name);
        let width = if labels {
            let size = ui
                .painter()
                .layout_no_wrap(label.clone(), font.clone(), Color32::WHITE)
                .size();
            (size.x + 16.).max(55.)
        } else {
            38.
        };
        let is_used = |t: ActiveTool| t == app.tool || t.is_lasso() && app.tool.is_lasso();
        let selected = tool.map_or(app.ruler, is_used);
        let mut button = Button::new("")
            .min_size(vec2(width, height))
            .corner_radius(9)
            .stroke(Stroke::NONE);
        if selected {
            // The mark slides from tool to tool. The ruler can be on beside them.
            let ruler = ui.visuals().selection.bg_fill;
            button = button.fill(tool.map_or(ruler, |_| Color32::TRANSPARENT));
        }
        let resp = match tool {
            // The first click takes a tool, another one opens its menu.
            Some(ObjectEraser | PixelEraser) if tool == Some(app.tool) => {
                egui::menu::menu_custom_button(ui, button, |ui| {
                    crate::ui::roomy_menu(ui);
                    for kind in [ObjectEraser, PixelEraser] {
                        let name = tr(lang, kind.name());
                        if ui.selectable_label(eraser == kind, name).clicked() {
                            app.last_eraser = kind;
                            app.tool = kind;
                            app.selection.clear();
                            ui.close_menu();
                        }
                    }
                    note(ui, tr(lang, "Holding E also uses this eraser"));
                })
                .response
            }
            Some(Pen | Pencil) if tool == Some(app.tool) && app.word.is_none() => {
                egui::menu::menu_custom_button(ui, button, |ui| {
                    crate::ui::roomy_menu(ui);
                    line_kinds(app, ui);
                })
                .response
            }
            Some(Highlighter) if app.tool == Highlighter => {
                egui::menu::menu_custom_button(ui, button, |ui| {
                    crate::ui::roomy_menu(ui);
                    for (follow, name) in [(true, "Snap to text"), (false, "Freely")] {
                        if ui
                            .selectable_label(app.follow_text == follow, tr(lang, name))
                            .clicked()
                        {
                            app.follow_text = follow;
                            ui.close_menu();
                        }
                    }
                })
                .response
            }
            Some(Lasso | SquareLasso) if app.tool.is_lasso() => {
                egui::menu::menu_custom_button(ui, button, |ui| {
                    crate::ui::roomy_menu(ui);
                    for kind in [Lasso, SquareLasso] {
                        let name = tr(lang, kind.name());
                        if ui.selectable_label(lasso == kind, name).clicked() {
                            app.last_lasso = kind;
                            app.tool = kind;
                            ui.close_menu();
                        }
                    }
                    note(ui, tr(lang, "Holding L also uses this selection"));
                })
                .response
            }
            Some(Shape) if app.tool == Shape => {
                egui::menu::menu_custom_button(ui, button, |ui| {
                    if let Some(figure) = figures(ui, app.figure, lang) {
                        app.figure = figure;
                        app.tool = Shape;
                        app.selection.clear();
                        ui.close_menu();
                    }
                    if app.word.is_none() {
                        ui.separator();
                        ui.horizontal(|ui| {
                            crate::ui::roomy_menu(ui);
                            line_kinds(app, ui);
                        });
                    }
                })
                .response
            }
            _ => {
                let resp = ui.add(button);
                if resp.clicked() {
                    if let Some(tool) = tool {
                        app.tool = tool;
                        if !tool.is_lasso() {
                            app.selection.clear();
                        }
                    } else {
                        app.ruler = !app.ruler;
                    }
                }
                resp
            }
        };
        let color = if selected || resp.hovered() {
            ui.visuals().hyperlink_color
        } else {
            ui.visuals().text_color()
        };
        if !quick {
            mark(ui, name, resp.rect);
        }
        let start = *first.get_or_insert(resp.rect);
        if selected && tool.is_some() {
            motion::slide_mark(ui, egui::Id::new(("tool", quick)), below, start, resp.rect);
        }
        let center = resp.rect.center();
        let origin = center - vec2(12., if labels { 21. } else { 12. });
        tool_icon(ui.painter(), origin, tool, color);
        if labels {
            ui.painter().text(
                center + vec2(0., 14.),
                Align2::CENTER_CENTER,
                &label,
                font.clone(),
                color,
            );
        }
        let menus = [
            Highlighter,
            Shape,
            ObjectEraser,
            PixelEraser,
            Lasso,
            SquareLasso,
        ];
        // On a small button it would lie on the pen, and there the dashes are beside the width.
        let has_lines = labels && matches!(tool, Some(Pen | Pencil)) && app.word.is_none();
        if has_lines || tool.is_some_and(|tool| menus.contains(&tool)) {
            let x = if labels {
                center.x + 21.
            } else {
                resp.rect.right() - 6.
            };
            chevron(ui.painter(), Pos2::new(x, origin.y + 3.), color);
        }
        let name = match tool {
            Some(kind @ (ObjectEraser | PixelEraser | SquareLasso)) => app.t(kind.name()),
            Some(Highlighter) if app.follow_text => app.t("Highlighter: snap to text"),
            None => app.t("Ruler: draw straight lines"),
            _ => label,
        };
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, &name)
        });
        resp.on_hover_text(format!("{name}   {shortcut}"));
    }
}

/// The shapes as pictures. Returns the one that was chosen.
fn figures(ui: &mut Ui, current: Figure, lang: Language) -> Option<Figure> {
    let mut chosen = None;
    ui.spacing_mut().item_spacing = vec2(4., 4.);
    for row in Figure::ALL.chunks(5) {
        ui.horizontal(|ui| {
            for &(figure, name) in row {
                let name = tr(lang, name);
                let button = Button::new("").min_size(vec2(46., 42.)).corner_radius(8);
                let button = button.selected(figure == current).stroke(Stroke::NONE);
                let button = ui.add(button);
                button.widget_info(|| {
                    let kind = egui::WidgetType::SelectableLabel;
                    egui::WidgetInfo::selected(kind, true, figure == current, &name)
                });
                // Drawn large and shown small, or the head of an arrow would fill the picture.
                const SMALLER: f32 = 0.42;
                let (w, h) = (
                    62.,
                    if figure == Figure::Known(ShapeKind::Line) {
                        40.
                    } else {
                        50.
                    },
                );
                let line = figure.line((-w / 2., h / 2.), (w / 2., -h / 2.), 3.);
                let line = match figure {
                    Figure::Known(ShapeKind::Line | ShapeKind::Arrow) | Figure::DoubleArrow => line,
                    _ => figure.line((-w / 2., -h / 2.), (w / 2., h / 2.), 3.),
                };
                let place = |(x, y): &(f64, f64)| {
                    button.rect.center() + vec2(*x as f32, *y as f32) * SMALLER
                };
                let ink = Stroke::new(1.5_f32, ui.visuals().text_color());
                let line = line.iter().map(place).collect();
                ui.painter().add(egui::Shape::line(line, ink));
                if button.on_hover_text(name).clicked() {
                    chosen = Some(figure);
                }
            }
        });
    }
    chosen
}

pub fn tool_icon(p: &egui::Painter, origin: Pos2, tool: Option<ActiveTool>, color: Color32) {
    use ActiveTool::*;
    let stroke = Stroke::new(1.65_f32, color);
    let line = |path: &[[i8; 2]]| {
        p.add(egui::Shape::line(
            path.iter()
                .map(|[x, y]| origin + vec2(*x as f32, *y as f32))
                .collect(),
            stroke,
        ));
    };
    match tool {
        Some(Pen) => {
            line(&[
                [3, 21],
                [6, 9],
                [14, 5],
                [19, 10],
                [15, 18],
                [3, 21],
                [10, 14],
            ]);
            line(&[[14, 5], [17, 2], [22, 7], [19, 10]]);
            p.circle_stroke(origin + vec2(11., 13.), 2., stroke);
        }
        Some(Pencil) => {
            line(&[[3, 21], [4, 16], [17, 3], [21, 7], [8, 20], [3, 21]]);
            line(&[[14, 6], [18, 10]]);
            line(&[[4, 16], [8, 20]]);
        }
        Some(Highlighter) => {
            line(&[[15, 2], [5, 12], [12, 19], [22, 9]]);
            line(&[[7, 14], [3, 18], [8, 18], [10, 17]]);
            line(&[[2, 21], [16, 21]]);
        }
        Some(eraser @ (ObjectEraser | PixelEraser)) => {
            // The one that takes whole strokes has a cross.
            if eraser == ObjectEraser {
                line(&[[1, 3], [5, 7]]);
                line(&[[5, 3], [1, 7]]);
            }
            line(&[[7, 20], [2, 15], [14, 3], [21, 10], [11, 20], [7, 20]]);
            line(&[[7, 10], [14, 17]]);
            line(&[[11, 20], [22, 20]]);
        }
        Some(Lasso) => {
            p.add(egui::Shape::ellipse_stroke(
                origin + vec2(12., 10.),
                vec2(9., 6.),
                stroke,
            ));
            p.circle_stroke(origin + vec2(6., 16.), 2.5, stroke);
            line(&[[8, 17], [11, 21], [16, 21], [18, 19]]);
        }
        Some(SquareLasso) => {
            for corner in [
                [[3, 8], [3, 4], [7, 4]],
                [[17, 4], [21, 4], [21, 8]],
                [[21, 16], [21, 20], [17, 20]],
                [[7, 20], [3, 20], [3, 16]],
            ] {
                line(&corner);
            }
            for side in [
                [[10, 4], [14, 4]],
                [[10, 20], [14, 20]],
                [[3, 11], [3, 13]],
                [[21, 11], [21, 13]],
            ] {
                line(&side);
            }
        }
        Some(Shape) => {
            p.circle_stroke(origin + vec2(8., 8.), 5., stroke);
            line(&[[11, 11], [21, 11], [21, 21], [11, 21], [11, 11]]);
        }
        Some(Text) => {
            line(&[[4, 8], [4, 4], [20, 4], [20, 8]]);
            line(&[[12, 4], [12, 20]]);
            line(&[[8, 20], [16, 20]]);
        }
        Some(Hand) => {
            line(&[
                [7, 13],
                [7, 6],
                [9, 5],
                [10, 6],
                [10, 11],
                [10, 3],
                [12, 2],
                [13, 3],
                [13, 11],
                [13, 5],
                [15, 4],
                [16, 5],
                [16, 12],
                [16, 8],
                [18, 7],
                [19, 8],
                [19, 17],
                [16, 21],
                [10, 21],
                [3, 13],
                [4, 11],
                [7, 13],
            ]);
        }
        None => {
            line(&[[2, 16], [16, 2], [22, 8], [8, 22], [2, 16]]);
            for i in [5, 8, 11, 14] {
                line(&[[i, 18 - i], [i + 2, 20 - i]]);
            }
        }
    }
}

/// Visible around black ink in the dark theme and white ink in the light one.
pub fn ink_edge(visuals: &egui::Visuals) -> Color32 {
    if visuals.dark_mode {
        Color32::from_white_alpha(70)
    } else {
        Color32::from_black_alpha(55)
    }
}

/// The eight colors. Returns the one that was chosen.
pub fn palette(app: &FreeInkApp, ui: &mut Ui, current: &str) -> Option<&'static str> {
    ui.spacing_mut().item_spacing.x = 3.;
    let size = if ui.available_width() >= 475. {
        29.
    } else {
        25.
    };
    let mut chosen = None;
    let names = [
        "Black", "Red", "Orange", "Green", "Blue", "Purple", "Pink", "White",
    ];
    for (key, (hex, name)) in (1..).zip(PALETTE.iter().zip(names)) {
        let name = app.t(name);
        let [r, g, b, _] = parse_rgba8(hex);
        let selected = current.eq_ignore_ascii_case(hex);
        let (rect, resp) = ui.allocate_exact_size(vec2(size, 36.), Sense::click());
        let fill = Color32::from_rgb(r, g, b);
        let radius = size * 0.35;
        let edge = ink_edge(ui.visuals());
        ui.painter()
            .circle(rect.center(), radius, fill, Stroke::new(1_f32, edge));
        let around = selected || resp.hovered();
        let around = ui.ctx().animate_bool_responsive(resp.id, around);
        if around > 0. {
            let line = ui.visuals().hyperlink_color.gamma_multiply(around);
            let line = Stroke::new(2_f32, line);
            ui.painter()
                .circle_stroke(rect.center(), radius + 2.5 * around, line);
        }
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, selected, &name)
        });
        if resp
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .on_hover_text(format!("{name}   {key}"))
            .clicked()
        {
            chosen = Some(*hex);
        }
    }
    chosen
}

fn ink_controls(app: &mut FreeInkApp, ui: &mut Ui) {
    if app.word.is_some() && app.tool == ActiveTool::Text {
        return crate::ui::word_bar::word_controls(app, ui);
    }
    if let Some(hex) = palette(app, ui, &app.color) {
        app.pick_color(hex);
    }
    let custom = !PALETTE.contains(&app.color.as_str());
    let [r, g, b, _] = parse_rgba8(&app.color);
    let button = Button::new(if custom { "" } else { "+" })
        .corner_radius(16)
        .min_size(vec2(30., 30.));
    let button = if custom {
        button
            .fill(Color32::from_rgb(r, g, b))
            .stroke(ui.visuals().selection.stroke)
    } else {
        button
    };
    let response = ui.scope(|ui| {
        ui.spacing_mut().interact_size.y = 30.;
        ui.spacing_mut().button_padding = vec2(0., 0.);
        ui.add(button)
    });
    let response = response.inner;
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, true, app.t("Custom color"))
    });
    let button = response.rect;
    if response.on_hover_text(app.t("Custom color")).clicked() {
        app.color_picker.open = !app.color_picker.open;
    }
    if app.color_picker.open {
        color_window(app, ui.ctx(), button);
    }
    divider(ui);
    if app.tool == ActiveTool::Text {
        let (current, width) = (app.font.clone(), ui.available_width() - 74.);
        let width = width.clamp(70., 150.);
        if let Some(font) = crate::ui::fonts::font_menu(app, ui, Some(&current), true, width) {
            app.font = font;
        }
        let label = app.t("Size");
        let (size, limits) = app.tool_size();
        let field = egui::DragValue::new(size)
            .range(limits)
            .speed(0.25)
            .fixed_decimals(0)
            .suffix(" px")
            // An opened file may hold larger letters; showing them must not shrink them.
            .clamp_existing_to_range(false);
        ui.add(field).on_hover_text(label);
        return;
    }
    if dash_button(app, ui) {
        ui.add_space(4.);
    }
    let label = app.t("Width");
    if ui.available_width() > 218. {
        ui.label(&label);
        ui.add_space(6.);
    }
    // The names of the tools are longer with the letters of some computers.
    let number = ui.available_width() >= 125.;
    ui.spacing_mut().slider_width = (ui.available_width() - 84.).clamp(54., 145.);
    ui.spacing_mut().interact_size.y = 20.;
    ui.spacing_mut().button_padding.y = 1.;
    let accent = ui.visuals().hyperlink_color;
    ui.spacing_mut().slider_rail_height = 5.;
    ui.visuals_mut().widgets.inactive.fg_stroke = Stroke::new(2_f32, accent);
    ui.visuals_mut().selection.bg_fill = accent;
    let (size, limits) = app.tool_size();
    let slider = egui::Slider::new(size, limits);
    let slider = slider.suffix(" px").trailing_fill(true);
    ui.add(slider.show_value(number)).on_hover_text(label);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_and_width_fit_at_every_width() {
        let mut app = crate::state::tests::app();
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        for (lang, tool) in [
            (Language::Vi, ActiveTool::Pen),
            (Language::En, ActiveTool::Pen),
            (Language::Vi, ActiveTool::Text),
        ] {
            (app.lang, app.tool) = (lang, tool);
            for width in (620..1800).step_by(20) {
                let size = vec2(width as f32, 600.);
                let screen = egui::Rect::from_min_size(Pos2::ZERO, size);
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| draw_ribbon(&mut app, ctx));
                let id = egui::Id::new(("tour", "Colors"));
                let ink = ctx.data(|d| d.get_temp::<egui::Rect>(id)).unwrap();
                assert!(
                    ink.right() <= size.x - 8.,
                    "{width} {lang:?} {tool:?} {ink:?}"
                );
            }
        }
    }

    #[test]
    fn one_click_takes_a_tool_that_has_a_menu() {
        let mut app = crate::state::tests::app();
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        let frame = |app: &mut FreeInkApp, events| {
            let screen = egui::Rect::from_min_size(Pos2::ZERO, vec2(1420., 600.));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| draw_ribbon(app, ctx));
        };
        frame(&mut app, vec![]);
        for (name, tool) in [
            ("Eraser", ActiveTool::ObjectEraser),
            ("Shapes", ActiveTool::Shape),
            ("Lasso", ActiveTool::Lasso),
        ] {
            let id = egui::Id::new(("tour", name));
            let pos = ctx.data(|d| d.get_temp::<egui::Rect>(id)).unwrap().center();
            frame(&mut app, vec![egui::Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                let click = egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                };
                frame(&mut app, vec![click]);
            }
            assert_eq!(app.tool, tool);
        }
    }
}
