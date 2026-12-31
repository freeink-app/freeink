use egui::{
    vec2, Button, Color32, FontId, Frame, Margin, Painter, Pos2, Response, RichText, Sense, Stroke,
    TextEdit, TextStyle, Ui,
};
use freeink_core::{tr, Language, PageTemplate};
use freeink_render::fontdb;

pub mod backup;
pub mod cloud;
pub mod float;
pub mod folders;
pub mod fonts;
pub mod help;
pub mod history;
pub mod home;
pub mod icons;
pub mod ink;
pub mod modals;
pub mod motion;
pub mod overview;
pub mod page_bar;
pub mod pages;
pub mod print;
pub mod report;
pub mod ribbon;
pub mod settings;
pub mod share;
pub mod sidebar;
pub mod simple;
pub mod tabs;
pub mod topbar;
pub mod tour;
pub mod trash;
pub mod update;
pub mod word_bar;

pub const BLUE: Color32 = Color32::from_rgb(38, 101, 211);
/// For a button that deletes something for good.
pub const RED: Color32 = Color32::from_rgb(187, 52, 63);
pub const HEAD_HEIGHT: f32 = 60.;

fn font_data(db: &fontdb::Database, font: fontdb::ID) -> Option<egui::FontData> {
    db.with_face_data(font, |bytes, index| {
        let mut data = egui::FontData::from_owned(bytes.to_vec());
        data.index = index;
        data
    })
}

pub fn configure(ctx: &egui::Context, resources: &freeink_render::RenderResources) {
    // The bundled egui fonts lack Vietnamese vowels with tone marks.
    let text = resources.text.borrow();
    let db = text.font_system.db();
    let mut fonts = egui::FontDefinitions::default();
    for (family, names) in [
        (
            egui::FontFamily::Proportional,
            [
                "SegoeUI",
                "HelveticaNeue",
                "ArialMT",
                "NotoSans-Regular",
                "DejaVuSans",
            ],
        ),
        (
            egui::FontFamily::Name("bold".into()),
            [
                "SegoeUI-Semibold",
                "HelveticaNeue-Bold",
                "Arial-BoldMT",
                "NotoSans-Bold",
                "DejaVuSans-Bold",
            ],
        ),
    ] {
        let mut fallback = fonts.families[&egui::FontFamily::Proportional].clone();
        if let Some(face) = names
            .iter()
            .find_map(|name| db.faces().find(|face| face.post_script_name == *name))
        {
            if let Some(data) = font_data(db, face.id) {
                fonts
                    .font_data
                    .insert(face.post_script_name.clone(), data.into());
                fallback.insert(0, face.post_script_name.clone());
            }
        }
        fonts.families.insert(family, fallback);
    }
    ctx.set_fonts(fonts);
    // Ctrl and + zooms the page, not the buttons.
    ctx.options_mut(|o| {
        o.zoom_with_keyboard = false;
        #[cfg(windows)]
        let apart = freeink_input::win32::double_click();
        #[cfg(target_os = "macos")]
        let apart = freeink_input::mac::double_click();
        #[cfg(any(windows, target_os = "macos"))]
        (o.input_options.max_double_click_delay = apart);
    });
    ctx.all_styles_mut(|style| {
        style.animation_time = motion::TIME;
        style.spacing.item_spacing = vec2(8., 8.);
        style.spacing.button_padding = vec2(12., 6.);
        style.spacing.interact_size.y = 34.;
        style.spacing.window_margin = Margin::same(18);
        style.spacing.menu_margin = Margin::same(8);
        style.spacing.menu_spacing = 6.;
        for key in [TextStyle::Body, TextStyle::Button] {
            style.text_styles.insert(key, FontId::proportional(14.));
        }

        let v = &mut style.visuals;
        let dark = v.dark_mode;
        let tone = |light, night| if dark { night } else { light };
        let ink = tone(
            Color32::from_rgb(35, 49, 72),
            Color32::from_rgb(230, 236, 247),
        );
        let line = tone(
            Color32::from_rgb(220, 227, 237),
            Color32::from_rgb(61, 73, 91),
        );
        let accent = tone(BLUE, Color32::from_rgb(137, 185, 255));
        v.panel_fill = tone(Color32::WHITE, Color32::from_rgb(32, 39, 53));
        v.window_fill = v.panel_fill;
        v.window_stroke = Stroke::new(1_f32, line);
        v.window_highlight_topmost = false;
        v.extreme_bg_color = tone(
            Color32::from_rgb(246, 248, 252),
            Color32::from_rgb(25, 31, 43),
        );
        v.faint_bg_color = tone(
            Color32::from_rgb(235, 240, 247),
            Color32::from_rgb(20, 25, 35),
        );
        v.selection.bg_fill = tone(
            Color32::from_rgb(227, 238, 255),
            Color32::from_rgb(42, 66, 104),
        );
        v.selection.stroke = Stroke::new(1.5_f32, accent);
        v.hyperlink_color = accent;
        v.interact_cursor = Some(egui::CursorIcon::PointingHand);
        v.error_fg_color = tone(
            Color32::from_rgb(190, 40, 54),
            Color32::from_rgb(255, 133, 138),
        );
        v.warn_fg_color = tone(
            Color32::from_rgb(154, 84, 0),
            Color32::from_rgb(245, 184, 96),
        );
        let shadow = |y, blur, light, night| egui::epaint::Shadow {
            offset: [0, y],
            blur,
            spread: 0,
            color: Color32::from_black_alpha(if dark { night } else { light }),
        };
        v.window_shadow = shadow(12, 40, 45, 120);
        v.popup_shadow = shadow(6, 20, 32, 100);
        let button = tone(
            Color32::from_rgb(238, 242, 248),
            Color32::from_rgb(45, 54, 72),
        );
        let hovered = tone(
            Color32::from_rgb(224, 231, 242),
            Color32::from_rgb(58, 69, 91),
        );
        let w = &mut v.widgets;
        for widget in [
            &mut w.noninteractive,
            &mut w.inactive,
            &mut w.hovered,
            &mut w.active,
            &mut w.open,
        ] {
            widget.expansion = 0.;
            widget.fg_stroke.color = ink;
            widget.bg_stroke = Stroke::NONE;
            widget.bg_fill = line;
            widget.weak_bg_fill = button;
        }
        w.noninteractive.bg_stroke = Stroke::new(1_f32, line);
        w.hovered.weak_bg_fill = hovered;
        w.active.weak_bg_fill = v.selection.bg_fill;
        w.open.weak_bg_fill = v.selection.bg_fill;
    });
    set_edges(ctx, false);
}

