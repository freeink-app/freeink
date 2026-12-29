//! FreeInk Cloud, as far as the open window is concerned: when to look for changes, and what they
//! do to the notes in memory. `cloud.rs` does the work.

mod account;
pub mod history;
pub mod share;

use eframe::egui;
use freeink_core::{Language, Note, WordFile};
use freeink_sync::client::history::Deleted;
use freeink_sync::client::Report;
use freeink_sync::wire::{self, Problem};
use freeink_sync::Error;
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::FreeInkApp;
use crate::cloud::history::Back;
use crate::cloud::news::{Heard, Listener};
use crate::cloud::share::Links;
use crate::cloud::{self, Account, Changed, Entry, Job, News, Question, Working, Written};

/// So long an open Word file waits: all of its text is sent again after every change.
const WORD_WAIT: Duration = Duration::from_secs(60 * 60);

pub struct Cloud {
    /// `None` while the cloud is off.
    pub account: Option<Account>,
    pub dialog_open: bool,
    pub entry: Entry,
    /// Why the last thing in the dialog did not work.
    pub error: Option<String>,
    /// A new recovery code, until it is written down.
    pub code: Option<String>,
    pub view: View,
    pub form: Form,
    /// The space and the devices, once the server told them.
    pub details: Option<wire::Account>,
    asking: Option<Receiver<account::Answer>>,
    pub history: Option<history::HistoryWindow>,
    /// Those that can be brought back, once the server told them.
    pub deleted: Option<Vec<Deleted>>,
    pub links: Option<Links>,
    pub share: Option<share::ShareWindow>,
    pub opening: Option<share::OpenWindow>,
    /// What becomes a note next.
    back: Option<Back>,
    /// Until that is done.
    pub is_bringing: bool,

    working: Option<Working>,
    /// Since the first look that worked.
    listener: Option<Listener>,
    /// The server tells it when another device has sent something.
    is_told: bool,
    /// The thread wants to write into the open note, and somebody is writing there now.
    question: Option<Question>,
    /// The closed note that the thread writes now.
    writing: Option<(String, Receiver<Written>)>,
    /// Closed notes that are not like those in the list any more.
    old: Vec<String>,

    /// When the first and the last change were saved that are not sent.
    unsent: Option<(Instant, Instant)>,
    /// The open Word file, and since when it has changes that are not sent.
    word: Option<(String, Instant)>,
    /// When somebody last did something in this window.
    used: Instant,
    last_try: Option<Instant>,
    failures: u32,
    /// Everything was the same here and there.
    was_same: bool,
    pub problems: Vec<String>,
}

/// What the window shows of an account.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Overview,
    Password,
    Code,
    Deleted,
    Links,
    Delete,
}

/// What somebody typed there.
#[derive(Default, Clone)]
pub struct Form {
    pub password: String,
    pub new: String,
    pub again: String,
    /// Sign the other devices out.
    pub alone: bool,
    pub show_password: bool,
    pub edit_server: bool,
}

impl Cloud {
    pub fn new(account: Option<Account>) -> Self {
        Self {
            account,
            dialog_open: false,
            entry: Entry {
                server: cloud::PUBLIC_SERVER.into(),
                ..Entry::default()
            },
            error: None,
            code: None,
            view: View::Overview,
            form: Form::default(),
            details: None,
            asking: None,
            history: None,
            deleted: None,
            links: None,
            share: None,
            opening: None,
            back: None,
            is_bringing: false,
            working: None,
            listener: None,
            is_told: false,
            question: None,
            writing: None,
            old: Vec::new(),
            unsent: None,
            word: None,
            used: Instant::now(),
            last_try: None,
            failures: 0,
            was_same: false,
            problems: Vec::new(),
        }
    }

    /// Shows another part of the window. What was typed is forgotten.
    pub fn show(&mut self, view: View) {
        let alone = true;
        (self.view, self.error) = (view, None);
        self.form = Form {
            alone,
            ..Form::default()
        };
    }

