//! Reads a precision touchpad through DirectManipulation. Windows then tells how far the fingers
//! moved the content and lets it roll on by itself, as a Mac does. Without it, a touchpad looks like
//! a mouse wheel. Mice, pens and older touchpads never come here.
//!
//! It is made for windows that let Windows move their content. FreeInk draws its own, so there is a
//! viewport with nothing in it, and the app asks for its position before every frame.

use std::cell::Cell;
use std::ffi::c_void;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;
use windows::core::{implement, Result};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::DirectManipulation::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Input::Pointer::GetPointerType;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetClientRect, DM_POINTERHITTEST, POINTER_INPUT_TYPE, PT_TOUCHPAD, WM_NCDESTROY,
};

const SUBCLASS_ID: usize = 0x4649_4E54; // "FINT"

pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// What the fingers did since the last frame, in pixels of the window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    Scroll(f32, f32),
    Zoom(f32),
}

pub struct Touchpad {
    contact: Rc<Contact>,
    updates: IDirectManipulationUpdateManager,
    content: IDirectManipulationContent,
    busy: Arc<AtomicBool>,
    began: Instant,
    follow: Follow,
    /// Whether the content is not where it began.
    moved: bool,
    trust: Trust,
}

/// What the window needs when fingers touch the touchpad.
struct Contact {
    manager: IDirectManipulationManager,
    viewport: IDirectManipulationViewport,
    on: Cell<bool>,
    area: Cell<RECT>,
}

impl Touchpad {
    /// # Safety
    /// `hwnd` must be a live window of this thread. winit has already prepared the thread for COM.
    pub unsafe fn new(hwnd: isize, wake: Wake) -> Result<Self> {
        let hwnd = HWND(hwnd as *mut c_void);
        let manager: IDirectManipulationManager =
            CoCreateInstance(&DirectManipulationManager, None, CLSCTX_INPROC_SERVER)?;
        let updates = manager.GetUpdateManager()?;
        let viewport: IDirectManipulationViewport = manager.CreateViewport(None, hwnd)?;
        viewport.ActivateConfiguration(
            DIRECTMANIPULATION_CONFIGURATION_INTERACTION
                | DIRECTMANIPULATION_CONFIGURATION_TRANSLATION_X
                | DIRECTMANIPULATION_CONFIGURATION_TRANSLATION_Y
                | DIRECTMANIPULATION_CONFIGURATION_TRANSLATION_INERTIA
                | DIRECTMANIPULATION_CONFIGURATION_RAILS_X
                | DIRECTMANIPULATION_CONFIGURATION_RAILS_Y
                | DIRECTMANIPULATION_CONFIGURATION_SCALING,
        )?;
        viewport.SetViewportOptions(DIRECTMANIPULATION_VIEWPORT_OPTIONS_MANUALUPDATE)?;
        let busy = Arc::new(AtomicBool::new(false));
        let watch = Watch {
            busy: busy.clone(),
            wake,
        };
        viewport.AddEventHandler(hwnd, &IDirectManipulationViewportEventHandler::from(watch))?;
        let content = viewport.GetPrimaryContent()?;
        let contact = Rc::new(Contact {
            manager,
            viewport,
            on: Cell::new(true),
            area: Cell::default(),
        });
        contact.fit(hwnd)?;
        contact.manager.Activate(hwnd)?;
        contact.viewport.Enable()?;
        let raw = Rc::into_raw(contact.clone());
        if !SetWindowSubclass(hwnd, Some(on_message), SUBCLASS_ID, raw as usize).as_bool() {
            drop(Rc::from_raw(raw));
            return Err(windows::core::Error::from_win32());
        }
        Ok(Self {
            contact,
            updates,
            content,
            busy,
            began: Instant::now(),
            follow: Follow::default(),
            moved: false,
            trust: Trust::default(),
        })
    }

    /// Whether the next touch comes here, if it works. Otherwise it is a mouse wheel for the window.
    pub fn set_on(&self, on: bool) -> bool {
        let on = on && !self.trust.is_gone();
        self.contact.on.set(on);
        on
    }

