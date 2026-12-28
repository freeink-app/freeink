//! News of the other computer, through a bad network. A test waits and pauses for some seconds only:
//! see `cloud/news.rs`.

use super::*;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

/// Stands between the computers and the server.
#[derive(Default)]
struct Relay {
    open: Mutex<Vec<TcpStream>>,
    /// Those that are open bring nothing any more, and nobody is told. New ones work.
    dead: AtomicUsize,
    /// What the server says or hears is changed to something of the same length.
    changes: Vec<(&'static str, &'static str)>,
    /// How often somebody waited for news.
    waits: AtomicUsize,
}

impl Relay {
    /// From now on, the computers come here.
    fn start(server: &mut Server, changes: Vec<(&'static str, &'static str)>) -> Arc<Self> {
        let to = server.address.replace("http://", "");
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        server.address = format!("http://{}", listener.local_addr().unwrap());
        let relay = Arc::new(Self {
            changes,
            ..Self::default()
        });
        let all = relay.clone();
        std::thread::spawn(move || {
            for from in listener.incoming().flatten() {
                let Ok(to) = TcpStream::connect(&to) else {
                    continue; // the server is not there, and this closes the connection
                };
                let n = {
                    let mut open = all.open.lock().unwrap();
                    open.extend([from.try_clone().unwrap(), to.try_clone().unwrap()]);
                    open.len()
                };
                let ends = (from.try_clone().unwrap(), to.try_clone().unwrap());
                for (from, to) in [(from, to), (ends.1, ends.0)] {
                    let relay = all.clone();
                    std::thread::spawn(move || relay.pass_on(n, from, to));
                }
            }
        });
        relay
    }

    fn pass_on(&self, n: usize, mut from: TcpStream, mut to: TcpStream) {
        let mut buffer = vec![0; 1 << 16];
        while let Ok(size @ 1..) = from.read(&mut buffer) {
            if n <= self.dead.load(Ordering::SeqCst) {
                continue;
            }
            let mut bytes = buffer[..size].to_vec();
            for (old, new) in &self.changes {
                let at = bytes.windows(old.len()).position(|w| w == old.as_bytes());
                if let Some(at) = at {
                    bytes[at..at + old.len()].copy_from_slice(new.as_bytes());
                }
            }
            if bytes.windows(6).any(|w| w == b"&wait=") {
                self.waits.fetch_add(1, Ordering::SeqCst);
            }
            if to.write_all(&bytes).is_err() {
                break;
            }
        }
        let _ = to.shutdown(std::net::Shutdown::Both);
    }

