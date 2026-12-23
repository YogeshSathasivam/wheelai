//! One thread owns UI Automation. Every UIA call another process answers runs here, so an app
//! that hangs only ever holds up this thread: callers wait a bounded time and fail closed.
use std::collections::{HashMap, VecDeque};
use std::sync::{
    Arc, OnceLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
    mpsc,
};
use std::time::{Duration, Instant};
use wheelai_core::Check;
use windows::{
    Win32::{Foundation::HWND, System::Com::*, UI::Accessibility::*},
    core::Interface,
};

pub(super) const BUSY: &str = "Cannot verify source";
const UNAVAILABLE: &str = "UI Automation unavailable";
/// A job running longer than this means the app it asked is not answering.
const STUCK: Duration = Duration::from_secs(2);
/// Selections kept for open transactions and undo, oldest forgotten first.
const KEPT: usize = 16;

/// How a selection's field takes an edit (the ladder in docs/windows/native.md §6.2).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Rung {
    /// `EM_REPLACESEL` on a classic Edit or RichEdit window.
    Message,
    /// The clipboard and Ctrl+V.
    Paste,
}
/// A captured selection, kept on this thread.
#[derive(Clone)]
pub(super) struct Held {
    pub element: IUIAutomationElement,
    pub pattern: IUIAutomationTextPattern,
    pub range: IUIAutomationTextRange,
    /// The foreground window when the selection was captured.
    pub src: HWND,
    /// The window nearest the field, for `EM_REPLACESEL`.
    pub window: HWND,
    pub rung: Rung,
    pub before: String,
    pub after: String,
    /// The app's own copy of the original, once an edit needed its formatting: Undo pastes it.
    pub copied: Option<Arc<super::clipboard::Saved>>,
}
pub(super) struct Worker {
    pub uia: IUIAutomation,
    held: HashMap<u64, Held>,
    order: VecDeque<u64>,
    next: u64,
}
impl Worker {
    fn new() -> Option<Self> {
        // SAFETY: COM is initialized for this (MTA) thread before the worker is made.
        let uia: IUIAutomation = unsafe {
            CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)
                .or_else(|_| CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER))
                .ok()?
        };
        // A hung provider fails within a second instead of the default minutes.
        if let Ok(u2) = uia.cast::<IUIAutomation2>() {
            unsafe {
                let _ = u2.SetConnectionTimeout(1000);
                let _ = u2.SetTransactionTimeout(1000);
            }
        }
        Some(Self {
            uia,
            held: HashMap::new(),
            order: VecDeque::new(),
            next: 1,
        })
    }
    pub fn keep(&mut self, held: Held) -> u64 {
        let id = self.next;
        self.next += 1;
        self.held.insert(id, held);
        self.order.push_back(id);
        while self.order.len() > KEPT {
            if let Some(old) = self.order.pop_front() {
                self.held.remove(&old);
            }
        }
        id
    }
    pub fn get(&self, id: u64) -> Option<&Held> {
        self.held.get(&id)
    }
    /// Keeps the app's own copy of a selection's original.
    pub fn note_copy(&mut self, id: u64, copied: Arc<super::clipboard::Saved>) {
        if let Some(h) = self.held.get_mut(&id) {
            h.copied = Some(copied)
        }
    }
    fn forget(&mut self, id: u64) {
        self.held.remove(&id);
        self.order.retain(|i| *i != id);
    }
}

type Job = Box<dyn FnOnce(Option<&mut Worker>) + Send>;
static JOBS: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
static EPOCH: OnceLock<Instant> = OnceLock::new();
/// When the running job started, in milliseconds after `EPOCH` plus one; zero when idle.
static RUNNING: AtomicU64 = AtomicU64::new(0);

fn now() -> u64 {
    EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64 + 1
}
fn jobs() -> Option<&'static mpsc::Sender<Job>> {
    if let Some(s) = JOBS.get() {
        return Some(s);
    }
    let (tx, rx) = mpsc::channel::<Job>();
    let started = std::thread::Builder::new()
        .name("wheelai-uia".into())
        .spawn(move || {
            // SAFETY: this thread joins the MTA once and never leaves it.
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            let mut worker = if com { Worker::new() } else { None };
            for job in rx {
                RUNNING.store(now(), Ordering::Release);
                job(worker.as_mut());
                RUNNING.store(0, Ordering::Release);
            }
        })
        .is_ok();
    if !started {
        return None;
    }
    // Another thread may have raced us; its sender wins and ours closes, ending our thread.
    let _ = JOBS.set(tx);
    JOBS.get()
}
/// Whether the worker is held up by an app that stopped answering.
pub(super) fn stuck() -> bool {
    let at = RUNNING.load(Ordering::Acquire);
    at != 0 && now().saturating_sub(at) > STUCK.as_millis() as u64
}
fn post(job: Job) -> bool {
    jobs().is_some_and(|s| s.send(job).is_ok())
}
/// Runs `f` on the worker and waits at most `wait` for its answer.
pub(super) fn run<T: Send + 'static>(
    wait: Duration,
    f: impl FnOnce(&mut Worker) -> Check<T> + Send + 'static,
) -> Check<T> {
    run_until(wait, Arc::new(AtomicBool::new(false)), move |w, _| f(w))
}
/// As `run`, and sets `gone` when the caller stops waiting, so the job never acts afterwards.
pub(super) fn run_until<T: Send + 'static>(
    wait: Duration,
    gone: Arc<AtomicBool>,
    f: impl FnOnce(&mut Worker, &AtomicBool) -> Check<T> + Send + 'static,
) -> Check<T> {
    if stuck() {
        return Err(BUSY);
    }
    let (tx, rx) = mpsc::sync_channel(1);
    let flag = gone.clone();
    let job: Job = Box::new(move |w| {
        let answer = match w {
            _ if flag.load(Ordering::Acquire) => Err(BUSY),
            Some(w) => f(w, &flag),
            None => Err(UNAVAILABLE),
        };
        let _ = tx.send(answer);
    });
    if !post(job) {
        return Err(UNAVAILABLE);
    }
    let answer = rx.recv_timeout(wait);
    gone.store(true, Ordering::Release);
    answer.unwrap_or(Err(BUSY))
}
/// Runs `f` on the worker without waiting for it.
pub(super) fn spawn(f: impl FnOnce(&mut Worker) + Send + 'static) -> bool {
    post(Box::new(move |w| {
        if let Some(w) = w {
            f(w)
        }
    }))
}
/// Lets go of a selection nobody holds any more.
pub(super) fn forget(id: u64) {
    post(Box::new(move |w| {
        if let Some(w) = w {
            w.forget(id)
        }
    }));
}