    pub fn close(&mut self) {
        self.dialog_open = false;
        self.code = None;
        self.entry.password.clear();
        self.show(View::Overview);
    }

    pub fn is_on(&self) -> bool {
        self.account.as_ref().is_some_and(|a| a.token.is_some())
    }

    pub fn is_working(&self) -> bool {
        self.working.is_some()
    }

    /// The account is being changed: the window stays open until the answer was seen.
    pub fn is_changing(&self) -> bool {
        self.is_asking()
            && self.share.is_none()
            && ![View::Overview, View::Deleted, View::Links].contains(&self.view)
    }

    /// The account is being deleted.
    pub fn is_leaving(&self) -> bool {
        self.view == View::Delete && self.is_asking()
    }

    pub fn is_asking(&self) -> bool {
        self.asking.is_some()
    }

    pub fn has_unsent(&self) -> bool {
        self.is_on() && (self.unsent.is_some() || self.word.is_some())
    }

    /// Whether everything that is here is in the cloud, too.
    pub fn is_up_to_date(&self) -> bool {
        let is_fine = self.was_same && self.problems.is_empty() && !self.has_failed();
        self.is_on() && is_fine && !self.has_unsent()
    }

    /// Whether the app has looked for changes since `was_same` was set to false, or has tried to.
    pub fn is_checked(&self) -> bool {
        (self.was_same || self.has_failed()) && !self.is_working()
    }

    pub fn has_failed(&self) -> bool {
        self.failures > 0
    }

    #[cfg(test)]
    pub fn fail(&mut self) {
        self.failures = 1;
    }

    /// The app ends in the middle of something.
    #[cfg(test)]
    pub fn crash(&mut self) {
        self.question = None;
        self.writing = None;
        if let Some(working) = self.working.take() {
            let _ = working.stop().join();
        }
    }

    /// Look again at once.
    pub fn hurry(&mut self) {
        self.last_try = None;
        self.failures = 0;
    }

    /// A note was saved, and `word` is the open one if it is a Word file.
    pub(super) fn saved(&mut self, word: Option<String>) {
        if !self.is_on() {
            return;
        }
        let now = Instant::now();
        self.unsent = Some((self.unsent.map_or(now, |(first, _)| first), now));
        if let Some(id) = word {
            if self.word.as_ref().is_none_or(|(old, _)| *old != id) {
                self.word = Some((id, now));
            }
        }
    }

    /// When to send changes from here and to ask for others.
    fn due(&self) -> Instant {
        let seconds = Duration::from_secs;
        let Some(last) = self.last_try.filter(|_| self.back.is_none()) else {
            return Instant::now();
        };
        if self.failures > 0 {
            return last + seconds(60 << (self.failures - 1).min(4)).min(seconds(600));
        }
        match self.unsent {
            // The other devices have it a moment later.
            Some((first, last)) if self.is_told => (last + seconds(1)).min(first + seconds(10)),
            None if self.is_told => last + seconds(600),
            // After a pause, and in between when somebody writes for a long time. The server keeps
            // every version for a day, so not much more often.
            Some((first, last)) => (last + seconds(4)).min(first + seconds(30)),
            // Without changes, a look is one small request.
            None if self.used.elapsed() < seconds(300) => last + seconds(5),
            None => last + seconds(30),
        }
    }
}

impl FreeInkApp {
    pub fn poll_cloud(&mut self, ctx: &egui::Context) {
        self.take_cloud_answer();
        self.listen();
        self.take_cloud_news();
        self.take_old_versions();
        self.take_opened();
        if !self.may_look() {
            return;
        }
        if ctx.input(|i| i.focused && !i.events.is_empty()) {
            self.cloud.used = Instant::now();
        }
        if self.cloud.is_working() {
            if self.cloud.question.is_some() {
                ctx.request_repaint_after(Duration::from_secs(1));
            }
        } else if self.cloud.due() <= Instant::now() {
            self.start_cloud(false);
        }
    }