/// The simple layout is `sharp`: it has straight edges and thin lines in place of round corners and
/// shadows. The colors stay those of FreeInk. Lines also fit the pixels of the screen.
pub fn set_edges(ctx: &egui::Context, sharp: bool) {
    let line = thin(ctx.pixels_per_point());
    let round = |radius: u8| egui::CornerRadius::same(if sharp { 0 } else { radius });
    let now = &ctx.style().visuals;
    if now.window_corner_radius == round(14) && now.window_stroke.width == line {
        return;
    }
    ctx.all_styles_mut(|style| {
        let v = &mut style.visuals;
        v.window_corner_radius = round(14);
        v.menu_corner_radius = round(10);
        v.window_stroke.width = line;
        let w = &mut v.widgets;
        w.noninteractive.bg_stroke.width = line;
        for widget in [
            &mut w.noninteractive,
            &mut w.inactive,
            &mut w.hovered,
            &mut w.active,
            &mut w.open,
        ] {
            widget.corner_radius = round(8);
        }
    });
}

/// The width of a thin line in points. Many laptops show a point as 1.25 or 1.5 pixels, and a line
/// that covers a part of a pixel is blurred.
fn thin(pixels_per_point: f32) -> f32 {
    pixels_per_point.round().max(1.) / pixels_per_point
}

/// Whether the corners are those of the simple layout.
pub fn is_sharp(visuals: &egui::Visuals) -> bool {
    visuals.menu_corner_radius == egui::CornerRadius::ZERO
}

/// The radius of a corner that egui does not know of.
pub fn corner(visuals: &egui::Visuals, radius: f32) -> f32 {
    match is_sharp(visuals) {
        true => 0.,
        false => radius,
    }
}

pub fn bar(ctx: &egui::Context) -> Frame {
    Frame::NONE
        .fill(ctx.style().visuals.panel_fill)
        .inner_margin(Margin::symmetric(16, 0))
}

