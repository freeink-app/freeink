//! Draws, erases and scrolls with made-up pen and mouse events, as in the running app.

use super::*;
use crate::state::new_id;
use crate::state::tests::{app, typing};
use freeink_core::{Item, Note, Page, PageTemplate, PAGE_W};
use freeink_ink::{InkTool, SmoothingLevel};
use freeink_io::{import_image_rgba, save_note_file};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[test]
fn long_notes_scroll_through_every_page() {
    use egui::{Event, MouseWheelUnit, PointerButton, RawInput, Rect};
    let path = std::env::temp_dir().join(format!("freeink-15p-{}.freeink", new_id()));
    let mut note = Note::new("n".into(), "15 pages", PageTemplate::Ruled, 1);
    note.pages = vec![Page::new(PageTemplate::Ruled); 15];
    save_note_file(&path, &note).unwrap();
    let mut app = app();
    app.import_path(&path);
    let _ = std::fs::remove_file(&path);
    assert_eq!(app.current_note().pages.len(), 15);

    let ctx = egui::Context::default();
    crate::ui::configure(&ctx, &app.resources);
    let screen = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1420., 920.));
    let frame = |app: &mut FreeInkApp, events| {
        let input = RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
    };
    let over_page = egui::pos2(830., 500.);
    frame(&mut app, vec![Event::PointerMoved(over_page)]);
    let mut seen = vec![app.current_page_idx];
    for _ in 0..80 {
        let wheel = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: Vec2::new(0., -250.),
            modifiers: Default::default(),
        };
        frame(&mut app, vec![wheel]);
        assert!(app.views.contains_key(&app.current_page_idx));
        assert!(app.views.len() <= 5, "off-screen pages must be freed");
        seen.push(app.current_page_idx);
    }
    seen.dedup();
    assert_eq!(seen, (0..15).collect::<Vec<_>>());

    // Pages match the screen pixels, also right after zooming settles.
    assert_eq!(app.views[&app.current_page_idx].surface.scale, app.zoom);
    // A page that is turned to comes into view from one screen away, then stays.
    let turn = |app: &mut FreeInkApp, page| {
        app.turn_to_page(page);
        let end = app.pan.y;
        frame(app, vec![]);
        let away = (app.pan.y - end).abs();
        assert!(away > 50. && away <= app.view_size.y, "{away}");
        end
    };
    let end = turn(&mut app, 2);
    (0..15).for_each(|_| frame(&mut app, vec![]));
    assert_eq!((app.pan.y, app.current_page_idx), (end, 2));
    // Something else that moves the page ends the turn.
    turn(&mut app, 12);
    app.go_to_page(9);
    let end = app.pan.y;
    (0..3).for_each(|_| frame(&mut app, vec![]));
    assert_eq!(app.pan.y, end);
    // The page glides to where a notch of the wheel takes it, but follows the touchpad of a Mac at once.
    let wheel = |unit, y| Event::MouseWheel {
        unit,
        delta: Vec2::new(0., y),
        modifiers: Default::default(),
    };
    let notch = || vec![wheel(MouseWheelUnit::Line, -1.)];
    frame(&mut app, notch());
    let first = end - app.pan.y;
    assert!((2. ..30.).contains(&first), "{first}");
    frame(&mut app, notch());
    (0..30).for_each(|_| frame(&mut app, vec![]));
    let gone = |app: &FreeInkApp| ((end - app.pan.y) * 10.).round() / 10.;
    assert_eq!(gone(&app), 80.);
    frame(&mut app, vec![wheel(MouseWheelUnit::Point, 25.)]);
    assert_eq!(gone(&app), 55.);
    #[cfg(windows)]
    {
        frame(&mut app, vec![wheel(MouseWheelUnit::Line, 0.5)]);
        frame(&mut app, vec![wheel(MouseWheelUnit::Line, -0.5)]);
        (0..30).for_each(|_| frame(&mut app, vec![]));
        assert_eq!(gone(&app), 55.);
    }
    // It stops when somebody takes hold of the page, or goes elsewhere.
    frame(&mut app, notch());
    let press = |pressed| Event::PointerButton {
        pos: over_page,
        button: PointerButton::Middle,
        pressed,
        modifiers: Default::default(),
    };
    let stopped = app.pan.y;
    frame(&mut app, vec![press(true)]);
    frame(&mut app, vec![press(false)]);
    assert_eq!(app.pan.y, stopped);
    // The middle button drags the page, and only while it is held. No tool draws meanwhile.
    let blank = |app: &FreeInkApp| app.current_note().pages.iter().all(|p| p.items.is_empty());
    frame(&mut app, vec![press(true)]);
    for way in [10., 25., 40.] {
        let to = over_page + Vec2::new(0., way);
        frame(&mut app, vec![Event::PointerMoved(to)]);
    }
    let way = app.pan.y - stopped;
    assert!((way - 40.).abs() < 0.1, "{way}");
    let up = Event::PointerButton {
        pos: over_page + Vec2::new(0., 40.),
        button: PointerButton::Middle,
        pressed: false,
        modifiers: Default::default(),
    };
    frame(&mut app, vec![up]);
    let stopped = app.pan.y;
    frame(&mut app, vec![Event::PointerMoved(over_page)]);
    assert!(app.pan.y == stopped && blank(&app));
    frame(&mut app, notch());
    app.go_to_page(9);
    (0..3).for_each(|_| frame(&mut app, vec![]));
    assert_eq!(app.pan.y, end);
    // Zooming keeps the reader on the same page.
    app.set_zoom(2.0);
    frame(&mut app, vec![]);
    assert_eq!(app.page_at(app.view_size.y / 2.0), 9);
    app.zoomed_at -= Duration::from_secs(1);
    frame(&mut app, vec![]);
    // egui's default limit is 2048 pixels; larger textures panic.
    let height = app.views[&9].surface.full_rect().h;
    assert!((2040..=2048).contains(&height), "{height}");

    // Zoomed in, the next page is drawn before it comes into view, or scrolling stops there. Not
    // much earlier: it takes a lot of memory.
    app.set_zoom(3.0);
    app.go_to_page(5);
    frame(&mut app, vec![]);
    assert!(!app.views.contains_key(&6));
    app.pan.y = app.view_size.y * 1.5 - app.page_top(6);
    (0..3).for_each(|_| frame(&mut app, vec![]));
    assert_eq!(app.page_at(app.view_size.y), 5);
    assert!(app.views[&6].texture.is_some());

    // Ink lands on the page under the pen, not on the page last used.
    app.set_zoom(0.4);
    app.go_to_page(3);
    frame(&mut app, vec![]);
    let canvas_top = screen.bottom() - app.view_size.y;
    let y = canvas_top + PAGE_MARGIN + app.pan.y + 4.5 * app.page_top(1);
    let press = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let at = |dx| egui::pos2(830. + dx, y);
    frame(&mut app, vec![Event::PointerMoved(at(0.))]);
    let texture = |app: &FreeInkApp, idx| app.views[&idx].texture.as_ref().unwrap().id();
    assert_eq!(texture(&app, 3), texture(&app, 4));
    frame(&mut app, vec![press(at(0.), true)]);
    assert_ne!(texture(&app, 3), texture(&app, 4));
    for i in 1..6 {
        frame(&mut app, vec![Event::PointerMoved(at(i as f32 * 8.))]);
    }
    frame(&mut app, vec![press(at(40.), false)]);
    let inked: Vec<usize> = (0..15)
        .filter(|&i| !app.current_note().pages[i].items.is_empty())
        .collect();
    assert_eq!(inked, [4]);
    assert!(app.views[&3].surface.shows(&app.current_note().pages[3]));
    assert!(app.views[&3].surface.dry.data() != app.views[&4].surface.dry.data());

    // Scrolling on after the last page adds one, but not after an empty page.
    let scroll = |app: &mut FreeInkApp, y| {
        let wheel = Event::MouseWheel {
            unit: MouseWheelUnit::Point,
            delta: Vec2::new(0., y),
            modifiers: Default::default(),
        };
        frame(app, vec![wheel]);
        app.current_note().pages.len()
    };
    app.go_to_page(14);
    (0..9).for_each(|_| assert_eq!(scroll(&mut app, -50.), 15));
    let ink = app.current_note().pages[4].items.clone();
    app.current_note_mut().pages[14].items = ink;
    let counts: Vec<usize> = (0..9).map(|_| scroll(&mut app, -50.)).collect();
    assert_eq!(counts, [15, 15, 16, 16, 16, 16, 16, 16, 16]);
    app.undo();
    assert_eq!(app.current_note().pages.len(), 15);
}

