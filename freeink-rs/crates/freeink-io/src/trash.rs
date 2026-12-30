//! Deleted notes, for a while. They are in a file like the library, beside it. Their rows are copied
//! as they are, so that a large PDF takes no memory and a damaged note stays what it is.

use crate::{IoError, NotebookStore};
use freeink_core::Note;
use rusqlite::params;
use std::path::PathBuf;

const KEPT: i64 = 30 * 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct Trashed {
    pub id: String,
    pub title: String,
    /// When it was deleted, in milliseconds.
    pub at: i64,
}

/// Its column `modified` tells when a note was deleted.
pub struct Trash {
    store: NotebookStore,
    library: PathBuf,
}

impl Trash {
    /// The one of a library. Notes that were in it for 30 days are gone.
    pub fn open(library: PathBuf, now: i64) -> Result<Self, IoError> {
        let store = NotebookStore::open_path(library.with_extension("trash.db"))?;
        let trash = Self { store, library };
        for note in trash.notes()? {
            if note.at < now - KEPT {
                trash.delete(&note.id)?;
            }
        }
        Ok(trash)
    }

    /// Copies a note of the library. The caller deletes it there.
    pub fn put(&self, id: &str, now: i64) -> Result<(), IoError> {
        let conn = &self.store.conn;
        conn.execute("ATTACH ?1 AS library", [self.library.to_string_lossy()])?;
        let copy = || -> Result<(), IoError> {
            let tx = conn.unchecked_transaction()?;
            for table in ["pages", "pdfs"] {
                tx.execute(
                    &format!("DELETE FROM main.{table} WHERE note_id = ?1"),
                    [id],
                )?;
            }
            tx.execute(
                "INSERT OR REPLACE INTO main.notes (id, title, created, modified, json, linked_path)
                 SELECT id, title, created, ?2, json, linked_path FROM library.notes WHERE id = ?1",
                params![id, now],
            )?;
            tx.execute(
                "INSERT INTO main.pages (note_id, n, json)
                 SELECT note_id, n, json FROM library.pages WHERE note_id = ?1",
                [id],
            )?;
            tx.execute(
                "INSERT INTO main.pdfs (note_id, id, data)
                 SELECT note_id, id, data FROM library.pdfs WHERE note_id = ?1",
                [id],
            )?;
            Ok(tx.commit()?)
        };
        let copied = copy();
        conn.execute("DETACH library", [])?;
        copied
    }

    /// The last one that was deleted comes first.
    pub fn notes(&self) -> Result<Vec<Trashed>, IoError> {
        let sql = "SELECT id, title, modified FROM notes ORDER BY modified DESC";
        let mut query = self.store.conn.prepare(sql)?;
        let rows = query.query_map([], |row| {
            Ok(Trashed {
                id: row.get(0)?,
                title: row.get(1)?,
                at: row.get(2)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    /// With its pages and PDFs. It stays here until `delete`.
    pub fn read(&self, id: &str) -> Result<Note, IoError> {
        let found = self.store.list_some(|note| note == id)?.notes.pop();
        let gone = IoError::Damaged("This note is damaged and cannot be restored.");
        self.store.read_copy(&found.ok_or(gone)?.0)
    }

    pub fn delete(&self, id: &str) -> Result<(), IoError> {
        self.store.delete_note(id)
    }

    /// Gives the space back, too.
    pub fn empty(&self) -> Result<(), IoError> {
        let all = "DELETE FROM pdfs; DELETE FROM pages; DELETE FROM notes; VACUUM;";
        Ok(self.store.conn.execute_batch(all)?)
    }
}