/// A short line between two groups; one as tall as the bar would cut it into boxes.
pub fn divider(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(13., 24.), Sense::hover());
    let line = ui.visuals().window_stroke;
    ui.painter().vline(rect.center().x, rect.y_range(), line);
}

/// A square button with a drawn icon; `name` is its tooltip and what a screen reader says.
pub fn icon_button(
    ui: &mut Ui,
    enabled: bool,
    name: String,
    icon: impl FnOnce(&Painter, Pos2, Stroke),
) -> Response {
    let button = Button::new("")
        .min_size(vec2(34., 34.))
        .stroke(Stroke::NONE);
    let r = ui
        .scope(|ui| {
            let w = &mut ui.visuals_mut().widgets;
            w.inactive.weak_bg_fill = Color32::TRANSPARENT;
            w.noninteractive.weak_bg_fill = Color32::TRANSPARENT;
            ui.add_enabled(enabled, button)
        })
        .inner;
    let mut color = ui.visuals().text_color();
    if !enabled {
        color = color.gamma_multiply(0.38);
    }
    icon(ui.painter(), r.rect.center(), Stroke::new(1.7_f32, color));
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, &name));
    r.on_hover_text(name)
}

/// Lines through points given relative to `center`.
pub fn draw_lines(p: &Painter, center: Pos2, stroke: Stroke, lines: &[&[[f32; 2]]]) {
    for line in lines {
        let points = line.iter().map(|[x, y]| center + vec2(*x, *y)).collect();
        p.add(egui::Shape::line(points, stroke));
    }
}

/// An arrow to the left (-1) or to the right (1).
pub fn arrow_button(ui: &mut Ui, side: f32, enabled: bool, name: String) -> bool {
    let line = [[-2.5 * side, -5.], [2.5 * side, 0.], [-2.5 * side, 5.]];
    icon_button(ui, enabled, name, |p, c, s| draw_lines(p, c, s, &[&line])).clicked()
}

/// Arrows to the pages before and after, with the number of the one that is shown, counted from 0.
/// Returns the page to show next.
pub fn page_arrows(
    ui: &mut Ui,
    lang: Language,
    width: f32,
    shown: usize,
    total: usize,
) -> Option<usize> {
    let mut next = None;
    ui.horizontal(|ui| {
        ui.add_space((width - 126.) / 2.); // two arrows and the number
        if arrow_button(ui, -1., shown > 0, tr(lang, "Previous page")) {
            next = Some(shown - 1);
        }
        let text = format!("{} / {total}", shown + 1);
        ui.add_sized(vec2(46., 34.), egui::Label::new(text));
        if arrow_button(ui, 1., shown + 1 < total, tr(lang, "Next page")) {
            next = Some(shown + 1);
        }
    });
    next
}

/// Scrolls while something is dragged this close to the top or the bottom of `window`.
pub fn scroll_at_edge(ui: &egui::Ui, window: egui::Rect, pos: egui::Pos2, edge: f32) {
    let beyond =
        (edge - (pos.y - window.top())).max(0.) - (edge - (window.bottom() - pos.y)).max(0.);
    if beyond != 0. {
        ui.scroll_with_delta(egui::vec2(0., beyond.clamp(-edge, edge) * 0.3));
        ui.ctx().request_repaint();
    }
}

/// A thin line around a sheet, in place of its shadow.
pub fn paper_edge(p: &Painter, rect: egui::Rect) {
    let line = Stroke::new(thin(p.pixels_per_point()), Color32::from_rgb(183, 199, 222));
    p.rect_stroke(rect, 0., line, egui::StrokeKind::Outside);
}

/// An empty sheet that lies on the desk.
pub fn paper(ui: &Ui, rect: egui::Rect) {
    let shadow = egui::Shadow {
        offset: [0, 6],
        blur: 22,
        spread: 0,
        color: Color32::from_black_alpha(46),
    };
    match is_sharp(ui.visuals()) {
        true => paper_edge(ui.painter(), rect),
        false => _ = ui.painter().add(shadow.as_shape(rect, 0.)),
    }
    ui.painter().rect_filled(rect, 0., Color32::WHITE);
}

/// Plus or minus.
pub fn sign_button(ui: &mut Ui, plus: bool, enabled: bool, name: String) -> bool {
    let lines: [&[[f32; 2]]; 2] = [&[[-5.5, 0.], [5.5, 0.]], &[[0., -5.5], [0., 5.5]]];
    let lines = &lines[..1 + usize::from(plus)];
    icon_button(ui, enabled, name, |p, c, s| draw_lines(p, c, s, lines)).clicked()
}