#[test]
fn dots_slow_strokes_and_fast_taps_are_all_drawn() {
    use egui::{pos2, Event, PointerButton, Pos2, RawInput, Rect};
    let mut app = app();
    app.add_note(Note::new("n".into(), "ink", PageTemplate::Blank, 1));
    let ctx = egui::Context::default();
    crate::ui::configure(&ctx, &app.resources);
    let frame = |app: &mut FreeInkApp, events| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1420., 920.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
    };
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let strokes = |app: &FreeInkApp| -> Vec<Vec<(f64, f64)>> {
        app.current_page()
            .items
            .iter()
            .map(|it| match &**it {
                Item::Stroke { points, .. } => points.iter().map(|p| (p.x, p.y)).collect(),
                other => panic!("unexpected {other:?}"),
            })
            .collect()
    };
    let a = pos2(800., 500.);
    frame(&mut app, vec![Event::PointerMoved(a)]);

    // Ink shows while the pen creeps less than egui's 6 point drag threshold.
    frame(&mut app, vec![button(a, true)]);
    assert!(app.live_stroke.is_some(), "ink must start on contact");
    for i in 1..=8 {
        let pos = a + Vec2::new(i as f32 * 0.5, 0.);
        frame(&mut app, vec![Event::PointerMoved(pos)]);
    }
    assert!(app.live_stroke.as_ref().unwrap().points.len() >= 9);
    frame(&mut app, vec![button(a + Vec2::new(4., 0.), false)]);
    let slow = strokes(&app).remove(0);
    let reach = app.smoothing.reach() / app.zoom as f64;
    assert!((slow.last().unwrap().0 - slow[0].0 - 4.0 / app.zoom as f64).abs() < reach);

    // A fast line leads the last sample briefly. Stopping or turning removes the guess.
    frame(&mut app, vec![button(a, true)]);
    let fast = a + Vec2::new(80., 0.);
    frame(
        &mut app,
        vec![
            Event::PointerMoved(a + Vec2::new(40., 0.)),
            Event::PointerMoved(fast),
        ],
    );
    let buf = app.live_stroke.as_ref().unwrap();
    let tip = buf.points.last().unwrap().x;
    assert_eq!(buf.predicted[0].x, tip + 16.);
    let ahead = buf.wet_points().last().unwrap().x - tip;
    assert!(ahead > 16. - 2. * reach, "{ahead}");
    // The pointer goes with the ink, it does not run ahead.
    assert!((f64::from(app.ink_tip.x) - tip - ahead).abs() < 0.01);
    for _ in 0..2 {
        frame(&mut app, vec![]);
    }
    let wet = app.live_stroke.as_ref().unwrap().wet_points();
    assert!((wet.last().unwrap().x - tip).abs() < reach);
    let turn = fast + Vec2::new(0., 40.);
    frame(&mut app, vec![Event::PointerMoved(turn)]);
    assert!(app.live_stroke.as_ref().unwrap().predicted.is_empty());
    frame(&mut app, vec![button(turn, false)]);
    app.undo();
    // The guess is not in a stroke that ends at once.
    frame(&mut app, vec![button(a, true)]);
    let moves = [a + Vec2::new(40., 0.), fast].map(Event::PointerMoved);
    frame(&mut app, moves.to_vec());
    frame(&mut app, vec![button(fast, false)]);
    let ink = strokes(&app).remove(1);
    assert!(ink.iter().all(|&(x, _)| x < tip + reach));
    app.undo();

    // A dot, a tap within one frame, and a lift plus new press within one frame.
    frame(&mut app, vec![button(a, true)]);
    frame(&mut app, vec![button(a, false)]);
    assert_eq!(strokes(&app).len(), 2);
    frame(&mut app, vec![button(a, true), button(a, false)]);
    assert_eq!(strokes(&app).len(), 3);
    frame(&mut app, vec![button(a, true)]);
    frame(&mut app, vec![button(a, false), button(a, true)]);
    assert_eq!(strokes(&app).len(), 4);
    frame(&mut app, vec![button(a, false)]);
    assert_eq!(strokes(&app).len(), 5);

    // Also on a page that is drawn only in part, while the picture before zooming is on screen.
    let (mut full, before) = (app.current_page().items.clone(), app.zoom);
    let line =
        |i| freeink_core::line_ink(None, &[(50., 60. + i as f64), (90., 60.)], "#000000", 2.);
    full.extend((0..100).map(|i| Arc::new(line(i))));
    std::mem::swap(&mut app.current_page_mut().items, &mut full);
    app.rebuild_page();
    app.page_time = Duration::ZERO;
    let size = |app: &FreeInkApp| app.views[&0].texture.as_ref().unwrap().size()[0] as u32;
    let is_whole = |app: &FreeInkApp| {
        !app.views[&0].is_waiting() && size(app) == app.views[&0].surface.dry.width()
    };
    frame(&mut app, vec![]);
    assert!(is_whole(&app));
    let zoom = |app: &mut FreeInkApp| {
        app.zoom *= 0.9;
        app.zoomed_at -= Duration::from_secs(1);
        frame(app, vec![]);
        assert!(!is_whole(app));
    };
    zoom(&mut app);
    frame(&mut app, vec![button(a, true), button(a, false)]);
    assert!(is_whole(&app) && app.current_page().items.len() == 106);
    // The next step of the zoom comes before the last one was drawn.
    zoom(&mut app);
    app.zoom *= 0.9;
    app.zoomed_at = Instant::now();
    frame(&mut app, vec![button(a, true)]);
    assert!(is_whole(&app));
    frame(&mut app, vec![button(a, false)]);
    app.current_page_mut().items = full;
    app.zoom = before;
    app.rebuild_page();

    // One eraser tap removes one of the stacked dots.
    app.tool = ActiveTool::ObjectEraser;
    frame(&mut app, vec![button(a, true)]);
    frame(&mut app, vec![button(a, false)]);
    assert_eq!(strokes(&app).len(), 4);
    app.tool = ActiveTool::Pen;

    // Hovering, or pressing outside the canvas, draws nothing.
    let toolbar = pos2(800., 30.);
    frame(&mut app, vec![Event::PointerMoved(toolbar)]);
    frame(&mut app, vec![button(toolbar, true)]);
    frame(&mut app, vec![Event::PointerMoved(a)]);
    frame(&mut app, vec![button(a, false)]);
    // Neither does the click that closes a dialog.
    app.new_note_modal.open = true;
    frame(&mut app, vec![]);
    frame(&mut app, vec![]);
    let outside = pos2(500., 800.);
    frame(&mut app, vec![Event::PointerMoved(outside)]);
    frame(&mut app, vec![button(outside, true)]);
    frame(&mut app, vec![button(outside, false)]);
    assert!(app.live_stroke.is_none());
    assert_eq!(strokes(&app).len(), 4);
}