    fn cut(&self) {
        for end in self.open.lock().unwrap().drain(..) {
            let _ = end.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// Draws only when it has to, as a real one does.
#[derive(Default)]
pub struct Window {
    ctx: egui::Context,
    is_woken: Arc<AtomicBool>,
    next: Option<Instant>,
}

impl Window {
    pub fn wake(&self) -> cloud::Wake {
        let is_woken = self.is_woken.clone();
        Arc::new(move || is_woken.store(true, Ordering::SeqCst))
    }
}

impl Computer {
    /// What the app does in a frame, as far as the cloud is concerned.
    fn frame(&mut self) {
        let is_due = self.window.next.is_some_and(|next| next <= Instant::now());
        if !self.window.is_woken.swap(false, Ordering::SeqCst) && !is_due {
            return;
        }
        let input = egui::RawInput {
            focused: true,
            ..Default::default()
        };
        let output = self.window.ctx.run(input, |ctx| {
            self.app.poll_cloud(ctx);
            self.app.autosave(ctx);
            self.app.wake_for_cloud(ctx);
        });
        let delay = output.viewport_output[&egui::ViewportId::ROOT].repaint_delay;
        self.window.next = Instant::now().checked_add(delay);
    }
}

/// Without news it takes longer than this: saved after a second, and sent after four more. A slow
/// computer needs some of that time, too.
const WITHOUT_NEWS: f64 = 4.9;

/// Both windows are open until this is so. Returns how long it took.
#[track_caller]
fn until(both: &mut [Computer; 2], is_so: impl Fn(&[Computer; 2]) -> bool) -> Duration {
    let begin = Instant::now();
    both.iter().for_each(|c| c.window.wake()());
    while !is_so(both) {
        assert!(begin.elapsed().as_secs() < 30, "it takes too long");
        both.iter_mut().for_each(Computer::frame);
        std::thread::sleep(Duration::from_millis(5));
    }
    begin.elapsed()
}

/// One writes, and the other one has it after so many seconds.
#[track_caller]
fn seconds_until_it_is_there(both: &mut [Computer; 2], text: &str) -> f64 {
    both[0].write(text);
    let is_there = |both: &[Computer; 2]| both[1].pages()[0].contains(text);
    let seconds = until(both, is_there).as_secs_f64();
    until(both, |both| !both.iter().any(|c| c.app.cloud.is_working()));
    seconds
}

fn are_told(both: &[Computer; 2]) -> bool {
    both.iter().all(|c| c.app.cloud.is_told)
}

fn start(
    changes: Vec<(&'static str, &'static str)>,
) -> Option<(Arc<Relay>, Server, [Computer; 2])> {
    let mut server = Server::start()?;
    let relay = Relay::start(&mut server, changes);
    let (server, both) = two_computers_of(server);
    Some((relay, server, both))
}

#[test]
fn news_come_at_once_also_after_the_connection_was_lost() {
    let Some((relay, mut server, mut both)) = start(Vec::new()) else {
        return;
    };
    until(&mut both, are_told);
    // It is saved after a second, and sent after another one.
    let seconds = seconds_until_it_is_there(&mut both, "first");
    assert!((1.9..WITHOUT_NEWS).contains(&seconds), "{seconds}");

    // A proxy cuts all connections. The next request goes through a new one.
    relay.cut();
    let seconds = seconds_until_it_is_there(&mut both, "second");
    assert!(seconds < WITHOUT_NEWS, "{seconds}");

    // The connections are dead, but nobody says so: the computer was asleep, or is somewhere else.
    relay
        .dead
        .store(relay.open.lock().unwrap().len(), Ordering::SeqCst);
    let seconds = seconds_until_it_is_there(&mut both, "third");
    assert!(seconds < 8., "{seconds}");
    until(&mut both, are_told);

    // The server starts again.
    let _ = (server.program.kill(), server.program.wait());
    until(&mut both, |both| !both.iter().any(|c| c.app.cloud.is_told));
    both[0].write("fourth");
    until(&mut both, |both| both[0].app.cloud.has_failed());
    let program = std::env::var_os("FREEINK_CLOUD").unwrap();
    server.program = Server::run(&program, &server.folder, &server.place);
    let is_there = |both: &[Computer; 2]| both[1].pages()[0].contains("fourth");
    let seconds = until(&mut both, is_there).as_secs_f64();
    // Not after a minute, as when a look has failed before.
    assert!(seconds < 8., "{seconds}");
    until(&mut both, are_told);
    until(&mut both, |both| {
        !both.iter().any(|c| c.app.cloud.has_failed())
    });
    assert!(relay.waits.load(Ordering::SeqCst) < 60);
}

#[test]
fn a_dead_connection_does_not_stop_a_look() {
    let Some(mut server) = Server::start() else {
        return;
    };
    let relay = Relay::start(&mut server, Vec::new());
    let net = cloud::Net::with(&server.address, &Arc::default(), Duration::from_secs(1));
    let mut api = freeink_sync::api::Api::new(net, None);
    api.server().unwrap();
    // It is used again, and dead now.
    let open = relay.open.lock().unwrap().len();
    relay.dead.store(open, Ordering::SeqCst);
    let begin = Instant::now();
    api.server().unwrap();
    assert!(begin.elapsed().as_secs() < 3);
    assert_eq!(relay.open.lock().unwrap().len(), open + 2);
    // What changes something is not sent twice.
    relay.dead.store(open + 2, Ordering::SeqCst);
    assert!(api.put(vec![1]).is_err());
    assert_eq!(relay.open.lock().unwrap().len(), open + 2);
}

/// The usual looks bring everything, and nobody asks all the time. Returns how long it took.
fn it_does_not_wait(
    change: (&'static str, &'static str),
    asked: std::ops::RangeInclusive<usize>,
) -> Option<f64> {
    let (relay, _server, mut both) = start(vec![change])?;
    let begin = Instant::now();
    until(&mut both, |_| begin.elapsed().as_secs() >= 5);
    let waits = relay.waits.load(Ordering::SeqCst);
    assert!(asked.contains(&waits), "{waits}");
    let seconds = seconds_until_it_is_there(&mut both, "late");
    assert!(seconds < 12., "{seconds}");
    assert!(!both.iter().any(|c| c.app.cloud.has_failed()));
    Some(seconds)
}

#[test]
fn an_older_server_is_asked_now_and_then() {
    // It does not say that it can wait.
    let seconds = it_does_not_wait(("\"max_wait\":", "\"min_wait\":"), 0..=0);
    assert!(seconds.is_none_or(|s| s > WITHOUT_NEWS), "{seconds:?}");
}

#[test]
fn a_server_with_too_many_who_wait_is_asked_now_and_then() {
    // It answers at once.
    it_does_not_wait(("&wait=3", "&wait=0"), 1..=12);
}