pub fn chevron(p: &Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    draw_lines(p, center, stroke, &[&[[-3.5, -1.5], [0., 2.], [3.5, -1.5]]]);
}

/// Text for a button that opens a menu, with room for the arrow `menu_arrow` draws.
pub fn menu_title(text: String) -> String {
    format!("{text}      ")
}

pub fn menu_arrow(ui: &Ui, button: &Response) {
    let center = button.rect.right_center() - vec2(16., 0.);
    chevron(ui.painter(), center, muted(ui));
}

/// egui leaves almost no room around the entries of a menu.
pub fn roomy_menu(ui: &mut Ui) {
    ui.spacing_mut().button_padding = vec2(10., 6.);
    ui.spacing_mut().item_spacing.y = 2.;
    // An entry that cannot be used fades to this color. A transparent one would hide it.
    let menu = ui.visuals().window_fill;
    ui.visuals_mut().widgets.noninteractive.weak_bg_fill = menu;
}

/// A menu under `button`, or above it in the lower half of the window, with their right edges in
/// line: egui's own menus open to the right, where they would touch the edge of the window. Close it with `Memory::close_popup`.
pub fn right_menu(ui: &Ui, button: &Response, contents: impl FnOnce(&mut Ui)) {
    let id = button.id.with("menu");
    if button.clicked() {
        ui.memory_mut(|m| m.toggle_popup(id));
    }
    if !ui.memory(|m| m.is_popup_open(id)) {
        return;
    }
    let (screen, place) = (ui.ctx().screen_rect(), button.rect);
    let way = 8. * motion::appear(ui.ctx(), id) - 2.;
    let (pivot, corner, room) = if place.center().y > screen.center().y {
        let corner = place.right_top() - vec2(0., way);
        (egui::Align2::RIGHT_BOTTOM, corner, place.top() - 28.)
    } else {
        let corner = place.right_bottom() + vec2(0., way);
        let room = screen.bottom() - place.bottom() - 28.;
        (egui::Align2::RIGHT_TOP, corner, room)
    };
    // A long menu scrolls in a low window.
    let menu = egui::Area::new(id)
        .order(egui::Order::Foreground)
        .pivot(pivot)
        .fixed_pos(corner)
        .constrain_to(screen.shrink(8.))
        .show(ui.ctx(), |ui| {
            Frame::menu(ui.style()).show(ui, |ui| {
                let layout = egui::Layout::top_down_justified(egui::Align::LEFT);
                ui.set_max_height(room); // or it stays at the usual height of a new area
                let scroll = egui::ScrollArea::vertical();
                scroll.show(ui, |ui| {
                    ui.with_layout(layout, |ui| {
                        roomy_menu(ui);
                        ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
                        contents(ui);
                    });
                });
            });
        });
    let escape = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if escape || (!button.clicked() && menu.response.clicked_elsewhere()) {
        ui.memory_mut(|m| m.close_popup());
    }
}

/// A row of choices in one track, the current one highlighted. In a menu it fills the width.
pub fn choices<T: PartialEq>(
    ui: &mut Ui,
    value: &mut T,
    options: impl IntoIterator<Item = (T, String), IntoIter: ExactSizeIterator>,
) {
    let options = options.into_iter();
    let gaps = 2. * (options.len() + 2) as f32; // the frame around them included
    let width = if ui.layout().horizontal_justify() {
        (ui.available_width() - gaps) / options.len() as f32
    } else {
        0.
    };
    let sharp = is_sharp(ui.visuals());
    let track = match sharp {
        true => Frame::NONE,
        false => Frame::NONE
            .fill(ui.visuals().extreme_bg_color)
            .stroke(ui.visuals().window_stroke)
            .corner_radius(9),
    };
    track.inner_margin(2).show(ui, |ui| {
        if sharp {
            // The one that is chosen changes black and white.
            let v = ui.visuals_mut();
            v.selection.bg_fill = v.text_color();
            v.selection.stroke.color = v.panel_fill;
        }
        ui.spacing_mut().interact_size.y = 28.;
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.;
            ui.spacing_mut().button_padding = vec2(11., 4.);
            let below = ui.painter().add(egui::Shape::Noop);
            let mut first = None;
            for (option, text) in options {
                let chosen = *value == option;
                let label = egui::SelectableLabel::new(chosen, text);
                let fill = ui.visuals().selection.bg_fill;
                ui.visuals_mut().selection.bg_fill = Color32::TRANSPARENT; // the mark shows it
                let choice = if width > 0. {
                    ui.add_sized([width, 28.], label)
                } else {
                    ui.add(label)
                };
                ui.visuals_mut().selection.bg_fill = fill;
                let (id, start) = *first.get_or_insert((choice.id, choice.rect));
                if chosen {
                    motion::slide_mark(ui, id, below, start, choice.rect);
                }
                if choice.clicked() {
                    *value = option;
                }
            }
        });
    });
}