#[test]
fn pen_pressure_eraser_and_palm() {
    use egui::{pos2, Event, PointerButton, Pos2, RawInput, Rect, TouchPhase};
    use freeink_input::PointerPhase::{self, *};
    let mut app = app();
    app.add_note(Note::new("n".into(), "pen", PageTemplate::Blank, 1));
    let ctx = egui::Context::default();
    crate::ui::configure(&ctx, &app.resources);
    let ppp = 1.5;
    let mut time = 0.0;
    // One frame. `pen` is (phase, x, pressure, eraser); egui repeats it as a touch.
    let mut frame = |app: &mut FreeInkApp,
                     pen: &[(PointerPhase, f64, f64, bool)],
                     palm: &[(TouchPhase, f32)]| {
        let mut events = Vec::new();
        let mut touch = |phase, x| {
            let pos = pos2(x, 500.);
            events.push(Event::Touch {
                device_id: egui::TouchDeviceId(0),
                id: egui::TouchId(0),
                phase,
                pos,
                force: None,
            });
            events.push(Event::PointerMoved(pos));
            if phase != TouchPhase::Move {
                events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: phase == TouchPhase::Start,
                    modifiers: Default::default(),
                });
            }
        };
        for &(phase, x, pressure, eraser_tip) in pen {
            app.pen_queue.lock().unwrap().push(PointerEvent {
                pointer_id: 7,
                source: InputSource::Pen,
                phase,
                x: x * ppp,
                y: 500. * ppp,
                pressure,
                tilt_x: 20.,
                tilt_y: -10.,
                twist: 0.,
                eraser_tip,
                button: Button::Main,
                time_ms: 0.,
                pen_ms: None,
            });
            let phase = match phase {
                Down => TouchPhase::Start,
                Up => TouchPhase::End,
                _ => TouchPhase::Move,
            };
            touch(phase, x as f32);
        }
        for &(phase, x) in palm {
            touch(phase, x);
        }
        time += 0.016;
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1420., 920.))),
            time: Some(time),
            events,
            ..Default::default()
        };
        input
            .viewports
            .get_mut(&egui::ViewportId::ROOT)
            .unwrap()
            .native_pixels_per_point = Some(ppp as f32);
        let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
    };
    frame(&mut app, &[], &[]);

    // Every sample keeps its own pressure and tilt, once, at the right place.
    app.smoothing = SmoothingLevel::Off;
    frame(&mut app, &[(Hover, 700., 0., false)], &[]);
    frame(&mut app, &[(Down, 700., 0.1, false)], &[]);
    let batch = [(Move, 720., 0.4, false), (Move, 740., 0.9, false)];
    frame(&mut app, &batch, &[]);
    frame(&mut app, &[(Up, 750., 0., false)], &[]);
    let Item::Stroke { points, .. } = &*app.current_page().items[0] else {
        panic!("expected a stroke");
    };
    let pressures: Vec<f64> = points.iter().map(|p| p.p).collect();
    assert_eq!(pressures, [0.1, 0.4, 0.9, 0.9]);
    assert!(points.iter().take(3).all(|p| (p.tx, p.ty) == (20., -10.)));
    let length = points[3].x - points[0].x;
    assert!((length - 50. / app.zoom as f64).abs() < 0.01, "{length}");

    let sharp = &app.views[&0].surface;
    assert_eq!(sharp.scale, app.zoom * ppp as f32, "150% display");

    // The fountain pen writes ink of a pen, with the width of its nib as the pressure.
    app.tool = ActiveTool::Fountain;
    for (pressure, widths) in [(true, 0.3..0.45), (false, 0.5..0.51)] {
        app.pressure = pressure;
        frame(&mut app, &[(Down, 700., 0.5, false)], &[]);
        frame(&mut app, &[(Move, 740., 0.5, false)], &[]);
        frame(&mut app, &[(Up, 750., 0., false)], &[]);
        let ink = app.current_page_mut().items.pop().unwrap();
        let Item::Stroke { tool, points, .. } = &*ink else {
            panic!("expected a stroke");
        };
        assert_eq!(*tool, InkTool::Pen);
        assert!(points.iter().all(|p| widths.contains(&p.p)), "{points:?}");
    }
    (app.tool, app.pressure) = (ActiveTool::Pen, true);

    // A palm resting next to the pen draws nothing.
    use TouchPhase::{End, Move as Slide, Start};
    frame(&mut app, &[(Hover, 700., 0., false)], &[(Start, 900.)]);
    frame(&mut app, &[], &[(Slide, 950.)]);
    frame(&mut app, &[], &[(End, 950.)]);
    assert_eq!(app.current_page().items.len(), 1);

    // A palm that lands first is dropped when the pen touches.
    for _ in 0..40 {
        frame(&mut app, &[], &[]);
    }
    frame(&mut app, &[], &[(Start, 900.)]);
    assert_eq!(app.drawing, Some(InputSource::Touch));
    frame(&mut app, &[(Down, 600., 0.5, false)], &[(Slide, 950.)]);
    frame(&mut app, &[(Up, 610., 0., false)], &[(End, 950.)]);
    assert_eq!(app.current_page().items.len(), 2);

    // The eraser end erases with any tool selected, and the tool stays selected.
    frame(&mut app, &[(Down, 720., 0.5, true)], &[]);
    frame(&mut app, &[(Up, 720., 0., true)], &[]);
    assert_eq!(app.current_page().items.len(), 1);
    assert_eq!(app.tool, ActiveTool::Pen);

    // Opening another note mid-stroke does not carry the ink over.
    frame(&mut app, &[(Down, 700., 0.5, false)], &[]);
    app.switch_note(1);
    let count = app.current_page().items.len();
    frame(&mut app, &[(Up, 740., 0., false)], &[]);
    assert_eq!(app.current_page().items.len(), count);
    app.switch_note(0);

    // Fingers still draw when no pen is around.
    for _ in 0..40 {
        frame(&mut app, &[], &[]);
    }
    frame(&mut app, &[], &[(Start, 900.)]);
    frame(&mut app, &[], &[(End, 920.)]);
    assert_eq!(app.current_page().items.len(), 2);
}

#[test]
fn two_fingers_move_and_zoom_the_page_and_a_palm_does_not() {
    use egui::{pos2, vec2, Event, MouseWheelUnit, PointerButton, Pos2, RawInput, Rect};
    use egui::{TouchDeviceId, TouchId, TouchPhase, TouchPhase::*};
    let mut app = app();
    let mut note = Note::new("n".into(), "touch", PageTemplate::Blank, 1);
    note.pages = vec![Page::new(PageTemplate::Blank); 5];
    app.add_note(note);
    app.set_zoom(1.0);
    let ctx = egui::Context::default();
    crate::ui::configure(&ctx, &app.resources);
    let mut time = 10.0;
    let mut frame = |app: &mut FreeInkApp, seconds: f64, events: Vec<Event>| {
        time += seconds;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1420., 920.))),
            time: Some(time),
            modifiers: match events[..] {
                [Event::MouseWheel { modifiers, .. }] => modifiers,
                _ => Default::default(),
            },
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
    };
    // The first finger is the pointer, too.
    let finger = |id: u64, phase: TouchPhase, x: f32, y: f32| {
        let pos = pos2(x, y);
        let mut events = vec![Event::Touch {
            device_id: TouchDeviceId(0),
            id: TouchId(id),
            phase,
            pos,
            force: None,
        }];
        if id == 0 {
            events.push(Event::PointerMoved(pos));
            if phase != Move {
                events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: phase == Start,
                    modifiers: Default::default(),
                });
            }
        }
        events
    };
    let both = |phase, a: (f32, f32), b: (f32, f32)| {
        [finger(0, phase, a.0, a.1), finger(1, phase, b.0, b.1)].concat()
    };
    let lift = |app: &mut FreeInkApp, frame: &mut dyn FnMut(&mut FreeInkApp, f64, Vec<Event>)| {
        frame(app, 0.016, both(End, (800., 500.), (900., 500.)));
        frame(app, 1.0, vec![]);
    };
    frame(&mut app, 0.016, vec![]);

    // The first finger lands alone and begins to draw.
    frame(&mut app, 0.016, finger(0, Start, 800., 500.));
    frame(&mut app, 0.016, finger(0, Move, 801., 500.));
    assert_eq!(app.drawing, Some(InputSource::Touch));
    frame(&mut app, 0.016, finger(1, Start, 900., 500.));
    let (pan, middle) = (app.pan, app.view_size.x / 2.0);
    let left = 1420.0 - app.view_size.x;
    let on_page = |app: &FreeInkApp, x: f32| (x - left - middle - app.pan.x) / app.zoom;
    let under = on_page(&app, 850.5);
    frame(&mut app, 0.016, both(Move, (750., 500.), (949., 500.)));
    assert!((app.zoom - 199. / 99.).abs() < 0.01, "{}", app.zoom);
    assert!((on_page(&app, 849.5) - under).abs() < 0.6);
    let zoom = app.zoom;
    frame(&mut app, 0.016, both(Move, (750., 450.), (949., 450.)));
    assert_eq!(app.zoom, zoom, "both moved the same way");
    assert!(app.pan.y < pan.y - 40.0);
    // Fingers that touch are no distance apart.
    let zoom = app.zoom;
    frame(&mut app, 0.016, both(Move, (800., 450.), (800., 450.)));
    frame(&mut app, 0.016, both(Move, (800., 450.), (800., 450.)));
    frame(&mut app, 0.016, both(Move, (750., 450.), (949., 450.)));
    assert!((0.25..=3.0).contains(&app.zoom), "{}", app.zoom);
    app.zoom = zoom;
    // One finger that stays does not draw.
    frame(&mut app, 0.016, finger(1, End, 949., 450.));
    frame(&mut app, 0.016, finger(0, Move, 700., 480.));
    lift(&mut app, &mut frame);
    assert!(app.current_note().pages.iter().all(|p| p.items.is_empty()));

    // A hand that comes down during a long stroke neither ends it nor moves the page.
    let view = (app.pan, app.zoom);
    frame(&mut app, 0.016, finger(0, Start, 800., 500.));
    frame(&mut app, 0.5, finger(0, Move, 820., 500.));
    frame(&mut app, 0.016, finger(1, Start, 900., 600.));
    frame(&mut app, 0.016, both(Move, (840., 500.), (930., 640.)));
    lift(&mut app, &mut frame);
    assert_eq!((app.pan, app.zoom), view);
    assert_eq!(app.current_page().items.len(), 1);

    // What the first finger erased comes back.
    app.tool = ActiveTool::ObjectEraser;
    frame(&mut app, 0.016, finger(0, Start, 820., 500.));
    assert!(app.current_page().items.is_empty());
    frame(&mut app, 0.016, finger(1, Start, 900., 500.));
    lift(&mut app, &mut frame);
    assert_eq!(app.current_page().items.len(), 1);
    app.tool = ActiveTool::Pen;
    assert_eq!((app.pan, app.zoom), view);

    // Nor does one that rests beside a pen, also after the pen has gone.
    let pen = |phase| PointerEvent {
        pointer_id: 7,
        source: InputSource::Pen,
        phase,
        x: 700.,
        y: 500.,
        pressure: 0.5,
        tilt_x: 0.,
        tilt_y: 0.,
        twist: 0.,
        eraser_tip: false,
        button: Button::Main,
        time_ms: 0.,
        pen_ms: None,
    };
    frame(&mut app, 0.016, both(Start, (800., 500.), (900., 500.)));
    app.pen_queue.lock().unwrap().push(pen(PointerPhase::Hover));
    frame(&mut app, 0.016, vec![]);
    frame(&mut app, 2.0, both(Move, (780., 560.), (930., 580.)));
    lift(&mut app, &mut frame);
    assert_eq!((app.pan, app.zoom), view);
    assert_eq!(app.current_page().items.len(), 1);

    // A touchpad reports zooming by itself (Mac), or as a wheel with Ctrl (Windows).
    frame(&mut app, 0.016, vec![Event::PointerMoved(pos2(850., 500.))]);
    app.set_zoom(1.0);
    for _ in 0..10 {
        frame(&mut app, 0.016, vec![Event::Zoom(1.002)]);
    }
    assert!((app.zoom - 1.02).abs() < 0.001, "{}", app.zoom);
    let before = app.pan;
    let wheel = Event::MouseWheel {
        unit: MouseWheelUnit::Line,
        delta: vec2(0., 1.),
        modifiers: egui::Modifiers::CTRL,
    };
    frame(&mut app, 0.016, vec![wheel]);
    for _ in 0..30 {
        frame(&mut app, 0.016, vec![]);
    }
    assert!((1.15..1.35).contains(&app.zoom), "{}", app.zoom);
    assert!(app.pan.y < before.y, "zooms at the pointer");
}

