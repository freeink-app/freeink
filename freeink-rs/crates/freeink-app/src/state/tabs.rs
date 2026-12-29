//! The notes that have a tab. Only the one in front is in memory, the others are read again when
//! somebody goes back to them. Without a tab, the start page covers the note that is still open.

use super::FreeInkApp;
use egui::Vec2;

/// Where the library remembers the tabs until the next start.
const META: &str = "tabs";

pub struct Tab {
    pub note: String,
    /// What was in view: the page, where it was, and the zoom.
    view: Option<(usize, Vec2, f32)>,
}

impl Tab {
    fn new(note: String) -> Self {
        Self { note, view: None }
    }
}

impl FreeInkApp {
    /// No note has a tab, so there is nothing to draw on, to print or to export.
    pub fn is_home(&self) -> bool {
        self.tab.is_none()
    }

    /// The tabs of the last time. Returns whether there were none, because all had been closed.
    pub(super) fn load_tabs(&mut self) -> bool {
        let saved = self.store.as_ref().ok();
        let saved = saved.and_then(|st| st.get_meta(META).ok()?);
        let Some(saved) = saved.and_then(|json| serde_json::from_str::<Vec<String>>(&json).ok())
        else {
            return false;
        };
        let was_home = saved.is_empty();
        let exists = |id: &String| self.notes.iter().any(|n| n.id.as_ref() == Some(id));
        self.tabs = saved.into_iter().filter(exists).map(Tab::new).collect();
        was_home
    }

    fn save_tabs(&self) {
        let ids: Vec<_> = self.tabs.iter().map(|tab| &tab.note).collect();
        if let (Ok(st), Ok(json)) = (&self.store, serde_json::to_string(&ids)) {
            let _ = st.remember(META, &json);
        }
    }

    /// The note in front makes room for the one with this id, or is read again.
    pub(super) fn leave_tab(&mut self, next: Option<&str>) {
        let history = std::mem::take(&mut self.history);
        let view = (self.current_page_idx, self.pan, self.zoom);
        let last = self.left.take();
        if let Some(tab) = self.tab.and_then(|tab| self.tabs.get_mut(tab)) {
            tab.view = Some(view);
            if next != Some(&tab.note) {
                self.left = Some((tab.note.clone(), history));
            }
        }
        if let Some((_, history)) = last.filter(|(id, _)| next == Some(id)) {
            self.history = history;
        }
    }

    /// The note that was just opened comes to the front, with a new tab if it has none.
    pub(super) fn show_tab(&mut self) {
        let Some(id) = self.library_note().id.clone() else {
            return;
        };
        self.note_opened(id.clone());
        let at = self.tabs.iter().position(|tab| tab.note == id);
        let at = at.unwrap_or_else(|| {
            self.tabs.push(Tab::new(id));
            self.tabs.len() - 1
        });
        self.tab = Some(at);
        if let Some((page, pan, zoom)) = self.tabs[at].view {
            self.set_zoom(zoom);
            // Another device may have taken pages away since.
            self.current_page_idx = page.min(self.current_note().pages.len() - 1);
            self.pan = pan;
        }
        self.save_tabs();
    }

    /// Takes away the tab of a note, for example because the note was deleted.
    pub(super) fn drop_tab(&mut self, id: &str) {
        self.left.take_if(|(left, _)| left == id);
        let Some(at) = self.tabs.iter().position(|tab| tab.note == id) else {
            return;
        };
        self.tabs.remove(at);
        self.tab = match self.tab {
            Some(front) if front == at => None,
            front => front.map(|front| front - usize::from(at < front)),
        };
        self.save_tabs();
    }

    pub fn go_to_tab(&mut self, at: usize) {
        let id = self.tabs.get(at).map(|tab| &tab.note);
        let note = |id| self.notes.iter().position(|n| n.id.as_ref() == Some(id));
        if let Some(idx) = id.and_then(note) {
            self.switch_note(idx);
        }
    }

    /// The tab after the one in front (1) or before it (-1), and around at the ends.
    pub fn next_tab(&mut self, step: isize) {
        if let Some(at) = self.tab {
            let count = self.tabs.len() as isize;
            self.go_to_tab((at as isize + step).rem_euclid(count) as usize);
        }
    }

    pub fn close_tab(&mut self, at: usize) {
        if self.tab != Some(at) {
            if let Some(id) = self.tabs.get(at).map(|tab| tab.note.clone()) {
                self.drop_tab(&id);
            }
            return;
        }
        // The one to the right moves to its place.
        let next = if at + 1 < self.tabs.len() { 1 } else { -1 };
        if self.tabs.len() > 1 {
            self.next_tab(next);
            if self.tab != Some(at) {
                self.close_tab(at);
            }
        } else {
            self.close_all_tabs();
        }
    }

    pub fn close_other_tabs(&mut self, at: usize) {
        self.go_to_tab(at);
        if self.tab == Some(at) {
            self.tabs = vec![self.tabs.remove(at)];
            self.tab = Some(0);
            self.save_tabs();
        }
    }

    pub fn close_all_tabs(&mut self) {
        // A Word file whose edits cannot be written must stay in view.
        if self.leave_word() {
            self.go_home();
        }
    }