/// A text field: the only control with a border, so it does not look like a button.
pub fn field(ui: &mut Ui, edit: TextEdit) -> Response {
    field_with_room(ui, edit, 0)
}

/// With room at its right end for a button.
pub fn field_with_room(ui: &mut Ui, edit: TextEdit, room: i8) -> Response {
    let line = ui.visuals().window_stroke;
    ui.scope(|ui| {
        let w = &mut ui.visuals_mut().widgets;
        w.inactive.bg_stroke = line;
        w.hovered.bg_stroke = line;
        let mut margin = Margin::symmetric(10, 9);
        margin.right += room;
        ui.add(edit.margin(margin))
    })
    .inner
}

/// egui's hint text is too pale to read.
pub fn hint(ui: &Ui, text: String) -> RichText {
    RichText::new(text).color(muted(ui))
}

pub fn checkbox(ui: &mut Ui, on: &mut bool, text: String) -> Response {
    let text = RichText::new(text).color(ui.visuals().text_color());
    let line = Stroke::new(1_f32, muted(ui));
    let checked = *on;
    ui.scope(|ui| {
        ui.spacing_mut().icon_width = 18.;
        ui.spacing_mut().icon_spacing = 8.;
        let field = ui.visuals().extreme_bg_color;
        let round = corner(ui.visuals(), 5.).into();
        let w = &mut ui.visuals_mut().widgets;
        for w in [&mut w.inactive, &mut w.hovered, &mut w.active] {
            w.corner_radius = round;
            w.bg_fill = if checked { BLUE } else { field };
            w.bg_stroke = if checked { Stroke::NONE } else { line };
            w.fg_stroke = Stroke::new(2_f32, Color32::WHITE);
        }
        ui.checkbox(on, text)
    })
    .inner
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, egui::FontFamily::Name("bold".into()))
}

pub fn primary(text: String) -> Button<'static> {
    Button::new(RichText::new(text).color(Color32::WHITE).font(bold(14.)))
        .fill(BLUE)
        .stroke(Stroke::NONE)
        .min_size(vec2(88., 34.))
}

/// Cancel and Close: as large as the button beside it.
pub fn secondary(text: String) -> Button<'static> {
    Button::new(text).min_size(vec2(88., 34.))
}

/// The green of what is saved.
pub fn saved(ui: &Ui) -> Color32 {
    match ui.visuals().dark_mode {
        true => Color32::from_rgb(95, 218, 176),
        false => Color32::from_rgb(19, 127, 96),
    }
}

pub fn muted(ui: &Ui) -> Color32 {
    if ui.visuals().dark_mode {
        Color32::from_rgb(165, 181, 203)
    } else {
        Color32::from_rgb(91, 108, 134)
    }
}

pub const PAPERS: [(PageTemplate, &str); 12] = [
    (PageTemplate::Ruled, "Ruled paper"),
    (PageTemplate::Narrow, "Narrow lines"),
    (PageTemplate::School, "School squares"),
    (PageTemplate::Blank, "Blank paper"),
    (PageTemplate::Graph, "Graph paper"),
    (PageTemplate::Squares, "Small squares"),
    (PageTemplate::Dots, "Dot grid"),
    (PageTemplate::Isometric, "Triangle grid"),
    (PageTemplate::Cornell, "Cornell notes"),
    (PageTemplate::Music, "Music staff"),
    (PageTemplate::Dark, "Blackboard"),
    (PageTemplate::DarkSquares, "Dark squares"),
];