#[test]
fn erasers_reach_wrapped_lines_and_one_undo_brings_back_a_swipe() {
    use egui::{pos2, vec2, Event, PointerButton, Pos2, RawInput, Rect};
    let mut app = app();
    app.add_note(Note::new("n".into(), "erase", PageTemplate::Blank, 1));
    for y in [100.0, 400.0] {
        app.text_edit = typing(None, &"many words ".repeat(12));
        let text = app.text_edit.as_mut().unwrap();
        // Wide enough that the first ends above the second with any system's font.
        (text.y, text.w) = (y, 400.0);
        app.commit_text_edit();
    }
    let box_ = app.bounds(&app.current_page().items[0]);
    assert!((60.0..280.0).contains(&box_.h), "{} high", box_.h);
    let low = box_.y + box_.h - 15.0;
    app.apply_pixel_eraser(vec![freeink_core::MaskPoint { x: 50.0, y: low }]);
    assert_eq!(app.current_page().items[0].erasures().len(), 1);
    assert_eq!(app.current_page().items[1].erasures().len(), 0);
    app.undo();

    let ctx = egui::Context::default();
    crate::ui::configure(&ctx, &app.resources);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1420., 920.));
    let frame = |app: &mut FreeInkApp, events| {
        let input = RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
    };
    app.tool = ActiveTool::ObjectEraser;
    frame(&mut app, vec![]);
    let canvas = pos2(
        screen.right() - app.view_size.x / 2. - PAGE_W as f32 * app.zoom / 2.,
        screen.bottom() - app.view_size.y + PAGE_MARGIN,
    );
    let zoom = app.zoom;
    let at = |y: f64| canvas + vec2(50., y as f32) * zoom;
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let (a, b) = (at(low), at(415.0));
    frame(&mut app, vec![Event::PointerMoved(a), button(a, true)]);
    frame(&mut app, vec![Event::PointerMoved(b)]);
    frame(&mut app, vec![button(b, false)]);
    assert_eq!(app.current_page().items.len(), 0);
    app.undo();
    assert_eq!(app.current_page().items.len(), 2);

    // The pixel eraser takes the ink away while it moves, and one undo brings it back.
    app.tool = ActiveTool::PixelEraser;
    app.eraser_width = 60.;
    frame(&mut app, vec![]);
    let picture = |app: &FreeInkApp| app.views[&0].surface.dry.data().to_vec();
    let whole = picture(&app);
    let (a, b) = (at(low), at(415.0));
    let halfway = a + (b - a) / 2.;
    frame(&mut app, vec![Event::PointerMoved(a), button(a, true)]);
    let first = picture(&app);
    assert_ne!(first, whole);
    frame(&mut app, vec![Event::PointerMoved(halfway)]);
    frame(&mut app, vec![Event::PointerMoved(b)]);
    let last = picture(&app);
    assert_ne!(last, first);
    let marks = |app: &FreeInkApp| -> Vec<usize> {
        let items = app.current_page().items.iter();
        items.map(|it| it.erasures().len()).collect()
    };
    assert!(marks(&app) == [0, 0], "nothing is cut before the end");
    frame(&mut app, vec![button(b, false)]);
    frame(&mut app, vec![]);
    assert!(marks(&app) == [1, 1]);
    app.undo();
    frame(&mut app, vec![]);
    assert!(picture(&app) == whole);
    // Nor does one that was given up leave anything.
    frame(&mut app, vec![Event::PointerMoved(a), button(a, true)]);
    assert!(picture(&app) != whole);
    app.discard_gesture();
    frame(&mut app, vec![button(a, false)]);
    frame(&mut app, vec![]);
    assert!(picture(&app) == whole && marks(&app) == [0, 0]);
}

