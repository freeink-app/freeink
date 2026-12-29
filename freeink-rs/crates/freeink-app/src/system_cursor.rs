//! Gives the pointers that FreeInk draws to the system. The system moves its pointer itself, so
//! it stays at the hand while a frame is still being drawn. eframe has no way to do this.

use egui::epaint::{ClippedShape, Mesh, Primitive, TessellationOptions, Tessellator};
use egui::{pos2, vec2, Color32, CursorIcon, Pos2, Rect, Vec2};

/// What egui is told meanwhile. Nothing else in the app uses this one, so a later icon wins.
pub const MARK: CursorIcon = CursorIcon::Cell;

/// Windows and graphics cards were not made for larger ones, in pixels.
const MAX_SIZE: f32 = 256.;

#[derive(Default)]
pub struct SystemCursor {
    system: Option<system::Window>,
    /// The shapes around the tip of the pointer and the pixels per point.
    shown: (Vec<ClippedShape>, f32),
}

/// Straight RGBA, with the tip of the pointer in pixels.
#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
struct Picture {
    size: [usize; 2],
    tip: [usize; 2],
    pixels: Vec<[u8; 4]>,
}

impl SystemCursor {
    /// # Safety
    /// `window` must be the live window of eframe (Windows) or its view (Mac), on their thread.
    #[cfg(any(windows, target_os = "macos"))]
    pub unsafe fn install(&mut self, window: *mut std::ffi::c_void) {
        self.system = system::Window::new(window);
    }

    pub fn can_show(&self, shapes: &[ClippedShape], scale: f32) -> bool {
        let areas = shapes.iter().map(|s| s.shape.visual_bounding_rect());
        let area = areas.fold(Rect::NOTHING, Rect::union);
        self.system.is_some() && !shapes.is_empty() && (area.size() * scale).max_elem() <= MAX_SIZE
    }

    /// Shows this pointer over the window until the next call, or that of egui without shapes.
    /// `zoom` is how much larger egui draws than the system.
    pub fn show(&mut self, shapes: Vec<ClippedShape>, scale: f32, zoom: f32) {
        let next = (shapes, scale);
        if next == self.shown || (next.0.is_empty() && self.shown.0.is_empty()) {
            return;
        }
        if let Some(system) = &mut self.system {
            let picture = (!next.0.is_empty()).then(|| picture(next.0.clone(), scale));
            system.set(picture.as_ref(), scale / zoom);
        }
        self.shown = next;
    }
}

/// The shapes as pixels. Zero is the tip.
fn picture(shapes: Vec<ClippedShape>, scale: f32) -> Picture {
    let options = TessellationOptions {
        // They are in the texture of the fonts.
        prerasterized_discs: false,
        ..Default::default()
    };
    let parts = Tessellator::new(scale, options, [1, 1], Vec::new()).tessellate_shapes(shapes);
    let meshes: Vec<_> = parts
        .into_iter()
        .filter_map(|part| match part.primitive {
            Primitive::Mesh(mesh) => Some(mesh),
            Primitive::Callback(_) => None,
        })
        .collect();
    // With the tip and the soft edges.
    let mut area = Rect::from_min_size(Pos2::ZERO, Vec2::ZERO);
    meshes
        .iter()
        .for_each(|mesh| area = area.union(mesh.calc_bounds()));
    let min = (area.min.to_vec2() * scale).floor();
    let max = (area.max.to_vec2() * scale).ceil() + vec2(1., 1.);
    let size = [(max.x - min.x) as usize, (max.y - min.y) as usize];
    let mut pixels = vec![Color32::TRANSPARENT; size[0] * size[1]];
    for mesh in &meshes {
        fill(mesh, scale, min, size, &mut pixels);
    }
    Picture {
        size,
        tip: [-min.x as usize, -min.y as usize],
        pixels: pixels.iter().map(Color32::to_srgba_unmultiplied).collect(),
    }
}

fn fill(mesh: &Mesh, scale: f32, min: Vec2, size: [usize; 2], pixels: &mut [Color32]) {
    let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
    for corners in mesh.indices.as_chunks::<3>().0 {
        let mut v = [0, 1, 2].map(|i| {
            let vertex = &mesh.vertices[corners[i] as usize];
            (vertex.pos.to_vec2() * scale - min, vertex.color)
        });
        let whole = cross(v[1].0 - v[0].0, v[2].0 - v[0].0);
        if whole == 0. {
            continue;
        }
        if whole < 0. {
            v.swap(1, 2);
        }
        let bounds = Rect::from_points(&v.map(|(at, _)| at.to_pos2())).intersect(
            Rect::from_min_size(pos2(0., 0.), vec2(size[0] as f32, size[1] as f32)),
        );
        for y in bounds.top() as usize..bounds.bottom().ceil().max(0.) as usize {
            for x in bounds.left() as usize..bounds.right().ceil().max(0.) as usize {
                let at = vec2(x as f32 + 0.5, y as f32 + 0.5);
                // How near each corner is. A pixel on an edge belongs to one of its two sides.
                let near = [(1, 2), (2, 0), (0, 1)].map(|(a, b)| {
                    let way = v[b].0 - v[a].0;
                    let part = cross(way, at - v[a].0);
                    let first = way.y < 0. || (way.y == 0. && way.x > 0.);
                    (part > 0. || (part == 0. && first)).then_some(part / whole.abs())
                });
                let [Some(a), Some(b), Some(c)] = near else {
                    continue;
                };
                let mix = |i: usize| {
                    let color = |k: usize| f32::from(v[k].1.to_array()[i]);
                    (color(0) * a + color(1) * b + color(2) * c).round() as u8
                };
                let color = Color32::from_rgba_premultiplied(mix(0), mix(1), mix(2), mix(3));
                let pixel = &mut pixels[y * size[0] + x];
                *pixel = pixel.blend(color);
            }
        }
    }
}