/// The top left part of the paper.
pub fn paper_preview(ui: &Ui, rect: egui::Rect, template: PageTemplate) {
    const SMALLER: f32 = 0.13;
    let color = |[r, g, b]: [u8; 3]| Color32::from_rgb(r, g, b);
    let edge = Stroke::new(1_f32, Color32::from_rgb(183, 199, 222));
    let outside = egui::StrokeKind::Outside;
    ui.painter()
        .rect(rect, 3., color(template.color()), edge, outside);
    let p = ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let place = |x: f64, y: f64| rect.min + vec2(x as f32, y as f32) * SMALLER;
    for ink in template.ink(freeink_core::PAGE_H) {
        // So small, light lines are hard to see.
        let color = match template.is_dark() {
            true => color(ink.color),
            false => color(ink.color.map(|c| c - (0xff - c) / 2)),
        };
        for [x, y, x2, y2] in ink.lines {
            p.line_segment([place(x, y), place(x2, y2)], Stroke::new(0.8_f32, color));
        }
        for (x, y) in ink.dots {
            let dot = place(x, y);
            if rect.contains(dot) {
                p.circle_filled(dot, 0.8, color);
            }
        }
    }
}

/// All kinds of paper as pictures with their names. Returns the one that was chosen.
pub fn papers(ui: &mut Ui, lang: Language, current: Option<PageTemplate>) -> Option<PageTemplate> {
    let mut chosen = None;
    ui.spacing_mut().item_spacing = vec2(6., 6.);
    let round = corner(ui.visuals(), 9.);
    if is_sharp(ui.visuals()) {
        ui.visuals_mut().widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    }
    for row in PAPERS.chunks(4) {
        ui.horizontal(|ui| {
            for &(paper, name) in row {
                let name = tr(lang, name);
                let selected = current == Some(paper);
                let button = Button::new("").selected(selected).corner_radius(round);
                let button = ui.add(button.min_size(vec2(104., 82.)));
                button.widget_info(|| {
                    let kind = egui::WidgetType::SelectableLabel;
                    egui::WidgetInfo::selected(kind, true, selected, &name)
                });
                let center = button.rect.center();
                let picture = egui::Rect::from_center_size(center - vec2(0., 10.), vec2(42., 46.));
                paper_preview(ui, picture, paper);
                ui.painter().text(
                    center + vec2(0., 27.),
                    egui::Align2::CENTER_CENTER,
                    name,
                    FontId::proportional(12.5),
                    ui.visuals().text_color(),
                );
                if button.clicked() {
                    chosen = Some(paper);
                }
            }
        });
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::app;
    use crate::state::FreeInkApp;
    use egui::Vec2;
    use freeink_core::Language;

    #[test]
    fn workspace_controls_work_at_desktop_and_minimum_sizes() {
        use egui::{Event, PointerButton, RawInput, Rect, Shape};
        for (size, lang, sidebar) in [
            (Vec2::new(1420., 920.), Language::En, true),
            (Vec2::new(760., 440.), Language::Vi, false),
        ] {
            let mut app = app();
            app.lang = lang;
            let ctx = egui::Context::default();
            crate::ui::configure(&ctx, &app.resources);
            let screen = Rect::from_min_size(egui::Pos2::ZERO, size);
            let frame = |app: &mut FreeInkApp, events| {
                ctx.run(
                    RawInput {
                        screen_rect: Some(screen),
                        events,
                        ..Default::default()
                    },
                    |ctx| app.draw_workspace(ctx),
                )
            };
            let press = |app: &mut FreeInkApp, pos| {
                for pressed in [true, false] {
                    frame(
                        app,
                        vec![
                            Event::PointerMoved(pos),
                            Event::PointerButton {
                                pos,
                                button: PointerButton::Primary,
                                pressed,
                                modifiers: Default::default(),
                            },
                        ],
                    );
                }
            };
            let click = |app: &mut FreeInkApp, key: &str| {
                let label = app.t(key);
                let output = frame(app, vec![]);
                let pos = output
                    .shapes
                    .iter()
                    .find_map(|shape| match &shape.shape {
                        Shape::Text(t) if t.galley.text().contains(&label) => {
                            Some(t.visual_bounding_rect().center())
                        }
                        _ => None,
                    })
                    .unwrap_or_else(|| panic!("missing {label}"));
                assert!(screen.contains(pos));
                press(app, pos);
            };
            frame(&mut app, vec![]);
            assert_eq!(app.sidebar_open, sidebar);
            for (choice, theme) in [("Light", egui::Theme::Light), ("Dark", egui::Theme::Dark)] {
                app.dark = Some(theme == egui::Theme::Light);
                app.settings = Some(settings::Group::General);
                (0..2).for_each(|_| drop(frame(&mut app, vec![])));
                click(&mut app, choice);
                app.settings = None;
                frame(&mut app, vec![]);
                let options = egui::pos2(size.x - 33., 30.);
                press(&mut app, options);
                let entries = frame(&mut app, vec![]).shapes;
                // "Delete page" is gray: there is only one.
                for name in ["Delete page", "Check for updates"] {
                    let is_seen = |shape: &Shape| matches!(shape, Shape::Text(t) if t.galley.text() == app.t(name));
                    let scrolls = size.y < 600.;
                    assert!(
                        scrolls || entries.iter().any(|s| is_seen(&s.shape)),
                        "{name}"
                    );
                }
                assert_eq!((ctx.theme(), app.dark), (theme, Some(choice == "Dark")));
                press(&mut app, options); // closes the menu again
            }
            app.sidebar_open = true;
            for _ in 0..15 {
                frame(&mut app, vec![]); // it slides in
            }
            // The lines around the panels meet: one edge from top to bottom.
            let panel = |id: &'static str| {
                let state = egui::containers::panel::PanelState::load(&ctx, egui::Id::new(id));
                state.unwrap().rect
            };
            let side = panel("freeink_sidebar");
            assert_eq!(side.y_range(), screen.y_range());
            for bar in ["freeink_topbar", "freeink_ribbon"] {
                assert_eq!(panel(bar).left(), side.right(), "{bar}");
            }
            // The tools can be hidden, and the page gets their place.
            let height = app.view_size.y;
            let tabs = panel("freeink_tabs");
            for hidden in [true, false] {
                press(
                    &mut app,
                    panel("freeink_tabs").right_center() - vec2(25., 0.),
                );
                for _ in 0..15 {
                    frame(&mut app, vec![]);
                }
                assert_eq!(app.tools_hidden, hidden);
                let top = if hidden {
                    panel("freeink_topbar").bottom()
                } else {
                    tabs.top()
                };
                assert_eq!(panel("freeink_tabs").top(), top);
                assert_eq!(app.view_size.y, height + tabs.top() - top);
                assert_eq!(app.is_compact(), hidden);
                if hidden && size.x > 1000. {
                    // They are in the bar at the top instead.
                    let id = egui::Id::new(("tour", "Pencil"));
                    let marks = ctx.data(|d| d.get_temp::<Rect>(id)).unwrap();
                    assert!(panel("freeink_topbar").contains_rect(marks), "{marks:?}");
                    app.tool = crate::state::ActiveTool::Pen;
                    press(&mut app, marks.center());
                    assert_eq!(app.tool, crate::state::ActiveTool::Pencil);
                }
            }
            // Full screen has nothing but that bar and the page, and brings back the rest.
            app.toggle_full_screen(&ctx);
            for _ in 0..15 {
                frame(&mut app, vec![]);
            }
            assert!(!app.sidebar_open && app.view_size.y == size.y - HEAD_HEIGHT);
            app.toggle_full_screen(&ctx);
            for _ in 0..15 {
                frame(&mut app, vec![]);
            }
            assert!(app.sidebar_open && app.view_size.y == height);
            click(&mut app, "New note");
            assert!(app.new_note_modal.open);
            frame(&mut app, vec![]);
            click(&mut app, "Graph paper");
            click(&mut app, "Create note");
            assert_eq!(app.notes.len(), 2);
            assert_eq!(app.current_page().template, PageTemplate::Graph);
            frame(&mut app, vec![]);
            // The last button of the bar over the page.
            let bar = egui::Id::new(("tour", "Pages"));
            let bar = ctx.data(|d| d.get_temp::<Rect>(bar)).unwrap();
            assert!(bar.width() < 420. && bar.left() > side.right(), "{bar:?}");
            press(&mut app, bar.right_center() - vec2(22., 0.));
            let high = freeink_core::PAGE_H as f32 * app.zoom;
            // A quarter of the size is the smallest.
            assert!(high < app.view_size.y || app.zoom == 0.25, "{high}");
        }
    }
}