#[test]
fn images_move_resize_layer_and_undo() {
    use egui::{pos2, vec2, Event, PointerButton, Pos2, RawInput, Rect};
    let mut app = app();
    app.add_note(Note::new("n".into(), "img", PageTemplate::Blank, 1));
    let ctx = egui::Context::default();
    crate::ui::configure(&ctx, &app.resources);
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1420., 920.));
    let mut time = 0.0;
    let mut frame = |app: &mut FreeInkApp, events| {
        time += 0.016;
        let input = RawInput {
            screen_rect: Some(screen),
            time: Some(time),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
    };
    frame(&mut app, vec![]);
    // Drag between two page points, checking that nothing changes before the release.
    let mut drag = |app: &mut FreeInkApp, from: (f64, f64), to: (f64, f64)| {
        let canvas = pos2(
            screen.right() - app.view_size.x,
            screen.bottom() - app.view_size.y,
        );
        let left = canvas.x + (app.view_size.x - PAGE_W as f32 * app.zoom) / 2.;
        let top = canvas.y + PAGE_MARGIN + app.pan.y;
        let at = |p: (f64, f64)| pos2(left, top) + vec2(p.0 as f32, p.1 as f32) * app.zoom;
        let (a, b) = (at(from), at(to));
        let button = |pos, pressed| Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let before = app.current_page().items.clone();
        frame(app, vec![Event::PointerMoved(a), button(a, true)]);
        frame(app, vec![Event::PointerMoved(a + (b - a) / 2.)]);
        frame(app, vec![Event::PointerMoved(b)]);
        assert_eq!(app.current_page().items, before);
        frame(app, vec![button(b, false)]);
    };
    let image_box = |app: &FreeInkApp| {
        let mut items = app.current_page().items.iter();
        items
            .find(|it| matches!(***it, Item::Image { .. }))
            .map(|it| app.bounds(it))
            .unwrap()
    };
    let near = |a: f64, b: f64| assert!((a - b).abs() < 1.0, "{a} is not {b}");

    let img = import_image_rgba(200, 100, vec![200; 200 * 100 * 4]).unwrap();
    app.insert_image(img.clone());
    assert!(app.selection.len() == 1 && app.tool == ActiveTool::Lasso);
    let b = image_box(&app);
    near(b.x + b.w / 2., PAGE_W / 2.);
    assert!(b.y >= 0. && b.y + b.h < app.view_size.y as f64 / app.zoom as f64);

    // Move it, then pull its bottom right corner: the shape is kept.
    let mid = (b.x + b.w / 2., b.y + b.h / 2.);
    drag(&mut app, mid, (mid.0 - 100., mid.1 + 40.));
    let m = image_box(&app);
    near(m.x, b.x - 100.);
    near(m.y, b.y + 40.);
    near(m.w, b.w);
    let corner = (m.x + m.w, m.y + m.h);
    drag(&mut app, corner, (corner.0 + 100., corner.1 + 50.));
    let r = image_box(&app);
    near(r.w, m.w + 100.);
    near(r.w / r.h, 2.);
    near(r.x, m.x);
    // One undo per drag.
    app.undo();
    near(image_box(&app).w, m.w);
    app.undo();
    near(image_box(&app).x, b.x);
    app.redo();
    app.redo();
    near(image_box(&app).w, r.w);

    // A tap selects, a second image goes elsewhere, layers swap and Delete removes.
    app.selection.clear();
    let inside = (r.x + 20., r.y + 20.);
    drag(&mut app, inside, inside);
    assert!(app.selection.len() == 1);
    let first = app.selection.clone();
    app.insert_image(img.clone());
    app.insert_image(img);
    let boxes: Vec<_> = app
        .current_page()
        .items
        .iter()
        .map(|i| app.bounds(i))
        .collect();
    assert!(boxes[1].x != boxes[2].x);
    app.selection = first.clone();
    app.layer_selection(true);
    assert!(crate::state::is_selected(
        &first,
        &app.current_page().items[2]
    ));
    app.layer_selection(false);
    assert!(crate::state::is_selected(
        &first,
        &app.current_page().items[0]
    ));
    app.delete_selection();
    assert_eq!(app.current_page().items.len(), 2);
}

#[test]
fn text_boxes_near_the_right_edge_are_wide_enough() {
    use egui::{Event, PointerButton, RawInput, Rect};
    let mut app = app();
    app.tool = ActiveTool::Text;
    let ctx = egui::Context::default();
    crate::ui::configure(&ctx, &app.resources);
    let screen = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(1420., 920.));
    let frame = |app: &mut FreeInkApp, events| {
        let input = RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
    };
    frame(&mut app, vec![]);
    frame(&mut app, vec![]);
    // The page is 816 wide in the middle of the canvas, right of the sidebar.
    let canvas = Rect::from_min_max(egui::pos2(1420. - app.view_size.x, 136.), screen.max);
    let pos = canvas.center() + Vec2::new(PAGE_W as f32 / 2. * app.zoom - 6., 0.);
    for pressed in [true, false] {
        let click = Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(&mut app, vec![Event::PointerMoved(pos), click]);
    }
    let text = app.text_edit.as_ref().expect("a click starts a text box");
    assert!(text.w >= 180. && text.x + text.w <= PAGE_W);
}

#[test]
fn a_finger_taken_away_by_the_system_draws_nothing_and_closing_keeps_the_stroke() {
    use egui::{pos2, vec2, Event, PointerButton, RawInput, Rect, TouchPhase};
    let mut app = app();
    let ctx = egui::Context::default();
    crate::ui::configure(&ctx, &app.resources);
    let frame = |app: &mut FreeInkApp, events| {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1420., 920.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
    };
    frame(&mut app, vec![]);
    frame(&mut app, vec![]);
    let before = app.current_page().items.len();
    let (from, to) = (pos2(800., 600.), pos2(860., 620.));
    let touch = |phase, pos| Event::Touch {
        device_id: egui::TouchDeviceId(0),
        id: egui::TouchId(0),
        phase,
        pos,
        force: None,
    };
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    let draw = |app: &mut FreeInkApp| {
        let start = vec![
            touch(TouchPhase::Start, from),
            Event::PointerMoved(from),
            button(from, true),
        ];
        frame(app, start);
        let next = vec![touch(TouchPhase::Move, to), Event::PointerMoved(to)];
        frame(app, next);
        assert!(app.drawing.is_some());
    };
    draw(&mut app);
    let cancel = vec![touch(TouchPhase::Cancel, to), Event::PointerGone];
    frame(&mut app, cancel);
    assert!(app.drawing.is_none(), "saving and shortcuts go on");
    assert_eq!(app.current_page().items.len(), before);

    // A normal lift also ends with the pointer gone.
    draw(&mut app);
    let lift = vec![
        touch(TouchPhase::End, to),
        button(to, false),
        Event::PointerGone,
    ];
    frame(&mut app, lift);
    assert_eq!(app.current_page().items.len(), before + 1);

    draw(&mut app);
    assert!(app.may_close(&ctx));
    let saved = app.store.as_ref().unwrap().load_all().unwrap().notes;
    assert_eq!(saved[0].0.pages[0].items.len(), before + 2);
}