#[cfg(windows)]
mod system {
    use super::Picture;
    use std::cell::Cell;
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{CreateBitmap, DeleteObject};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateIconIndirect, DestroyCursor, PostMessageW, SetCursor, HCURSOR, HTCLIENT, ICONINFO,
        WM_MOUSEMOVE, WM_SETCURSOR,
    };

    thread_local! {
        /// The one that `answer` gives, if any.
        static CURSOR: Cell<HCURSOR> = const { Cell::new(HCURSOR(std::ptr::null_mut())) };
    }

    pub struct Window {
        window: HWND,
        /// Windows may still show it after `CURSOR` is empty.
        last: HCURSOR,
    }

    impl Window {
        /// # Safety
        /// `window` must be a live window of this thread.
        pub unsafe fn new(window: *mut std::ffi::c_void) -> Option<Self> {
            let window = HWND(window);
            let ok = SetWindowSubclass(window, Some(answer), 0x4649_4E43, 0).as_bool();
            ok.then_some(Self {
                window,
                last: HCURSOR::default(),
            })
        }

        pub fn set(&mut self, picture: Option<&Picture>, _: f32) {
            // SAFETY: the window lives as long as the app, and nobody else has these cursors.
            unsafe {
                let cursor = picture.and_then(|p| cursor(p)).unwrap_or_default();
                CURSOR.set(cursor);
                if !cursor.is_invalid() {
                    SetCursor(cursor);
                    if !self.last.is_invalid() {
                        let _ = DestroyCursor(self.last);
                    }
                    self.last = cursor;
                }
                // winit sets that of egui after this frame, and then no other until the next move.
                let place = LPARAM((WM_MOUSEMOVE << 16 | HTCLIENT) as isize);
                let _ = PostMessageW(
                    self.window,
                    WM_SETCURSOR,
                    WPARAM(self.window.0 as usize),
                    place,
                );
            }
        }
    }

    unsafe extern "system" fn answer(
        window: HWND,
        message: u32,
        w: WPARAM,
        l: LPARAM,
        _: usize,
        _: usize,
    ) -> LRESULT {
        let cursor = CURSOR.get();
        let inside = (l.0 & 0xffff) as u32 == HTCLIENT;
        if message == WM_SETCURSOR && inside && !cursor.is_invalid() {
            SetCursor(cursor);
            return LRESULT(1);
        }
        DefSubclassProc(window, message, w, l)
    }

    pub(super) unsafe fn cursor(picture: &Picture) -> Option<HCURSOR> {
        let [width, height] = picture.size.map(|n| n as i32);
        let bgra: Vec<_> = picture
            .pixels
            .iter()
            .map(|[r, g, b, a]| [*b, *g, *r, *a])
            .collect();
        // Only a pointer without alpha needs the mask. Its rows have whole words.
        let mask = vec![0xff_u8; picture.size[0].div_ceil(16) * 2 * picture.size[1]];
        let info = ICONINFO {
            fIcon: BOOL(0),
            xHotspot: picture.tip[0] as u32,
            yHotspot: picture.tip[1] as u32,
            hbmMask: CreateBitmap(width, height, 1, 1, Some(mask.as_ptr().cast())),
            hbmColor: CreateBitmap(width, height, 1, 32, Some(bgra.as_ptr().cast())),
        };
        let icon = CreateIconIndirect(&info);
        let _ = DeleteObject(info.hbmMask);
        let _ = DeleteObject(info.hbmColor);
        icon.ok().map(|icon| HCURSOR(icon.0))
    }
}

