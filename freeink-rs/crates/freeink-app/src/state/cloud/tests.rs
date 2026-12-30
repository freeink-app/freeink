//! Computers with a real server between them. `FREEINK_CLOUD` is the path of the program, which is
//! made with `cargo build` in the repository `freeink-cloud`. Without it, these tests do nothing.

use super::*;
use crate::state::tests::{has_text, typing};
use crate::state::Edit;
use freeink_core::{Page, PageTemplate};
use freeink_io::NotebookStore;
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc::channel;

mod news;

pub struct Server {
    program: Child,
    /// Where the computers find it.
    address: String,
    place: String,
    folder: PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

fn new_folder() -> PathBuf {
    let name = format!("freeink-app-cloud-{}", crate::state::new_id());
    let folder = std::env::temp_dir().join(name);
    std::fs::create_dir(&folder).unwrap();
    folder
}

impl Server {
    fn start() -> Option<Self> {
        let program = std::env::var_os("FREEINK_CLOUD")?;
        let free = TcpListener::bind("127.0.0.1:0").unwrap();
        let place = free.local_addr().unwrap().to_string();
        drop(free);
        let folder = new_folder();
        Some(Self {
            program: Self::run(&program, &folder, &place),
            address: format!("http://{place}"),
            place,
            folder,
        })
    }

