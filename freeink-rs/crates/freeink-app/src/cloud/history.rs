//! Old versions of a note, and deleted notes. A thread reads them from the server as long as the
//! window is open. It writes nothing: a version is brought back by the thread that brings changes.

use super::{failed, Account, Net, Types, Wake};
use crate::updater::CURRENT_VERSION;
use freeink_core::Page;
use freeink_io::NotebookStore;
use freeink_library::{Gate, Notebook};
use freeink_sync::client::history::{Deleted, History, Old, Version};
use freeink_sync::client::{Client, Library};
use freeink_sync::crypto::Key;
use freeink_sync::Error;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use uuid::Uuid;

/// Which version to show, and which of its pages. `None` is the one that changed.
#[derive(Clone, PartialEq)]
pub struct Ask {
    pub version: Version,
    pub page: Option<usize>,
}

pub enum Answer {
    /// So many of so many pages were looked at.
    Looking(usize, usize),
    /// With the time of each version on the clock of this computer.
    Versions(Arc<History>, Vec<(Version, String)>),
    Shown(Ask, Shown),
    Failed(Error),
}

/// One page of a version.
pub struct Shown {
    /// `None` for a Word file.
    pub page: Option<Page>,
    /// Counted from 0.
    pub index: usize,
    pub count: usize,
    /// So many other pages are not on the server any more.
    pub missing: usize,
}

/// The thread ends when this is dropped.
pub struct Looking {
    pub ask: Sender<Ask>,
    pub answers: Receiver<Answer>,
    stop: Arc<AtomicBool>,
}

impl Drop for Looking {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
impl Looking {
    /// Nobody ever answers.
    pub fn nowhere() -> Self {
        let ((ask, _), (tell, answers)) = (channel(), channel());
        std::mem::forget(tell);
        let stop = Arc::default();
        Self { ask, answers, stop }
    }
}

/// What is to become a note.
pub enum Back {
    /// With what comes behind the title.
    Version(Arc<History>, Version, String),
    /// As it was at last.
    Deleted(Uuid),
}

impl Back {
    pub(super) fn bring<L: Library, H: freeink_sync::api::Http>(
        &self,
        client: &mut Client<L, H>,
    ) -> Result<Uuid, Error> {
        let (old, title) = match self {
            Self::Version(history, version, time) => {
                let old = client.look(history, version)?;
                let title = format!("{} ({time})", old.title());
                (old, title)
            }
            Self::Deleted(note) => {
                let history = client.history(*note, |_, _| ())?;
                let last = history.versions().into_iter().find(|v| !v.copy);
                let last = last.ok_or(Error::Damaged("the note is not there any more"))?;
                let old = client.look(&history, &last)?;
                let title = old.title().to_string();
                (old, title)
            }
        };
        client.bring_back(&old, &title, crate::state::now_ms())
    }
}

/// The deleted notes that can be brought back.
pub fn deleted(library: &Path, account: &Account) -> Result<Vec<Deleted>, Error> {
    reading(library, account, &Arc::default(), |client| client.deleted())
}

pub(super) const NOT_READY: &str =
    "This note is not ready for the cloud yet. Try again in a moment.";

/// Lets `work` ask the server, but not write into the library.
pub(super) fn reading<T>(
    library: &Path,
    account: &Account,
    stop: &Arc<AtomicBool>,
    work: impl FnOnce(&mut Client<Notebook, Net>) -> Result<T, Error>,
) -> Result<T, Error> {
    let conn = NotebookStore::connect(library).map_err(failed)?;
    let key = Key::from_text(&account.key)?;
    // It asks for a note whose ids are not complete, which the first look for changes does.
    let gate: Gate = Box::new(|_, _| Err(failed(NOT_READY)));
    work(&mut Client {
        library: &mut Notebook::new(conn, key.clone(), gate),
        api: &mut account.api(stop),
        reader: &Types,
        key: &key,
        program: CURRENT_VERSION,
    })
}

pub fn look(library: PathBuf, account: Account, note: Uuid, wake: Wake) -> Looking {
    let (ask, asked) = channel();
    let (tell, answers) = channel();
    let stop = Arc::new(AtomicBool::new(false));
    let stopped = stop.clone();
    std::thread::spawn(move || {
        let tell = |answer| {
            let _ = tell.send(answer);
            wake();
        };
        let done = reading(&library, &account, &stopped, |client| {
            answer(client, &library, note, asked, &tell)
        });
        if let Err(e) = done {
            tell(Answer::Failed(e));
        }
    });
    Looking { ask, answers, stop }
}

fn answer(
    client: &mut Client<Notebook, Net>,
    library: &Path,
    note: Uuid,
    asked: Receiver<Ask>,
    tell: &dyn Fn(Answer),
) -> Result<(), Error> {
    let clock = NotebookStore::connect(library).map_err(failed)?;
    let history = client.history(note, |n, all| tell(Answer::Looking(n, all)))?;
    let versions = history.versions().into_iter().map(|version| {
        let sql = "SELECT strftime('%Y-%m-%d %H:%M', ?1, 'unixepoch', 'localtime')";
        let time = clock.query_row(sql, [version.at], |r| r.get(0));
        Ok((version, time.map_err(failed)?))
    });
    let versions = versions.collect::<Result<_, Error>>()?;
    let history = Arc::new(history);
    tell(Answer::Versions(history.clone(), versions));

    let mut open: Option<(Version, Old)> = None;
    while let Ok(mut ask) = asked.recv() {
        // Whoever clicks through the list waits only for the last one.
        while let Ok(newer) = asked.try_recv() {
            ask = newer;
        }
        let version = &ask.version;
        let mut show = || -> Result<Shown, Error> {
            if open.as_ref().is_none_or(|(old, _)| old != version) {
                open = Some((version.clone(), client.look(&history, version)?));
            }
            let (_, old) = open.as_ref().ok_or(Error::Damaged("a version"))?;
            let index = ask.page.or(old.changed).unwrap_or(0);
            let revision = old.pages.get(index).filter(|_| !old.is_word());
            let page = revision.map(|page| {
                Page::deserialize(client.page(page)?).map_err(|_| Error::Damaged("a page"))
            });
            Ok(Shown {
                page: page.transpose()?,
                index,
                count: old.pages.len(),
                missing: old.missing,
            })
        };
        let shown = show();
        tell(match shown {
            Ok(shown) => Answer::Shown(ask, shown),
            Err(e) => Answer::Failed(e),
        });
    }
    Ok(())
}