    /// Whether the content still moves, so the next frame has to ask again.
    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::Relaxed)
    }

    /// Ask before every frame.
    pub fn step(&mut self) -> Option<Step> {
        if !self.is_busy() && !self.moved {
            return None;
        }
        // SAFETY: the window made all of them on this thread.
        let step = unsafe { self.read() };
        let now = self.began.elapsed().as_secs_f32();
        self.trust.hear(&step, self.is_busy(), now);
        step.unwrap_or_default()
    }

    unsafe fn read(&mut self) -> Result<Option<Step>> {
        let viewport = &self.contact.viewport;
        self.updates.Update(None)?;
        let step = self.follow.step(is_moving(viewport)?, self.place()?);
        self.moved = self.is_busy();
        if !self.moved {
            // Begin the next time from the same place: a zoom has limits.
            let area = self.contact.area.get();
            let (right, bottom) = (area.right as f32, area.bottom as f32);
            viewport.ZoomToRect(0., 0., right, bottom, false)?;
            self.updates.Update(None)?;
            self.follow.step(false, self.place()?);
        }
        Ok(step)
    }

    unsafe fn place(&self) -> Result<[f32; 6]> {
        let mut place = [0.; 6];
        self.content.GetContentTransform(&mut place)?;
        Ok(place)
    }
}

unsafe fn is_moving(viewport: &IDirectManipulationViewport) -> Result<bool> {
    let status = viewport.GetStatus()?;
    Ok(status == DIRECTMANIPULATION_RUNNING || status == DIRECTMANIPULATION_INERTIA)
}

impl Contact {
    /// How far the content rolls depends on the size of the viewport.
    unsafe fn fit(&self, hwnd: HWND) -> Result<()> {
        let mut area = RECT::default();
        GetClientRect(hwnd, &mut area)?;
        // It is empty while the window is minimized.
        if area != self.area.get() && area.right > 0 && area.bottom > 0 {
            self.viewport.SetViewportRect(&area)?;
            self.area.set(area);
        }
        Ok(())
    }
}

unsafe extern "system" fn on_message(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    subclass_id: usize,
    ref_data: usize,
) -> LRESULT {
    let contact = ref_data as *const Contact;
    if msg == DM_POINTERHITTEST && (*contact).on.get() {
        let id = (wparam.0 & 0xffff) as u32;
        let mut kind = POINTER_INPUT_TYPE::default();
        if GetPointerType(id, &mut kind).is_ok() && kind == PT_TOUCHPAD {
            crate::win32::hear("touchpad");
            let _ = (*contact).fit(hwnd);
            let _ = (*contact).viewport.SetContact(id);
        }
    }
    if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(hwnd, Some(on_message), subclass_id);
        let contact = Rc::from_raw(contact);
        let _ = contact.viewport.Abandon();
        let _ = contact.manager.Deactivate(hwnd);
    }
    DefSubclassProc(hwnd, msg, wparam, lparam)
}

/// Hears when fingers come, and when the content rests after they left.
#[implement(
    IDirectManipulationViewportEventHandler,
    IDirectManipulationInteractionEventHandler
)]
struct Watch {
    busy: Arc<AtomicBool>,
    wake: Wake,
}

impl IDirectManipulationInteractionEventHandler_Impl for Watch_Impl {
    fn OnInteraction(
        &self,
        _: Option<&IDirectManipulationViewport2>,
        kind: DIRECTMANIPULATION_INTERACTION_TYPE,
    ) -> Result<()> {
        match kind {
            DIRECTMANIPULATION_INTERACTION_BEGIN => self.busy.store(true, Ordering::Relaxed),
            DIRECTMANIPULATION_INTERACTION_END => self.busy.store(false, Ordering::Relaxed),
            _ => return Ok(()),
        }
        (self.wake)();
        Ok(())
    }
}

/// The app asks for all of this itself.
impl IDirectManipulationViewportEventHandler_Impl for Watch_Impl {
    fn OnViewportStatusChanged(
        &self,
        _: Option<&IDirectManipulationViewport>,
        _: DIRECTMANIPULATION_STATUS,
        _: DIRECTMANIPULATION_STATUS,
    ) -> Result<()> {
        Ok(())
    }

    fn OnViewportUpdated(&self, _: Option<&IDirectManipulationViewport>) -> Result<()> {
        Ok(())
    }

    fn OnContentUpdated(
        &self,
        _: Option<&IDirectManipulationViewport>,
        _: Option<&IDirectManipulationContent>,
    ) -> Result<()> {
        Ok(())
    }
}