    fn run(program: &std::ffi::OsStr, folder: &Path, place: &str) -> Child {
        let program = Command::new(program)
            .arg("serve")
            .env("FREEINK_DATA", folder)
            .env("FREEINK_BIND", place)
            .env("FREEINK_REGISTRATION", "open")
            .env("FREEINK_LOG", "error")
            .spawn()
            .unwrap();
        for _ in 0..500 {
            if TcpStream::connect(place).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        program
    }
}

pub struct Computer {
    app: FreeInkApp,
    pub folder: PathBuf,
    window: news::Window,
}

impl Drop for Computer {
    fn drop(&mut self) {
        self.app.store = Err("closed".into());
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

/// The app as it starts with the library in this folder.
pub fn open(folder: &Path) -> FreeInkApp {
    let store = NotebookStore::open_path(folder.join("freeink.db"));
    FreeInkApp::with_store(store, Vec::new())
}

impl Computer {
    fn new() -> Self {
        let folder = new_folder();
        let mut app = open(&folder);
        let window = news::Window::default();
        app.resources.pdfs.wake = Some(window.wake());
        Self {
            app,
            folder,
            window,
        }
    }

    fn enter(&mut self, server: &Server, way: cloud::Way, password: &str) {
        self.app.cloud.entry = Entry {
            way,
            server: server.address.clone(),
            user: "huy".into(),
            password: password.into(),
            code: self.app.cloud.entry.code.clone(),
            ..Entry::default()
        };
        self.app.enter_cloud();
        self.answer();
    }

    fn answer(&mut self) {
        while self.app.cloud.is_asking() {
            self.app.take_cloud_answer();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Looks for changes until the thread is done, or waits because the note is in use.
    fn look(&mut self) {
        if !self.app.cloud.is_working() {
            self.app.save_pending();
            self.app.start_cloud(false);
        }
        while self.app.cloud.is_working() {
            self.app.take_cloud_news();
            if self.app.cloud.question.is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(self.app.cloud.failures, 0, "{:?}", self.app.cloud.problems);
        self.is_like_its_library();
    }

    /// The next save writes only what changes from now on, so both must be the same.
    fn is_like_its_library(&self) {
        let app = &self.app;
        let store = NotebookStore::open_path(self.folder.join("freeink.db")).unwrap();
        let all = store.load_all().unwrap().notes;
        assert_eq!(all.len(), app.notes.len());
        for (there, _) in &all {
            let here = app.notes.iter().find(|n| n.id == there.id).unwrap();
            assert_eq!((&here.title, &here.folder), (&there.title, &there.folder));
            assert_eq!(here.modified, there.modified);
            assert_eq!(here.summary(), there.summary());
            let file = |n: &Note| n.word.as_ref().map(|w| w.file.clone());
            assert_eq!(file(here), file(there));
            if !here.pages.is_empty() {
                let mut here = here.clone();
                here.set_files(&Default::default());
                assert_eq!(here.pages, there.pages);
            }
        }
    }

    fn open(&mut self, title: &str) {
        let idx = self.app.notes.iter().position(|n| n.title == title);
        assert!(self.app.switch_note(idx.expect(title)));
    }

    fn write(&mut self, text: &str) {
        self.app.text_edit = typing(None, text);
        self.app.commit_text_edit();
    }

    /// The texts on each page of the open note.
    fn pages(&self) -> Vec<String> {
        self.app.current_note().pages.iter().map(texts).collect()
    }

    fn titles(&self) -> Vec<&str> {
        let mut titles: Vec<_> = self.app.notes.iter().map(|n| n.title.as_str()).collect();
        titles.sort();
        titles
    }
}

/// The texts on a page, in the order of the alphabet.
fn texts(page: &Page) -> String {
    let text = |item: &std::sync::Arc<_>| match &**item {
        freeink_core::Item::Text { text, .. } => text.clone(),
        _ => "?".into(),
    };
    let mut texts: Vec<String> = page.items.iter().map(text).collect();
    texts.sort();
    texts.join(" ")
}

/// Two computers with the same account and an open note on both, which has a page with `a`.
pub fn two_computers() -> Option<(Server, [Computer; 2])> {
    Some(two_computers_of(Server::start()?))
}

fn two_computers_of(server: Server) -> (Server, [Computer; 2]) {
    let mut both = [Computer::new(), Computer::new()];
    let [first, second] = &mut both;
    first
        .app
        .create_note("Chemistry".into(), PageTemplate::Ruled);
    first.write("a");
    first.enter(&server, cloud::Way::Create, "correct horse");
    assert_eq!(first.app.cloud.error, None);
    first.look();
    second.enter(&server, cloud::Way::SignIn, "correct horse");
    second.look();
    // The welcome note of another computer stays there.
    assert_eq!(second.titles(), ["Chemistry", "Welcome to FreeInk"]);
    second.open("Chemistry");
    assert_eq!(second.pages(), ["a"]);
    (server, both)
}

#[test]
fn the_open_note_takes_over_what_another_computer_wrote() {
    let Some((_server, [mut first, mut second])) = two_computers() else {
        return;
    };
    // Both write before they hear from each other.
    first.write("b");
    second.write("c");
    first.look();
    second.look();
    first.look();
    for computer in [&mut first, &mut second] {
        assert_eq!(computer.pages(), ["a b c"]);
        assert!(computer.app.unsaved.is_empty());
    }
    // Undo takes back only what was done here.
    second.app.undo();
    assert_eq!(second.pages(), ["a b"]);
    second.app.redo();
    second.app.undo();
    second.look();
    first.look();
    assert_eq!(first.pages(), ["a b"]);
    first.app.undo();
    assert_eq!(first.pages(), ["a"]);
    first.app.redo();

    // A page before the one in view. The view stays, and so does what is selected.
    let item = second.app.current_page().items[0].id().unwrap().to_string();
    second.app.selection.insert(item.clone());
    let top = second.app.page_top(0) + second.app.pan.y;
    let pages = &mut first.app.current_note_mut().pages;
    let mut page = Page::new(PageTemplate::Blank);
    page.id = Some(crate::state::new_id());
    pages.insert(0, page);
    first.app.mark_changed();
    first.write("d");
    first.look();
    second.look();
    assert_eq!(second.pages(), ["d", "a b"]);
    assert_eq!(second.app.current_page_idx, 1);
    assert_eq!(second.app.page_top(1) + second.app.pan.y, top);
    assert!(second.app.selection.contains(&item));

    // Nothing happens to the note while somebody types in it.
    first.write("e");
    first.look();
    second.app.text_edit = typing(None, "f");
    second.look();
    second.look();
    assert_eq!(second.pages(), ["d", "a b"]);
    second.app.commit_text_edit();
    second.look();
    first.look();
    let both = [first.pages(), second.pages()];
    assert_eq!(both[0], both[1]);
    assert!(both[0].concat().contains('e') && both[0].concat().contains('f'));
}

#[test]
fn notes_are_in_the_same_folders_everywhere() {
    let Some((_server, [mut first, mut second])) = two_computers() else {
        return;
    };
    let folders = |computer: &Computer| -> Vec<_> {
        let folder = |title| computer.app.notes.iter().find(|n| n.title == title);
        ["Chemistry", "Lab"]
            .map(|t| folder(t).unwrap().folder.clone().unwrap_or_default())
            .into()
    };
    first.app.create_note("Lab".into(), PageTemplate::Ruled);
    first.write("x");
    first.look();
    second.look();
    for title in ["Chemistry", "Lab"] {
        let note = first.app.notes.iter().find(|n| n.title == title).unwrap();
        let id = note.id.clone().unwrap();
        first
            .app
            .move_to_folder(std::slice::from_ref(&id), Some("School"));
    }
    let before = second.app.notes.iter().map(|n| n.modified).max();
    first.look();
    second.look();
    assert_eq!(second.app.notes.iter().map(|n| n.modified).max(), before);
    assert_eq!(folders(&second), ["School", "School"]);

    // One of them is open on the first computer, and the other one is closed.
    for title in ["Chemistry", "Lab"] {
        second.open(title);
        second.write("y");
    }
    second.look();
    first.look();
    assert_eq!(first.pages(), ["x y"]);
    assert_eq!(folders(&first), ["School", "School"]);
    first.open("Chemistry");
    assert_eq!(first.pages(), ["a y"]);
    // Both write before they hear from each other.
    first.write("p");
    second.open("Chemistry");
    second.write("q");
    first.look();
    second.look();
    first.look();
    assert_eq!(first.pages(), ["a p q y"]);
    assert_eq!(folders(&first), ["School", "School"]);

    // Another name, while one of the notes is open there. The old folder does not stay behind.
    let names = |computer: &mut Computer| -> Vec<_> {
        computer.app.find_folders(); // as the sidebar does
        let folders = computer.app.folders.iter();
        folders.map(|folder| folder.name.clone()).collect()
    };
    assert_eq!(names(&mut second), ["School"]);
    first.app.rename_folder("School", "Uni");
    first.look();
    second.look();
    assert_eq!(folders(&second), ["Uni", "Uni"]);
    assert_eq!(names(&mut second), ["Uni"]);
    second.app.remove_folder("Uni", false);
    second.look();
    first.look();
    assert_eq!(folders(&first), ["", ""]);
    for computer in [&first, &second] {
        assert!(open(&computer.folder)
            .notes
            .iter()
            .all(|n| n.folder.is_none()));
    }

    // Version 1.27 used the library of the second computer, and took no notice of the folder.
    first.app.remove_folder("Uni", false);
    let lab = first.app.notes.iter().find(|n| n.title == "Lab").unwrap();
    let id = lab.id.clone().unwrap();
    first
        .app
        .move_to_folder(std::slice::from_ref(&id), Some("Lab"));
    first.look();
    second.look();
    let path = second.folder.join("freeink.db");
    let conn = NotebookStore::connect(&path).unwrap();
    let sql = "UPDATE notes SET json = json_remove(json, '$.folder')";
    conn.execute(sql, []).unwrap();
    second.app.store = Err("closed".into());
    cloud::catch_up(&path);
    let after = open(&second.folder);
    let lab = after.notes.iter().find(|n| n.title == "Lab").unwrap();
    assert_eq!(lab.folder.as_deref(), Some("Lab"));
}

#[test]
fn another_computer_has_a_line_within_seconds() {
    let seconds = Duration::from_secs;
    let mut cloud = Cloud::new(None);
    let now = Instant::now();
    let wait = |cloud: &Cloud| cloud.due().saturating_duration_since(now).as_secs();
    cloud.last_try = Some(now);
    assert_eq!(wait(&cloud), 5);
    cloud.used = now.checked_sub(seconds(301)).unwrap();
    assert_eq!(wait(&cloud), 30);
    cloud.unsent = Some((now, now));
    assert_eq!(wait(&cloud), 4);
    // Somebody writes on and on.
    cloud.unsent = Some((now, now + seconds(29)));
    assert_eq!(wait(&cloud), 30);
    cloud.failures = 1;
    assert_eq!(wait(&cloud), 60);
    // The server tells of news.
    (cloud.is_told, cloud.failures) = (true, 0);
    assert_eq!(wait(&cloud), 10);
    cloud.unsent = Some((now, now));
    assert_eq!(wait(&cloud), 1);
    cloud.unsent = None;
    assert_eq!(wait(&cloud), 600);
}

#[test]
fn closed_notes_change_and_go_away() {
    let Some((_server, [mut first, mut second])) = two_computers() else {
        return;
    };
    second.open("Welcome to FreeInk");
    first.app.notes[0].title = "Physics".into();
    first.app.touch_current();
    first.write("b");
    first.app.add_page();
    first.look();
    second.look();
    assert_eq!(second.titles(), ["Physics", "Welcome to FreeInk"]);
    let physics = second.app.notes.iter().find(|n| n.title == "Physics");
    assert_eq!(physics.unwrap().summary().0, 2);
    second.open("Physics");
    assert_eq!(second.pages(), ["a b", ""]);

    // It is open on both, and one of them deletes it.
    second.app.delete_note(second.app.current_note_idx);
    second.look();
    first.look();
    assert_eq!(first.titles(), ["Welcome to FreeInk"]);
    assert_eq!(first.app.current_note().title, "Welcome to FreeInk");
    let toast = first.app.toast.take().unwrap().message;
    assert!(toast.contains("Physics"), "{toast}");

    // Somebody writes into the welcome note now, so it is a note like others.
    first.write("mine");
    first.look();
    second.look();
    assert_eq!(second.titles().len(), 2);
    second.look();
    first.look();
    assert_eq!(first.titles().len(), 1, "that of the second is untouched");

    // The other computer brings the deleted note back, with all of its pages.
    first.app.open_cloud_dialog();
    first.answer();
    first.app.find_deleted_notes();
    first.answer();
    let deleted = first.app.cloud.deleted.clone().unwrap();
    let titles: Vec<_> = deleted.iter().map(|n| n.title.as_str()).collect();
    assert_eq!(titles, ["Physics"]);
    first.app.bring_deleted_back(deleted[0].note);
    first.look();
    assert!(!first.app.cloud.dialog_open && !first.app.cloud.is_bringing);
    assert_eq!(first.app.current_note().title, "Physics");
    assert_eq!(first.pages(), ["a b", ""]);
    second.look();
    second.open("Physics");
    assert_eq!(second.pages(), ["a b", ""]);
    // Nobody can bring back what is not there.
    first.app.open_cloud_dialog();
    first.answer();
    first.app.bring_deleted_back(uuid::Uuid::nil());
    first.look();
    let error = first.app.cloud.error.clone().unwrap();
    assert_eq!(error, "The server does not have all of it any more.");
    assert!(!first.app.cloud.is_bringing);
}

#[test]
fn undo_after_a_look_at_another_note_keeps_what_came_meanwhile() {
    let Some((_server, [mut first, mut second])) = two_computers() else {
        return;
    };
    second.write("b");
    second.look();
    first.look();
    second.app.create_note("Other".into(), PageTemplate::Blank);
    first.write("c");
    first.look();
    second.look();
    second.open("Chemistry");
    second.app.undo();
    assert_eq!(second.pages(), ["a b c"]);
}

#[test]
fn the_start_page_stays_while_the_note_below_it_changes() {
    let Some((_server, [mut first, mut second])) = two_computers() else {
        return;
    };
    second.app.close_all_tabs();
    first.write("b");
    first.look();
    second.look();
    assert!(second.app.is_home());
    second.open("Chemistry");
    assert_eq!(second.pages(), ["a b"]);

    second.app.close_all_tabs();
    first.app.delete_note(first.app.current_note_idx);
    first.look();
    second.look();
    assert!(second.app.is_home() && !second.titles().contains(&"Chemistry"));
}

#[test]
fn a_word_file_waits_while_it_is_open() {
    let Some((server, [mut first, mut second])) = two_computers() else {
        return;
    };
    let file = crate::canvas::word_tests::word_file("<w:p><w:r><w:t>old</w:t></w:r></w:p>");
    // It has a large picture.
    let mut noise = 1u32;
    let picture = (0..1_500_000).map(|_| {
        noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (noise >> 24) as u8
    });
    let zip = std::fs::File::options().read(true).write(true).open(&file);
    let mut zip = zip::ZipWriter::new_append(zip.unwrap()).unwrap();
    let options = zip::write::SimpleFileOptions::default();
    zip.start_file("word/media/image1.png", options).unwrap();
    std::io::Write::write_all(&mut zip, &picture.collect::<Vec<_>>()).unwrap();
    zip.finish().unwrap();
    let title = file.file_stem().unwrap().to_str().unwrap().to_string();
    first.app.add_word(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    let write = |computer: &mut Computer, text: &str| {
        let written = computer.app.edit_word(Edit::Other, |session| {
            let (start, _) = session.ends("body")?;
            session.insert_text(&start, text)
        });
        written.unwrap();
    };
    let text = |computer: &Computer| {
        let session = &computer.app.word.as_ref().unwrap().session;
        let (from, to) = session.ends("body").unwrap();
        session.text(&from, &to).unwrap()
    };
    // It was changed only just now, so it is not sent before it is closed.
    first.look();
    second.look();
    assert_eq!(second.titles().len(), 2);
    first.open("Chemistry");
    first.look();
    second.look();
    second.open(&title);
    assert_eq!(text(&second), "old");

    // Another version comes while it is open.
    first.open(&title);
    write(&mut first, "new ");
    first.app.close_all_tabs(); // the start page hides it, that is as good as closed
    first.look();
    second.look();
    assert_eq!(text(&second), "new old");

    // Two versions cannot be one.
    first.open(&title);
    write(&mut first, "A");
    write(&mut second, "B");
    first.open("Chemistry");
    second.open("Chemistry");
    first.look();
    second.look();
    let other = format!("{title} (other version)");
    assert!(second.titles().contains(&&*other));
    let toast = second.app.toast.take().unwrap().message;
    assert!(toast.contains(&title), "{toast}");
    second.open(&title);
    assert_eq!(text(&second), "Anew old");
    second.open(&other);
    assert_eq!(text(&second), "Bnew old");
    // Four versions, and the picture was sent once.
    let mut sent = 0;
    let mut folders = vec![server.folder.join("objects")];
    while let Some(folder) = folders.pop() {
        for file in std::fs::read_dir(folder).unwrap().map(|f| f.unwrap()) {
            match file.metadata().unwrap() {
                folder if folder.is_dir() => folders.push(file.path()),
                object => sent += object.len(),
            }
        }
    }
    assert!((1_500_000..1_600_000).contains(&sent), "{sent}");
}

#[test]
fn the_cloud_can_be_left_and_entered_again() {
    let Some((server, [mut first, mut second])) = two_computers() else {
        return;
    };
    let library = second.folder.join("freeink.db");
    let file = second.folder.join("cloud").join("account.json");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::fs::metadata(file.parent().unwrap()).unwrap();
        assert_eq!(folder.permissions().mode() & 0o777, 0o700);
    }
    let is_on = || freeink_library::is_on(&NotebookStore::connect(&library).unwrap()).unwrap();

    // The first computer sends the second one away.
    first.app.ask_details();
    first.answer();
    let details = first.app.cloud.details.take().unwrap();
    assert_eq!(details.sessions.len(), 2);
    let other = details.sessions.iter().find(|s| !s.current).unwrap();
    first.app.sign_out_device(other.id);
    first.answer();
    assert_eq!(first.app.cloud.details.as_ref().unwrap().sessions.len(), 1);
    second.write("b");
    second.app.save_pending();
    second.app.start_cloud(false);
    while second.app.cloud.is_working() {
        second.app.take_cloud_news();
    }
    assert!(!second.app.cloud.is_on() && second.app.toast.is_some());
    let app = open(&second.folder);
    assert!(app.cloud.account.is_some() && !app.cloud.is_on());

    // A wrong password, then the code instead of it.
    second.enter(&server, cloud::Way::SignIn, "wrong password");
    let error = second.app.cloud.error.clone().unwrap();
    assert_eq!(error, "The user name or the password is wrong");
    second.app.cloud.entry.code = first.app.cloud.code.clone().unwrap().to_lowercase();
    second.enter(&server, cloud::Way::Recover, "battery staple");
    assert_eq!(second.app.cloud.error, None);
    second.look();
    first.look();
    assert_eq!(first.pages(), ["a b"]);

    // Leaving takes everything away but the notes.
    assert!(is_on() && file.exists());
    second.app.turn_cloud_off();
    second.answer();
    assert_eq!(second.app.cloud.error, None);
    assert!(!is_on() && !file.exists());
    assert_eq!(second.pages(), ["a b"]);
    second.write("c");
    second.app.save_pending();
    first.app.ask_details();
    first.answer();
    assert_eq!(first.app.cloud.details.as_ref().unwrap().sessions.len(), 1);
    second.enter(&server, cloud::Way::SignIn, "battery staple");
    second.look();
    first.look();
    assert_eq!(first.pages(), ["a b c"]);
    assert_eq!(second.titles(), first.titles());
}

#[test]
fn the_last_changes_leave_with_the_app() {
    let Some((server, [mut first, mut second])) = two_computers() else {
        return;
    };
    first.write("b");
    first.app.save_pending();
    assert!(first.app.cloud.has_unsent());
    first.app.finish_cloud();
    assert!(!first.app.cloud.has_unsent());
    // Written so late that it was not even saved.
    first.write("late");
    eframe::App::on_exit(&mut first.app);
    second.look();
    assert_eq!(second.pages(), ["a b late"]);
    // Without a connection the app ends at once, and the next start sends them.
    drop(server);
    first.write("c");
    first.app.save_pending();
    let start = Instant::now();
    first.app.finish_cloud();
    assert!(start.elapsed() < Duration::from_secs(5));
    assert!(first.app.cloud.has_failed() && has_text(first.app.current_note(), "c"));
}

/// Waits for what the window with the old versions asked for.
fn wait_for(computer: &mut Computer, ready: impl Fn(&history::HistoryWindow) -> bool) {
    let start = Instant::now();
    while !ready(computer.app.cloud.history.as_ref().unwrap()) {
        assert!(start.elapsed() < Duration::from_secs(20));
        computer.app.take_old_versions();
        std::thread::sleep(Duration::from_millis(1));
    }
}

impl Computer {
    /// Opens the window with the old versions of the note in view.
    fn open_history(&mut self) -> &mut history::HistoryWindow {
        self.app.open_history(self.app.current_note_idx);
        wait_for(self, |window| {
            window.versions.is_some() && window.asked.is_none()
        });
        self.app.cloud.history.as_mut().unwrap()
    }

    fn old_text(&self) -> String {
        let window = self.app.cloud.history.as_ref().unwrap();
        let page = window.shown.as_ref().unwrap().page.as_ref().unwrap();
        texts(page)
    }
}

#[test]
fn an_old_version_comes_back_as_another_note() {
    let Some((_server, [mut first, mut second])) = two_computers() else {
        return;
    };
    first.app.cloud.close();
    assert!(second.open_history().versions.as_ref().unwrap().is_empty());
    second.app.cloud.history = None;

    first.app.add_page();
    first.app.current_page_idx = 1;
    first.write("b");
    first.look();
    second.look();
    second.app.current_note_mut().pages[0].items.clear();
    second.app.mark_changed();
    second.look();
    first.look();
    assert_eq!(first.pages(), ["", "b"]);

    // The page that changed is in view, and the others are beside it.
    let window = first.open_history();
    assert_eq!(window.versions.as_ref().unwrap().len(), 2);
    let shown = window.shown.as_ref().unwrap();
    assert_eq!((shown.index, shown.count, shown.missing), (1, 2, 0));
    assert_eq!(first.old_text(), "b");
    let window = first.app.cloud.history.as_mut().unwrap();
    window.show(Some(0));
    wait_for(&mut first, |window| window.asked.is_none());
    assert_eq!(first.old_text(), "a");
    let window = first.app.cloud.history.as_mut().unwrap();
    window.chosen = 1;
    window.show(None);
    wait_for(&mut first, |window| window.asked.is_none());
    let window = first.app.cloud.history.as_ref().unwrap();
    assert_eq!(window.shown.as_ref().unwrap().count, 1);

    // It is another note, and the one in view stays as it is.
    let title = format!("Chemistry ({})", window.version().unwrap().1);
    first.app.bring_back();
    first.look();
    assert!(first.app.cloud.history.is_none() && !first.app.is_dialog_open());
    assert_eq!(first.app.current_note().title, title);
    assert_eq!(first.pages(), ["a"]);
    assert!(first.app.toast.take().unwrap().message.contains(&title));
    first.write("c");
    first.look();
    second.look();
    second.open(&title);
    assert_eq!(second.pages(), ["a c"]);
    second.open("Chemistry");
    assert_eq!(second.pages(), ["", "b"]);
}

impl Computer {
    /// Pastes this and opens it. Returns what went wrong.
    fn open_link(&mut self, text: &str) -> Option<String> {
        self.app.ask_for_link();
        self.app.cloud.opening.as_mut().unwrap().text = text.into();
        self.app.open_link();
        while (self.app.cloud.opening.as_ref()).is_some_and(|window| window.is_working()) {
            self.app.take_opened();
            std::thread::sleep(Duration::from_millis(1));
        }
        self.app.cloud.opening.take()?.error
    }

    /// Makes or renews the link to the open note.
    fn share(&mut self) -> String {
        self.app.open_share(self.app.current_note_idx);
        self.answer();
        self.app.share_note();
        self.answer();
        assert_eq!(self.app.cloud.error, None);
        self.app.cloud.link().unwrap().1.clone()
    }
}

#[test]
fn a_link_gives_somebody_without_an_account_their_own_copy() {
    let Some((_server, [mut first, _second])) = two_computers() else {
        return;
    };
    let link = first.share();
    first.app.cloud.close_share();
    let mut friend = Computer::new();
    assert_eq!(friend.open_link(&format!("Look: {link} !")), None);
    assert!(!friend.app.is_dialog_open());
    assert_eq!(friend.app.current_note().title, "Chemistry");
    assert_eq!(friend.pages(), ["a"]);
    assert_ne!(
        friend.app.current_note().id,
        first.app.current_note().id,
        "a note of their own"
    );
    friend.write("mine");
    friend.app.save_pending();
    friend.is_like_its_library();

    // The same link shows what is written since, once it is sent again.
    first.write("b");
    assert_eq!(friend.open_link(&link), None);
    assert_eq!(friend.pages(), ["a"]);
    assert_eq!(first.share(), link);
    assert_eq!(friend.open_link(&link), None);
    assert_eq!(friend.pages(), ["a b"]);

    // With its PDF.
    let pages = &first.app.current_note().pages;
    let text = &mut freeink_render::TextEngine::new();
    let pdf = freeink_io::create_vector_pdf(pages, text, Default::default()).unwrap();
    let file = first.folder.join("slides.pdf");
    std::fs::write(&file, &pdf).unwrap();
    first.app.import_path(&file);
    let slides = first.share();
    assert_eq!(friend.open_link(&slides), None);
    let page = &friend.app.current_note().pages[0];
    let data = page.pdf.as_ref().unwrap().data.as_ref().unwrap();
    assert_eq!(**data, pdf);

    // A Word file.
    first.app.cloud.close_share();
    let word = crate::canvas::word_tests::word_file("<w:p><w:r><w:t>old</w:t></w:r></w:p>");
    first.app.add_word(&word).unwrap();
    let link = first.share();
    assert_eq!(friend.open_link(&link), None);
    let bytes = |c: &Computer| c.app.library_note().word.as_ref()?.data.clone();
    assert!(friend.app.word.is_some() && bytes(&friend) == bytes(&first));
    first.app.cloud.close_share();
    first.app.delete_note(first.app.current_note_idx);
    let slides_note = first.app.notes.iter().position(|n| n.title == "slides");
    assert!(first.app.switch_note(slides_note.unwrap()));

    // Nothing is behind it when its note is deleted, although the server never had that note.
    first.app.cloud.close_share();
    first.app.delete_note(first.app.current_note_idx);
    let start = Instant::now();
    while friend.open_link(&slides).is_none() {
        assert!(start.elapsed() < Duration::from_secs(20));
    }
    let gone = "Nothing is behind this link any more. Ask for a new one.";
    assert_eq!(friend.open_link(&slides).as_deref(), Some(gone));

    // Or when somebody ends it.
    first.app.show_links();
    first.answer();
    let id = first.app.cloud.links.as_ref().unwrap().all[0].0.link;
    first.app.end_link(id);
    first.answer();
    assert!(first.app.cloud.links.as_ref().unwrap().all.is_empty());
    assert_eq!(friend.open_link(&link).as_deref(), Some(gone));
}

#[test]
fn old_versions_have_their_pdf_and_need_the_server() {
    let Some((server, [mut first, _second])) = two_computers() else {
        return;
    };
    let pages = &first.app.current_note().pages;
    let text = &mut freeink_render::TextEngine::new();
    let pdf = freeink_io::create_vector_pdf(pages, text, Default::default()).unwrap();
    let file = first.folder.join("slides.pdf");
    std::fs::write(&file, pdf).unwrap();
    first.app.import_path(&file);
    first.look();
    let pages = first.app.current_note().pages.len();
    first.write("new");
    first.look();
    first.open_history();
    let window = first.app.cloud.history.as_ref().unwrap();
    let page = window.shown.as_ref().unwrap().page.as_ref().unwrap();
    let data = page.pdf.as_ref().unwrap().data.as_ref();
    assert!(data.is_some_and(|data| data.starts_with(b"%PDF")));
    first.app.bring_back();
    first.look();
    assert_eq!(first.app.notes.len(), 4);
    assert_eq!(first.pages(), vec![""; pages]);
    let page = &first.app.current_note().pages[0];
    assert!(page.pdf.as_ref().unwrap().data.is_some());

    first.open("Chemistry");
    first.write("b");
    first.look();
    first.open_history();
    drop(server);
    first.app.bring_back();
    first.app.start_cloud(false);
    while first.app.cloud.is_working() {
        first.app.take_cloud_news();
    }
    let window = first.app.cloud.history.as_ref().unwrap();
    assert!(window.error.is_some() && !first.app.cloud.is_bringing);
    assert_eq!(
        (first.app.notes.len(), first.pages()),
        (4, vec!["a b".into()])
    );
}

#[test]
fn a_note_keeps_its_pages_when_two_computers_delete_all_of_them() {
    let Some((_server, [mut first, mut second])) = two_computers() else {
        return;
    };
    first.app.add_page();
    first.app.current_page_idx = 1;
    first.write("b");
    first.look();
    second.look();
    first.app.current_page_idx = 0;
    first.app.delete_page(first.app.current_page_idx);
    second.app.current_page_idx = 1;
    second.app.delete_page(second.app.current_page_idx);
    first.look();
    second.look();
    first.look();
    assert_eq!(
        (first.pages(), second.pages()),
        (vec!["a".into(), "b".into()], first.pages())
    );
}

impl Computer {
    fn change_password(&mut self, old: &str, new: &str, alone: bool) -> Option<String> {
        self.app.cloud.show(View::Password);
        self.app.cloud.form = Form {
            password: old.into(),
            new: new.into(),
            again: new.into(),
            alone,
            ..Form::default()
        };
        self.app.change_password();
        self.answer();
        self.app.cloud.error.clone()
    }
}

#[test]
fn a_new_password_and_a_new_code_replace_the_old_ones() {
    let Some((server, [mut first, mut second])) = two_computers() else {
        return;
    };
    assert!(
        first.app.cloud.dialog_open,
        "the code is shown even if the window was closed"
    );
    let code = first.app.cloud.code.take().unwrap();
    let error = second.change_password("wrong password", "battery staple", true);
    assert_eq!(error.unwrap(), "The password or the code is wrong");
    assert!(second.app.cloud.view == View::Password);
    first.look();

    // The first computer goes on.
    let error = second.change_password("correct horse", "battery staple", false);
    assert_eq!(error, None);
    assert!(second.app.cloud.view == View::Overview && second.app.toast.take().is_some());
    assert!(second.app.cloud.form.new.is_empty());
    first.write("b");
    first.look();
    // As if the answer had not come, and somebody tries again.
    let error = second.change_password("correct horse", "battery staple", true);
    assert_eq!(error, None);
    assert_eq!(second.app.cloud.details.as_ref().unwrap().sessions.len(), 1);

    first.write("c");
    first.app.save_pending();
    first.app.start_cloud(false);
    while first.app.cloud.is_working() {
        first.app.take_cloud_news();
    }
    assert!(!first.app.cloud.is_on());
    first.enter(&server, cloud::Way::SignIn, "correct horse");
    let error = first.app.cloud.error.clone().unwrap();
    assert_eq!(error, "The user name or the password is wrong");
    first.enter(&server, cloud::Way::SignIn, "battery staple");
    first.look();
    second.look();
    assert_eq!(second.pages(), ["a b c"]);
    // The code is still good, until there is a new one.
    first.app.cloud.entry.code = code.clone();
    first.enter(&server, cloud::Way::Recover, "correct horse");
    assert_eq!(first.app.cloud.error, None);
    first.app.cloud.show(View::Code);
    first.app.cloud.form.password = "correct horse".into();
    first.app.renew_code();
    first.answer();
    let new = first.app.cloud.code.take().unwrap();
    assert!(new != code && first.app.cloud.view == View::Overview);
    second.app.cloud.entry.code = code;
    second.enter(&server, cloud::Way::Recover, "battery staple");
    assert!(second.app.cloud.error.is_some());
    second.app.cloud.entry.code = new;
    second.enter(&server, cloud::Way::Recover, "battery staple");
    assert_eq!(second.app.cloud.error, None);
}

#[test]
fn a_deleted_account_leaves_the_notes_on_all_computers() {
    let Some((server, [mut first, mut second])) = two_computers() else {
        return;
    };
    second.write("b");
    second.look();
    // What the other computer wrote comes here before.
    first.app.ask_to_delete();
    assert!(!first.app.cloud.is_checked());
    first.look();
    assert!(first.app.cloud.is_checked());
    assert_eq!(first.pages(), ["a b"]);

    first.app.cloud.form.password = "wrong password".into();
    first.app.delete_account();
    assert!(first.app.cloud.is_leaving());
    first.answer();
    let error = first.app.cloud.error.clone().unwrap();
    assert_eq!(error, "The password or the code is wrong");
    first.look();
    first.app.cloud.form.password = "correct horse".into();
    first.app.delete_account();
    first.answer();
    assert_eq!(first.app.cloud.error, None);
    let toast = first.app.toast.take().unwrap().message;
    assert!(toast.contains("still on this computer"), "{toast}");

    // Nothing of the cloud is left, and the note is written as before.
    assert!(!first.app.cloud.is_on() && first.app.cloud.account.is_none());
    assert!(!first.folder.join("cloud").join("account.json").exists());
    let library = NotebookStore::connect(first.folder.join("freeink.db")).unwrap();
    assert!(!freeink_library::is_on(&library).unwrap());
    first.write("c");
    first.app.save_pending();
    first.is_like_its_library();
    assert_eq!(first.pages(), ["a b c"]);

    second.app.start_cloud(false);
    while second.app.cloud.is_working() {
        second.app.take_cloud_news();
    }
    assert!(!second.app.cloud.is_on());
    assert_eq!(second.pages(), ["a b"]);
    second.enter(&server, cloud::Way::SignIn, "correct horse");
    assert!(second.app.cloud.error.is_some());
    // Somebody begins again with the same name.
    second.enter(&server, cloud::Way::Create, "battery staple");
    second.look();
    first.enter(&server, cloud::Way::SignIn, "battery staple");
    first.look();
    assert_eq!(first.app.cloud.error, None);
    assert!(first.titles().contains(&"Chemistry"));
}

#[test]
fn page_changes_keep_the_view_and_require_a_complete_note() {
    let mut note = Note::new("n".into(), "old", PageTemplate::Blank, 0);
    let page = |id: &str| {
        let mut page = Page::new(PageTemplate::Dots);
        page.id = Some(id.into());
        page
    };
    note.pages = vec![page("a"), page("b"), page("c")];
    let change = |pages| Changed {
        title: "new".into(),
        created: 0,
        modified: 1,
        word: None,
        folder: None,
        pages,
    };
    let before = note.clone();
    for pages in [vec![], vec![("a".into(), None), ("missing".into(), None)]] {
        assert!(put_into(&mut note, change(pages)).is_none());
        assert_eq!(note, before);
    }
    let mut edited = page("a");
    edited.template = PageTemplate::Music;
    let update = change(vec![
        ("c".into(), None),
        ("d".into(), Some(page("d"))),
        ("a".into(), Some(edited.clone())),
    ]);
    assert_eq!(
        put_into(&mut note, update).unwrap(),
        [Some(2), None, Some(0)]
    );
    assert_eq!(note.pages, [page("c"), page("d"), edited]);
}

#[test]
fn a_note_that_went_away_while_another_was_opened_leaves_the_list() {
    let mut computer = Computer::new();
    computer
        .app
        .create_note("Chemistry".into(), PageTemplate::Ruled);
    let id = computer.app.notes[1].id.clone().unwrap();
    // The thread deletes the closed note, and the window waits for that before it goes on.
    let (done, written) = channel();
    computer.app.cloud.writing = Some((id.clone(), written));
    let library = NotebookStore::open_path(computer.folder.join("freeink.db")).unwrap();
    library.delete_note(&id).unwrap();
    done.send(Written::Deleted).unwrap();
    computer.app.finish_edits();

    computer.app.take_cloud_news();
    computer.is_like_its_library();
}

#[test]
fn both_computers_move_to_another_server() {
    let Some((_old, mut both)) = two_computers() else {
        return;
    };
    let new = Server::start().unwrap();
    // Each has something that the other one never saw.
    both[0].write("b");
    both[1].write("c");
    for computer in &mut both {
        computer.app.save_pending();
        computer.app.turn_cloud_off();
        computer.answer();
    }
    let [first, second] = &mut both;
    first.enter(&new, cloud::Way::Create, "correct horse");
    first.look();
    second.enter(&new, cloud::Way::SignIn, "correct horse");
    second.look();
    first.look();
    second.look();
    assert_eq!(first.titles(), second.titles());
    assert_eq!(first.titles(), ["Chemistry", "Welcome to FreeInk"]);
    assert_eq!(
        (first.pages(), second.pages()),
        (vec!["a b c".into()], vec!["a b c".into()])
    );
}
