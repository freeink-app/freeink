//! The color, the line and the width of the ink, in both toolbars and beside the floating button.

use crate::state::{ActiveTool, FreeInkApp, PALETTE};
use crate::ui::tour::mark;
use crate::ui::{chevron, divider, field};
use egui::{vec2, Align2, Button, Color32, Pos2, Sense, Stroke, Ui};
use freeink_core::{hsv_to_hex, parse_rgba8};

pub fn ink_controls(app: &mut FreeInkApp, ui: &mut Ui) {
    if app.word.is_some() && app.tool == ActiveTool::Text {
        return crate::ui::word_bar::word_controls(app, ui);
    }
    if let Some(hex) = palette(app, ui, &app.color) {
        app.pick_color(hex);
    }
    other_controls(app, ui);
}

/// What is beside the eight colors.
pub fn other_controls(app: &mut FreeInkApp, ui: &mut Ui) {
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
    line_controls(app, ui);
}

/// Whether the line has dashes, and its width.
pub fn line_controls(app: &mut FreeInkApp, ui: &mut Ui) {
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

/// Shows the color, and opens what is beside the tools in the large toolbar.
pub fn ink_button(app: &mut FreeInkApp, ui: &mut Ui) {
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
    if app.ink_open {
        box_below(app, ui, button.rect, |app, ui| {
            ui.set_width(box_width(ui));
            ui.horizontal(|ui| ink_controls(app, ui));
        });
    }
}

/// What the colors and the width need in a box.
pub fn box_width(ui: &Ui) -> f32 {
    (ui.ctx().screen_rect().width() - 40.).min(520.)
}

/// A box below `button` that stays there until somebody draws.
pub fn box_below(
    app: &mut FreeInkApp,
    ui: &Ui,
    button: egui::Rect,
    contents: impl FnOnce(&mut FreeInkApp, &mut Ui),
) {
    let below = egui::Area::new(egui::Id::new("compact_ink"))
        .order(egui::Order::Middle)
        .pivot(Align2::CENTER_TOP)
        .fixed_pos(button.center_bottom() + vec2(0., 18.))
        .constrain_to(ui.ctx().screen_rect().shrink(8.));
    below.show(ui.ctx(), |ui| {
        egui::Frame::popup(ui.style())
            .inner_margin(10.)
            .show(ui, |ui| {
                contents(app, ui);
            });
    });
    if app.drawing.is_some() {
        app.ink_open = false; // the page is what counts now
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

/// Visible around black ink in the dark theme and white ink in the light one.
pub fn ink_edge(visuals: &egui::Visuals) -> Color32 {
    if visuals.dark_mode {
        Color32::from_white_alpha(70)
    } else {
        Color32::from_black_alpha(55)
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
        ActiveTool::Pen | ActiveTool::Fountain | ActiveTool::Pencil | ActiveTool::Shape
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
