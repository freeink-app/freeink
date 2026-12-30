//! Open files, and save notes as `.freeink` files.

use freeink_core::{tr_fmt, Item, Note, Page, PageTemplate, ValidatedBackup};
use freeink_io::{
    import_docx_file, import_image_file, import_pdf_file, load_backup, load_freeink_file,
    save_library_backup, save_note_file, write_atomic, IoError,
};
use freeink_word::WordError;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use super::notes::SLOW;
use super::word::is_docx;
use super::{doc_stem, new_id, now_ms, FreeInkApp, LinkedFile, OLD_LIBRARY};

/// Tells whether a file is still the one that was read or written here. Its time does not: cloud
/// programs change that on files they only looked at.
pub(super) fn fingerprint(path: &Path) -> std::io::Result<String> {
    freeink_io::files::file_hash(&mut std::fs::File::open(path)?)
}

/// Whether two paths lead to one file: letter case, accents and links can differ. A file on a
/// drive that is not connected has only its path.
pub(super) fn is_same_file(a: &Path, b: &Path) -> bool {
    let place = |path: &Path| std::fs::canonicalize(path).ok();
    a == b || place(a).is_some_and(|a| place(b) == Some(a))
}

pub(super) fn file_name(path: &Path) -> &str {
    let name = path.file_name().and_then(|s| s.to_str());
    name.unwrap_or("file.freeink")
}

/// The pages without ids, which are made up while loading.
fn content(pages: &[Page]) -> Vec<Page> {
    let bare = |it: &Arc<Item>| {
        let mut it = Item::clone(it);
        it.set_id(None);
        Arc::new(it)
    };
    let pages = pages.iter().map(|p| Page {
        id: None,
        items: p.items.iter().map(bare).collect(),
        ..p.clone()
    });
    pages.collect()
}

/// Gives the pages of a file the ids of those that they were, or the cloud would take all of them
/// for new ones: first those that did not change, then those at the same place.
fn keep_page_ids(old: &[Page], new: &mut [Page]) {
    let (was, is) = (content(old), content(new));
    let mut left: Vec<_> = old.iter().map(|page| page.id.clone()).collect();
    let mut changed = Vec::new();
    for (i, page) in new.iter_mut().enumerate() {
        match (0..old.len()).find(|&j| left[j].is_some() && was[j] == is[i]) {
            Some(j) => page.id = left[j].take(),
            None => changed.push(i),
        }
    }
    for i in changed {
        if let Some(id) = left.get_mut(i).and_then(Option::take) {
            new[i].id = Some(id);
        }
    }
}

fn same_content(a: &Note, b: &Note) -> bool {
    let same = match (&a.word, &b.word) {
        (Some(a), Some(b)) => a.data == b.data,
        (None, None) => content(&a.pages) == content(&b.pages),
        _ => false,
    };
    a.title == b.title && same
}

impl FreeInkApp {
    pub fn smart_save(&mut self) {
        self.commit_text_edit();
        self.persist_current_note();
        if let Some(id) = self.current_note().id.clone() {
            if let Some(path) = self.linked_files.get(&id).map(|l| l.path.clone()) {
                self.save_linked(&id, &path);
                return;
            }
        }
        if let Some(e) = &self.save_error {
            let message = format!("{}: {e}", self.t("Save failed"));
            self.show_toast(message, None, None);
            return;
        }
        self.show_toast(
            self.tf(
                "Saved in FreeInk · {mod}+Shift+S to save as .freeink",
                "mod",
                crate::ui::topbar::MOD,
            ),
            None,
            None,
        );
    }

    fn save_linked(&mut self, id: &str, path: &Path) {
        let name = file_name(path);
        if self.reload_linked(path) {
            let text = match self.word {
                None => "{file} was changed elsewhere, so this is its content now. Undo brings back your pages",
                Some(_) => "{file} was changed elsewhere, so this is its content now",
            };
            self.show_toast(self.tf(text, "file", name), None, None);
            return;
        }
        let saved = self.keep_other_version(id, path).and_then(|other| {
            self.write_file(path)?;
            Ok(other)
        });
        match saved {
            Ok(other) => {
                if let Some(link) = self.linked_files.get_mut(id) {
                    link.dirty = false;
                    link.seen = fingerprint(path).ok();
                }
                self.persist_current_note();
                let message = match other {
                    None => self.tf("Saved to {file}", "file", name),
                    Some(title) => tr_fmt(
                        self.lang,
                        "Saved to {file}. The other version that was in it is now the note \"{title}\"",
                        &[("file", name), ("title", &title)],
                    ),
                };
                self.show_toast(message, Some(path.to_path_buf()), None);
            }
            Err(e) => self.show_toast(format!("Save failed: {e}"), None, None),
        }
    }