    /// A new version must not change the library before it was seen to work.
    fn may_look(&self) -> bool {
        self.cloud.is_on() && !self.cloud.is_leaving() && self.starting.is_none()
    }

    /// Comes back when it is time to look. Call this at the end of a frame, which may have saved.
    pub fn wake_for_cloud(&self, ctx: &egui::Context) {
        if self.may_look() && !self.cloud.is_working() {
            let due = self.cloud.due();
            ctx.request_repaint_after(due.saturating_duration_since(Instant::now()));
        }
    }

    /// Hears whether another device has sent something.
    fn listen(&mut self) {
        let cloud = &mut self.cloud;
        if !cloud.is_on() {
            cloud.listener = None;
        }
        let Some(listener) = &cloud.listener else {
            return cloud.is_told = false;
        };
        // The server also tells what this device sent just now. A look that is on its way brings the
        // rest, or the listener asks again after it.
        let is_working = cloud.working.is_some();
        for heard in listener.heard.try_iter() {
            if let Heard::Waits(waits) = heard {
                cloud.is_told = waits;
            }
            // Also if the server can be reached again.
            if !is_working && (heard == Heard::News || cloud.is_told && cloud.failures > 0) {
                cloud.last_try = None;
            }
        }
    }

    fn wake(&self) -> cloud::Wake {
        let wake = self.resources.pdfs.wake.clone();
        wake.unwrap_or_else(|| Arc::new(|| {}))
    }

    fn start_cloud(&mut self, closing: bool) {
        let (Some(account), Some(library)) = (self.cloud.account.clone(), self.library_path())
        else {
            return;
        };
        self.cloud.last_try = Some(Instant::now());
        self.cloud.unsent = None;
        let word = self.word.as_ref().filter(|_| !self.is_home());
        let word = word.and(self.library_note().id.clone());
        let waits = |(id, since): &(String, Instant)| {
            !closing && word.as_ref() == Some(id) && since.elapsed() < WORD_WAIT
        };
        self.cloud.word = self.cloud.word.take().filter(waits);
        let id = |note: &Note| note.id.as_ref()?.parse().ok();
        let is_untouched = |note: &&Note| {
            let welcome = |lang| freeink_core::tr(lang, "Welcome to FreeInk");
            note.created == note.modified
                && [Language::En, Language::Vi]
                    .map(welcome)
                    .contains(&note.title)
        };
        let job = Job {
            library,
            account,
            known: self.notes.iter().filter_map(id).collect(),
            leave_out: (self.notes.iter().filter(is_untouched))
                .filter_map(id)
                .collect(),
            later: (self.cloud.word.iter())
                .filter_map(|(id, _)| id.parse().ok())
                .collect(),
            other_version: self.t("other version"),
            back: self.cloud.back.take(),
        };
        self.cloud.working = Some(job.start(self.wake()));
    }

