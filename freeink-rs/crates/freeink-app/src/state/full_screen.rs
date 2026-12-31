//! Full screen: only the page, and the tools in the bar at the top.

use super::FreeInkApp;
use eframe::egui::{Context, ViewportCommand};

pub struct FullScreen {
    /// Whether the list of notes was open before.
    sidebar: bool,
    /// The system takes a moment to get there.
    entered: bool,
}

impl FreeInkApp {
    pub fn toggle_full_screen(&mut self, ctx: &Context) {
        if let Some(before) = self.full_screen.take() {
            self.sidebar_open = before.sidebar;
        } else {
            self.full_screen = Some(FullScreen {
                sidebar: std::mem::take(&mut self.sidebar_open),
                entered: false,
            });
        }
        let on = self.full_screen.is_some();
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(on));
    }

    /// Somebody may leave it with a button of the system.
    pub fn follow_full_screen(&mut self, ctx: &Context) {
        let now = ctx.input(|i| i.viewport().fullscreen.unwrap_or(false));
        if let Some(full) = &mut self.full_screen {
            full.entered |= now;
            if full.entered && !now {
                self.sidebar_open = full.sidebar;
                self.full_screen = None;
            }
        }
    }

    /// Without the tabs and the bar with the pages.
    pub fn is_bare(&self) -> bool {
        self.full_screen.is_some() && self.is_compact() || self.is_simple()
    }

    /// One row holds all there is above the page.
    pub fn is_simple(&self) -> bool {
        self.simple && self.is_compact()
    }

    /// The tools are in the bar at the top, and not in one of their own. The tour shows them all.
    pub fn is_compact(&self) -> bool {
        (self.tools_hidden || self.simple || self.full_screen.is_some())
            && self.tour.is_none()
            && self.overview.is_none()
            && !self.is_home()
    }
}
