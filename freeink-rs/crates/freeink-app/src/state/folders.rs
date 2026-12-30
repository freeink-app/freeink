//! Folders for the notes in the sidebar. A note keeps the name of its folder; the list of folders is
//! in the settings, so that an empty one stays.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

use super::FreeInkApp;
use freeink_core::Note;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub name: String,
    pub closed: bool,
}

/// What the dialog for a name gives a name to.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Naming {
    #[default]
    Nothing,
    Note(String),
    Folder(String),
    /// A new folder, and the notes that go into it.
    NewFolder(Vec<String>),
}

impl FreeInkApp {
    /// A backup brings notes with folders that are not in the list yet.
    pub fn find_folders(&mut self) {
        for name in self.notes.iter().filter_map(|note| note.folder.as_ref()) {
            if !self.folders.iter().any(|folder| folder.name == *name) {
                self.folders.push(Folder {
                    name: name.clone(),
                    closed: false,
                });
            }
        }
    }

    /// The notes that are marked, in the order of the list, if this is one of them. Otherwise only
    /// this one.
    pub fn marked_with(&self, note: &str) -> Vec<String> {
        if !self.marked.contains(note) {
            return vec![note.into()];
        }
        let ids = self.notes.iter().filter_map(|n| n.id.as_ref());
        ids.filter(|id| self.marked.contains(*id))
            .cloned()
            .collect()
    }

    /// Puts notes into a folder, or takes them out of all.
    pub fn move_to_folder(&mut self, notes: &[String], folder: Option<&str>) {
        let moves = |id: Option<&str>| notes.iter().any(|note| id == Some(note));
        self.change_folders(|id, _| moves(id).then(|| folder.map(Into::into)));
        self.marked.clear();
    }

    /// Puts notes before another one in the list or behind it, and into the same folder.
    pub fn place_notes(&mut self, notes: &[String], other: &str, behind: bool) {
        let ids = self.notes.iter().filter_map(|n| n.id.clone());
        let mut order: Vec<_> = ids.filter(|id| !notes.contains(id)).collect();
        let Some(at) = order.iter().position(|id| id == other) else {
            return;
        };
        let at = at + usize::from(behind);
        order.splice(at..at, notes.iter().cloned());
        self.note_order = order;
        self.sort_notes();
        let other = self.notes.iter().find(|n| n.id.as_deref() == Some(other));
        let folder = other.and_then(|n| n.folder.clone());
        self.move_to_folder(notes, folder.as_deref());
    }

    /// By the places that somebody gave them. Notes that came later are at the top.
    pub(super) fn sort_notes(&mut self) {
        let open = self.notes[self.current_note_idx].id.clone();
        let order = self.note_order.iter().zip(1..);
        let places: HashMap<_, usize> = order.collect();
        let place = |note: &Note| note.id.as_ref().and_then(|id| places.get(id));
        self.notes
            .sort_by_key(|note| place(note).copied().unwrap_or(0));
        let open = self.notes.iter().position(|note| note.id == open);
        self.current_note_idx = open.unwrap_or(0);
    }

    /// Another folder may have that name already. Then they become one.
    pub fn rename_folder(&mut self, old: &str, new: &str) {
        if new == old {
            return;
        }
        let known = self.folders.iter().any(|folder| folder.name == new);
        self.folders.retain(|folder| folder.name != old || !known);
        for folder in self.folders.iter_mut().filter(|f| f.name == old) {
            folder.name = new.into();
        }
        self.change_folders(|_, folder| (folder == Some(old)).then(|| Some(new.into())));
    }

    /// The notes in it stay in the library, or go to the trash.
    pub fn remove_folder(&mut self, name: &str, with_notes: bool) {
        if with_notes {
            let inside = |note: &&Note| note.folder.as_deref() == Some(name);
            let notes = self.notes.iter().filter(inside);
            let notes: Vec<_> = notes.filter_map(|note| note.id.clone()).collect();
            self.delete_notes(&notes);
        }
        self.folders.retain(|folder| folder.name != name);
        self.change_folders(|_, folder| (folder == Some(name)).then_some(None));
    }

    /// Another device took the last note out of these folders, or gave them another name.
    pub(super) fn drop_folders(&mut self, names: &[String]) {
        let used: HashSet<_> = (self.notes.iter())
            .filter_map(|note| note.folder.as_ref())
            .collect();
        (self.folders).retain(|f| !names.contains(&f.name) || used.contains(&f.name));
    }