    pub(super) fn go_home(&mut self) {
        self.tabs.clear();
        self.tab = None;
        self.selection.clear();
        self.save_tabs();
    }
}

#[cfg(test)]
mod tests {
    use super::Tab;
    use crate::state::tests::{app, has_text, typing};
    use crate::state::FreeInkApp;
    use freeink_core::{Note, PageTemplate};
    use freeink_io::NotebookStore;

    fn titles(app: &FreeInkApp) -> Vec<&str> {
        let is = |note: &&Note, tab: &Tab| note.id.as_ref() == Some(&tab.note);
        let note = |tab| app.notes.iter().find(|n| is(n, tab)).unwrap();
        app.tabs.iter().map(|tab| &*note(tab).title).collect()
    }

    fn open(app: &mut FreeInkApp, title: &str) {
        let idx = app.notes.iter().position(|n| n.title == title).unwrap();
        assert!(app.switch_note(idx));
        assert_eq!(app.library_note().title, title);
    }

    #[test]
    fn tabs_open_close_and_keep_what_was_in_view() {
        let mut app = app();
        app.go_home();
        for title in ["a", "b", "c"] {
            app.create_note(title.into(), PageTemplate::Ruled);
        }
        app.add_page();
        (app.current_page_idx, app.pan.y, app.zoom) = (1, -700., 1.5);
        open(&mut app, "a");
        assert_eq!((titles(&app), app.tab), (vec!["a", "b", "c"], Some(0)));
        app.set_zoom(0.5);
        app.next_tab(-1);
        assert_eq!((app.tab, app.current_page_idx), (Some(2), 1));
        assert_eq!((app.pan.y, app.zoom), (-700., 1.5));
        app.next_tab(1);
        assert_eq!((app.tab, app.zoom), (Some(0), 0.5));

        // Undo goes on after a look at another note.
        app.text_edit = typing(None, "answer");
        app.commit_text_edit();
        open(&mut app, "b");
        assert!(!app.history.can_undo());
        open(&mut app, "a");
        assert!(has_text(app.current_note(), "answer"));
        app.undo();
        assert!(!has_text(app.current_note(), "answer"));
        app.redo();
        app.save_pending();
        open(&mut app, "b");
        open(&mut app, "a");
        assert!(has_text(app.current_note(), "answer"));

        // The next one comes to the front, at the end the one before.
        app.close_tab(0);
        assert_eq!((titles(&app), app.tab), (vec!["b", "c"], Some(0)));
        assert_eq!(app.library_note().title, "b");
        open(&mut app, "a");
        app.close_tab(0);
        assert_eq!((titles(&app), app.tab), (vec!["c", "a"], Some(1)));
        app.close_tab(1);
        assert_eq!((titles(&app), app.tab), (vec!["c"], Some(0)));
        app.close_tab(0);
        assert!(app.is_home() && app.notes.len() == 4);
        // The note that was open last, too.
        open(&mut app, "c");
        assert_eq!(titles(&app), ["c"]);

        // There is no page for a picture, so it gets one.
        app.close_all_tabs();
        let picture = include_bytes!("../../../../../assets/app.png");
        let path = std::env::temp_dir().join(format!("{}.png", crate::state::new_id()));
        std::fs::write(&path, picture).unwrap();
        app.import_path(&path);
        std::fs::remove_file(&path).unwrap();
        assert_eq!((app.tabs.len(), app.current_page().items.len()), (1, 1));
        assert_eq!(app.notes.len(), 5);
    }

    #[test]
    fn a_deleted_note_loses_its_tab() {
        let mut app = app();
        app.go_home();
        for title in ["a", "b", "c"] {
            app.create_note(title.into(), PageTemplate::Ruled);
        }
        let delete = |app: &mut FreeInkApp, title: &str| {
            app.delete_note(app.notes.iter().position(|n| n.title == title).unwrap());
        };
        delete(&mut app, "a");
        assert_eq!((titles(&app), app.tab), (vec!["b", "c"], Some(1)));
        delete(&mut app, "c");
        assert_eq!((titles(&app), app.tab), (vec!["b"], Some(0)));
        assert_eq!(app.library_note().title, "b");
        delete(&mut app, "b");
        assert!(app.is_home() && app.notes.len() == 1);
    }

    #[test]
    fn tabs_are_there_again_at_the_next_start() {
        let path = std::env::temp_dir().join(format!("freeink-tabs-{}.db", crate::state::new_id()));
        let start = || FreeInkApp::with_store(NotebookStore::open_path(&path), Vec::new());
        let mut app = start();
        let welcome = app.library_note().title.clone();
        app.create_note("a".into(), PageTemplate::Ruled);
        app.create_note("b".into(), PageTemplate::Ruled);
        open(&mut app, "a");
        drop(app);
        let mut app = start();
        assert_eq!(
            (titles(&app), app.tab),
            (vec![&*welcome, "a", "b"], Some(1))
        );
        app.close_other_tabs(2);
        assert_eq!((titles(&app), app.tab), (vec!["b"], Some(0)));
        app.close_all_tabs();
        drop(app);
        let app = start();
        assert!(app.is_home() && app.tabs.is_empty());
        drop(app);
        std::fs::remove_file(path).unwrap();
    }
}