    /// Sends the last changes before the app ends, if that is quick. Otherwise the next start does.
    pub fn finish_cloud(&mut self) {
        let until = Instant::now() + Duration::from_secs(10);
        while self.cloud.failures == 0 && Instant::now() < until {
            if !self.cloud.is_working() {
                if !self.cloud.has_unsent() || self.cloud.is_leaving() {
                    break;
                }
                self.start_cloud(true);
            }
            self.take_cloud_news();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn take_cloud_news(&mut self) {
        // What `finish_writing` found to be gone is still in the list.
        let (mut look, mut back) = (!self.cloud.old.is_empty(), None);
        loop {
            if let Some((id, written)) = self.cloud.writing.take() {
                match written.try_recv() {
                    Ok(_) => self.cloud.old.push(id),
                    Err(TryRecvError::Disconnected) => {}
                    Err(TryRecvError::Empty) => {
                        self.cloud.writing = Some((id, written));
                        break;
                    }
                }
                look = true;
            }
            if let Some(question) = self.cloud.question.take() {
                if !self.let_write(question) {
                    break;
                }
                look = true;
            }
            let Some(working) = &self.cloud.working else {
                break;
            };
            match working.news.try_recv() {
                Ok(News::MayWrite(question)) => self.cloud.question = Some(question),
                Ok(News::New) => look = true,
                Ok(News::Back(note)) => {
                    self.cloud.is_bringing = false;
                    back = Some(note);
                }
                Ok(News::Done(done)) => self.cloud_done(done),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.cloud_done(Err(Error::Library(
                        "Something went wrong. Try again.".into(),
                    )));
                }
            }
        }
        if look {
            self.list_changes();
        }
        if let Some(note) = back {
            self.brought_back(note);
        }
    }

    /// Whether what somebody does now could be lost if the open note changed.
    fn is_in_use(&self) -> bool {
        self.drawing.is_some()
            || self.before_erasing.is_some()
            || self.text_edit.is_some()
            || (self.word.as_ref()).is_some_and(|w| w.dirty || w.ink_due.is_some())
    }

    /// Lets the thread write a note, and takes over what it wrote if the note is open. Returns false
    /// if that has to wait.
    fn let_write(&mut self, question: Question) -> bool {
        let id = &question.note;
        let is_this = |note: &Note| note.id.as_ref() == Some(id);
        let is_open = is_this(self.library_note());
        if is_open && self.is_in_use() {
            self.cloud.question = Some(question);
            return false;
        }
        if self.unsaved.contains(id) {
            self.save_pending();
            if self.unsaved.contains(id) {
                return true; // no answer is a no
            }
        }
        if !is_open {
            // Undo would take back what comes now.
            self.left.take_if(|(left, _)| left == id);
            // Its last save may have failed, and it stayed in memory.
            let note = self.notes.iter_mut().find(|n| is_this(n));
            if let (Ok(st), Some(note)) = (&self.store, note.filter(|n| !n.pages.is_empty())) {
                st.close_note(note);
            }
            let _ = question.is_open.send(false);
            self.cloud.writing = Some((question.note, question.written));
        } else if question.is_open.send(true).is_ok() {
            // A few milliseconds, and the note must not change until then.
            if let Ok(written) = question.written.recv() {
                self.take_over(written);
            }
        }
        true
    }

    /// Waits until the thread has written the closed note that it has in its hands. Call this before
    /// a note is opened, deleted or copied.
    pub(super) fn finish_writing(&mut self) {
        if let Some((id, written)) = self.cloud.writing.take() {
            if written.recv().is_ok() {
                self.cloud.old.push(id);
                self.renew_closed();
            }
        }
    }

    pub(super) fn is_writing(&self, id: &str) -> bool {
        (self.cloud.writing.as_ref()).is_some_and(|(writing, _)| writing == id)
    }

    /// Reads closed notes again that were changed. All notes stay in their places, and those that
    /// are left in `old` are not in the library any more. Returns false if it cannot be read.
    fn renew_closed(&mut self) -> bool {
        let old = &mut self.cloud.old;
        if old.is_empty() {
            return true;
        }
        let list = self.store.as_ref().ok();
        let list = list.and_then(|st| st.list_some(|id| old.iter().any(|old| old == id)).ok());
        let Some(list) = list else {
            return false;
        };
        let mut left = Vec::new();
        for (new, _) in list.notes {
            let Some(note) = self.notes.iter_mut().find(|n| n.id == new.id) else {
                continue;
            };
            old.retain(|id| Some(id) != new.id.as_ref());
            note.created = new.created;
            if !new.id.is_some_and(|id| self.unsaved.contains(&id)) {
                note.title = new.title;
                note.modified = new.modified;
                if note.folder != new.folder {
                    left.extend(std::mem::replace(&mut note.folder, new.folder));
                }
            }
            if note.pages.is_empty() {
                note.word = new.word;
                note.closed = new.closed;
            }
        }
        self.drop_folders(&left);
        true
    }

    /// Puts new notes into the list, and takes away those that were deleted.
    fn list_changes(&mut self) {
        if !self.renew_closed() {
            return;
        }
        for id in std::mem::take(&mut self.cloud.old) {
            if let Some(idx) = self.notes.iter().position(|n| n.id.as_ref() == Some(&id)) {
                self.forget_note(idx);
            }
        }
        let known: HashSet<_> = self.notes.iter().filter_map(|n| n.id.as_deref()).collect();
        let list = self.store.as_ref().ok();
        let list = list.and_then(|st| st.list_some(|id| !known.contains(id)).ok());
        for (note, _) in list.map(|list| list.notes).unwrap_or_default() {
            // Before those that have a place already.
            let is_placed = |n: &Note| n.id.as_ref().is_some_and(|id| self.note_order.contains(id));
            let newer = |n: &&Note| n.modified > note.modified && !is_placed(n);
            let at = self.notes.iter().take_while(newer).count();
            self.notes.insert(at, note);
            self.current_note_idx += usize::from(at <= self.current_note_idx);
        }
    }

    /// Another device changed the open note, and the library has that already.
    fn take_over(&mut self, written: Written) {
        let idx = self.current_note_idx;
        let changed = match written {
            Written::All => return self.read_open_note_again(),
            Written::Changed(changed) => changed,
            Written::Deleted => {
                let text = "\"{title}\" was deleted on another device.";
                let text = self.tf(text, "title", &self.notes[idx].title);
                self.forget_note(idx);
                return self.show_toast(text, None, None);
            }
        };
        let before = self.notes[idx].clone();
        if let Some(link) = before
            .id
            .as_ref()
            .and_then(|id| self.linked_files.get_mut(id))
        {
            link.dirty = true;
        }
        let note = &mut self.notes[idx];
        let moved = put_into(note, changed);
        if note.folder != before.folder {
            self.drop_folders(before.folder.as_slice());
        }
        let Some(moved) = moved else {
            return self.read_open_note_again();
        };
        let note = &mut self.notes[idx];
        let loaded = self.store.as_ref().is_ok_and(|st| {
            let loaded = st.load_files(note).is_ok();
            st.now_on_disk(note);
            loaded
        });
        let word = |note: &Note| note.word.as_ref().map(|w| w.file.clone());
        if !loaded || word(&before) != word(note) {
            return self.read_open_note_again();
        }
        if self.word.is_some() {
            return;
        }
        // What is in view stays where it is.
        let after = std::mem::replace(&mut self.notes[idx].pages, before.pages);
        let here = self.current_page_idx.min(moved.len() - 1);
        let top = self.page_top(here);
        let before = std::mem::replace(&mut self.notes[idx].pages, after);
        let pages = &self.notes[idx].pages;
        self.history.carry(&before, pages);
        self.current_page_idx = moved[here].unwrap_or(here).min(pages.len() - 1);
        self.rebuild_all_pages();
        self.pan.y -= self.page_top(self.current_page_idx) - top;
        let items = &self.current_page().items;
        let here: Vec<_> = items.iter().filter_map(|i| i.id()).collect();
        let selection = self
            .selection
            .iter()
            .filter(|id| here.contains(&id.as_str()));
        self.selection = selection.cloned().collect();
    }

    fn read_open_note_again(&mut self) {
        let (idx, page, pan) = (self.current_note_idx, self.current_page_idx, self.pan);
        let note = &mut self.notes[idx];
        let id = note.id.clone();
        // Before it is read: a full note takes hundreds of MB.
        self.history.clear();
        if let Ok(st) = &self.store {
            st.close_note(note);
        }
        let was_home = self.is_home();
        self.activate_note(idx);
        if was_home {
            self.go_home();
        }
        if self.library_note().id == id {
            self.current_page_idx = page.min(self.current_note().pages.len() - 1);
            self.pan = pan;
        }
    }

    fn cloud_done(&mut self, done: Result<Report, Error>) {
        self.cloud.working = None;
        if let Some(listener) = &self.cloud.listener {
            listener.looked();
        } else if let (Ok(_), Some(account)) = (&done, &self.cloud.account) {
            let library = self.library_path();
            let start = |library| Listener::start(account, library, self.wake());
            self.cloud.listener = library.map(start);
        }
        if self.cloud.back.is_none() && std::mem::take(&mut self.cloud.is_bringing) {
            // It ended before it came to that.
            if let Err(error) = &done {
                self.not_brought_back(error);
            }
        }
        let before = std::mem::take(&mut self.cloud.problems);
        let mut news = Vec::new();
        match done {
            Ok(report) => {
                self.cloud.failures = 0;
                self.cloud.was_same = true;
                for id in report.conflicts {
                    let id = id.to_string();
                    let note = self.notes.iter().find(|n| n.id.as_ref() == Some(&id));
                    let text = "Two devices edited the same spot in \"{title}\". Nothing was lost, but please check the page. Anything overwritten is saved under \"Earlier versions\" in the note menu.";
                    news.extend(note.map(|note| self.tf(text, "title", &note.title)));
                }
                for (notes, text) in [
                    (
                        report.too_new,
                        "{count} notes need a newer FreeInk. Update it to see their changes.",
                    ),
                    (
                        report.damaged,
                        "{count} notes are damaged in the cloud. Here they stay as they are.",
                    ),
                ] {
                    if !notes.is_empty() {
                        let text = self.tf(text, "count", notes.len());
                        self.cloud.problems.push(text);
                    }
                }
                let problem = report.problem.map(|e| self.cloud_error(&e));
                self.cloud.problems.extend(problem);
            }
            Err(Error::Offline(_)) => self.cloud.failures += 1,
            Err(error) => {
                self.cloud.failures += 1;
                let text = if matches!(error, Error::Refused(Problem::SignIn, ..)) {
                    let library = self.library_path();
                    if let Some(account) = &mut self.cloud.account {
                        account.token = None;
                        let _ = library.map(|library| account.save(&library));
                    }
                    self.t("Sign in to FreeInk Cloud again. Your notes are safe on this computer.")
                } else {
                    self.cloud_error(&error)
                };
                self.cloud.problems.push(text);
            }
        }
        // The same problem is told once.
        let problems = self.cloud.problems.iter();
        news.extend(problems.filter(|p| !before.contains(p)).cloned());
        if !news.is_empty() {
            self.show_toast(news.join(" "), None, None);
        }
    }
}

/// Makes a note like the one that another device wrote. Returns where each page went, or nothing if
/// a page is missing.
fn put_into(note: &mut Note, changed: Changed) -> Option<Vec<Option<usize>>> {
    if changed.pages.is_empty() {
        return None;
    }
    let old: HashMap<_, _> = note
        .pages
        .iter()
        .enumerate()
        .filter_map(|(i, page)| Some((page.id.as_ref()?, i)))
        .collect();
    let mut moved = vec![None; note.pages.len()];
    let mut pages = Vec::with_capacity(changed.pages.len());
    for (id, page) in changed.pages {
        let index = old.get(&id).copied();
        if let Some(i) = index {
            moved[i] = Some(pages.len());
        }
        pages.push(match page {
            Some(page) => page,
            None => note.pages[index?].clone(),
        });
    }
    note.folder = changed.folder;
    let files = note.files();
    note.title = changed.title;
    note.created = changed.created;
    note.modified = changed.modified;
    note.pages = pages;
    note.word = changed.word.map(|file| WordFile { file, data: None });
    note.set_files(&files);
    Some(moved)
}

#[cfg(test)]
pub mod tests;
