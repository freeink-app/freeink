//! The simple layout: one small row, and the rest of the window is the page. The tool in use is a
//! circle in the color of its ink, and another click on it opens all that it can be.

use crate::state::{ActiveTool, FreeInkApp};
use crate::ui::icons::{self, Icon};
use crate::ui::page_bar::{add_button, page_number, paper_button};
use crate::ui::tour::mark;
use crate::ui::{bar, chevron, choices, icon_button, ink, ribbon, topbar};
use egui::{
    vec2, Align, Button, Color32, FontId, Layout, Margin, RichText, Sense, Stroke, Ui, Vec2,
};
use freeink_core::parse_rgba8;

const HEIGHT: f32 = 54.;
const TOOL: f32 = 40.;
const GAP: f32 = 4.;
/// What the tools need, the colors, and the buttons for the pages.
const TOOLS: f32 = 6. * (TOOL + GAP);
const COLORS: f32 = 8. * 32.;
const PAGES: f32 = 150.;

pub fn draw_bar(app: &mut FreeInkApp, ctx: &egui::Context) {
    egui::TopBottomPanel::top("freeink_topbar")
        .exact_height(HEIGHT)
        .frame(bar(ctx).inner_margin(Margin::symmetric(10, 0)))
        .show(ctx, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = GAP;
                topbar::options_menu(app, ui, true);
                if app.full_screen.is_some() {
                    topbar::full_screen_button(app, ui);
                }
                let row = Layout::left_to_right(Align::Center);
                let part = |ui: &mut Ui, width, contents: &mut dyn FnMut(&mut Ui)| {
                    let size = vec2(width, ui.available_height());
                    ui.allocate_ui_with_layout(size, row, contents);
                };
                // What is on the left comes first. Without room for them, the colors are below the tool.
                let room = ui.available_width() - TOOLS;
                // The text of a Word file has its own.
                let colors = room >= COLORS + PAGES + 4. * (TOOL + GAP)
                    && !(app.word.is_some() && app.tool == ActiveTool::Text);
                part(ui, TOOLS, &mut |ui| tools(app, ui, colors));
                if colors {
                    part(ui, COLORS, &mut |ui| {
                        if let Some(hex) = ink::palette(app, ui, &app.color) {
                            app.pick_color(hex);
                        }
                    });
                }
                let room = ui.available_width() - PAGES - 4. * (TOOL + GAP);
                crate::ui::update::update_button(app, ui, room);
                ui.with_layout(row, |ui| note(app, ui));
            });
        });
}

/// What is done with the note: saving, going back, its pages and its name.
fn note(app: &mut FreeInkApp, ui: &mut Ui) {
    if !app.sidebar_open {
        let button = topbar::sidebar_button(app, ui);
        mark(ui, "Notes", button);
    }
    let (state, color, tip) = topbar::saving(app, ui);
    let name = format!("{}: {}\n{tip}", app.t("Save"), app.t(state));
    let save = icon_button(ui, true, name, |p, c, stroke| {
        icons::draw(p, c, Icon::Save, stroke);
        if !matches!(state, "Saved" | "Saving…") {
            p.circle_filled(c + vec2(8., -8.), 4., color);
        }
    });
    mark(ui, "Save", save.rect);
    topbar::save_entries(app, ui, &save);
    topbar::undo_button(app, ui);
    topbar::redo_button(app, ui);
    if ui.available_width() < PAGES {
        return;
    }
    if app.word.is_none() {
        paper_button(app, ui);
        add_button(app, ui);
    }
    page_number(app, ui);
    let room = ui.available_width() - 24.;
    if room >= 90. {
        // In the middle of what is left.
        let width = topbar::title_width(app, ui, TITLE).min(room);
        ui.add_space((room - width) / 2.);
        topbar::title(app, ui, width, TITLE);
    }
}

const TITLE: FontId = FontId::proportional(14.);

