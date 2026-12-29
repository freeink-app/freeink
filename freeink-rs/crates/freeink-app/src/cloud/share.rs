//! Links to a copy of a note: made and ended by whoever wrote it, and opened by anybody who has one.

use super::history::reading;
use super::{failed, Account, Net};
use freeink_core::{check_files, validate_page, Note, NoteFiles, WordFile, LIMITS};
use freeink_sync::client::Library;
use freeink_sync::crypto::Key;
use freeink_sync::share::{open, Address, Piece};
use freeink_sync::wire::{LinkInfo, Problem};
use freeink_sync::Error;
use serde_json::Value;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Arc;
use uuid::Uuid;

/// The links of an account.
pub struct Links {
    /// After so many days a link may end.
    pub days: Vec<u32>,
    /// With what somebody else needs to open it.
    pub all: Vec<(LinkInfo, String)>,
}

pub fn links(account: &Account) -> Result<Links, Error> {
    let mut api = account.api(&Arc::default());
    let rules = api.server()?.links;
    let rules = rules.ok_or_else(|| failed("This server cannot share notes."))?;
    let key = Key::from_text(&account.key)?;
    let link = |link: LinkInfo| {
        let address = Address::new(&account.server, link.link, &key)?;
        Ok::<_, Error>((link, address.to_string()))
    };
    Ok(Links {
        days: rules.days,
        all: api
            .links()?
            .into_iter()
            .map(link)
            .collect::<Result<_, _>>()?,
    })
}

/// Sends a note as it is in the library now, for a new link or in place of what an old one shows.
/// `tell` hears how many of how many parts are done.
pub fn share(
    library: &Path,
    account: &Account,
    (note, link, days): (Uuid, Uuid, u32),
    stop: &Arc<AtomicBool>,
    tell: impl FnMut(usize, usize),
) -> Result<Links, Error> {
    reading(library, account, stop, |client| {
        // Right after somebody signed in, the library is not ready for the cloud.
        if client.library.local(note)?.is_none() {
            return Err(failed("Your notes are on their way…"));
        }
        client.share(note, link, days, tell)
    })?;
    links(account)
}

pub fn end(account: &Account, link: Uuid) -> Result<Links, Error> {
    account.api(&Arc::default()).end_link(link)?;
    links(account)
}

/// The server ends the links of a deleted note, but it hears nothing of one that it never had.
pub fn end_all_of(account: &Account, note: Uuid) -> Result<(), Error> {
    let mut api = account.api(&Arc::default());
    for link in api.links()?.iter().filter(|link| link.note == note) {
        api.end_link(link.link)?;
    }
    Ok(())
}

/// The link in a text that somebody pasted, perhaps with the message around it.
pub fn read(text: &str) -> Option<Address> {
    text.split_whitespace().find_map(|w| Address::read(w).ok())
}

pub const STRANGE: &str = "This note is damaged, or needs a newer FreeInk.";

pub enum Opened {
    /// So many of so many pages came, or MB of a file.
    Pages(usize, usize),
    File(u64, u64),
    Done(Result<Box<Note>, Error>),
}

/// Gets the note of a link on a thread, which ends soon after `stop`. Nobody has to be signed in.
pub fn get(address: Address, stop: Arc<AtomicBool>, wake: super::Wake) -> Receiver<Opened> {
    let (tell, opened) = channel();
    std::thread::spawn(move || {
        let tell = |news| {
            let _ = tell.send(news);
            wake();
        };
        let net = Net::new(&address.server, &stop);
        let done = collect(|take| open(net, &address, take), tell);
        tell(Opened::Done(done.map(Box::new)));
    });
    opened
}

/// Makes a note of the pieces. A stranger made them, so they are checked like a `.freeink` file.
fn collect(
    open: impl FnOnce(&mut dyn FnMut(Piece) -> Result<(), Error>) -> Result<(), Error>,
    tell: impl Fn(Opened),
) -> Result<Note, Error> {
    let strange = |_| failed(STRANGE);
    let mut manifest = Value::Null;
    let (mut pages, mut files) = (Vec::new(), std::collections::BTreeMap::new());
    let mut take = |piece| {
        match piece {
            Piece::Begin { manifest: new } => {
                manifest = new;
                pages.clear();
                files.clear();
            }
            Piece::Page { page, doc } => {
                let mut read = validate_page(&doc.to_string()).map_err(strange)?;
                read.id = Some(page.to_string());
                pages.push(read);
                let count = manifest["pages"].as_array().map_or(0, Vec::len);
                tell(Opened::Pages(pages.len(), count));
            }
            Piece::File {
                file, size, bytes, ..
            } => {
                let data: &mut Vec<u8> = files.entry(file).or_default();
                data.extend(bytes);
                tell(Opened::File(data.len() as u64 >> 20, size >> 20));
            }
        }
        Ok(())
    };
    open(&mut take)?;
    let title = manifest["title"].as_str().unwrap_or_default();
    let title = title.chars().filter(|c| !c.is_control());
    let word = manifest["word"].as_str();
    let now = crate::state::now_ms();
    let mut note = Note {
        id: Some(crate::state::new_id()),
        title: title.take(LIMITS.title).collect(),
        created: now,
        modified: now,
        pages,
        word: word.map(|file| WordFile {
            file: file.into(),
            data: None,
        }),
        folder: None,
        closed: None,
    };
    let files = files.into_iter().map(|(id, data)| (id, Arc::new(data)));
    note.set_files(&files.collect::<NoteFiles>());
    check_files(&note).map_err(strange)?;
    note.ensure_item_ids(crate::state::new_id);
    Ok(note)
}

/// Whether nothing is behind a link any more. The server does not say why.
pub fn is_gone(error: &Error) -> bool {
    matches!(error, Error::Refused(Problem::NotFound, ..))
}
