//! The windows that make a link to the open note, and that open the link of somebody else.
//! `cloud/share.rs` does the work.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex};

use freeink_sync::share::Address;
use freeink_sync::wire::{LinkInfo, Problem};
use freeink_sync::Error;
use uuid::Uuid;

use super::account::Answer;
use super::{Cloud, FreeInkApp, View};
use crate::cloud::share::{self, Opened};

/// Dropping it stops what is on its way.
#[derive(Default)]
pub struct Stop(Arc<AtomicBool>);

impl Drop for Stop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

pub struct ShareWindow {
    pub note: Uuid,
    pub title: String,
    pub days: u32,
    /// So many of so many parts are sent.
    pub progress: Arc<Mutex<(usize, usize)>>,
    stop: Stop,
}

/// Opens the link of somebody else.
#[derive(Default)]
pub struct OpenWindow {
    pub text: String,
    pub error: Option<String>,
    /// The last news of what is on its way.
    pub progress: Option<Opened>,
    coming: Option<(Receiver<Opened>, Stop)>,
}

impl OpenWindow {
    pub fn address(&self) -> Option<Address> {
        share::read(&self.text)
    }

    pub fn is_working(&self) -> bool {
        self.coming.is_some()
    }
}

impl Cloud {
    /// The link of the note in the window. Of several, the one with the newest copy.
    pub fn link(&self) -> Option<&(LinkInfo, String)> {
        let note = self.share.as_ref()?.note;
        let all = self.links.as_ref()?.all.iter();
        all.filter(|(link, _)| link.note == note)
            .max_by_key(|(link, _)| link.at)
    }

    pub fn close_share(&mut self) {
        (self.share, self.links, self.asking, self.error) = (None, None, None, None);
    }
}

impl FreeInkApp {
    pub fn open_share(&mut self, idx: usize) {
        if !self.switch_note(idx) {
            return;
        }
        let note = self.library_note();
        let Some(id) = note.id.as_ref().and_then(|id| id.parse().ok()) else {
            return;
        };
        let title = note.title.clone();
        self.cloud.close_share();
        self.cloud.share = Some(ShareWindow {
            note: id,
            title,
            days: 30,
            progress: Arc::default(),
            stop: Stop::default(),
        });
        self.ask_links();
    }

    /// Shows all links in the window of FreeInk Cloud.
    pub fn show_links(&mut self) {
        self.cloud.show(View::Links);
        self.cloud.links = None;
        self.ask_links();
    }

    fn ask_links(&mut self) {
        if let Some(account) = self.cloud.account.clone().filter(|_| self.cloud.is_on()) {
            self.ask_cloud(move || Answer::Links(share::links(&account)));
        }
    }

    /// Makes a link to the note in the window, or sends the note as it is now to the one it has.
    pub fn share_note(&mut self) {
        self.commit_text_edit();
        self.save_pending();
        if let Some(e) = &self.save_error {
            return self.cloud.error = Some(format!("{}: {e}", self.t("Save failed")));
        }
        let link = self.cloud.link().map(|(info, _)| info.link);
        let (Some(library), Some(account), Some(window)) = (
            self.library_path(),
            self.cloud.account.clone(),
            &self.cloud.share,
        ) else {
            return;
        };
        let what = (window.note, link.unwrap_or_else(Uuid::new_v4), window.days);
        let (progress, stop) = (window.progress.clone(), window.stop.0.clone());
        let wake = self.wake();
        self.ask_cloud(move || {
            let tell = |done, all| {
                *progress.lock().unwrap_or_else(|e| e.into_inner()) = (done, all);
                wake();
            };
            Answer::Shared(share::share(&library, &account, what, &stop, tell))
        });
    }

    pub fn end_link(&mut self, link: Uuid) {
        if let Some(account) = self.cloud.account.clone() {
            self.ask_cloud(move || Answer::Links(share::end(&account, link)));
        }
    }