/// `colors` says that the colors are beside them.
fn tools(app: &mut FreeInkApp, ui: &mut Ui, colors: bool) {
    use ActiveTool::{Fountain, Hand, Pen, Pencil, Shape, Text};
    for (tool, name, shortcut) in ribbon::all_tools(app) {
        // All pens share one place. The ruler is with the shapes.
        let Some(tool) = tool.filter(|tool| match tool {
            Pen | Fountain | Pencil => *tool == app.last_pen,
            tool => *tool != Hand,
        }) else {
            continue;
        };
        let used = tool == app.tool || tool.is_lasso() && app.tool.is_lasso();
        let (rect, button) = ui.allocate_exact_size(Vec2::splat(TOOL), Sense::click());
        mark(ui, name, rect);
        let has_ink = matches!(
            tool,
            Pen | Fountain | Pencil | ActiveTool::Highlighter | Shape | Text
        );
        let fill = match parse_rgba8(&app.color) {
            [r, g, b, _] if has_ink => Color32::from_rgb(r, g, b),
            _ => ui.visuals().text_color(),
        };
        circle(ui, &button, (tool, used), fill);
        let name = app.t(tool.name());
        button.widget_info(|| {
            egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, used, &name)
        });
        let mut hint = format!("{name}   {}", app.letters.get(shortcut));
        if used {
            hint = format!(
                "{hint}\n{}",
                app.t("Click again for colors, width, and more")
            );
        }
        let button = button.on_hover_cursor(egui::CursorIcon::PointingHand);
        if button.on_hover_text(hint).clicked() {
            app.ink_open = used && !app.ink_open;
            app.tool = tool;
            if !tool.is_lasso() {
                app.selection.clear();
            }
        }
        if used && app.ink_open {
            ink::box_below(app, ui, rect, |app, ui| choices_of_tool(app, ui, colors));
        }
    }
}

/// The picture of a tool. The one in use lies on a circle.
fn circle(ui: &Ui, button: &egui::Response, (tool, used): (ActiveTool, bool), fill: Color32) {
    let (p, visuals, c) = (ui.painter(), ui.visuals(), button.rect.center());
    let radius = TOOL / 2. - 2.;
    if button.hovered() {
        p.circle_filled(c, radius, visuals.widgets.inactive.weak_bg_fill);
    }
    let way = ui.ctx().animate_bool_responsive(button.id, used);
    let edge = Stroke::new(1_f32, ink::ink_edge(visuals));
    if way > 0. {
        p.circle(c, radius * way, fill, edge);
        chevron(p, c + vec2(0., radius + 4.), visuals.text_color());
    }
    let [r, g, b, _] = fill.to_array().map(f32::from);
    let color = match r * 0.3 + g * 0.59 + b * 0.11 {
        _ if !used => visuals.text_color(),
        light if light > 160. => Color32::from_rgb(35, 49, 72),
        _ => Color32::WHITE,
    };
    // A little smaller than in the large toolbar, or the corners would touch the circle.
    ribbon::tool_icon(p, c - vec2(12., 12.), Some(tool), color);
}

