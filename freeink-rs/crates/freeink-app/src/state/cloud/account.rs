//! What the window of FreeInk Cloud asks the server, and what comes back.

use freeink_sync::client::history::Deleted;
use freeink_sync::wire::{self, Problem};
use freeink_sync::Error;
use std::sync::mpsc::TryRecvError;

use super::{Cloud, FreeInkApp, View};
use crate::cloud::share::Links;
use crate::cloud::{self, Account, Working};

pub(super) enum Answer {
    Entered(Result<(Account, Option<String>), Error>),
    Details(Result<wire::Account, Error>),
    Password(Result<(), Error>),
    Code(Result<String, Error>),
    Found(Result<Vec<Deleted>, Error>),
    Links(Result<Links, Error>),
    Shared(Result<Links, Error>),
    Deleted(Result<(), Error>),
    Off(Result<(), Error>),
}

impl FreeInkApp {
    /// What to tell about a problem with the cloud.
    pub(super) fn cloud_error(&self, error: &Error) -> String {
        let text = match error {
            Error::Offline(_) => {
                "The server cannot be reached. Check the address and the internet connection."
            }
            Error::Refused(Problem::QuotaExceeded, ..) => {
                "Your cloud storage is full. New changes will only be saved on this computer."
            }
            Error::Refused(Problem::UpdateRequired, ..) => {
                "This version of FreeInk isn't compatible with the server. Please update both."
            }
            Error::Refused(_, message, _) => message,
            Error::Damaged(what) if *what == "the recovery code" => {
                "The password or the code is wrong"
            }
            Error::Library(message) => return format!("FreeInk Cloud: {}", self.t(message)),
            error => return format!("FreeInk Cloud: {error}"),
        };
        self.t(text)
    }

    pub(super) fn ask_cloud(&mut self, work: impl FnOnce() -> Answer + Send + 'static) {
        let (done, asking) = std::sync::mpsc::channel();
        self.cloud.asking = Some(asking);
        self.cloud.error = None;
        let wake = self.wake();
        std::thread::spawn(move || {
            let _ = done.send(work());
            wake();
        });
    }

    pub(super) fn take_cloud_answer(&mut self) {
        let answer = match self.cloud.asking.as_ref().map(|a| a.try_recv()) {
            None | Some(Err(TryRecvError::Empty)) => return,
            Some(Ok(answer)) => answer,
            Some(Err(TryRecvError::Disconnected)) => Answer::Off(Err(Error::Library(
                "Something went wrong. Try again.".into(),
            ))),
        };
        self.cloud.asking = None;
        let error = match answer {
            Answer::Entered(Ok((account, code))) => {
                self.cloud = Cloud {
                    // The code is shown only once, so also if the window was closed meanwhile.
                    dialog_open: self.cloud.dialog_open || code.is_some(),
                    code,
                    ..Cloud::new(Some(account))
                };
                self.ask_details();
                return;
            }
            Answer::Details(Ok(details)) => return self.cloud.details = Some(details),
            Answer::Password(Ok(())) => {
                self.cloud.show(View::Overview);
                self.show_toast(self.t("Your password is changed."), None, None);
                return self.ask_details();
            }
            Answer::Code(Ok(code)) => {
                self.cloud.show(View::Overview);
                return self.cloud.code = Some(code);
            }
            Answer::Found(Ok(deleted)) => return self.cloud.deleted = Some(deleted),
            Answer::Links(Ok(links)) => return self.cloud.links = Some(links),
            Answer::Shared(Ok(links)) => {
                self.cloud.links = Some(links);
                let text = "The link shows the note as it is now.";
                return self.show_toast(self.t(text), None, None);
            }
            // A full account can still have its notes on this computer.
            Answer::Shared(Err(Error::Refused(_, message, _))) => {
                return self.cloud.error = Some(self.t(&message));
            }
            Answer::Deleted(Ok(())) => {
                self.cloud = Cloud {
                    dialog_open: self.cloud.dialog_open,
                    ..Cloud::new(None)
                };
                let text = "Your account is deleted. Your notes are still on this computer.";
                return self.show_toast(self.t(text), None, None);
            }
            Answer::Off(Ok(())) => return,
            Answer::Entered(Err(e))
            | Answer::Details(Err(e))
            | Answer::Password(Err(e))
            | Answer::Code(Err(e))
            | Answer::Found(Err(e))
            | Answer::Links(Err(e))
            | Answer::Shared(Err(e))
            | Answer::Deleted(Err(e))
            | Answer::Off(Err(e)) => e,
        };
        self.cloud.error = Some(self.cloud_error(&error));
    }

    pub fn open_cloud_dialog(&mut self) {
        self.cloud.dialog_open = true;
        if self.cloud.is_on() {
            self.ask_details();
        } else if let Some(account) = &self.cloud.account {
            // The session ended.
            self.cloud.entry.server = account.server.clone();
            self.cloud.entry.user = account.user.clone();
        }
    }

    pub fn enter_cloud(&mut self) {
        let Some(library) = self.library_path() else {
            return;
        };
        let entry = self.cloud.entry.clone();
        self.ask_cloud(move || Answer::Entered(cloud::enter(&entry, &library)));
    }

    pub fn ask_details(&mut self) {
        if let Some(account) = self.cloud.account.clone() {
            self.ask_cloud(move || Answer::Details(cloud::ask(&account)));
        }
    }

    pub fn sign_out_device(&mut self, session: i64) {
        if let Some(account) = self.cloud.account.clone() {
            self.ask_cloud(move || Answer::Details(cloud::sign_out(&account, session)));
        }
    }

    pub fn change_password(&mut self) {
        let form = self.cloud.form.clone();
        if let Some(account) = self.cloud.account.clone() {
            self.ask_cloud(move || {
                let (old, new) = (&form.password, &form.new);
                Answer::Password(cloud::set_password(&account, old, new, form.alone))
            });
        }
    }

    pub fn renew_code(&mut self) {
        let password = self.cloud.form.password.clone();
        if let Some(account) = self.cloud.account.clone() {
            self.ask_cloud(move || Answer::Code(cloud::new_code(&account, &password)));
        }
    }

    pub fn find_deleted_notes(&mut self) {
        self.cloud.show(View::Deleted);
        self.cloud.deleted = None;
        if let (Some(account), Some(library)) = (self.cloud.account.clone(), self.library_path()) {
            self.ask_cloud(move || Answer::Found(cloud::history::deleted(&library, &account)));
        }
    }

    /// Asks before the account is deleted. The newest notes come here first.
    pub fn ask_to_delete(&mut self) {
        self.cloud.show(View::Delete);
        self.cloud.was_same = false;
        self.cloud.hurry();
    }

    pub fn delete_account(&mut self) {
        let password = self.cloud.form.password.clone();
        if let (Some(account), Some(library)) = (self.cloud.account.clone(), self.library_path()) {
            self.ask_cloud(move || {
                Answer::Deleted(cloud::delete_account(&account, &password, &library))
            });
        }
    }

    pub fn turn_cloud_off(&mut self) {
        let (Some(account), Some(library)) = (self.cloud.account.take(), self.library_path())
        else {
            return;
        };
        self.cloud.question = None;
        self.finish_writing();
        self.list_changes();
        let thread = self.cloud.working.take().map(Working::stop);
        self.cloud = Cloud {
            dialog_open: self.cloud.dialog_open,
            ..Cloud::new(None)
        };
        self.ask_cloud(move || {
            if let Some(thread) = thread {
                let _ = thread.join();
            }
            Answer::Off(cloud::turn_off(&account, &library))
        });
    }
}
