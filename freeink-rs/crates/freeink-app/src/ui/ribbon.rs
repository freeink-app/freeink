use crate::shortcuts::Shortcut;
use crate::state::{ActiveTool, FreeInkApp};
use crate::ui::ink::{ink_button, ink_controls};
use crate::ui::tour::mark;
use crate::ui::{bar, chevron, corner, divider, is_sharp, motion, muted};
use egui::{vec2, Align2, Button, Color32, FontId, Pos2, RichText, Stroke, Ui};
use freeink_core::{tr, Figure, Language, ShapeKind};

/// The letters of the names below the tools.
const NAME: FontId = FontId::proportional(12.);
/// What the colors and the width need beside them, and the text of a Word file.
const INK_PAGE: f32 = 465.;
const INK_WORD: f32 = 805.;

pub fn draw_ribbon(app: &mut FreeInkApp, ctx: &egui::Context) {
    // The row for the text of a Word file is longer. All tools keep one height, or the page would
    // jump.
    let (one_row, ink) = match app.word {
        Some(_) => (1155., INK_WORD),
        None => (920., INK_PAGE),
    };
    let width = ctx.available_rect().width();
    let stacked = width < one_row;
    // Each computer has its own letters, and each language its own names.
    let names = all_tools(app).map(|(_, name, _)| name_width(ctx, app.t(name)) + 4.);
    let labels = width >= names.iter().sum::<f32>() + ink;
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
    const TOOLS: f32 = 10. * 42.;
    const INK: f32 = 480.;
    let whole = room >= TOOLS + INK;
    let few = most < TOOLS + 42.;
    let width = match (whole, few) {
        (true, _) => TOOLS + INK,
        (_, false) => TOOLS + 42.,
        _ if most < 6. * 42. + 42. => return, // the window is very small
        _ => 7. * 42.,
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

/// The name and the shortcut of each tool. The ruler can be on beside the others.
pub fn all_tools(app: &FreeInkApp) -> [(Option<ActiveTool>, &'static str, Shortcut); 10] {
    use ActiveTool::*;
    [
        (Some(Pen), "Pen", Shortcut::Pen),
        (Some(Fountain), "Fountain pen", Shortcut::Fountain),
        (Some(Pencil), "Pencil", Shortcut::Pencil),
        (Some(Highlighter), "Highlighter", Shortcut::Highlighter),
        (Some(app.last_eraser), "Eraser", Shortcut::Eraser),
        (Some(app.last_lasso), "Lasso", Shortcut::Lasso),
        (Some(Shape), "Shapes", Shortcut::Shapes),
        (Some(Text), "Text", Shortcut::Text),
        (Some(Hand), "Pan", Shortcut::Pan),
        (None, "Ruler", Shortcut::Ruler),
    ]
}

/// The width of a button with this name below its picture.
fn name_width(ctx: &egui::Context, name: String) -> f32 {
    let name = ctx.fonts(|f| f.layout_no_wrap(name, NAME, Color32::WHITE));
    (name.size().x + 10.).max(50.)
}

/// The tools. `quick` is for the button that floats over the page: only those to write with.
pub fn tools(app: &mut FreeInkApp, ui: &mut Ui, labels: bool, quick: bool) {
    use ActiveTool::*;
    let (eraser, lasso) = (app.last_eraser, app.last_lasso);
    let lang = app.lang;
    ui.spacing_mut().item_spacing.x = 4.;
    ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    let height = if labels { 58. } else { 38. };
    let below = ui.painter().add(egui::Shape::Noop);
    let mut first = None;
    for (tool, name, shortcut) in all_tools(app) {
        if quick && matches!(tool, None | Some(Shape | Text | Hand)) {
            continue;
        }
        let shortcut = app.letters.get(shortcut);
        let label = app.t(name);
        let width = if labels {
            name_width(ui.ctx(), label.clone())
        } else {
            38.
        };
        let is_used = |t: ActiveTool| t == app.tool || t.is_lasso() && app.tool.is_lasso();
        let selected = tool.map_or(app.ruler, is_used);
        let mut button = Button::new("")
            .min_size(vec2(width, height))
            .corner_radius(corner(ui.visuals(), 9.))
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
                    let text = "Holding {key} also uses this eraser";
                    note(ui, app.tf(text, "key", shortcut));
                })
                .response
            }
            Some(Pen | Fountain | Pencil) if tool == Some(app.tool) && app.word.is_none() => {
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
                    let text = "Holding {key} also uses this selection";
                    note(ui, app.tf(text, "key", shortcut));
                })
                .response
            }
            Some(Shape) if app.tool == Shape => {
                egui::menu::menu_custom_button(ui, button, |ui| {
                    if let Some(figure) = figures(ui, app.figure, lang, 5) {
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
                NAME,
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
        let has_lines =
            labels && matches!(tool, Some(Pen | Fountain | Pencil)) && app.word.is_none();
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

/// The shapes as pictures, in rows. Returns the one that was chosen.
pub fn figures(ui: &mut Ui, current: Figure, lang: Language, columns: usize) -> Option<Figure> {
    let mut chosen = None;
    ui.spacing_mut().item_spacing = vec2(4., 4.);
    let sharp = is_sharp(ui.visuals());
    if sharp {
        // Only pictures, and the chosen one changes black and white.
        let v = ui.visuals_mut();
        v.selection.bg_fill = v.text_color();
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    }
    for row in Figure::ALL.chunks(columns) {
        ui.horizontal(|ui| {
            for &(figure, name) in row {
                let name = tr(lang, name);
                let button = Button::new("")
                    .min_size(vec2(46., 42.))
                    .corner_radius(corner(ui.visuals(), 8.));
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
                let ink = match sharp && figure == current {
                    true => ui.visuals().panel_fill,
                    false => ui.visuals().text_color(),
                };
                let ink = Stroke::new(1.5_f32, ink);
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
        // A nib that points down, with its slit.
        Some(Fountain) => {
            line(&[
                [12, 22],
                [6, 13],
                [8, 6],
                [16, 6],
                [18, 13],
                [12, 22],
                [12, 14],
            ]);
            line(&[[8, 2], [16, 2]]);
            p.circle_stroke(origin + vec2(12., 12.), 1.8, stroke);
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