#[test]
fn held_keys_the_right_button_and_the_ruler() {
    use egui::{vec2, Event, Key, PointerButton, Pos2, RawInput, Rect};
    let mut app = app();
    app.add_note(Note::new("n".into(), "n", PageTemplate::Blank, 1));
    let ctx = egui::Context::default();
    crate::ui::configure(&ctx, &app.resources);
    let mut time = 0.;
    let mut frame = |app: &mut FreeInkApp, seconds: f64, events| {
        time += seconds;
        let size = vec2(1420., 920.);
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, size)),
            time: Some(time),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.frame(ctx));
    };
    let key = |key, pressed| Event::Key {
        key,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: Default::default(),
    };
    let button = |pos, button, pressed| Event::PointerButton {
        pos,
        button,
        pressed,
        modifiers: Default::default(),
    };
    (0..3).for_each(|_| frame(&mut app, 0.02, vec![]));

    let middle = Pos2::new(840., 500.);
    // A key that is held gives its tool only for that time, a short press for good.
    for (k, tool) in [
        (Key::E, ActiveTool::ObjectEraser),
        (Key::V, ActiveTool::Hand),
        (Key::L, ActiveTool::Lasso),
    ] {
        for (seconds, after) in [(0.5, ActiveTool::Pen), (0.1, tool)] {
            app.tool = ActiveTool::Pen;
            frame(&mut app, 0.02, vec![key(k, true)]);
            frame(&mut app, seconds, vec![]);
            assert_eq!((app.tool, app.passing_tool()), (tool, Some(tool)));
            frame(&mut app, 0.02, vec![key(k, false)]);
            assert_eq!(app.tool, after, "{k:?} for {seconds}");
            assert_eq!(app.passing_tool(), None);
        }
        // Even a whole click between frames counts as using the held key.
        for split in 1..=5 {
            app.tool = ActiveTool::Pencil;
            let mut events = vec![
                key(k, true),
                Event::PointerMoved(middle),
                button(middle, PointerButton::Primary, true),
                button(middle, PointerButton::Primary, false),
                key(k, false),
            ];
            let rest = events.split_off(split);
            frame(&mut app, 0.02, events);
            frame(&mut app, 0.02, rest);
            assert_eq!(app.tool, ActiveTool::Pencil, "{k:?} split at {split}");
            assert_eq!(app.passing_tool(), None);
        }
        // The last auto-repeat can arrive in the same frame as the release.
        frame(&mut app, 0.02, vec![key(k, true)]);
        frame(&mut app, 0.5, vec![key(k, true), key(k, false)]);
        assert_eq!(app.tool, ActiveTool::Pencil);
        // A tap that ends before the click still chooses the tool.
        frame(
            &mut app,
            0.02,
            vec![
                key(k, true),
                key(k, false),
                button(middle, PointerButton::Primary, true),
                button(middle, PointerButton::Primary, false),
            ],
        );
        assert_eq!((app.tool, app.passing_tool()), (tool, None));
    }
    // Key-up during a stroke waits for the lift, then the pen is ready immediately.
    app.tool = ActiveTool::Pen;
    frame(
        &mut app,
        0.02,
        vec![
            key(Key::E, true),
            button(middle, PointerButton::Primary, true),
        ],
    );
    frame(&mut app, 0.02, vec![key(Key::E, false)]);
    assert_eq!(app.tool, ActiveTool::ObjectEraser);
    frame(
        &mut app,
        0.02,
        vec![button(middle, PointerButton::Primary, false)],
    );
    assert_eq!((app.tool, app.passing_tool()), (ActiveTool::Pen, None));

    // A key that went down during a stroke and stays down gives its tool after the lift.
    let click = |down| button(middle, PointerButton::Primary, down);
    frame(&mut app, 0.02, vec![click(true)]);
    frame(&mut app, 0.02, vec![key(Key::E, true)]);
    frame(&mut app, 0.02, vec![click(false)]);
    frame(&mut app, 0.5, vec![key(Key::E, true)]);
    assert_eq!(app.tool, ActiveTool::ObjectEraser);
    frame(&mut app, 0.5, vec![key(Key::E, false)]);
    assert_eq!(app.tool, ActiveTool::Pen);

    // A tablet can send the whole tap through the native queue before key-up.
    let pen = PointerEvent {
        source: InputSource::Pen,
        phase: PointerPhase::Down,
        ..app.last_sample.unwrap()
    };
    app.pen_queue.lock().unwrap().extend([
        pen,
        PointerEvent {
            phase: PointerPhase::Up,
            ..pen
        },
    ]);
    frame(&mut app, 0.02, vec![key(Key::E, true), key(Key::E, false)]);
    assert_eq!((app.tool, app.passing_tool()), (ActiveTool::Pen, None));

    // With another key before the first is let go, the tool before both is back.
    frame(&mut app, 0.02, vec![key(Key::E, true)]);
    frame(&mut app, 0.5, vec![key(Key::E, true), key(Key::L, true)]);
    assert_eq!(app.tool, ActiveTool::Lasso);
    frame(&mut app, 0.5, vec![key(Key::E, false)]);
    frame(&mut app, 0.02, vec![key(Key::L, false)]);
    assert_eq!(app.tool, ActiveTool::Pen);

    let tool_of = |action| match action {
        ButtonAction::Tool(tool) => Some(tool),
        ButtonAction::Command(_) => None,
    };
    // A key that is down only during the drag.
    let with = std::cell::Cell::new(None);
    let mut drag = |app: &mut FreeInkApp, which, way: &[(f32, f32)]| {
        let way: Vec<Pos2> = way.iter().map(|&(x, y)| middle + vec2(x, y)).collect();
        let (first, last) = (way[0], way[way.len() - 1]);
        let mut start = vec![Event::PointerMoved(first), button(first, which, true)];
        start.splice(0..0, with.get().map(|k| key(k, true)));
        frame(app, 0.02, start);
        for &pos in &way[1..] {
            frame(app, 0.02, vec![Event::PointerMoved(pos)]);
            let own = match which {
                PointerButton::Middle => tool_of(app.middle_button),
                PointerButton::Secondary => tool_of(app.right_button),
                _ => with.get().and(tool_of(app.right_button)),
            };
            assert_eq!(app.passing_tool(), own, "its name is shown");
            assert_eq!(app.hand_at(&ctx), Some(pos), "beside the pointer");
        }
        let mut end = vec![button(last, which, false)];
        end.extend(with.get().map(|k| key(k, false)));
        frame(app, 0.02, end);
        frame(app, 0.02, vec![]);
    };
    let (left, right) = (PointerButton::Primary, PointerButton::Secondary);
    let count = |app: &FreeInkApp| app.current_page().items.len();
    drag(
        &mut app,
        left,
        &[(-100., -200.), (0., -190.), (100., -200.)],
    );
    assert_eq!(count(&app), 1);

    // A lasso goes away with the right button or its key, too. What it caught can be moved with any
    // tool, until that is used beside it.
    app.right_button = ButtonAction::Tool(ActiveTool::SquareLasso);
    app.last_lasso = ActiveTool::SquareLasso;
    let around = [(-150., -240.), (0., -230.), (150., -110.)];
    let top = |app: &FreeInkApp| app.bounds(&app.current_page().items[0]).y;
    for tool in [ActiveTool::Hand, ActiveTool::Text, ActiveTool::Pen] {
        for (which, k) in [(right, None), (left, Some(Key::L))] {
            app.tool = tool;
            with.set(k);
            drag(&mut app, which, &around);
            with.set(None);
            assert_eq!((app.selection.len(), app.tool), (1, tool), "{k:?}");
            for (from, to) in [(-195., -145.), (-145., -195.)] {
                let before = top(&app);
                drag(&mut app, left, &[(0., from), (0., -170.), (0., to)]);
                let way = top(&app) - before;
                assert!(
                    (way - f64::from(to - from)).abs() < 1.,
                    "{tool:?} {k:?} {way}"
                );
                assert_eq!((app.selection.len(), app.tool), (1, tool));
            }
        }
    }
    drag(&mut app, left, &[(-50., 0.), (0., 5.), (50., 0.)]);
    assert_eq!((app.selection.len(), count(&app)), (0, 2), "it writes on");
    app.undo();
    // An eraser goes away with the button.
    app.tool = ActiveTool::Pen;
    app.right_button = ButtonAction::Tool(ActiveTool::ObjectEraser);
    drag(&mut app, right, &[(0., -240.), (0., -150.), (0., -100.)]);
    assert_eq!((count(&app), app.tool), (0, ActiveTool::Pen));

    // The middle button has a tool of its own.
    app.undo();
    app.middle_button = ButtonAction::Tool(ActiveTool::ObjectEraser);
    app.right_button = ButtonAction::Tool(ActiveTool::Lasso);
    let way = [(0., -240.), (0., -150.), (0., -100.)];
    drag(&mut app, PointerButton::Middle, &way);
    assert_eq!((count(&app), app.tool), (0, ActiveTool::Pen));

    // A line that starts at a side of the ruler follows it, others are free.
    app.ruler = true;
    let wavy = |y: f32| [(-80., y), (-20., y + 30.), (60., y - 25.), (90., y + 9.)];
    let spread = |app: &FreeInkApp| {
        let items = &app.current_page().items;
        let Item::Stroke { points, width, .. } = &**items.last().unwrap() else {
            panic!("no ink");
        };
        let y = || points.iter().map(|p| p.y);
        assert_eq!(*width, app.width);
        y().fold(f64::MIN, f64::max) - y().fold(f64::MAX, f64::min)
    };
    // The canvas ends at the edge of the window.
    let canvas_top = 920. - app.view_size.y;
    let to_middle = canvas_top + app.view_size.y / 2. - middle.y;
    let side = to_middle + 40.;
    drag(&mut app, left, &wavy(side));
    assert!(spread(&app) < 0.01, "{}", spread(&app));
    drag(&mut app, left, &wavy(side + 90.));
    assert!(spread(&app) > 20.);
    assert_eq!(count(&app), 2);

    // It is moved by its middle and turned by its ends, and draws nothing then.
    let to = |y: f32| (60., to_middle + y);
    drag(&mut app, left, &[to(0.), to(-50.), to(-100.)]);
    assert_eq!(count(&app), 2);
    drag(&mut app, left, &wavy(side - 100.));
    assert!(count(&app) == 3 && spread(&app) < 0.01);
    let end = 380. * app.zoom.min(1.);
    drag(
        &mut app,
        left,
        &[
            (end, to_middle - 100.),
            (end, to_middle),
            (end, to_middle + 60.),
        ],
    );
    assert_eq!(count(&app), 3);
    assert!(
        app.ruler_place.degrees() > 90,
        "{}",
        app.ruler_place.degrees()
    );
}

#[test]
fn a_page_area_without_room_ends_nothing() {
    use egui::{pos2, vec2, Event, Key, Modifiers, RawInput, Rect};
    let mut app = app();
    app.add_page();
    app.ruler = true;
    let ctx = egui::Context::default();
    crate::ui::configure(&ctx, &app.resources);
    for size in [vec2(80., 40.), vec2(0., 0.)] {
        let events = vec![Event::Key {
            key: Key::E,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }];
        let screen_rect = Some(Rect::from_min_size(pos2(0., 0.), size));
        let input = RawInput {
            screen_rect,
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.frame(ctx));
    }
    app.view_size = vec2(-10., -20.);
    app.turn_to_page(1);
    let none = Rect::from_min_max(pos2(10., 10.), pos2(2., 2.));
    app.hold_ruler(pos2(5., 5.), none);
    app.drag_ruler(pos2(8., 8.), none);

    app.close_all_tabs();
    app.open_export_modal();
    assert!(
        !app.export_modal.open,
        "an export of a note that nobody sees"
    );
}