/// What the tool in use can be, and its ink.
fn choices_of_tool(app: &mut FreeInkApp, ui: &mut Ui, colors: bool) {
    use ActiveTool::*;
    let lang = app.lang;
    let named = |tool: ActiveTool| (tool, freeink_core::tr(lang, tool.name()));
    ui.label(RichText::new(app.t(app.tool.name())).size(16.));
    match app.tool {
        Pen | Fountain | Pencil => choices(ui, &mut app.tool, [Pen, Fountain, Pencil].map(named)),
        Highlighter => {
            let kinds = [(true, app.t("Snap to text")), (false, app.t("Freely"))];
            choices(ui, &mut app.follow_text, kinds);
        }
        ObjectEraser | PixelEraser => {
            choices(ui, &mut app.tool, [ObjectEraser, PixelEraser].map(named));
            app.last_eraser = app.tool;
            if app.tool == PixelEraser {
                ui.set_width(260.);
                ui.horizontal(|ui| ink::line_controls(app, ui));
            }
            return;
        }
        Lasso | SquareLasso => {
            choices(ui, &mut app.tool, [Lasso, SquareLasso].map(named));
            app.last_lasso = app.tool;
            return;
        }
        Shape => {
            if let Some(figure) = ribbon::figures(ui, app.figure, lang, 10) {
                app.figure = figure;
            }
            let ruler = Button::new(app.t("Ruler: draw straight lines")).selected(app.ruler);
            if ui.add(ruler).clicked() {
                app.ruler = !app.ruler;
            }
        }
        Text | Hand => {}
    }
    ui.add_space(4.);
    if colors {
        ui.set_width(330.);
        ui.horizontal(|ui| ink::other_controls(app, ui));
    } else {
        ui.set_width(ink::box_width(ui));
        ui.horizontal(|ui| ink::ink_controls(app, ui));
    }
}

#[cfg(test)]
mod tests {
    use crate::state::{ActiveTool, FreeInkApp};
    use egui::{pos2, vec2, Event, Id, PointerButton, Pos2, RawInput, Rect, Vec2};
    use freeink_core::Language;