#[cfg(target_os = "macos")]
mod system {
    use super::Picture;
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyObject, Imp, Sel};
    use objc2::{class, ffi, msg_send, sel};
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use objc2_foundation::NSData;
    use std::cell::RefCell;
    use std::sync::OnceLock;

    /// winit's own `resetCursorRects`.
    static USUAL: OnceLock<Imp> = OnceLock::new();

    thread_local! {
        static CURSOR: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
    }

    pub struct Window(Retained<AnyObject>);

    impl Window {
        /// # Safety
        /// `view` must be winit's live view, and this the main thread.
        pub unsafe fn new(view: *mut std::ffi::c_void) -> Option<Self> {
            let view = Retained::retain(view.cast::<AnyObject>())?;
            let name = sel!(resetCursorRects);
            if USUAL.get().is_none() {
                USUAL
                    .set(view.class().instance_method(name)?.implementation())
                    .ok()?;
                let reset: unsafe extern "C-unwind" fn(_, _) = reset;
                let reset: Imp = std::mem::transmute(reset);
                let class: *const _ = view.class();
                ffi::class_replaceMethod(class.cast_mut(), name, reset, c"v@:".as_ptr());
            }
            Some(Self(view))
        }

        pub fn set(&mut self, picture: Option<&Picture>, scale: f32) {
            CURSOR.set(picture.and_then(|p| cursor(p, scale)));
            // SAFETY: the messages and their types are those of the AppKit headers.
            unsafe {
                let window: Option<Retained<AnyObject>> = msg_send![&self.0, window];
                if let Some(window) = window {
                    let () = msg_send![&window, invalidateCursorRectsForView: &*self.0];
                }
            }
        }
    }

    unsafe extern "C-unwind" fn reset(view: &AnyObject, name: Sel) {
        let own = CURSOR.with_borrow(Clone::clone);
        if let Some(cursor) = own {
            let bounds: CGRect = msg_send![view, bounds];
            let () = msg_send![view, addCursorRect: bounds, cursor: &*cursor];
        } else if let Some(usual) = USUAL.get() {
            let usual: unsafe extern "C-unwind" fn(&AnyObject, Sel) = std::mem::transmute(*usual);
            usual(view, name);
        }
    }

    pub(super) fn cursor(picture: &Picture, scale: f32) -> Option<Retained<AnyObject>> {
        let [width, height] = picture.size.map(|n| n as u32);
        let pixels = picture.pixels.concat();
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbaImage::from_raw(width, height, pixels)?
            .write_to(&mut png, image::ImageFormat::Png)
            .ok()?;
        let points =
            |[x, y]: [usize; 2]| (x as f64 / f64::from(scale), y as f64 / f64::from(scale));
        let ((width, height), (x, y)) = (points(picture.size), points(picture.tip));
        // SAFETY: the messages and their types are those of the AppKit headers.
        unsafe {
            let data = NSData::with_bytes(&png.into_inner());
            let image: Allocated<AnyObject> = msg_send![class!(NSImage), alloc];
            let image: Option<Retained<AnyObject>> = msg_send![image, initWithData: &*data];
            let image = image?;
            let () = msg_send![&image, setSize: CGSize { width, height }];
            let cursor: Allocated<AnyObject> = msg_send![class!(NSCursor), alloc];
            msg_send![cursor, initWithImage: &*image, hotSpot: CGPoint { x, y }]
        }
    }
}

/// Elsewhere the app keeps drawing its pointer.
#[cfg(not(any(windows, target_os = "macos")))]
mod system {
    pub enum Window {}

    impl Window {
        pub fn set(&mut self, _: Option<&super::Picture>, _: f32) {
            match *self {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::Shape;

    #[test]
    fn a_pointer_becomes_the_same_picture_for_the_system() {
        let circle = |radius: f32, color| ClippedShape {
            clip_rect: Rect::EVERYTHING,
            shape: Shape::circle_filled(Pos2::ZERO, radius, color),
        };
        let half = Color32::RED.gamma_multiply(0.5);
        let shapes = vec![circle(10., half), circle(4., Color32::BLUE)];
        let picture = picture(shapes.clone(), 2.);
        let [x, y] = picture.tip;
        assert!(
            picture.size.iter().all(|n| (42..=48).contains(n)),
            "{:?}",
            picture.size
        );
        let at = |x: usize, y: usize| picture.pixels[y * picture.size[0] + x];
        assert_eq!(at(x, y), [0, 0, 255, 255]);
        // No pixel is missing or painted twice where two triangles meet.
        for (i, pixel) in picture.pixels.iter().enumerate() {
            let away = |n: usize, tip: usize| n as f32 + 0.5 - tip as f32;
            let (row, column) = (i / picture.size[0], i % picture.size[0]);
            let far = away(column, x).hypot(away(row, y));
            if (10.0..18.).contains(&far) {
                assert!(pixel[3].abs_diff(half.a()) <= 1, "{column} {row} {pixel:?}");
            }
            assert!(far < 22. || pixel[3] == 0, "{column} {row} {pixel:?}");
        }

        #[cfg(windows)]
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::{GetIconInfo, HICON, ICONINFO};
            let cursor = system::cursor(&picture).expect("a cursor");
            let mut info = ICONINFO::default();
            GetIconInfo(HICON(cursor.0), &mut info).unwrap();
            assert_eq!(
                [info.xHotspot as usize, info.yHotspot as usize],
                picture.tip
            );
            assert!(!info.fIcon.as_bool());
        }
        #[cfg(target_os = "macos")]
        {
            use objc2::msg_send;
            let cursor = system::cursor(&picture, 2.).expect("a cursor");
            let tip: objc2_core_foundation::CGPoint = unsafe { msg_send![&cursor, hotSpot] };
            assert_eq!([tip.x * 2., tip.y * 2.], picture.tip.map(|n| n as f64));
        }

        // Without a window, or when it is too large, the app draws it.
        assert!(!SystemCursor::default().can_show(&shapes, 2.));
    }
}