#[test]
fn wheel_crosses_blank_pages_without_backtracking_or_uploading_more_paper() {
    use egui::{pos2, vec2, Event, MouseWheelUnit, RawInput};
    let mut app = app();
    let mut note = Note::new("n".into(), "wheel", PageTemplate::Ruled, 1);
    note.pages.resize(10, Page::new(PageTemplate::Ruled));
    app.add_note(note);
    let ctx = egui::Context::default();
    crate::ui::configure(&ctx, &app.resources);
    let mut time = 0.;
    let mut frame = |app: &mut FreeInkApp, lines: f32, dt: f64| {
        time += dt;
        let mut events = vec![Event::PointerMoved(pos2(720., 500.))];
        if lines != 0. {
            events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Line,
                delta: vec2(0., lines),
                modifiers: Default::default(),
            });
        }
        let input = RawInput {
            time: Some(time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1420., 920.))),
            events,
            ..Default::default()
        };
        let before = app.pan.y;
        let _ = ctx.run(input, |ctx| app.draw_workspace(ctx));
        app.pan.y - before
    };
    let tick = 1. / 60.;
    frame(&mut app, 0., tick);
    let paper = app.views[&0].texture.as_ref().unwrap().id();
    for i in 0..140 {
        let step = frame(&mut app, -1., if i % 27 == 0 { 0.09 } else { tick });
        assert!((-80.0..0.).contains(&step), "frame {i} moved {step}");
        let ahead = app.page_at(2. * app.view_size.y - step);
        assert!(app.views.contains_key(&ahead));
        for view in app.views.values() {
            assert_eq!(view.texture.as_ref().unwrap().id(), paper);
        }
    }
    assert!(app.current_page_idx >= 5);
    for _ in 0..4 {
        assert!(frame(&mut app, 0., tick) <= 0.);
    }
    // One reverse tick immediately followed by a forward tick must not jerk the page back.
    assert!(frame(&mut app, 1., tick) <= 0.);
    assert!(frame(&mut app, -1., tick) <= 0.);
    for _ in 0..30 {
        assert!(frame(&mut app, 0., tick) <= 0.);
    }
    assert!((app.pan.y + 5600.).abs() < 0.1);
    // A deliberate change of direction still travels the full distance.
    frame(&mut app, 1., tick);
    for _ in 0..30 {
        frame(&mut app, 0., tick);
    }
    assert!((app.pan.y + 5560.).abs() < 0.1);
}

/// Many pens have a button that sends two clicks of the left mouse button.
#[test]
fn a_double_click_and_the_buttons_run_what_was_chosen() {
    use crate::state::Command;
    use egui::{vec2, Event, PointerButton, RawInput, Rect};
    let mut app = app();
    app.add_note(Note::new("n".into(), "n", PageTemplate::Blank, 1));
    let ctx = egui::Context::default();
    crate::ui::configure(&ctx, &app.resources);
    let mut time = 0.;
    let mut frame = |app: &mut FreeInkApp, seconds: f64, events| {
        time += seconds;
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1420., 920.))),
            time: Some(time),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.frame(ctx));
        time * 1000.
    };
    let at = Pos2::new(840., 500.);
    let mut click = |app: &mut FreeInkApp, button, pos, wait| {
        let press = |pressed| Event::PointerButton {
            pos,
            button,
            pressed,
            modifiers: Default::default(),
        };
        frame(app, wait, vec![Event::PointerMoved(pos), press(true)]);
        frame(app, 0.02, vec![press(false)])
    };
    let count = |app: &FreeInkApp| app.current_page().items.len();
    let left = PointerButton::Primary;
    (0..2).for_each(|_| _ = click(&mut app, left, at, 1.));
    assert_eq!(
        (count(&app), app.click_waits),
        (2, false),
        "nothing waits before it is chosen"
    );

    app.double_click = ButtonAction::Tool(ActiveTool::ObjectEraser);
    for tool in [ActiveTool::ObjectEraser, ActiveTool::Pen] {
        click(&mut app, left, at, 1.);
        click(&mut app, left, at, 0.05);
        assert_eq!(
            (app.tool, count(&app)),
            (tool, 2),
            "no dot, and nothing erased"
        );
    }
    // Two dots of a hand stay dots: slow ones, and those beside each other.
    click(&mut app, left, at + vec2(50., 0.), 1.);
    assert!(app.click_waits);
    click(&mut app, left, at + vec2(50., 0.), 0.5);
    click(&mut app, left, at + vec2(56., 0.), 0.05);
    click(&mut app, PointerButton::Middle, at, 1.);
    assert_eq!((app.tool, count(&app)), (ActiveTool::Pen, 5));

    // The first click is not even in the history.
    app.undo();
    app.double_click = ButtonAction::Command(Command::Redo);
    click(&mut app, left, at, 1.);
    click(&mut app, left, at, 0.05);
    assert_eq!(count(&app), 5);
    app.middle_button = ButtonAction::Command(Command::Undo);
    app.right_button = ButtonAction::Command(Command::Nothing);
    click(&mut app, PointerButton::Middle, at, 1.);
    let now = click(&mut app, PointerButton::Secondary, at, 1.);
    assert_eq!((count(&app), app.drawing), (4, None));

    // The clicks of its button are not taken for those that drivers send with the tip of the pen.
    let last = app.last_sample.unwrap();
    let pen = |phase, ms| PointerEvent {
        source: InputSource::Pen,
        phase,
        time_ms: now + ms,
        button: Button::Main,
        ..last
    };
    let (up, hover) = (pen(PointerPhase::Up, 0.), pen(PointerPhase::Hover, 990.));
    app.palm.should_accept(&up);
    app.palm.should_accept(&hover);
    click(&mut app, left, at, 1.);
    click(&mut app, left, at, 0.05);
    assert_eq!((count(&app), app.drawing), (5, None));

    // A dot of the pen does not wait for ever if something else moves meanwhile.
    let dot = [pen(PointerPhase::Down, 9e3), pen(PointerPhase::Up, 9e3)];
    app.pen_queue.lock().unwrap().extend(dot);
    let away = Event::PointerMoved(at + vec2(90., 0.));
    frame(&mut app, 1., vec![away]);
    assert_eq!((count(&app), app.drawing), (6, None));

    // While the second click is held down, its tool is there, and then the one before again.
    let mut hold = |app: &mut FreeInkApp, tool, to: Pos2| {
        app.double_click = ButtonAction::Tool(tool);
        let press = |pos, pressed| Event::PointerButton {
            pos,
            button: left,
            pressed,
            modifiers: Default::default(),
        };
        frame(app, 2., vec![Event::PointerMoved(at), press(at, true)]);
        frame(app, 0.02, vec![press(at, false)]);
        frame(app, 0.05, vec![press(at, true)]);
        for k in 0..=4 {
            let pos = at.lerp(to, k as f32 / 4.);
            frame(app, 0.1, vec![Event::PointerMoved(pos)]);
        }
        frame(app, 0.02, vec![press(to, false)]);
        assert_eq!((app.tool, app.drawing), (ActiveTool::Pen, None));
    };
    let pan = app.pan;
    hold(&mut app, ActiveTool::Hand, at - vec2(0., 60.));
    assert!(app.pan.y < pan.y - 30., "{:?} {pan:?}", app.pan);
    assert_eq!(count(&app), 6);
    app.pan = pan;
    hold(&mut app, ActiveTool::ObjectEraser, at + vec2(20., 0.));
    assert!(count(&app) < 6);
    app.undo();
    assert_eq!(
        count(&app),
        6,
        "one step back, and no dot of the first click"
    );
    // Without a move, it is a tap of that tool.
    hold(&mut app, ActiveTool::ObjectEraser, at);
    assert_eq!(count(&app), 5);
}