    /// Gives a note another folder if `new` says so for its id and its folder. Saves at once. This
    /// is no edit of the note: its time and its file stay as they are.
    fn change_folders(
        &mut self,
        new: impl Fn(Option<&str>, Option<&str>) -> Option<Option<String>>,
    ) {
        for note in &mut self.notes {
            if let Some(folder) = new(note.id.as_deref(), note.folder.as_deref()) {
                note.folder = folder;
                self.unsaved.extend(note.id.clone());
            }
        }
        self.find_folders();
        self.save_pending();
    }

    pub fn ask_for_name(&mut self, naming: Naming, now: String) {
        self.rename_modal.naming = naming;
        self.rename_modal.title = now;
        self.rename_modal.open = true;
    }

    /// Uses what was typed into the dialog for a name.
    pub fn give_name(&mut self) {
        let name = self.rename_modal.title.trim().to_string();
        if name.is_empty() {
            return;
        }
        match std::mem::take(&mut self.rename_modal.naming) {
            Naming::Nothing => {}
            Naming::Note(id) => {
                let mut notes = self.notes.iter_mut();
                if let Some(note) = notes.find(|note| note.id.as_ref() == Some(&id)) {
                    note.title = name;
                    self.touch_note(&id);
                    self.save_pending();
                }
            }
            Naming::Folder(old) => self.rename_folder(&old, &name),
            Naming::NewFolder(notes) => {
                if !self.folders.iter().any(|folder| folder.name == name) {
                    let closed = false;
                    self.folders.push(Folder {
                        name: name.clone(),
                        closed,
                    });
                }
                if !notes.is_empty() {
                    self.move_to_folder(&notes, Some(&name));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use freeink_core::PageTemplate;
    use freeink_io::IoError;

    #[test]
    fn notes_go_into_folders_and_come_out_again() {
        let mut app = crate::state::tests::app();
        for id in ["a", "b", "c"] {
            app.add_note(Note::new(id.into(), id, PageTemplate::Blank, 1));
        }
        let count = app.notes.len();
        let folder = |app: &FreeInkApp, id: &str| {
            let note = app.notes.iter().find(|n| n.id.as_deref() == Some(id));
            note.unwrap().folder.clone().unwrap_or_default()
        };
        let name = |app: &mut FreeInkApp, naming, name: &str| {
            app.rename_modal.naming = naming;
            app.rename_modal.title = name.into();
            app.give_name();
        };
        name(&mut app, Naming::NewFolder(vec!["a".into()]), " Math ");
        name(&mut app, Naming::NewFolder(vec![]), "Empty");
        app.place_notes(&["b".into()], "a", true);
        app.place_notes(&["c".into()], "a", false);
        app.move_to_folder(&["c".into()], None);
        // The note that is open keeps its folder when it is saved, a closed one its pages.
        app.persist_current_note();
        app.save_settings();
        let moved = app.notes.iter().filter(|note| note.folder.is_some());
        assert!(moved.clone().count() == 2);
        assert!(moved.into_iter().all(|note| note.modified == 1), "no edit");

        let mut app = FreeInkApp::with_store(app.store.map_err(IoError::Invalid), Vec::new());
        let names = |app: &FreeInkApp| -> Vec<String> {
            app.folders
                .iter()
                .map(|folder| folder.name.clone())
                .collect()
        };
        assert_eq!(names(&app), ["Math", "Empty"]);
        assert_eq!(
            ["a", "b", "c"].map(|id| folder(&app, id)),
            ["Math", "Math", ""]
        );
        // They stay where they were put, and a note that is new comes first.
        let ids = |app: &FreeInkApp| -> Vec<_> {
            app.notes.iter().filter_map(|n| n.id.clone()).collect()
        };
        assert_eq!(ids(&app)[..3], ["c", "a", "b"]);
        assert_eq!(app.library_note().id.as_deref(), Some("c"), "the open one");
        app.notes
            .push(Note::new("d".into(), "d", PageTemplate::Blank, 0));
        app.sort_notes();
        assert_eq!(ids(&app)[..2], ["d", "c"]);
        app.forget_note(0);
        let open = app.notes.iter().position(|n| n.id.as_deref() == Some("a"));
        assert!(app.switch_note(open.unwrap()));
        assert_eq!(app.current_note().pages.len(), 1);

        name(&mut app, Naming::Folder("Math".into()), "Empty");
        assert_eq!(
            (names(&app), folder(&app, "b")),
            (vec!["Empty".into()], "Empty".into())
        );
        app.move_to_folder(&["a".into()], None);
        app.remove_folder("Empty", false);
        assert_eq!((app.notes.len(), app.folders.len()), (count, 0));
        assert_eq!(folder(&app, "b"), "");
    }
}