    /// Whether the open note is a Word file whose changes go into it without `Ctrl + S`.
    pub fn saves_itself(&self) -> bool {
        self.word.is_some() && self.current_link().is_some_and(|l| is_docx(&l.path))
    }

    /// Puts the changes that the library has into the Word file, too. What another program did to
    /// the file is never replaced here: that waits for `smart_save`.
    pub fn autosave_word_file(&mut self) {
        let link = self.current_link().filter(|l| l.dirty).cloned();
        let Some(link) = link.filter(|_| self.saves_itself() && self.save_error.is_none()) else {
            return;
        };
        let start = Instant::now();
        let path = &link.path;
        let locked = std::fs::metadata(path).is_ok_and(|m| m.permissions().readonly());
        let result = if locked || link.seen.is_none() || fingerprint(path).ok() != link.seen {
            let text = "{file} is protected, or was changed or moved elsewhere, so it is not saved automatically. {mod}+S saves your version";
            let values = [("file", file_name(path)), ("mod", crate::ui::topbar::MOD)];
            Err(tr_fmt(self.lang, text, &values))
        } else {
            let result = self.write_file(path);
            result.map_err(|e| format!("{}: {e}", self.t("Save failed")))
        };
        if result.is_ok() {
            let id = self.current_note().id.clone();
            if let Some(link) = id.and_then(|id| self.linked_files.get_mut(&id)) {
                link.dirty = false;
                link.seen = fingerprint(path).ok();
            }
            self.remember_links();
        }
        let Some(word) = &mut self.word else {
            return;
        };
        word.is_slow |= start.elapsed() > SLOW;
        // Once is enough: it is tried again after each change.
        let told = std::mem::replace(&mut word.told, result.is_err());
        if let Some(message) = result.err().filter(|_| !told) {
            self.show_toast(message, None, None);
        }
    }

    /// Writes the open note to a file, as the kind that its name tells.
    fn write_file(&mut self, path: &Path) -> Result<(), String> {
        self.keep_word().map_err(|e| e.to_string())?;
        let note = self.library_note();
        let file = note.word.as_ref().and_then(|w| w.data.as_ref());
        match file.filter(|_| is_docx(path)) {
            Some(file) => write_atomic(path, file).map_err(|e| {
                let hint = self.t("If the file is open in Word, close it there first");
                format!("{e}. {hint}")
            }),
            None => save_note_file(path, note).map_err(|e| e.to_string()),
        }
    }

    /// What a linked file holds now, if it is one note.
    fn read_linked(&self, path: &Path) -> Option<Note> {
        if is_docx(path) {
            let (mut note, _) = self.read_word(path).ok()?;
            note.title.clone_from(&self.library_note().title); // the file knows none
            return Some(note);
        }
        match load_freeink_file(path) {
            Ok(ValidatedBackup::Note(note)) => Some(note),
            _ => None,
        }
    }

    /// FreeInk 1.5.1 did not remember what it wrote to a linked file. If the file is like the note,
    /// it holds no other version.
    pub(super) fn learn_linked_version(&mut self) {
        let link = self.current_link().filter(|l| !l.dirty && l.seen.is_none());
        let Some(path) = link.map(|l| l.path.clone()) else {
            return;
        };
        let now = fingerprint(&path).ok();
        let file = load_freeink_file(&path);
        if matches!(file, Ok(ValidatedBackup::Note(file)) if same_content(self.current_note(), &file))
        {
            let id = self.current_note().id.clone();
            if let Some(link) = id.and_then(|id| self.linked_files.get_mut(&id)) {
                link.seen = now;
            }
        }
    }