/// Whether the content follows the fingers. If it does not on this computer, nobody could move the
/// page, so the touchpad becomes a wheel again until the next start.
#[derive(Default)]
struct Trust {
    works: bool,
    /// When these fingers came, in seconds.
    since: Option<f32>,
    /// How often in a row nothing came of them.
    nothing: u32,
}

impl Trust {
    fn hear(&mut self, step: &Result<Option<Step>>, busy: bool, now: f32) {
        let since = *self.since.get_or_insert(now);
        if !busy {
            self.since = None;
        }
        match step {
            Ok(Some(_)) => (self.works, self.nothing) = (true, 0),
            // Fingers that only rest or tap do not count once it has worked.
            Ok(None) if busy || self.works || now - since < 0.3 => {}
            _ => self.nothing += 1,
        }
    }

    fn is_gone(&self) -> bool {
        self.nothing >= 3
    }
}

/// Turns the places of the content into steps.
struct Follow {
    scale: f32,
    at: (f32, f32),
    zooms: bool,
}

impl Default for Follow {
    fn default() -> Self {
        Self {
            scale: 1.,
            at: (0., 0.),
            zooms: false,
        }
    }
}

impl Follow {
    /// `place` is a matrix: the scale is first, the way is at the end.
    fn step(&mut self, moving: bool, place: [f32; 6]) -> Option<Step> {
        let [scale, .., x, y] = place;
        let way = (x - self.at.0, y - self.at.1);
        self.at = (x, y);
        if !moving || scale <= 0. {
            (self.scale, self.zooms) = (scale.max(f32::EPSILON), false);
            return None;
        }
        // Fingers that zoom also move the content a little, and at first they look like scrolling.
        let zoom = scale / self.scale;
        self.zooms |= (zoom - 1.).abs() > 0.005;
        if self.zooms {
            self.scale = scale;
            return (zoom != 1.).then_some(Step::Zoom(zoom));
        }
        (way != (0., 0.)).then_some(Step::Scroll(way.0, way.1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_touchpad_that_moves_nothing_becomes_a_wheel() {
        let swipe = |trust: &mut Trust, at: f32, step: Option<Step>| {
            trust.hear(&Ok(None), true, at);
            trust.hear(&Ok(step), true, at + 0.4);
            trust.hear(&Ok(None), false, at + 0.5);
        };
        let mut trust = Trust::default();
        for at in 0..3 {
            assert!(!trust.is_gone());
            swipe(&mut trust, at as f32, None);
        }
        assert!(trust.is_gone());

        // It works here: fingers may rest as often as they like. Only errors count.
        let mut trust = Trust::default();
        swipe(&mut trust, 0., Some(Step::Scroll(0., 9.)));
        for at in 1..9 {
            swipe(&mut trust, at as f32, None);
        }
        assert!(!trust.is_gone());
        for _ in 0..3 {
            let error = Err(windows::core::Error::from(
                windows::Win32::Foundation::E_FAIL,
            ));
            trust.hear(&error, true, 9.);
        }
        assert!(trust.is_gone());
    }

    #[test]
    fn fingers_scroll_or_zoom() {
        let place = |scale, x, y| [scale, 0., 0., scale, x, y];
        let mut follow = Follow::default();
        assert_eq!(follow.step(true, place(1., 0., 0.)), None);
        let steps =
            [(0., -12.), (0., -40.), (3., -40.)].map(|(x, y)| follow.step(true, place(1., x, y)));
        let ways = [(0., -12.), (0., -28.), (3., 0.)].map(|(x, y)| Some(Step::Scroll(x, y)));
        assert_eq!(steps, ways);
        // Windows puts the content back after each time. That is no way of the fingers.
        assert_eq!(follow.step(false, place(1., 0., 0.)), None);
        // The page does not move to the side while they zoom, also when they hold still or go back.
        let zooms = [1.25, 1.25, 1.].map(|scale| follow.step(true, place(scale, scale * 9., 5.)));
        assert_eq!(zooms, [Some(Step::Zoom(1.25)), None, Some(Step::Zoom(0.8))]);
        assert_eq!(follow.step(false, place(1., 0., 0.)), None);
        let scroll = follow.step(true, place(1., 0., 7.));
        assert_eq!(scroll, Some(Step::Scroll(0., 7.)));
    }
}