    /// Call this when a note is deleted: perhaps the server never had it.
    pub(in crate::state) fn end_links_of(&self, note: Option<&String>) {
        let account = self.cloud.account.clone().filter(|_| self.cloud.is_on());
        let note = note.and_then(|id| id.parse().ok());
        if let (Some(account), Some(note)) = (account, note) {
            std::thread::spawn(move || share::end_all_of(&account, note));
        }
    }

    pub fn ask_for_link(&mut self) {
        self.cloud.opening = Some(OpenWindow::default());
    }

    /// Fills in the link for the user, but not while another one is on its way.
    pub fn show_link(&mut self, text: String) {
        if !self
            .cloud
            .opening
            .as_ref()
            .is_some_and(OpenWindow::is_working)
        {
            self.ask_for_link();
            self.cloud.opening.as_mut().expect("just set").text = text;
        }
    }

    pub fn open_link(&mut self) {
        let wake = self.wake();
        let Some(window) = &mut self.cloud.opening else {
            return;
        };
        window.error = None;
        if let Some(address) = window.address() {
            let stop = Stop::default();
            window.coming = Some((share::get(address, stop.0.clone(), wake), stop));
        }
    }

    pub(super) fn take_opened(&mut self) {
        let Some(window) = &mut self.cloud.opening else {
            return;
        };
        let done = loop {
            match window.coming.as_ref().map(|(news, _)| news.try_recv()) {
                Some(Ok(Opened::Done(done))) => break done,
                Some(Ok(progress)) => window.progress = Some(progress),
                Some(Err(TryRecvError::Disconnected)) => {
                    break Err(Error::Library("Something went wrong. Try again.".into()))
                }
                None | Some(Err(TryRecvError::Empty)) => return,
            }
        };
        (window.coming, window.progress) = (None, None);
        let error = match done {
            // The open Word file closes only if it is saved.
            Ok(_) if !self.leave_word() => return,
            Ok(note) => {
                let text = self.tf("\"{title}\" is now in your notes.", "title", &note.title);
                self.cloud.opening = None;
                self.add_note(*note);
                return self.show_toast(text, None, None);
            }
            Err(e) if share::is_gone(&e) => {
                self.t("Nothing is behind this link any more. Ask for a new one.")
            }
            Err(Error::Refused(Problem::TooManyRequests, ..)) => {
                self.t("The server does not give it out right now. Try again later.")
            }
            Err(Error::Library(why)) => self.t(&why),
            Err(Error::Damaged(_)) => self.t(share::STRANGE),
            Err(e) => self.cloud_error(&e),
        };
        if let Some(window) = &mut self.cloud.opening {
            window.error = Some(error);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::instance::link;

    #[test]
    fn a_link_from_a_website_only_fills_in_the_window() {
        let mut app = crate::state::tests::app();
        let notes = app.notes.len();
        let account = freeink_sync::crypto::Key::from_text(&"A".repeat(43)).unwrap();
        let address = Address::new("https://notes.example.org", Uuid::from_u128(7), &account);
        let web = address.unwrap().to_string();
        let asked = web.replacen("https", "freeink", 1);
        let short = &asked[..asked.len() - 1];
        let file = std::env::temp_dir().join("freeink-link.freeink");
        let hidden = format!("freeink://{}", file.display());
        for (asked, is_whole) in [
            (asked.as_str(), true),
            (short, false),
            ("freeink:", false),
            ("freeink://", false),
            (&hidden, false),
        ] {
            app.open_asked(vec![asked.into()]);
            let window = app.cloud.opening.as_ref().expect(asked);
            assert_eq!(window.address().is_some(), is_whole, "{asked}");
            assert!(!window.is_working() && app.toast.is_none(), "{asked}");
            assert_eq!(window.text, link(asked.as_ref()).unwrap());
        }
        assert_eq!(app.notes.len(), notes);
        assert_eq!(link(&file), None);

        // One that is on its way goes on.
        let window = app.cloud.opening.as_mut().unwrap();
        window.text = "first".into();
        window.coming = Some((std::sync::mpsc::channel().1, Stop::default()));
        app.open_asked(vec![asked.into()]);
        assert_eq!(app.cloud.opening.as_ref().unwrap().text, "first");
    }
}