    /// Another PC may have written to the linked file since. Before the open note replaces that
    /// version, it becomes a note of its own. Returns its title.
    fn keep_other_version(&mut self, id: &str, path: &Path) -> Result<Option<String>, String> {
        let now = match fingerprint(path) {
            Ok(now) => Some(now),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(IoError::from(e).to_string()),
        };
        if self.linked_files.get(id).is_some_and(|l| l.seen == now) {
            return Ok(None);
        }
        let Some(mut note) = self.read_linked(path) else {
            let text = "The file holds something that FreeInk cannot read, so it was not replaced. Use {mod}+Shift+S to save to another file";
            return Err(self.tf(text, "mod", crate::ui::topbar::MOD));
        };
        if same_content(&note, self.library_note()) {
            return Ok(None);
        }
        note.id = Some(new_id());
        note.title = format!("{} ({})", note.title, self.t("other version"));
        (note.created, note.modified) = (now_ms(), now_ms());
        let store = self.store.as_ref().map_err(String::clone)?;
        store.save_note(&note, None).map_err(|e| e.to_string())?;
        store.close_note(&mut note);
        let title = note.title.clone();
        self.notes.insert(self.current_note_idx + 1, note);
        if let Some(link) = self.linked_files.get_mut(id) {
            link.seen = now; // or the next try would keep it again
        }
        Ok(Some(title))
    }

    pub fn save_as_freeink(&mut self, link: bool) {
        self.save_as(&self.t("FreeInk Notebook"), "freeink", link);
    }

    /// The Word file goes on in the new one, as in Word.
    pub fn save_as_word(&mut self) {
        self.save_as("Word", "docx", true);
    }

    fn save_as(&mut self, kind: &str, ending: &str, link: bool) {
        self.commit_text_edit();
        let title = doc_stem(&self.library_note().title);
        let path = rfd::FileDialog::new()
            .set_file_name(format!("{title}.{ending}"))
            .add_filter(kind, &[ending])
            .save_file();
        if let Some(path) = path {
            self.save_to(&path, link);
        }
    }

    pub(super) fn save_to(&mut self, path: &Path, link: bool) {
        let linked = self.current_link().map(|l| &l.path);
        if linked.is_some_and(|l| is_same_file(l, path)) {
            self.smart_save();
            return;
        }
        match self.write_file(path) {
            Ok(()) => {
                if link {
                    self.link_file(path);
                } else {
                    self.unlink(path);
                }
                self.persist_current_note();
                let message = self.tf("Saved \"{file}\"", "file", file_name(path));
                self.show_toast(message, Some(path.to_path_buf()), None);
            }
            Err(e) => self.show_toast(format!("Save failed: {e}"), None, None),
        }
    }

    /// Something else is in this file now, or its note cannot be opened.
    fn unlink(&mut self, path: &Path) {
        let same = |_: &String, l: &mut LinkedFile| is_same_file(&l.path, path);
        for (other, _) in self.linked_files.extract_if(same) {
            self.unsaved.insert(other);
        }
    }

    /// The open note was saved to this file. Another note that was in it has lost its file.
    fn link_file(&mut self, path: &Path) {
        let Some(id) = self.current_note().id.clone() else {
            return;
        };
        self.unlink(path);
        let link = LinkedFile {
            path: path.to_path_buf(),
            dirty: false,
            seen: fingerprint(path).ok(),
        };
        self.linked_files.insert(id, link);
    }

    pub fn backup_all_notes(&mut self) {
        self.commit_text_edit();
        let default_name = format!("FreeInk-Backup-{}.freeink", now_ms() / 1000);
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter(self.t("FreeInk Backup"), &["freeink"])
            .save_file()
        else {
            return;
        };
        self.back_up_to(&path);
    }

    pub(super) fn back_up_to(&mut self, path: &Path) {
        self.save_pending();
        self.finish_writing();
        // One damaged note must not stop the others from being backed up.
        let notes: Vec<Note> = (0..self.notes.len())
            .filter_map(|i| self.complete_note(i).ok())
            .collect();
        match save_library_backup(path, &notes) {
            Ok(left_out) => {
                self.unlink(path);
                self.save_pending();
                let saved = notes.len() - left_out;
                let damaged = self.notes.len() - saved;
                let message = self.count_notes("Backed up {count} notes", saved, damaged);
                self.show_toast(message, Some(path.into()), None);
            }
            Err(e) => self.show_toast(format!("Backup failed: {e}"), None, None),
        }
    }

    /// The message with the number of notes, and how many `damaged` ones are missing.
    fn count_notes(&self, message: &str, count: usize, damaged: usize) -> String {
        let message = self.tf(message, "count", count);
        if damaged == 0 {
            return message;
        }
        let left_out = "{count} damaged notes were left out";
        format!("{message} · {}", self.tf(left_out, "count", damaged))
    }

    pub fn open_file_dialog(&mut self) {
        let Some(path) = rfd::FileDialog::new()
            .add_filter(
                self.t("FreeInk, PDF, Word, or image"),
                &[
                    "freeink", "json", "db", "pdf", "docx", "png", "jpg", "jpeg", "webp", "gif",
                ],
            )
            .pick_file()
        else {
            return;
        };
        self.import_path(&path);
    }

