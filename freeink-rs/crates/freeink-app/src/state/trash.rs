//! Notes go to the trash first, see `freeink_io::Trash`. A library that is only in memory has none.

use super::{new_id, now_ms, FreeInkApp};
use freeink_core::duplicate_page;
use freeink_io::{IoError, Trash, Trashed};

impl FreeInkApp {
    /// Moves a note to the trash. Returns whether it is gone from the list.
    pub fn delete_note(&mut self, idx: usize) -> bool {
        if idx >= self.notes.len() {
            return false;
        }
        self.finish_edits();
        if let (Ok(st), Some(id)) = (&self.store, &self.notes[idx].id) {
            let library = st.path().map(|path| Trash::open(path, now_ms()));
            let copied = library.map_or(Ok(()), |trash| trash?.put(id, now_ms()));
            if let Err(e) = copied.and_then(|()| st.delete_note(id)) {
                self.show_toast(e.to_string(), None, None);
                return false; // or it would come back at the next start
            }
        }
        self.cloud.saved(None);
        self.end_links_of(self.notes[idx].id.as_ref());
        self.forget_note(idx);
        self.show_toast(self.t("Note moved to trash"), None, None);
        true
    }

    pub fn delete_notes(&mut self, ids: &[String]) {
        for id in ids {
            let idx = (self.notes.iter()).position(|note| note.id.as_ref() == Some(id));
            if idx.is_some_and(|idx| !self.delete_note(idx)) {
                return;
            }
        }
        if ids.len() > 1 {
            let text = self.tf("{n} notes moved to trash", "n", ids.len());
            self.show_toast(text, None, None);
        }
    }

    pub fn open_trash(&mut self) {
        self.use_trash(|_| Ok(()));
    }

    /// The window shows what is in the trash after `change`.
    fn use_trash(&mut self, change: impl FnOnce(&Trash) -> Result<(), IoError>) {
        let notes = match self.library_path() {
            Some(library) => Trash::open(library, now_ms()).and_then(|trash| {
                change(&trash)?;
                trash.notes()
            }),
            None => Ok(Vec::new()),
        };
        match notes {
            Ok(notes) => self.trash = Some(notes),
            Err(e) => self.show_toast(e.to_string(), None, None),
        }
    }

    /// As a new note in its folder: the cloud knows that the old one was deleted.
    pub fn restore_note(&mut self, id: &str) {
        let Some(library) = self.library_path().filter(|_| self.leave_word()) else {
            return;
        };
        let trash = match Trash::open(library, now_ms()) {
            Ok(trash) => trash,
            Err(e) => return self.show_toast(e.to_string(), None, None),
        };
        let mut note = match trash.read(id) {
            Ok(note) => note,
            Err(e) => return self.show_toast(e.to_string(), None, None),
        };
        let new = new_id();
        note.id = Some(new.clone());
        note.pages = note
            .pages
            .iter()
            .map(|p| duplicate_page(p, new_id))
            .collect();
        let text = self.tf("Restored as \"{title}\".", "title", &note.title);
        self.add_note(note);
        if self.unsaved.contains(&new) {
            return; // the library took nothing, so the trash keeps it
        }
        self.trash = None;
        match trash.delete(id) {
            Ok(()) => self.show_toast(text, None, None),
            Err(e) => self.show_toast(e.to_string(), None, None),
        }
    }

    pub fn delete_forever(&mut self, note: &Trashed) {
        self.use_trash(|trash| trash.delete(&note.id));
    }

    pub fn empty_trash(&mut self) {
        self.use_trash(Trash::empty);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::{app, has_text, typing};
    use freeink_core::{Page, PageTemplate};
    use freeink_io::NotebookStore;

    #[test]
    fn a_deleted_note_comes_back_from_the_trash_with_all_of_it() {
        let path = std::env::temp_dir().join(format!("freeink-trash-{}.db", new_id()));
        let mut app = app();
        app.store = Ok(NotebookStore::open_path(&path).unwrap());
        app.mark_changed();
        for title in ["a", "b", "c"] {
            app.create_note(title.into(), PageTemplate::Blank);
            let id = app.library_note().id.clone().unwrap();
            app.move_to_folder(&[id], Some("Math"));
        }
        // What is still being typed goes along.
        app.text_edit = typing(None, "typed last");
        let (count, id) = (app.notes.len(), app.library_note().id.clone().unwrap());
        app.current_note_mut()
            .pages
            .push(Page::new(PageTemplate::Music));
        app.mark_changed();
        app.delete_note(app.current_note_idx);
        assert_eq!(app.notes.len(), count - 1);
        app.open_trash();
        let trash = app.trash.clone().unwrap();
        assert_eq!((trash.len(), trash[0].title.as_str()), (1, "c"));
        app.restore_note(&trash[0].id);
        assert!(app.trash.is_none());
        let back = app.library_note();
        assert_eq!((back.title.as_str(), back.pages.len()), ("c", 2));
        assert_eq!(back.folder.as_deref(), Some("Math"));
        assert_ne!(
            back.id.as_ref(),
            Some(&id),
            "the cloud takes it for a new one"
        );
        assert!(has_text(
            &app.complete_note(app.current_note_idx).unwrap(),
            "typed last"
        ));

        // A folder goes with its notes, or without them.
        app.remove_folder("Math", true);
        assert_eq!((app.notes.len(), app.folders.len()), (count - 3, 0));
        app.open_trash();
        let trash = app.trash.clone().unwrap();
        assert_eq!(trash.len(), 3);
        app.delete_forever(&trash[1]);
        assert_eq!(app.trash.as_ref().unwrap().len(), 2);
        app.empty_trash();
        assert_eq!(app.trash.as_ref().unwrap().len(), 0);

        // After 30 days they are gone. If the trash cannot be written, nothing is deleted.
        app.create_note("old".into(), PageTemplate::Blank);
        app.delete_note(app.current_note_idx);
        let days = |n: i64| now_ms() + n * 24 * 60 * 60 * 1000;
        for (day, left) in [(29, 1), (31, 0)] {
            let trash = Trash::open(path.clone(), days(day)).unwrap();
            assert_eq!(trash.notes().unwrap().len(), left);
        }
        let file = path.with_extension("trash.db");
        for end in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{end}", file.display()));
        }
        std::fs::create_dir(&file).unwrap();
        app.create_note("stays".into(), PageTemplate::Blank);
        let count = app.notes.len();
        assert!(!app.delete_note(app.current_note_idx));
        assert_eq!(
            (app.notes.len(), &*app.library_note().title),
            (count, "stays")
        );
        std::fs::remove_dir(file).unwrap();
        drop(app); // Windows deletes no open library
        std::fs::remove_file(path).unwrap();
    }
}
