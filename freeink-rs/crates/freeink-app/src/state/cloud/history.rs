//! The window with the old versions of the open note. `cloud/history.rs` gets them.

use freeink_sync::client::history::{History, Version};
use freeink_sync::Error;
use std::sync::mpsc::TryRecvError;
use std::sync::Arc;

use super::FreeInkApp;
use crate::cloud::history::{look, Answer, Ask, Back, Looking, Shown};

pub struct HistoryWindow {
    looking: Looking,
    /// So many of so many pages were looked at.
    pub progress: (usize, usize),
    history: Arc<History>,
    /// With their times. `None` while the server is asked.
    pub versions: Option<Vec<(Version, String)>>,
    pub chosen: usize,
    /// What is on its way.
    pub asked: Option<Ask>,
    /// The last page that came, also while another one is on its way.
    pub shown: Option<Shown>,
    /// That page as it is on the screen, and how large it was drawn.
    pub picture: Option<(f32, egui::TextureHandle)>,
    /// The chosen version is becoming a note.
    pub is_bringing: bool,
    pub error: Option<String>,
}

impl HistoryWindow {
    pub fn new(looking: Looking) -> Self {
        Self {
            looking,
            progress: (0, 0),
            history: Arc::default(),
            versions: None,
            chosen: 0,
            asked: None,
            shown: None,
            picture: None,
            is_bringing: false,
            error: None,
        }
    }

    pub fn version(&self) -> Option<&(Version, String)> {
        self.versions.as_ref()?.get(self.chosen)
    }

    /// Asks for a page of the chosen version, or for the one that changed.
    pub fn show(&mut self, page: Option<usize>) {
        let version = self.version().map(|(version, _)| version.clone());
        self.asked = version.map(|version| Ask { version, page });
        self.error = None;
        if let Some(ask) = &self.asked {
            let _ = self.looking.ask.send(ask.clone());
        }
    }

    pub fn failed(&mut self, error: String) {
        (self.asked, self.is_bringing) = (None, false);
        self.error = Some(error);
    }
}

impl FreeInkApp {
    /// Opens the note, too: its PDFs are needed to show the old pages.
    pub fn open_history(&mut self, idx: usize) {
        if !self.switch_note(idx) {
            return;
        }
        self.commit_text_edit();
        let note = self.library_note().id.as_ref();
        let note = note.and_then(|id| id.parse().ok());
        let (Some(library), Some(account), Some(note)) =
            (self.library_path(), self.cloud.account.clone(), note)
        else {
            return;
        };
        let looking = look(library, account, note, self.wake());
        self.cloud.history = Some(HistoryWindow::new(looking));
    }

    pub(super) fn take_old_versions(&mut self) {
        let Some(mut window) = self.cloud.history.take() else {
            return;
        };
        loop {
            let answer = match window.looking.answers.try_recv() {
                Ok(answer) => answer,
                Err(TryRecvError::Disconnected) if window.error.is_none() => {
                    Answer::Failed(Error::Library("Something went wrong. Try again.".into()))
                }
                Err(_) => break,
            };
            match answer {
                Answer::Looking(n, all) => window.progress = (n, all),
                Answer::Versions(history, versions) => {
                    window.history = history;
                    window.versions = Some(versions);
                    window.show(None);
                }
                Answer::Shown(ask, mut shown) if window.asked.as_ref() == Some(&ask) => {
                    if let Some(pdf) = shown.page.as_mut().and_then(|p| p.pdf.as_mut()) {
                        pdf.data = self.current_note().files().remove(&pdf.file);
                    }
                    (window.asked, window.picture) = (None, None);
                    window.shown = Some(shown);
                }
                Answer::Shown(..) => {} // somebody was faster
                Answer::Failed(error) => window.failed(self.cloud_error(&error)),
            }
        }
        self.cloud.history = Some(window);
    }

    /// The thread that brings changes makes a note of the chosen version.
    pub fn bring_back(&mut self) {
        let Some(window) = &mut self.cloud.history else {
            return;
        };
        let Some((version, time)) = window.version().cloned() else {
            return;
        };
        self.cloud.back = Some(Back {
            history: window.history.clone(),
            version,
            time,
        });
        (window.is_bringing, window.error) = (true, None);
        self.cloud.hurry();
    }

    pub(super) fn brought_back(&mut self, note: Result<uuid::Uuid, Error>) {
        let note = match note {
            Ok(note) => note.to_string(),
            Err(error) => {
                let error = self.cloud_error(&error);
                return match &mut self.cloud.history {
                    Some(window) => window.failed(error),
                    None => self.show_toast(error, None, None),
                };
            }
        };
        let idx = self.notes.iter().position(|n| n.id.as_ref() == Some(&note));
        let Some(idx) = idx else {
            return;
        };
        let text = "The old version is a note of its own now: \"{title}\".";
        self.show_toast(self.tf(text, "title", &self.notes[idx].title), None, None);
        // Not if somebody closed the window and goes on elsewhere.
        if self.cloud.history.take().is_some() {
            self.switch_note(idx);
        }
    }
}