    /// Opens what the app was started for. A link waits in its window until somebody opens it.
    pub fn open_asked(&mut self, asked: Vec<PathBuf>) {
        for path in asked {
            match crate::instance::link(&path) {
                Some(link) => self.show_link(link),
                None => self.import_path(&path),
            }
        }
    }

    pub fn import_path(&mut self, path: &Path) {
        self.commit_text_edit();
        if path.join(OLD_LIBRARY).is_file() {
            if self.leave_word() {
                self.import_old_notes(path);
            }
            return;
        }
        if self.open_linked(path) {
            return;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        match ext.as_str() {
            "freeink" | "json" | "db" => {
                // First, so that a change while the file is read is noticed later.
                let seen = fingerprint(path).ok();
                // The app makes copies of its library by itself.
                let mut damaged = 0;
                let loaded = if ext == "db" {
                    load_backup(path).map(|(notes, left_out)| {
                        damaged = left_out;
                        ValidatedBackup::LibraryBackup(notes)
                    })
                } else {
                    load_freeink_file(path)
                };
                match loaded {
                    // The open Word file closes only for something that can be opened.
                    Ok(_) if !self.leave_word() => {}
                    Ok(ValidatedBackup::Note(mut note)) => {
                        let id = new_id();
                        note.id = Some(id.clone());
                        note.created = now_ms();
                        note.modified = now_ms();
                        if ext == "freeink" {
                            self.linked_files.insert(
                                id,
                                LinkedFile {
                                    path: path.to_path_buf(),
                                    dirty: false,
                                    seen,
                                },
                            );
                        }
                        self.add_note(note);
                        self.show_toast(self.t("Editable note imported"), None, None);
                    }
                    Ok(ValidatedBackup::LibraryBackup(restored)) => {
                        let count = restored.len();
                        self.finish_edits();
                        for mut n in restored.into_iter().rev() {
                            n.id = Some(new_id());
                            n.created = now_ms();
                            n.modified = now_ms();
                            self.unsaved.extend(n.id.clone());
                            self.notes.insert(0, n);
                        }
                        self.save_pending();
                        self.activate_note(0);
                        let text = "Restored {count} notes from backup";
                        self.show_toast(self.count_notes(text, count, damaged), None, None);
                    }
                    Err(e) => self.show_toast(e.to_string(), None, None),
                }
            }
            "pdf" => self.import_pdf(path, ""),
            "docx" if !self.leave_word() => {}
            "docx" => match self
                .add_word(path)
                .map(|()| None)
                .or_else(|error| match error {
                    // Then at least its text comes into a note.
                    WordError::Unsupported(_) | WordError::Engine(_) => {
                        import_docx_file(path, self.resources.text.get_mut()).map(Some)
                    }
                    error => Err(IoError::Invalid(error.to_string())),
                }) {
                Ok(None) => self.show_toast(
                    self.t("Word file opened. Your changes are saved to it automatically"),
                    None,
                    None,
                ),
                Ok(Some((note, missing))) => {
                    self.add_note(note);
                    let without = "Word file opened without {count} images FreeInk could not read";
                    let message = match missing {
                        0 => self.t("Word file opened"),
                        _ => self.tf(without, "count", missing),
                    };
                    self.show_toast(message, None, None);
                }
                Err(e) => self.show_toast(e.to_string(), None, None),
            },
            "png" | "jpg" | "jpeg" | "webp" | "gif" => match import_image_file(path) {
                Ok(img) => {
                    if self.is_home() {
                        let name = path.file_stem().and_then(|s| s.to_str());
                        self.create_note(name.unwrap_or_default().into(), PageTemplate::Blank);
                    }
                    self.insert_image(img);
                }
                Err(e) => self.show_toast(e.to_string(), None, None),
            },
            _ => self.show_toast(
                "Supported: .freeink, .pdf, .docx, PNG, JPG, WebP, GIF",
                None,
                None,
            ),
        }
    }

    /// Goes to the note that is linked to this file. Returns false if there is none.
    fn open_linked(&mut self, path: &Path) -> bool {
        let linked = |n: &Note| {
            let link = n.id.as_ref().and_then(|id| self.linked_files.get(id));
            link.is_some_and(|l| is_same_file(&l.path, path))
        };
        let Some(idx) = self.notes.iter().position(linked) else {
            return false;
        };
        if self.switch_note(idx) {
            self.reload_linked(path);
            let title = self.notes[idx].title.clone();
            let text = "Switched to open note \"{title}\"";
            self.show_toast(self.tf(text, "title", title), None, None);
            return true;
        }
        if self.word.as_ref().is_some_and(|w| w.dirty) {
            return true; // it could not be left
        }
        // The note in the library is damaged, but its file may be good.
        self.unlink(path);
        false
    }

    /// Try the password from the dialog.
    pub fn unlock_pdf(&mut self) {
        if let Some(path) = self.password_modal.files.pop() {
            let password = std::mem::take(&mut self.password_modal.password);
            self.import_pdf(&path, &password);
        }
    }

    /// Open a PDF, or ask for its password.
    pub fn import_pdf(&mut self, path: &Path, password: &str) {
        self.password_modal.password.clear();
        self.password_modal.wrong = !password.is_empty();
        match import_pdf_file(path, password) {
            Ok(_) if !self.leave_word() => {}
            Ok(mut note) => {
                note.created = now_ms();
                note.modified = now_ms();
                self.add_note(note);
                self.show_toast(
                    self.t("PDF opened, the original file stays as it is"),
                    None,
                    None,
                );
            }
            Err(IoError::Password) => self.password_modal.files.push(path.to_path_buf()),
            Err(e) => self.show_toast(e.to_string(), None, None),
        }
    }

    /// Another PC may have changed the file of the open note since. Unsaved changes here win.
    /// Returns whether the note changed.
    fn reload_linked(&mut self, path: &Path) -> bool {
        let Some(id) = self.current_note().id.clone() else {
            return false;
        };
        let Some(link) = self.linked_files.get(&id).filter(|l| !l.dirty) else {
            return false;
        };
        let now = fingerprint(path).ok();
        if link.seen == now {
            return false;
        }
        let Some(mut file) = self.read_linked(path) else {
            return false;
        };
        if let Some(link) = self.linked_files.get_mut(&id) {
            link.seen = now;
        }
        if same_content(self.library_note(), &file) {
            return false;
        }
        self.push_history();
        let new_word = self.word.is_some() || file.word.is_some();
        let page = self.current_page_idx.min(file.pages.len() - 1);
        let note = &mut self.notes[self.current_note_idx];
        keep_page_ids(&note.pages, &mut file.pages);
        (note.title, note.pages, note.word) = (file.title, file.pages, file.word);
        note.modified = now_ms();
        if new_word {
            self.open_note(self.current_note_idx);
            self.go_to_page(page.min(self.current_note().pages.len() - 1));
        }
        self.current_page_idx = page.min(self.current_note().pages.len() - 1);
        self.selection.clear();
        self.rebuild_all_pages();
        self.persist_current_note();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::tests::{app, has_text, typing};

    #[test]
    fn linked_file_fingerprints_include_the_last_partial_block() {
        use sha2::{Digest, Sha256};
        let path = std::env::temp_dir().join(format!("{}.freeink", new_id()));
        let data = vec![42; 131_073];
        std::fs::write(&path, &data).unwrap();
        let hash = fingerprint(&path).unwrap();
        std::fs::remove_file(path).unwrap();
        let expected: String = Sha256::digest(data)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(hash, expected);
    }

    #[test]
    fn linked_file_changes_are_remembered_after_restart() {
        let mut app = app();
        let id = app.current_note().id.clone().unwrap();
        let path = std::env::temp_dir().join(format!("{id}.freeink"));
        app.link_file(&path);
        app.persist_current_note();
        let restart =
            |app: FreeInkApp| FreeInkApp::with_store(app.store.map_err(IoError::Invalid), vec![]);

        let mut app = restart(app);
        assert!(!app.current_link().unwrap().dirty);
        app.mark_changed();
        app.save_pending();
        let mut app = restart(app);
        assert!(app.current_link().unwrap().dirty);
        app.smart_save();
        let mut app = restart(app);
        assert!(!app.current_link().unwrap().dirty);

        // Another PC changed the file: opening it again shows that, but keeps edits made here.
        let mut other = app.current_note().clone();
        app.import_path(&path);
        assert!(!app.history.can_undo(), "nothing new in the file");
        other.title = "elsewhere".into();
        other.pages[0].items.clear();
        save_note_file(&path, &other).unwrap();
        app.mark_changed();
        app.import_path(&path);
        assert_ne!(app.current_note().title, "elsewhere");
        let id = app.current_note().id.clone().unwrap();
        app.linked_files.get_mut(&id).unwrap().dirty = false;
        app.import_path(&path);
        assert_eq!(app.current_note().title, "elsewhere");
        assert!(app.current_page().items.is_empty() && !app.current_link().unwrap().dirty);
        app.undo();
        assert!(!app.current_page().items.is_empty());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_file_that_changed_elsewhere_keeps_its_pages_and_the_place() {
        let mut app = app();
        app.add_page();
        app.add_page();
        app.current_note_mut().pages[1].template = PageTemplate::Graph;
        let ids = |app: &FreeInkApp| -> Vec<_> {
            let pages = app.library_note().pages.iter();
            pages.map(|page| page.id.clone().unwrap()).collect()
        };
        let old = ids(&app);
        let path = std::env::temp_dir().join(format!("{}.freeink", new_id()));
        app.save_to(&path, true);

        // There, a new page is before all others and the last one is another paper.
        let mut other = app.current_note().clone();
        other.pages.insert(0, Page::new(PageTemplate::Dots));
        other.pages[3].template = PageTemplate::Music;
        save_note_file(&path, &other).unwrap();
        app.import_path(&path);
        let new = ids(&app);
        assert_eq!(new.len(), 4);
        assert_eq!(new[1..3], old[..2]);
        assert!(!old.contains(&new[0]));
        assert_eq!(
            new.iter().collect::<std::collections::HashSet<_>>().len(),
            4
        );
        std::fs::remove_file(path).unwrap();

        // A Word file stays at the page in view.
        let word = |text: &str| {
            crate::canvas::word_tests::word_file(&format!(
                r#"<w:p><w:r><w:t>{text}</w:t></w:r></w:p><w:p><w:r><w:br w:type="page"/><w:t>b</w:t></w:r></w:p>"#
            ))
        };
        let (path, next) = (word("a"), word("c"));
        app.import_path(&path);
        let old = ids(&app);
        app.go_to_page(1);
        std::fs::copy(&next, &path).unwrap();
        app.import_path(&path);
        assert_eq!((app.current_page_idx, ids(&app)), (1, old));
        for path in [path, next] {
            std::fs::remove_file(path).unwrap();
        }
    }

    /// A list in another order is another text for the library, which then waits for the disk.
    #[test]
    fn a_save_writes_the_same_lists_of_linked_files() {
        let mut app = app();
        for n in 0..20 {
            let link = LinkedFile {
                path: format!("{n}.docx").into(),
                dirty: true,
                seen: Some(n.to_string()),
            };
            app.linked_files.insert(n.to_string(), link);
        }
        let mut lists = || {
            app.save_pending();
            let read = |key| app.store.as_ref().unwrap().get_meta(key).unwrap().unwrap();
            let lists = ["changed_links", "linked_versions"].map(read);
            // As after opening another file.
            app.linked_files = std::mem::take(&mut app.linked_files).into_iter().collect();
            lists
        };
        assert_eq!(lists(), lists());
    }

    #[test]
    fn a_link_of_the_version_before_makes_no_second_note() {
        let mut app = app();
        let path = std::env::temp_dir().join(format!("freeink-app-{}.freeink", new_id()));
        app.save_to(&path, true);
        let store = app.store.as_ref().unwrap();
        store.set_meta("linked_versions", "{}").unwrap();
        let mut app = FreeInkApp::with_store(app.store.map_err(IoError::Invalid), vec![]);
        app.current_note_mut().title = "edited".into();
        app.mark_changed();
        app.smart_save();
        assert_eq!(app.notes.len(), 1);

        // A backup of all notes in that file is no version of this note.
        app.back_up_to(&path);
        assert!(app.linked_files.is_empty());
        app.import_path(&path);
        assert_eq!(app.notes.len(), 2);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_backup_without_all_notes_says_so() {
        let dir = std::env::temp_dir().join(format!("freeink-app-{}", new_id()));
        std::fs::create_dir(&dir).unwrap();
        let library = dir.join("freeink.db");
        let store = freeink_io::NotebookStore::open_path(&library);
        let mut app = FreeInkApp::with_store(store, Vec::new());
        app.create_note("odd".into(), freeink_core::PageTemplate::Ruled);
        let far = Item::Shape {
            id: None,
            shape: freeink_core::ShapeKind::Line,
            x: 1e7,
            y: 0.0,
            x2: 0.0,
            y2: 0.0,
            width: 3.0,
            color: "#000000".into(),
            erasures: Vec::new(),
        };
        app.current_page_mut().items.push(Arc::new(far));
        app.persist_current_note();
        let left_out = "1 damaged notes were left out";
        let said = |app: &FreeInkApp| app.toast.as_ref().unwrap().message.clone();

        app.back_up_to(&dir.join("all.freeink"));
        assert_eq!(said(&app), format!("Backed up 1 notes · {left_out}"));
        app.import_path(&library);
        let restored = format!("Restored 1 notes from backup · {left_out}");
        assert_eq!(said(&app), restored);
        app.import_path(&dir.join("all.freeink"));
        assert_eq!(said(&app), "Restored 1 notes from backup");
        assert_eq!(app.notes.len(), 4);
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_that_another_pc_changed_is_never_replaced_without_a_word() {
        let mut app = app();
        let path = std::env::temp_dir().join(format!("freeink-app-{}.freeink", new_id()));
        app.save_to(&path, true);
        let other_pc = |title: &str| {
            let note = Note::new("n".into(), title, freeink_core::PageTemplate::Dots, 1);
            save_note_file(&path, &note).unwrap();
        };
        let title_in_file = || match load_freeink_file(&path).unwrap() {
            ValidatedBackup::Note(note) => note.title,
            _ => unreachable!(),
        };
        let edit = |app: &mut FreeInkApp, title: &str| {
            app.current_note_mut().title = title.into();
            app.mark_changed();
        };
        let toast = |app: &FreeInkApp| app.toast.as_ref().unwrap().message.clone();

        // Only the time is new. Also after a restart, that is still the file from here.
        let same = std::fs::read(&path).unwrap();
        std::fs::write(&path, same).unwrap();
        app.persist_current_note();
        let mut app = FreeInkApp::with_store(app.store.map_err(IoError::Invalid), vec![]);
        edit(&mut app, "mine");
        app.smart_save();
        assert_eq!((app.notes.len(), title_in_file()), (1, "mine".into()));

        // Both changed: both stay, once, and also in the library.
        other_pc("theirs");
        edit(&mut app, "mine 2");
        app.smart_save();
        app.smart_save();
        assert_eq!(app.current_note().title, "mine 2");
        assert_eq!(title_in_file(), "mine 2");
        let saved = app.store.as_ref().unwrap().load_all().unwrap().notes;
        let copies = saved
            .iter()
            .filter(|(n, _)| n.title == "theirs (other version)");
        assert_eq!((app.notes.len(), copies.count()), (2, 1));

        // Nothing new here: the note follows the file, and undo leads back.
        other_pc("theirs 2");
        app.save_to(&path, false);
        assert_eq!(app.current_note().title, "theirs 2");
        assert!(toast(&app).contains("changed elsewhere") && app.history.can_undo());
        assert_eq!((app.notes.len(), title_in_file()), (2, "theirs 2".into()));

        // A file that cannot be read, or a version that cannot be kept, stays.
        edit(&mut app, "mine 3");
        std::fs::write(&path, "half of a file").unwrap();
        app.smart_save();
        assert!(toast(&app).contains("not replaced"), "{}", toast(&app));
        assert_eq!(std::fs::read(&path).unwrap(), b"half of a file");
        other_pc("theirs 3");
        app.store = Err("disk full".into());
        app.smart_save();
        assert!(toast(&app).contains("disk full") && app.current_link().unwrap().dirty);
        assert_eq!((app.notes.len(), title_in_file()), (2, "theirs 3".into()));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn one_file_is_one_note_however_its_path_is_written() {
        let dir = std::env::temp_dir().join(format!("freeink-app-{}", new_id()));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("a.freeink");
        save_note_file(&path, &Note::welcome("w".into(), 1)).unwrap();
        // Letter case makes no difference on Windows, and on most Macs.
        let mut others = vec![dir.join("A.FREEINK")];
        others.retain(|other| other.exists());
        #[cfg(unix)]
        {
            let link = dir.join("link");
            std::os::unix::fs::symlink(&dir, &link).unwrap();
            others.push(link.join("a.freeink"));
        }
        let mut app = app();
        app.import_path(&path);
        for other in others {
            app.import_path(&other);
            assert_eq!((app.notes.len(), app.linked_files.len()), (2, 1));
            assert_eq!(app.current_link().unwrap().path, path, "as it was opened");
            app.switch_note(1);
            app.save_to(&other, true);
            assert_eq!(app.linked_files.len(), 1, "the other note lost its file");
            app.link_file(&path);
            app.switch_note(0);
            app.save_to(&path, true);
        }
        // Without the drive, a file has only its path.
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(is_same_file(&path, &path) && !is_same_file(&path, &dir));
    }

    #[test]
    fn a_copy_in_the_file_of_another_note_does_not_replace_that_note() {
        let mut app = app();
        let path = std::env::temp_dir().join(format!("freeink-app-{}.freeink", new_id()));
        app.current_note_mut().title = "first".into();
        app.save_to(&path, true);
        app.create_note("second".into(), freeink_core::PageTemplate::Ruled);
        app.save_to(&path, false);
        assert!(app.linked_files.is_empty());
        app.switch_note(1);
        app.smart_save();
        assert_eq!(app.current_note().title, "first");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn the_file_of_a_damaged_note_opens_as_a_new_note() {
        let dir = std::env::temp_dir().join(format!("freeink-app-{}", new_id()));
        std::fs::create_dir(&dir).unwrap();
        let (library, path) = (dir.join("freeink.db"), dir.join("a.freeink"));
        let start = || {
            let store = freeink_io::NotebookStore::open_path(&library);
            FreeInkApp::with_store(store, Vec::new())
        };
        let mut app = start();
        app.current_note_mut().title = "good file".into();
        app.save_to(&path, true);
        drop(app);
        let raw = rusqlite::Connection::open(&library).unwrap();
        raw.execute("UPDATE pages SET json = 'x'", []).unwrap();
        drop(raw);

        let mut app = start();
        assert_ne!(app.current_note().title, "good file");
        app.import_path(&path);
        assert_eq!(app.current_note().title, "good file");
        assert_eq!(app.notes.len(), 3, "the damaged one stays, too");
        assert!(app.current_link().is_some() && app.linked_files.len() == 1);
        drop(app);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_belongs_to_the_note_saved_to_it_last() {
        let mut app = app();
        let path = std::env::temp_dir().join(format!("freeink-app-{}.freeink", new_id()));
        app.link_file(&path);
        app.create_note("second".into(), freeink_core::PageTemplate::Ruled);
        app.link_file(&path);
        app.persist_current_note();
        let saved = app.store.as_ref().unwrap().list().unwrap().notes;
        let links = saved.iter().filter(|(_, link)| link.is_some());
        let titles: Vec<_> = links.map(|(note, _)| note.title.as_str()).collect();
        assert_eq!(titles, ["second"]);
        assert_eq!(app.linked_files.len(), 1);
    }

    #[test]
    fn imported_text_is_edited_in_place() {
        let path = std::env::temp_dir().join(format!("freeink-app-{}.freeink", new_id()));
        save_note_file(&path, &Note::welcome("w".into(), 1)).unwrap();
        let mut app = app();
        app.import_path(&path);
        let _ = std::fs::remove_file(&path);

        let count = app.current_page().items.len();
        let id = app.current_page().items[0].id().map(String::from);
        assert!(id.is_some());
        app.text_edit = typing(id, "edited");
        app.commit_text_edit();
        assert_eq!(app.current_page().items.len(), count);
        assert!(has_text(app.current_note(), "edited"));
    }

    #[test]
    fn a_protected_pdf_asks_until_the_password_is_right() {
        use lopdf::{EncryptionState, EncryptionVersion, Permissions};
        let mut app = app();
        let pages = &app.current_note().pages;
        let options = freeink_io::PdfExportOptions::default();
        let text = &mut freeink_render::TextEngine::new();
        let pdf = freeink_io::create_vector_pdf(pages, text, options).unwrap();
        let mut pdf = lopdf::Document::load_mem(&pdf).unwrap();
        let id = lopdf::Object::string_literal("0123456789abcdef");
        pdf.trailer.set("ID", vec![id.clone(), id]);
        let version = EncryptionVersion::V1 {
            document: &pdf,
            owner_password: "owner",
            user_password: "right",
            permissions: Permissions::all(),
        };
        pdf.encrypt(&EncryptionState::try_from(version).unwrap())
            .unwrap();
        let path = std::env::temp_dir().join(format!("freeink-app-{}.pdf", new_id()));
        pdf.save(&path).unwrap();

        app.import_path(&path);
        assert!(!app.password_modal.wrong);
        app.password_modal.password = "wrong".into();
        app.unlock_pdf();
        assert!(app.password_modal.wrong && app.notes.len() == 1);
        assert_eq!(app.password_modal.files, std::slice::from_ref(&path));
        app.password_modal.password = "right".into();
        app.unlock_pdf();
        assert!(app.password_modal.files.is_empty() && app.notes.len() == 2);
        assert!(app.current_page().pdf.is_some());
        std::fs::remove_file(path).unwrap();
    }
}