#[test]
fn a_touchpad_on_windows_moves_the_page_evenly() {
    // Recorded on a laptop: milliseconds and parts of a step (120). One is exactly four steps.
    const SWIPE: [(f32, f32); 22] = [
        (0., -622.),
        (14.2, -498.),
        (30.3, -587.),
        (45.7, -471.),
        (61.4, -560.),
        (76.9, -477.),
        (93.6, -529.),
        (107.8, -419.),
        (123., -441.),
        (139.7, -480.),
        (155., -411.),
        (170.1, -396.),
        (186.6, -411.),
        (201.1, -370.),
        (217.4, -379.),
        (232.4, -344.),
        (248.3, -375.),
        (263.8, -317.),
        (279.3, -322.),
        (294.9, -287.),
        (310.7, -295.),
        (327.1, -278.),
    ];
    let ctx = egui::Context::default();
    for hz in [60., 120.] {
        let mut app = app();
        (app.pan, app.glide.pan) = (Vec2::ZERO, Vec2::ZERO);
        let mut steps = vec![];
        for frame in 0..hz as usize {
            let end = frame as f32 * 1000. / hz;
            let new = SWIPE
                .iter()
                .filter(|(at, _)| *at <= end && *at > end - 1000. / hz);
            let new: Vec<f32> = new.map(|(_, delta)| delta / 120.).collect();
            let part = new.iter().any(|delta| delta.fract() != 0.);
            let scroll = Vec2::new(0., new.iter().sum::<f32>() * 40.);
            steps.push(app.glide(&ctx, 1. / hz, scroll, part, false).y);
        }
        // Nothing is lost, and no frame of the swipe stands still or jumps.
        let all: f32 = SWIPE.iter().map(|(_, delta)| delta / 3.).sum();
        assert!((steps.iter().sum::<f32>() - all).abs() < 0.1);
        let moving = &steps[(hz * 0.08) as usize..(hz * 0.32) as usize];
        for pair in moving.windows(2) {
            let change = pair[1] / pair[0];
            assert!((0.6..1.5).contains(&change), "{hz} Hz: {moving:?}");
        }
    }
}

#[test]
fn a_page_that_is_slow_to_draw_stops_with_the_fingers() {
    let ctx = egui::Context::default();
    // The screen has 120 Hz, but a frame takes many turns of it.
    for slow in [0.04, 0.1] {
        let mut app = app();
        (app.pan, app.glide.pan) = (Vec2::ZERO, Vec2::ZERO);
        for _ in 0..200 {
            app.beat.even(1. / 120.);
        }
        let mut frame = |scroll: f32| {
            let time = app.beat.even(slow);
            let scroll = Vec2::new(0., scroll);
            app.glide(&ctx, time, scroll, true, false).y
        };
        let moved: f32 = (0..10).map(|_| frame(-150.)).sum();
        let rest = -1500. - moved;
        assert!(rest.abs() < 60., "{rest} are left when the fingers stop");
        let after: f32 = (0..3).map(|_| frame(0.)).sum();
        assert!((after - rest).abs() < 1., "{after} of {rest}");
    }
}

#[test]
fn every_notch_of_the_wheel_moves_the_page_the_same_way() {
    let ctx = egui::Context::default();
    // Where the page is after each frame, when the wheel turns in these.
    let turn = |notches: &[usize]| {
        let mut app = app();
        (app.pan, app.glide.pan) = (Vec2::ZERO, Vec2::ZERO);
        let mut y = 0.;
        let mut places = vec![];
        for frame in 0..90 {
            let scroll = if notches.contains(&frame) { 40. } else { 0. };
            y += app
                .glide(&ctx, 1. / 120., Vec2::new(0., scroll), false, false)
                .y;
            places.push(y);
        }
        places
    };
    // Whatever the rhythm is, the page goes the ways of the single notches together.
    let notches = [0, 5, 14, 19, 34];
    let alone = notches.map(|notch| turn(&[notch]));
    for (frame, y) in turn(&notches).into_iter().enumerate() {
        let sum: f32 = alone.iter().map(|places| places[frame]).sum();
        assert!((y - sum).abs() < 1.5, "frame {frame}: {y}, not {sum}");
    }
}

#[test]
fn a_notch_of_the_wheel_goes_as_far_as_windows_says() {
    let ctx = egui::Context::default();
    let mut app = app();
    let mut note = Note::new("n".into(), "wheel", PageTemplate::Ruled, 1);
    note.pages.resize(10, Page::new(PageTemplate::Ruled));
    app.add_note(note);
    crate::ui::configure(&ctx, &app.resources);
    let mut time = 0.;
    // How far the page is after a step of the wheel and half a second.
    let mut turn = |app: &mut FreeInkApp, step: f32| {
        let before = app.pan.y;
        for frame in 0..30 {
            time += 1. / 60.;
            let mut events = vec![egui::Event::PointerMoved(Pos2::new(720., 500.))];
            events.extend((frame == 1).then_some(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: Vec2::new(0., step),
                modifiers: Default::default(),
            }));
            let input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1420., 920.))),
                events,
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                draw_canvas(app, ctx);
            });
        }
        before - app.pan.y
    };
    turn(&mut app, 0.);
    let page = app.view_size.y * 0.9;
    for (lines, way) in [
        (3, 100.),
        (1, 33.33),
        (6, 200.),
        (u32::MAX, page),
        (999, page),
    ] {
        app.set_wheel_lines(lines);
        let gone = turn(&mut app, -1.);
        assert!((gone - way).abs() < 0.1, "{lines} lines went {gone}");
    }
    // A touchpad reports parts of a notch, and the page stays with the fingers.
    app.set_wheel_lines(3);
    if !cfg!(target_os = "macos") {
        let gone = turn(&mut app, -0.5);
        assert!((gone - 20.).abs() < 0.1, "the touchpad went {gone}");
        // Unless Windows tells them apart: then it is a mouse with a fine wheel.
        app.wheel_is_no_touchpad = true;
        let gone = turn(&mut app, -0.5);
        assert!((gone - 50.).abs() < 0.1, "half a notch went {gone}");
    }
    // It still takes three notches past the end to get another page.
    app.go_to_page(0);
    app.current_note_mut().pages.truncate(1);
    app.rebuild_all_pages();
    app.text_edit = typing(None, "not empty");
    app.commit_text_edit();
    app.pan.y = -1e6;
    turn(&mut app, 0.);
    for (notch, pages) in [(1, 1), (2, 1), (3, 2)] {
        turn(&mut app, -1.);
        // The last bit of a glide may be left out.
        assert_eq!(app.current_note().pages.len(), pages, "notch {notch}");
    }
}

#[test]
fn wheel_moves_the_page_evenly_and_both_edges_of_the_gap_together() {
    use egui::{pos2, vec2, Event, MouseWheelUnit, RawInput, Shape, ViewportId};
    // The first two put the next sheet half a pixel away from a whole pixel. Their wheel turns every
    // 50 ms, and that of the last one every 117 ms.
    for (pixels, zoom, hz, interval, most) in [
        (1.25, 0.85, 60, 3, 0.25),
        (1.5, 0.875, 120, 6, 0.25),
        (2., 1., 120, 14, 0.5),
    ] {
        let mut app = app();
        let mut note = Note::new("n".into(), "gap", PageTemplate::Ruled, 1);
        note.pages.push(Page::new(PageTemplate::Ruled));
        app.add_note(note);
        app.zoom = zoom;
        app.pan.y = -320.;
        let ctx = egui::Context::default();
        crate::ui::configure(&ctx, &app.resources);
        let mut last = 0.;
        let mut gap = None;
        // Each notch moves it 40 points.
        let average = 40. * pixels / interval as f32;
        // The page is there for half a second before.
        let first = hz / 2;
        for frame in 0..first + 12 * interval {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1100., 800.))),
                events: vec![Event::PointerMoved(pos2(550., 400.))],
                // The app begins some frames later than others, but the screen takes them evenly.
                time: Some((f64::from(frame) + [0., 0.3, 0.1][frame as usize % 3]) / f64::from(hz)),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(pixels);
            if frame >= first && (frame - first) % interval == 0 {
                input.events.push(Event::MouseWheel {
                    unit: MouseWheelUnit::Line,
                    delta: vec2(0., -1.),
                    modifiers: Default::default(),
                });
            }
            let output = ctx.run(input, |ctx| {
                draw_canvas(&mut app, ctx);
            });
            let paper = app.views[&0].texture.as_ref().unwrap().id();
            let mut pages = output.shapes.iter().filter_map(|s| match &s.shape {
                Shape::Mesh(mesh) if mesh.texture_id == paper => Some(mesh.calc_bounds()),
                _ => None,
            });
            let bottom = pages.next().unwrap().bottom();
            let top = pages.next().unwrap().top();
            let width = ((top - bottom) * pixels).round();
            assert_eq!(width, *gap.get_or_insert(width), "{hz} Hz frame {frame}");
            let y = (top * pixels).round();
            if frame > first + 4 * interval {
                let step: f32 = last - y;
                assert!(
                    (step - average).abs() <= average * most,
                    "{hz} Hz frame {frame} moved {step} px"
                );
            }
            last = y;
        }
    }
}
