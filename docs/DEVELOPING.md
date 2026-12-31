# FreeInk developer guide

The Rust port became the main desktop app in **1.1.0**. The original port plan is [archived at the 1.1.1 tag](https://github.com/freeink-app/freeink/blob/v1.1.1/docs/RUST-PORT-PLAN.md). This guide describes the shipping workspace.

## Build and test

Install [Rust stable](https://rustup.rs/). On Linux, see [Rust CI](../.github/workflows/rust-ci.yml) for the system packages used by the Ubuntu runner.

```sh
cd freeink-rs
cargo fmt --all -- --check
cargo test --workspace
cargo run --release -p freeink-app
```

CI checks Windows, macOS and Linux. Public native downloads target Windows x64 and Apple silicon. Use the [release workflow](GITHUB-RELEASES.md) to make distribution packages.

## Where things are

| Folder | What belongs there |
| --- | --- |
| [freeink-rs](../freeink-rs/) | The app: its code in `crates/`, the Windows installer, test scripts and the reference data in `fixtures/` |
| [legacy-electron](../legacy-electron/) | Moves the notes of the old Electron app to this one, so that its users can update |
| [bench](../bench/) | [Measures released versions](PERFORMANCE-AUDIT.md#measurements) for the Performance page of the website |
| [report-server](../report-server/) | Mails the [reports](#reports) from the app and the website to the maintainer |
| [docs](.) | Everything written for contributors. The [user guide](https://freeink.huythedev.com/guide.html) is on the website only, whose source is the branch [gh-pages](https://github.com/freeink-app/freeink/tree/gh-pages) |
| [assets](../assets/) | The logo. `app.icns` is `app.svg` with Mac corners (`rx="9"`) on 824 of 1024 dots; with other corners macOS puts it on a grey plate. `avatar.png`, made from `avatar.svg`, fills its whole square, for profiles on other sites |

## Where changes belong

| Crate | Responsibility |
| --- | --- |
| [freeink-app](../freeink-rs/crates/freeink-app/src/) | The program: windows, tools, saving, printing, file associations and updates |
| [freeink-input](../freeink-rs/crates/freeink-input/src/) | Pointer events, pressure and palm handling. winit knows no pen: `win32.rs` reads its samples from the window messages of Windows, where older touchpads also scroll to the side, and `mac.rs` from the mouse events of macOS. `touchpad_windows.rs` asks DirectManipulation how far fingers on a precision touchpad moved the page, if the settings say so. Then a part of a notch comes from a fine mouse wheel. No test has a touchpad: try scrolling, rolling on, zooming and a maximized window by hand after a change |
| [freeink-ink](../freeink-rs/crates/freeink-ink/src/) | The shape of a stroke: `steady.rs` takes the shake out of new ink, `nib.rs` is the fountain pen, `ribbon.rs` gives the points width and ends. `smooth.rs` steadies the points of notes from before 1.45.0 |
| [freeink-core](../freeink-rs/crates/freeink-core/src/) | Notes, history, selection geometry, stroke splitting, validation and EN/VI strings. `figure.rs` has the shapes and `paper.rs` the kinds of paper, as lines that the screen, the PDF and the menus draw |
| [freeink-render](../freeink-rs/crates/freeink-render/src/) | `draw.rs` draws a page, `surface.rs` shows it with the stroke in progress and draws only the items that changed since the last time, `fill.rs` fills the shape of a stroke, `bands.rs` draws many strokes on all processor cores, `eraser.rs` takes away what was erased (while the pixel eraser moves, `WetDrySurface::wipe` only shows the paper there; the marks come when it lifts, as one step to undo), plus text, PDF pages and image export |
| [freeink-io](../freeink-rs/crates/freeink-io/src/) | SQLite, editable files, image import, Word import for files that `freeink-word` cannot edit, PDF import and vector export |
| [freeink-word](../freeink-rs/crates/freeink-word/src/) | A Word file that is edited in place: `session.rs` opens and saves it, `story/rewrite.rs` puts changed text back into its XML, `typing.rs` and `caret.rs` edit, `ink.rs`, `object.rs` and `drawing.rs` are its ink, `view.rs` lays out the pages, `painter.rs` draws them on a thread of its own, and `print.rs` turns the file into pages for the printer |

Inside `freeink-app/src`:

| Place | Job |
| --- | --- |
| `main.rs` | Start, and the order in which a frame is drawn |
| `shortcuts.rs` | The keyboard, and the tools that a key gives while it is down |
| `state.rs`, `state/` | What the app knows and does. One file per job: `notes`, `pages`, `overview` to sort and change them, `thumbs` for their small pictures in the sidebar, `items` on a page, `selection` to move and resize them, `clipboard`, `folders`, `trash`, `order` to sort the notes, `files`, `export`, `backup`, `settings`, `full_screen`, `tabs`, `update`, `report` to the developer, `old_notes` of the Electron app, `first_notes` in the Microsoft Store, `word` for the Word file of a note |
| `ui.rs`, `ui/` | Shared looks, then one file per bar and for the windows. `help.rs` is the help window, with the links to the website. `settings.rs` is the window with all settings; the ••• menu has only what people do often. `ribbon.rs` has the tools, `ink.rs` the color, line and width beside them. `icons.rs` has the small icons of menus and settings, and the row that shows one. `folders.rs` has the folders in the sidebar and the place of a note that is dragged. The order of the notes is a setting of this computer and does not sync: `note_order` is the one that somebody made by dragging, and it stays while `list_order` shows another one. `tabs.rs` is the row of tabs, with the button that moves the tools into the bar at the top (`is_compact`). `simple.rs` is the simple layout (`is_simple`): one row in place of the bars, the tabs and all that floats over the page. It takes its buttons from the other files, and `set_edges` in `ui.rs` gives everything straight edges there. `home.rs` is the start page with all notes, and the menu that sorts them there and in the sidebar. `overview.rs` shows all pages at once, `pages.rs` those in the sidebar. `page_bar.rs` has the buttons over the page for paper, pages and zoom. `float.rs` is the button over the page with the tools to write. `tour.rs` is the feature tour: a part of the window calls `mark` with its name, and a step lights it up. `motion.rs` has all movement: use it instead of a clock of your own, so that it stops where the computer shows no animations |
| `canvas.rs`, `canvas/` | The page area. `cursor.rs` draws the pointer (`system_cursor.rs` gives it to the system, so that it never trails the hand), `gesture.rs` is what the pen does to it, `live.rs` the ink before the pen lifts and the advanced info, `selection.rs` the frame around what is selected, `text_box.rs` the box for typing, `marking.rs` the highlighter that follows the text, `ruler.rs` the ruler, `word_text.rs` the caret in a Word file |
| `window_windows.rs` | The size and the taskbar icon of the window on Windows, before it is shown |
| `print.rs`, `print_windows.rs`, `print_mac.rs` | Printing: the pages and the job, and the printers of each system. The print window is `ui/print.rs` |
| `cloud.rs`, `state/cloud.rs`, `ui/cloud.rs` | [FreeInk Cloud](#freeink-cloud): the thread that talks to the server, what the app does with its answers, and the window, with signing in as `ui/cloud/auth.rs`. `history.rs` beside each of them does the same for old versions, and `share.rs` for links to a copy of a note |
| `updater.rs`, `updater/` | Finding a new version; `download.rs` gets its file and refuses one without the checksum of the release, `install.rs` puts it in place, and `rollback.rs` brings the old one back when it cannot start. An app for all users of a Windows PC gets the installer instead, which asks for an administrator, and has no way back |
| `graphics.rs` | Whether the graphics card draws the window. The page itself is always drawn by the processor, so that the screen, pictures and PDF look the same; the card puts pages and menus on the screen. It asks the card only for what the window needs, so that old ones can draw it. `Watch` counts starts and windows that a card did not survive: after two in a row, the processor draws |
| `file_type.rs`, `instance.rs` | `.freeink` files, `freeink:` links, the "Open with" menus of PDF and Word files and the icon in Explorer, and one running app at a time. What the Mac opens is in `Info.plist` in the [release workflow](../.github/workflows/rust-release.yml), and for the Store in the manifest |

[vendor/egui-wgpu](../freeink-rs/vendor/egui-wgpu/README.md) is not ours: it is the part of egui that shows a frame in the window, with two changes, so that the ink stays closer to the pen. Its README says what to do when eframe gets a new version.

## Every computer is different

Nobody can try all pens, touchpads, cards and screens, and a fix for one model does not help the next one.

- **Count time, not samples or frames.** A mouse sends 60 or 1000 places a second, a screen shows 30 or 240 frames, and a slow computer drops some. `a_line_looks_the_same_from_every_mouse_and_pen` tests this for ink, and the tests with `wheel` and `touchpad` in their names for scrolling.
- **Trust no driver.** Clocks stand still or jump, places are rounded, pressure has 16 or 8192 levels, and a touchpad may be a wheel or the arrows of a scroll bar. Do what other programs do with it, Chrome or Firefox, whose code is public.
- **Ask the system** for what somebody has chosen there: the lines of a wheel, the time of a double click, the scale of the screen, no animations.
- **Lines and pictures fit whole pixels**, also when a point has 1.25 or 1.5 of them.
- **Ask for little:** what an old card, a small screen and 4 GB of memory have.
- **Something that fails gets out of the way:** the card, a touchpad and a cloud server that do not work must not cost notes or stop the pen.
- **A strange computer becomes a test.** The report (••• → Report a problem) says what its devices send. Make the fix general and keep the recording as a test.

## Keep it tidy

The general rules are in [AGENTS.md](../AGENTS.md). For this repository they mean:

- A file does one job. Around 600 lines, look for a second job to move out. Do not split a file that has only one: many tiny files are as hard to follow as one huge file.
- Tests sit at the end of the file they test. Tests that draw with made-up pen events are in `canvas/tests.rs`. `canvas/monkey.rs` uses the app at random and checks that nothing is lost: after a larger change, run it longer with `FREEINK_MONKEY=1-50 cargo test --release -p freeink-app random_use`.
- Delete code, files and options when nothing uses them. Git keeps the old version.
- Files that programs create, such as `dist/` and `target/`, stay out of Git.

## Keep notebooks readable

- [NotebookStore](../freeink-rs/crates/freeink-io/src/storage.rs) stores the library in `freeink.db` under the platform’s local app data directory, or [elsewhere in the Microsoft Store](#in-the-microsoft-store). Every page is a row of its own, so a save writes only the pages that changed. Up to 1.2 the pages were inside the note; such notes still open, and their next save moves the pages out. FreeInk 1.2 cannot show notes saved by 1.3, but keeps them. Keep unreadable rows intact. Only an item whose numbers were saved as `null` is left out when its page is read. A database error must remain visible to the user.
- Text in an open text box is not on the page yet, but every save writes the note as if the box were closed. The box keeps the id of its item, so the text is there once. Undo takes one box as one step.
- The folder of a note is a name in the note, `Note::folder`. The settings have the list of folders, so that an empty one stays. FreeInk Cloud syncs that name with the note, but not the list. A row always has the field, `null` for no folder: a row without it comes from a version without folders, and says nothing. `cloud::catch_up` mends such rows at the start.
- A deleted note goes to [the trash](../freeink-rs/crates/freeink-io/src/trash.rs) first: `freeink.trash.db` beside the library, with the same tables. Its rows are copied before they are deleted, so a crash in between leaves both. After 30 days it is gone, at the next look into the trash. Restoring makes a new note, because the cloud keeps in mind that the old one was deleted. The trash is not synced and not in the backups. The own order and the stars (`pinned`) are in the settings of one computer, too.
- Older versions stop at a `ShapeKind` or a `PageTemplate` that they do not know. So new shapes are saved as ink, and a new field such as `dashed`, or `landscape` of a page, has a default that is not written. A new paper has no such way around: say in the release notes that all computers need the update.
- Only the open note has its pages in memory. For any other one, `Note::closed` holds what the list shows, and `complete_note` uses `NotebookStore::read_copy` for a backup or a duplicate. Only `open_note` needs to remember those pages for the next save. A damaged page therefore shows when its note is opened or backed up; the app then leaves the mark `check-library.tmp` in `backups`, and the next start checks the library and repairs it from a copy.
- `state/tabs.rs` has the notes with a tab, by id. `tabs` in `meta` keeps them until the next start. Without a tab (`is_home`) the start page covers the canvas, but the last note stays open below it: the rest of the app relies on there being one. So whatever changes the open note has to ask `is_home` first, if it can be reached from there. Undo steps are kept for the note that was open before (`left`), and are dropped when another device changes it.
- Everything that changes which pages there are, or their order, goes through `arrange_pages` in `state/overview.rs`: it makes one step to undo, keeps the ids, which the cloud needs, and moves the pictures along. The overview draws its small pages with the same `views` as the page area, a few in each frame. The sidebar has its own (`thumbs`), because the page area needs the large ones at the same time. What replaces the pages from elsewhere calls `rebuild_all_pages`, which also forgets what was chosen there by place.
- The library remembers which note is about to be shown (`opening_note_id`) until its first frame is done. If the app crashes there, the next start opens another note. A crash that ends the app is written to `crash.log` beside the library; one that is caught, as with a damaged PDF, is not.
- A new version must not change the library before its first window is shown. Until then `rollback.rs` can put the version before it back, which has to read the same library.
- [backup.rs](../freeink-rs/crates/freeink-io/src/backup.rs) copies `freeink.db` once a day into `backups` beside it, and into the folder named in `backups/second-folder.txt`. A library that SQLite calls damaged is renamed to `damaged-<time>.db`, and the newest copy that passes a full check takes its place. A library that is gone or empty is replaced, too, and this is decided before SQLite opens it, because that would begin a new one. If a library is lost and no copy is good, the user is told once. The new library then forgets the second folder and says where it was, so that its copies cannot push out old ones on a drive that was away. The copy waits as `restore-<time>-<day>`, so a start after a power cut finishes the job. Other errors, such as a full disk, never replace the library. If the file is only in use at the start, FreeInk tries again for 3 seconds.
- [File handling](../freeink-rs/crates/freeink-app/src/state/files.rs) distinguishes the local library from a linked `.freeink` or `.docx` file. Test both save paths, reloads and undo when changing either one. Another PC may write to a linked file, for example through a cloud folder. So the library remembers a hash of each linked file as FreeInk last read or wrote it, under `linked_versions` in `meta`. When the file has another one, `Ctrl + S` first keeps its version as a note, or loads it if nothing changed here. A Word file also gets the changes by itself (`autosave_word_file`), after `autosave` and when its note is left. That never replaces what another program did to the file: then it says so once and waits for `Ctrl + S`.
- Imported PDFs keep the source document. The renderer uses hayro for display. [PDF export](../freeink-rs/crates/freeink-io/src/pdf_import.rs) uses lopdf to combine the original pages with the annotations. When exporting several copies of a page, leave the original links with the unchanged copy and move the links on the other copies with their text. Check both rotated and upright pages.
- Room on a PDF page is `PdfPage::parts`: which rows of the original are shown where. [room.rs](../freeink-rs/crates/freeink-core/src/room.rs) in `freeink-core` lays the parts out, `pdf_rows.rs` in `freeink-render` finds the rows that can be cut in the picture of the page, `state/room.rs` in `freeink-app` has the caret and moves the ink, and `pdf_parts.rs` in `freeink-io` exports the page by drawing the original once for each part, clipped. To check it on real files, run `FREEINK_PDFS=<folder> cargo test --release -p freeink-app room_in_the_pdfs -- --nocapture`: it compares every export with the screen
- [state/pages.rs](../freeink-rs/crates/freeink-app/src/state/pages.rs) records unscaled page tops and the widest page once per layout. Scrolling, pointing and zooming use the same boundaries. Getting a mutable note or rebuilding all pages clears them. Code that replaces pages directly must clear the layout before looking up the new positions. Empty pages with the same paper, orientation and scale share their surface and texture. Use `PageView::surface_mut` to draw and `upload` to show the result. Both give a page its own copy on the first change.
- E, L and V select a tool on a short tap. A hold longer than 300 ms or a press on the canvas with that tool makes the switch temporary. Record use on contact, including pan, because the whole gesture may finish in one frame. Handle key-up before the next press or after the active gesture ends.
- What the hand writes is finished before it is saved. [LiveStrokeBuffer](../freeink-rs/crates/freeink-input/src/lib.rs) takes the shake out of the samples (`steady`) and gives them the widths of a fountain pen (`fountain`), and the points are saved with `smoothing: Off`. So a fountain pen is an `InkTool::Pen` in a note, and older versions, the web version, Word and PDF show it without knowing about it. Its force cannot be read back from a note. Strokes with another `smoothing` are from before 1.45.0 and keep their look: do not change what `smooth.rs` does.
- How steady ink gets is a distance on the screen (`SmoothingLevel::reach`): the line stays about that close to the pen. More than one pixel makes small Vietnamese marks round. The times of the samples are only a hint, as a mouse and some drivers have none of their own: `even_times` works them out from the way between the samples. Test changes with fast rounds and uneven frames, too, not only with a pen.
- A pen sample has the time of the system (`pen_ms`), others that of their frame. The direction and speed of the pen come from it, never from the time at which the app looked.
- [LiveStrokeBuffer](../freeink-rs/crates/freeink-input/src/lib.rs) predicts up to 10 ms ahead for the live preview, from the last 10 ms and at most 16 page units. While the pen writes, the app draws the pointer at the end of the ink, as the one of the system would run ahead of it. The canvas removes the prediction after a pause of 20 ms. Only real samples go into the finished stroke. The renderer tracks the whole preview for clearing, even when just the changed tip goes to the screen.
- The highlighter finds words in three places: `pdf_text.rs` in `freeink-render` reads the letters of a PDF page, typed texts have them from their layout, and [words.rs](../freeink-rs/crates/freeink-core/src/words.rs) in `freeink-core` makes words and lines of both and tells which are between two places. What it leaves is ordinary highlighter ink, one straight stroke for each line, so older versions show it. In a Word file it sets the highlight of the text
- A Word file is a note with `Note::word`: the whole `.docx`, stored in the table of the PDFs (`pdfs`) under an id that is new after every change. Its pages in the library are blank and only tell how many there are. While it is open, `FreeInkApp::word` holds the document, and `current_note` returns a stand-in with the same id whose pages list the ink, so that the tools work as usual. `library_note` is the note itself, with the title. `keep_word` puts the document into it before every save. That writes the whole file while the window stands still, so if the last save took more than 50 ms, `autosave` waits for a pause of 30 s, but at most 5 min. What a tool changes there goes into the document at once, or 0.6 s after the last line that was drawn, because a new layout takes long in a long file. The history is the one of the document.
- A Word file is printed like an imported PDF: the engine writes its text and pictures as a PDF, and the ink lies on it as items. It is opened a second time for that, on another thread, as it was just saved. If a font must not be put into a PDF, all pages become pictures.
- The margin and the size in the print window become one rectangle on the sheet, `Printer::place`, which may be larger than what the printer reaches. A page of a note has the shape of Letter: on a longer sheet such as A4, `longer` lets its paper go on down to the end.
- Printing on the Mac goes through CUPS: `print_mac.rs` places the pages on sheets of the chosen paper with Core Graphics, so they stay sharp. On Windows each page is drawn as a picture for the driver. To see the sheets without a printer, run `FREEINK_KEEP_PRINT=<file.pdf> cargo test -p freeink-app print` and open the file.
- Ink in a Word file is an object in a paragraph (`w14:contentPart` with an InkML part), as Word writes it. The layout engine, [BetterOffice](https://crates.io/crates/betteroffice-docx-edit), only sees a thin picture in its place that tells where the paragraph is. The app draws the ink itself above the page, on the screen as on paper: the engine shows a gray box for a picture that is too much for it, such as one long line. Saving changes only the XML of the paragraphs that were edited, and reads the result again before it is written: if the text differs, the file is not touched.
- Add labels to [i18n.rs](../freeink-rs/crates/freeink-core/src/i18n.rs) and check both languages at the minimum window size.
- When the app starts to send anything else, change the [privacy page](https://freeink.huythedev.com/privacy.html) of the website with the same release, in both languages, and its date.
- Write texts for people who know little about computers: say what happens, with everyday words. No “sync”, “clipboard”, “DOCX” or “vector”.

## In the Microsoft Store

The package holds the same EXE as the GitHub release. `freeink_io::from_store` asks Windows whether the program runs in a package. There is no build of its own, so nothing goes to the Store that was not used before. [How to publish it](GITHUB-RELEASES.md#microsoft-store).

| What | Installed from GitHub | From the Store |
| --- | --- | --- |
| Library | `%LOCALAPPDATA%\freeink\FreeInk\data` | `%USERPROFILE%\FreeInk Notes`. In AppData, Windows would put new files into a private folder and delete them with the app, but open old ones where they are, which tears SQLite’s files apart. [store.rs](../freeink-rs/crates/freeink-io/src/store.rs) |
| First start | Takes over notes of the Electron app if its last version left them | Copies the library of an installed FreeInk, once. That library is only read. If it is open, the user is asked to close it |
| Updates | Downloads them from GitHub and replaces itself | [updater/store.rs](../freeink-rs/crates/freeink-app/src/updater/store.rs) asks the Store as often. If there is a new version, the button in the top bar appears and opens the page of FreeInk in the Store. The app never asks GitHub, which has new versions days before |
| `.freeink` files | Entries in the registry at every start | The manifest. The app writes nothing to the registry |

Everything else is the same. Known limits:

- After the first start, both apps have their own notes. To bring notes over later, in either direction, use **Save → Back up all notes…** and open that file in the other app.
- The folder for a second copy of the backups is not taken over. Choose it again.
- The Store app does not know the Electron app. Update the old app first with its own button, then install the one from the Store.
- Windows 10 1903 or newer, x64. Older ones would give the package a copy of the lock of the installed app, and the notes could change while they are copied.
- Do not add the capability `unvirtualizedResources` to use one library for both: Microsoft gives it to few kinds of apps.

[msix.ps1](../freeink-rs/installer/msix.ps1) makes the package from [AppxManifest.xml](../freeink-rs/installer/AppxManifest.xml) with the Windows SDK. To try it on a disposable Windows, run it with `-TestCertificate` as an administrator and open the package with `Add-AppxPackage`.

## FreeInk Cloud

**••• → FreeInk Cloud…** keeps the notes the same on several computers, through a [server](https://github.com/freeink-app/freeink-cloud) that everybody can run. The one of FreeInk, `PUBLIC_SERVER` in `cloud.rs`, is filled in already. It takes people with an invitation, and the window sends the request for one as a [report](#reports). It is off until somebody signs in. Until then nothing starts, nothing is sent and the library is not changed.

The crates `freeink-sync` (encryption, merging) and `freeink-library` (what changed in `freeink.db`) come from the repository of the server, where [the design](https://github.com/freeink-app/freeink-cloud/blob/main/docs/DESIGN.md) is explained and most of the tests are. Here is only what belongs to the app:

- Signing in adds tables and triggers to `freeink.db` that note what changed, so no place that saves has to know of the cloud. Signing out removes them. An older FreeInk opens such a library as before, and its changes are noted, too.
- The account and its key are in `cloud/account.json` beside the library, because copies of the library go to other places.
- A thread does all of the work with a connection of its own. Before it writes into a note, it asks the window with `Question`. The window saves first, and says no while somebody is drawing or typing there. Then it matches pages by ID to keep the view and selection. `HistoryStack::carry` applies the remote changes to undo and redo so that undo affects only local edits.
- Changes are sent 1 second after the last save, or after 10 seconds of steady writing. One thread (`cloud/news.rs`) waits at the server for those of others: a request is answered with the next change or after 25 seconds, and the window then looks for changes as usual. A dead connection is noticed after 35 seconds. If the server is older than 0.3.0, cannot be reached or does not wait, changes are sent after 4 seconds (or 30), and the app asks every 5 seconds, or every 30 if nobody has used it for 5 minutes. A Word file waits until it is closed or for an hour, because all of its text is sent again, or all of the file if it has less than 1 MB. Notes with a larger one cannot be read by FreeInk 1.17 and 1.18, which ask for an update.
- **••• → Earlier versions…** beside a note asks the server for its history, on another thread that ends with the window. That thread writes nothing. A version is brought back by the thread that brings changes, always as another note, so the present one is never overwritten. The deleted notes in the window of FreeInk Cloud come back in the same way.
- A website starts the app with `freeink://<server>/s#<link>.<key>`: the link of a shared note with another scheme. Windows gives it as an argument, the Mac calls `application:openURLs:`, which also brings files. `instance::link` turns it back into the usual link and only fills in the window “Open a shared link”: any website can do this, so nothing is loaded before the user clicks. What follows the `#` is the key of the note and must not get into a log or a message. Windows learns of it from `file_type.rs`, the installer and the Store manifest, the Mac from `Info.plist`.
- **••• → Share…** makes a link to a copy of the open note, and the window of FreeInk Cloud lists all links. Sending waits for no change to go out: it reads the library with a connection of its own, as the old versions do. The server ends the links of a deleted note, but `delete_note` also asks it to, because the server may never have had that note. A server before links says so in its rules, and the window tells.
- **••• → Open a shared link…** needs no account. The note comes from a stranger, so every page goes through `validate_page` like one of a `.freeink` file. It is added only when all of it has arrived. The page of the server behind a link names this menu entry, so do not rename it.
- Before an account can be deleted, the newest notes come from the server. Then it goes there first, and here only the notes stay.
- Nothing waits for the server, except the end of the app: at most 10 seconds for the last changes.

The tests with two computers need the server. Without it they do nothing. `rust-ci.yml` installs the one of the commit in `Cargo.toml`, on Linux and Windows. That commit must be on `main` of freeink-cloud. After a release of FreeInk Cloud, `update-cloud.yml` opens a pull request with the new commit within a day, here and in freeink-web. Click "Approve workflows to run" in each: GitHub starts CI for a pull request of a workflow only then, and it merges itself when CI passed. `./update-cloud.sh` does the same at once, without that click. The next release of the app brings it to people.

```sh
cargo build --manifest-path <freeink-cloud>/Cargo.toml
FREEINK_CLOUD=<freeink-cloud>/target/debug/freeink-cloud cargo test -p freeink-app -- cloud two_computers
```

After a larger change, also run `random_use_on_two_computers` with more seeds, as [above](#keep-it-tidy).

## Reports

**••• → Report a problem** in the app and the [report page](https://freeink.huythedev.com/report.html) send the same JSON to `freeink.huythedev.com/api/report`, a Cloudflare Worker. It reads up to 64,000 bytes of JSON, including when the sender omits `Content-Length`. It checks the report, mails it and keeps nothing. `crash.log` goes along only if the user ticks it. Test the Worker with `node --test report-server/worker.test.mjs`.

To set it up once:

1. In the Cloudflare dashboard, open **Email Service → Email Sending** and onboard `huythedev.com`. Do not onboard **Email Routing**: it would take the mail of the domain away from its present provider.
2. Under **Destination addresses**, add the address that gets the reports and open the link in the mail from Cloudflare. It can take a few minutes until mail to it is allowed.
3. In `report-server/`, run `npx wrangler login`, `npx wrangler deploy` and `npx wrangler secret put REPORT_TO`, and type that address. It is a secret so that it is not in this repository.

After a change, `npx wrangler deploy` is enough. Released apps keep sending to this address, those up to 1.16.1 to `huythedev.com/freeink/api/report`, so keep both working, and do not remove or rename a field. `npx wrangler tail` shows why a mail was not sent.

## Electron compatibility

[legacy-electron](../legacy-electron/README.md) moves the notes of the old app to the native one. It has no editor. If moving fails, people can try again or install 1.0.1. Preserve the old profile, origin, installer IDs and original notes.

For changes to that path, run these checks with Node.js 22.

```sh
cd legacy-electron
npm ci
npm test
```

Releases normally reuse the installers that were built from this folder before. See the **bridge** option in the [release checklist](GITHUB-RELEASES.md#test-and-publish). When nobody updates from the old app any more, delete the folder, its workflow, `state/old_notes.rs` and the bridge steps of the release.

The [golden fixtures](../freeink-rs/fixtures/) capture how the old JavaScript editor drew and erased. They were recorded at the [1.2.0 tag](https://github.com/freeink-app/freeink/tree/v1.2.0/legacy-electron/scripts). Do not change them to make a test pass.

[Performance checks](PERFORMANCE-AUDIT.md) · [Website](https://github.com/freeink-app/freeink/tree/gh-pages)
