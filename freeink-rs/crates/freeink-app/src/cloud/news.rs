//! Another thread that waits at the server until another device has sent something. It writes nothing
//! and brings nothing: it only says when to look.

use super::*;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Instant;

/// How long to stay away from a server that did not wait, at first and at most.
const PAUSE: [Duration; 2] = match cfg!(test) {
    true => [Duration::from_secs(1), Duration::from_secs(2)],
    false => [Duration::from_secs(5), Duration::from_secs(60)],
};
/// After this, an answer that is late does not come any more: the computer was asleep, or the
/// network is another one.
const LATE: Duration = Duration::from_secs(if cfg!(test) { 1 } else { 10 });
/// The longest that this program wants to wait, in seconds.
const WAIT: u64 = if cfg!(test) { 3 } else { 25 };

#[derive(Debug, PartialEq, Eq)]
pub enum Heard {
    /// Whether the server will tell of news. Otherwise the window has to look now and then.
    Waits(bool),
    /// Look now.
    News,
}

/// The thread ends with this, or when its present request does.
pub struct Listener {
    pub heard: Receiver<Heard>,
    looked: Sender<()>,
}

impl Listener {
    pub fn start(account: &Account, library: PathBuf, wake: Wake) -> Self {
        let (tell, heard) = channel();
        let (looked, was_looked) = channel();
        let read = Duration::from_secs(WAIT) + LATE;
        let net = Net::with(&account.server, &Arc::default(), read);
        let thread = Thread {
            api: Api::new(net, account.token.clone()),
            key: account.key.clone(),
            library,
            looked: was_looked,
            tell: move |heard| {
                let is_there = tell.send(heard).is_ok();
                wake();
                is_there
            },
        };
        std::thread::spawn(move || thread.run());
        Self { heard, looked }
    }

    /// The window has looked for changes, with or without success.
    pub fn looked(&self) {
        let _ = self.looked.send(());
    }
}

struct Thread<T> {
    api: Api<Net>,
    key: String,
    library: PathBuf,
    looked: Receiver<()>,
    tell: T,
}

impl<T: Fn(Heard) -> bool> Thread<T> {
    /// Returns when nobody listens any more.
    fn run(mut self) -> Option<()> {
        let mut wait = 0;
        let mut pause = PAUSE[0];
        loop {
            let begin = Instant::now();
            let before = self.position();
            let news = before.clone().and_then(|seq| self.ask(seq, &mut wait));
            let is_new = matches!(news, Ok(true));
            if is_new {
                while self.looked.try_recv().is_ok() {}
                (self.tell)(Heard::News).then_some(())?;
                self.looked.recv().ok()?;
            } else if news.is_err() {
                wait = 0; // perhaps it is another server when it is back
                (self.tell)(Heard::Waits(false)).then_some(())?;
            }
            let has_waited = !is_new && news.is_ok() && begin.elapsed().as_secs() + 1 >= wait;
            if has_waited || before.ok() != self.position().ok() {
                pause = PAUSE[0];
                continue;
            }
            // The answer came at once, and the next one would, too.
            self.rest(pause)?;
            pause = (pause * 2).min(PAUSE[1]);
        }
    }

    /// Up to where this computer has everything.
    fn position(&self) -> Result<u64, Error> {
        let conn = NotebookStore::connect(&self.library).map_err(failed)?;
        let gate = |_, _: Option<&Change>| Err(failed("nothing is written here"));
        let library = Notebook::new(conn, Key::from_text(&self.key)?, Box::new(gate));
        Ok(library.position()?.seq)
    }

    /// Returns whether there is something new after `seq`, perhaps only when the time is over.
    fn ask(&mut self, seq: u64, wait: &mut u64) -> Result<bool, Error> {
        if *wait == 0 {
            *wait = self.api.server()?.max_wait.min(WAIT);
            if *wait == 0 {
                return Err(failed("this server is older and does not wait"));
            }
        }
        // If nobody listens any more, `run` notices it next.
        (self.tell)(Heard::Waits(true));
        match self.api.wait_for_changes(seq, *wait) {
            Err(Error::Refused(Problem::Ahead, ..)) => Ok(true), // it came back from a backup
            changes => Ok(changes?.seq != seq),
        }
    }

    fn rest(&self, pause: Duration) -> Option<()> {
        let until = Instant::now() + pause;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            match self.looked.recv_timeout(left) {
                Ok(()) => {}
                Err(RecvTimeoutError::Timeout) => return Some(()),
                Err(RecvTimeoutError::Disconnected) => return None,
            }
        }
    }
}