    fn frame(ctx: &egui::Context, app: &mut FreeInkApp, size: Vec2, events: Vec<Event>) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
    }

    fn place(ctx: &egui::Context, name: &'static str) -> Option<Rect> {
        ctx.data(|d| d.get_temp(Id::new(("tour", name))))
    }

    const TOOLS: [&str; 6] = ["Pen", "Highlighter", "Eraser", "Lasso", "Shapes", "Text"];

    #[test]
    fn one_row_fits_at_every_width_and_the_page_gets_the_rest() {
        for lang in [Language::En, Language::Vi] {
            let mut app = crate::state::tests::app();
            (app.lang, app.simple) = (lang, true);
            app.notes[0].title = "A long name for a note about mathematics".into();
            let ctx = egui::Context::default();
            crate::ui::configure(&ctx, &app.resources);
            for width in (760..1800).step_by(40) {
                let size = vec2(width as f32, 600.);
                for sidebar in [false, true] {
                    (0..2).for_each(|_| frame(&ctx, &mut app, size, vec![]));
                    app.sidebar_open = sidebar;
                    ctx.data_mut(|d| d.clear());
                    (0..15).for_each(|_| frame(&ctx, &mut app, size, vec![]));
                    let mut last = place(&ctx, "Save").unwrap().right();
                    for name in TOOLS {
                        let tool = place(&ctx, name).unwrap();
                        assert!(tool.left() >= last, "{name} {width} {lang:?} {sidebar}");
                        last = tool.right();
                    }
                    assert!(last < size.x - 40., "{width}");
                    let page = size.x - app.view_size.x;
                    assert_eq!(
                        (app.view_size.y, page > 200.),
                        (600. - super::HEIGHT, sidebar)
                    );
                }
            }
        }
    }

    #[test]
    fn it_has_straight_edges_and_lines_fit_the_pixels() {
        let mut app = crate::state::tests::app();
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        let usual = ctx.style().visuals.clone();
        let mut look = |simple, pixels| {
            app.simple = simple;
            ctx.set_pixels_per_point(pixels);
            (0..3).for_each(|_| frame(&ctx, &mut app, vec2(1420., 920.), vec![]));
            ctx.style().visuals.clone()
        };
        for (pixels, line) in [(1., 1.), (1.25, 1.), (1.5, 2.), (1.75, 2.), (3., 3.)] {
            let sharp = look(true, pixels);
            assert!(crate::ui::is_sharp(&sharp) && sharp.dark_mode == usual.dark_mode);
            assert_eq!(sharp.window_stroke.width * pixels, line);
            assert_eq!(sharp.widgets.noninteractive.bg_stroke.width * pixels, line);
        }
        assert_eq!(look(false, 1.), usual, "nothing is left of it");
    }

    #[test]
    fn a_tap_that_slides_and_a_slow_click_still_count() {
        let mut app = crate::state::tests::app();
        app.simple = true;
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        let mut time = 0.;
        // Presses a tool, slides so many points, and lets go after so many seconds. Windows reports
        // a pen as a touch, too.
        let mut press = |pen: bool, way: f32, seconds: f64| {
            app.tool = ActiveTool::Pen;
            let mut step = |wait: f64, pos: Option<Pos2>, pressed: Option<bool>| {
                time += wait;
                let mut events: Vec<_> = pos.map(Event::PointerMoved).into_iter().collect();
                events.extend(pressed.map(|pressed| Event::PointerButton {
                    pos: pos.unwrap(),
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Default::default(),
                }));
                events.extend(pos.filter(|_| pen).map(|pos| Event::Touch {
                    device_id: egui::TouchDeviceId(1),
                    id: 1.into(),
                    phase: match pressed {
                        Some(true) => egui::TouchPhase::Start,
                        Some(false) => egui::TouchPhase::End,
                        None => egui::TouchPhase::Move,
                    },
                    pos,
                    force: None,
                }));
                let mut input = RawInput {
                    time: Some(time),
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1420., 920.))),
                    events,
                    ..Default::default()
                };
                eframe::App::raw_input_hook(&mut app, &ctx, &mut input);
                let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
            };
            (0..3).for_each(|_| step(1., None, None));
            let from = place(&ctx, "Eraser").unwrap().center();
            let to = from + vec2(way, 0.);
            step(0.01, Some(from), Some(true));
            step(seconds, Some(to), None);
            step(0.01, Some(to), Some(false));
            app.tool == ActiveTool::ObjectEraser
        };
        assert!(press(true, 13., 0.1), "1 mm on a small tablet");
        assert!(!press(true, 30., 0.1), "the pen goes elsewhere");
        assert!(press(false, 3., 3.), "a slow hand");
        assert!(!press(false, 13., 0.1), "a mouse stays where it is");
    }

    #[test]
    fn another_click_on_the_pen_opens_all_pens() {
        let mut app = crate::state::tests::app();
        app.simple = true;
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        let size = vec2(1420., 920.);
        let click = |app: &mut FreeInkApp, pos: Pos2| {
            let button = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            };
            for event in [Event::PointerMoved(pos), button(true), button(false)] {
                frame(&ctx, app, size, vec![event]);
            }
            (0..3).for_each(|_| frame(&ctx, app, size, vec![]));
        };
        (0..3).for_each(|_| frame(&ctx, &mut app, size, vec![]));
        let pen = place(&ctx, "Pen").unwrap().center();
        click(&mut app, place(&ctx, "Eraser").unwrap().center());
        assert!(app.tool == ActiveTool::ObjectEraser && !app.ink_open);
        click(&mut app, pen);
        assert!(app.tool == ActiveTool::Pen && !app.ink_open);
        click(&mut app, pen);
        assert!(app.ink_open);
        let area = egui::AreaState::load(&ctx, Id::new("compact_ink")).unwrap();
        let ink = app.current_page().items.len();
        click(&mut app, area.rect().left_top() + vec2(100., 56.));
        assert_eq!(
            (app.tool, app.last_pen),
            (ActiveTool::Fountain, ActiveTool::Fountain)
        );
        // It keeps its place in the row, and another tool does not make it a pen again.
        click(&mut app, place(&ctx, "Eraser").unwrap().center());
        click(&mut app, place(&ctx, "Fountain pen").unwrap().center());
        assert_eq!(app.tool, ActiveTool::Fountain);
        assert_eq!(app.current_page().items.len(), ink);
        // A line on the page closes the box.
        app.ink_open = true;
        click(&mut app, pos2(700., 700.));
        assert!(!app.ink_open);
    }
}
