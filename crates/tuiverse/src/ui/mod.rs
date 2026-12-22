//! Full-screen interface: event loop and terminal ownership.
//!
//! [`state`] decides, without touching the terminal; [`view`] draws. No thread
//! reads the keyboard: while an application runs, all keys are for it.

mod dashboard;
mod input;
mod keys;
mod state;
mod theme;
mod view;

use std::{
    io::{self, BufRead, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::Duration,
};

use ratatui::{
    DefaultTerminal,
    crossterm::{
        cursor::Show,
        event::{self, DisableBracketedPaste, EnableBracketedPaste, Event, KeyEventKind},
        execute,
        terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
    },
    layout::Position,
};
use rustix::termios::{OptionalActions, QueueSelector, Termios, tcflush, tcgetattr, tcsetattr};
use rustix::{
    event::{PollFd, PollFlags, poll},
    io::Errno,
};
use signal_hook::{
    consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM},
    flag,
};
use std::os::unix::process::ExitStatusExt;
use tuiverse_core::{
    adapter::Plan,
    store::{Announced, History, Library, Snapshot, Updates},
    text::printable,
};

use crate::{
    engine::{Engine, Hit, Result, Scan},
    lang::{Text, pair, t},
    launch::{self, Outcome},
};
use keys::Keymap;
use state::{Action, Change, State};
use theme::Theme;

/// Shorter than this, output was probably meant to be read.
const BRIEF: Duration = Duration::from_secs(1);

/// Mistakes in the settings only the interface uses.
pub fn check_config(engine: &Engine) -> Result<()> {
    Theme::new(engine.lang, &engine.config)?;
    Keymap::new(engine.lang, &engine.config.keys).map(|_| ())
}

pub fn run(engine: Engine) -> Result<()> {
    let library = Library::load(&engine.dirs).map_err(|e| e.to_string())?;
    let engine = Arc::new(engine);
    let mut state = State::new(
        engine.lang,
        History::load(&engine.dirs),
        Updates::load(&engine.dirs),
    );
    if let Some(m) = engine.system() {
        state.system = m.id();
    }
    state.keys = Keymap::new(engine.lang, &engine.config.keys)?;
    let theme = Theme::new(engine.lang, &engine.config)?;
    state.choices.clone_from(&library.apps);
    state.set_catalog(&engine);
    if let Some(snapshot) = Snapshot::load(&engine.dirs) {
        let mut apps = snapshot.applications;
        for a in &mut apps {
            let c = library.apps.get(&a.id.to_string());
            a.favorite = c.is_some_and(|c| c.favorite);
            a.hidden = c.is_some_and(|c| c.hidden);
        }
        state.set_apps(apps, &engine);
    }
    let error = |e: io::Error| e.to_string();
    let signals = Signals::register().map_err(error)?;
    watch_window(signals.stop.clone());
    let mut screen = Screen::enter().map_err(error)?;
    event_loop(&engine, &mut state, &theme, &signals, &mut screen).map_err(error)
}

fn event_loop(
    engine: &Arc<Engine>,
    state: &mut State,
    theme: &Theme,
    signals: &Signals,
    screen: &mut Screen,
) -> io::Result<()> {
    let mut scan = Some(start(engine, scan_all));
    let mut search: Option<Receiver<Hits>> = None;
    let mut check: Option<Receiver<Checks>> = None;
    let mut plan: Option<Receiver<Result<Plan>>> = None;
    let mut upstream: Option<Receiver<(String, Result<Announced>)>> = None;
    state.scanning = true;
    let mut dirty = true;
    loop {
        if let Some(result) = scan.as_ref().and_then(finished) {
            scan = None;
            state.scanning = false;
            dirty = true;
            match result.and_then(|r| r) {
                Ok(s) => {
                    state.set_apps(s.inventory.applications, engine);
                    if let Some(w) = s.warnings.first() {
                        state.message = Some(w.clone());
                    }
                }
                Err(e) => state.message = Some(e),
            }
        }
        if let Some(result) = search.as_ref().and_then(finished) {
            search = None;
            dirty = true;
            let (hits, notices) = result.unwrap_or_else(|e| (Vec::new(), vec![e]));
            state.set_hits(hits);
            state.message = notices.first().cloned();
        }
        if let Some(result) = check.as_ref().and_then(finished) {
            check = None;
            state.checking = false;
            dirty = true;
            match result.and_then(|r| r) {
                Ok((updates, notices)) => {
                    state.set_updates(updates);
                    state.message = notices.first().cloned();
                }
                Err(e) => state.message = Some(e),
            }
        }
        if let Some(result) = upstream.as_ref().and_then(finished) {
            upstream = None;
            state.asking = false;
            dirty = true;
            match result {
                Ok((id, answer)) => state.answered(id, answer),
                Err(e) => state.message = Some(e),
            }
        }
        if let Some(result) = plan.as_ref().and_then(finished) {
            plan = None;
            dirty = true;
            state.planned(result.and_then(|r| r));
        }
        if signals.stop.load(Ordering::Relaxed) || signals.interrupt.load(Ordering::Relaxed) {
            return Ok(());
        }
        if dirty {
            screen.terminal.draw(|f| view::draw(f, state, theme))?;
            dirty = false;
        }
        // Also how often a finished scan and signals are noticed.
        let busy = scan.is_some()
            || search.is_some()
            || check.is_some()
            || plan.is_some()
            || upstream.is_some();
        let wait = if busy { 50 } else { 250 };
        if !event::poll(Duration::from_millis(wait))? {
            continue;
        }
        dirty = true;
        let action = match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => state.key(key),
            Event::Paste(text) => state.paste(&text),
            _ => Action::None,
        };
        match action {
            Action::None => {}
            Action::Quit => return Ok(()),
            Action::Suspend => {
                screen.leave()?;
                launch::suspend_self();
                screen.resume()?;
            }
            Action::Rescan => {
                if scan.is_none() {
                    scan = Some(start(engine, scan_all));
                    state.scanning = true;
                }
            }
            Action::Search(text) => {
                state.online.asked = Some(text.clone());
                state.online.hits.clear();
                state.online.running = true;
                // An earlier search still running is simply forgotten.
                search = Some(start(engine, move |e| e.search(&text)));
            }
            Action::CheckUpdates => {
                if check.is_none() {
                    check = Some(start(engine, Engine::check_updates));
                    state.checking = true;
                }
            }
            Action::Dashboard => {
                let lines = dashboard::lines(engine, state);
                state.popup = Some(state::Popup::Dashboard(lines));
            }
            // An earlier plan still being prepared is forgotten.
            Action::Plan(operation) => {
                plan = Some(start(engine, move |e| e.plan(&operation)));
            }
            Action::PlanEntry(id) => {
                plan = Some(start(engine, move |e| e.plan_entry(&id)));
            }
            Action::Upstream(id) => {
                if upstream.is_none() {
                    state.asking = true;
                    upstream = Some(start(engine, move |e| {
                        let answer = e.upstream(&id);
                        (id, answer)
                    }));
                }
            }
            Action::Perform(plan) => {
                screen.leave()?;
                let result = engine.perform(&plan);
                if result.as_ref().is_ok_and(|o| o.status.success()) {
                    state.performed(&plan);
                }
                screen.recover(result.as_ref().is_ok_and(|o| o.status.signal().is_some()))?;
                signals.interrupt.store(false, Ordering::Relaxed);
                if !signals.stop.load(Ordering::Relaxed) {
                    // There is always something to read here.
                    report_end(engine, &plan.command[0], result, true)?;
                }
                screen.resume()?;
                // What was installed may have changed, even after a failure.
                scan = Some(start(engine, scan_all));
                state.scanning = true;
            }
            Action::Change(id, change) => {
                let rescan = matches!(change, Change::Interface(_));
                match engine.choose(&id, |c| change.apply(c)) {
                    Ok(()) => state.apply(&id, change),
                    Err(e) => state.message = Some(e),
                }
                if rescan {
                    // Only a scan knows what `automatic` gives. One already
                    // running may have read the old choice: replace it.
                    scan = Some(start(engine, scan_all));
                    state.scanning = true;
                }
            }
            Action::Run(id, request) => {
                match engine.record(&id, &request.program) {
                    Ok(l) => state.launched(&l),
                    Err(e) => state.message = Some(e.to_string()),
                }
                screen.leave()?;
                let result = launch::run(&request);
                screen.recover(result.as_ref().is_ok_and(|o| o.status.signal().is_some()))?;
                signals.interrupt.store(false, Ordering::Relaxed);
                if !signals.stop.load(Ordering::Relaxed) {
                    let program = request.program.display().to_string();
                    report_end(engine, &program, result, false)?;
                }
                screen.resume()?;
            }
        }
    }
}

/// Ends the program once the window is closed. Crossterm would read from it
/// forever, at full speed. Nothing is consumed here: only the hang-up is awaited.
fn watch_window(stop: Arc<AtomicBool>) {
    thread::spawn(move || {
        let stdin = io::stdin();
        loop {
            let mut fds = [PollFd::new(&stdin, PollFlags::empty())];
            match poll(&mut fds, None) {
                Ok(_) => break,
                Err(Errno::INTR) => {}
                Err(_) => return,
            }
        }
        stop.store(true, Ordering::Relaxed);
        // Time to finish normally, for instance to save a choice.
        thread::sleep(Duration::from_millis(500));
        std::process::exit(128 + SIGHUP);
    });
}

/// Leaves output on the screen when there is probably something to read.
fn report_end(
    engine: &Engine,
    program: &str,
    result: io::Result<Outcome>,
    always: bool,
) -> io::Result<()> {
    let l = engine.lang;
    let text = match result {
        Ok(o) if !always && o.status.success() && o.duration >= BRIEF => return Ok(()),
        Ok(o) => match (o.status.code(), o.status.signal()) {
            (Some(0), _) => None,
            (Some(code), _) => Some(pair(l, t(l, Text::Exited), code)),
            (_, Some(signal)) => Some(format!("{} {signal}", t(l, Text::Killed))),
            _ => None,
        },
        Err(e) => Some(pair(l, t(l, Text::LaunchFailed), e)),
    };
    let mut out = io::stdout().lock();
    writeln!(out)?;
    if let Some(text) = text {
        writeln!(out, "{} – {text}", printable(program))?;
    }
    write!(out, "{}", t(l, Text::PressEnter))?;
    out.flush()?;
    io::stdin().lock().read_line(&mut String::new())?;
    Ok(())
}

type Hits = (Vec<Hit>, Vec<String>);
type Checks = Result<(Updates, Vec<String>)>;

fn scan_all(engine: &Engine) -> Result<Scan> {
    engine.scan(true)
}

fn start<T: Send + 'static>(
    engine: &Arc<Engine>,
    work: impl FnOnce(&Engine) -> T + Send + 'static,
) -> Receiver<T> {
    let (tx, rx) = mpsc::channel();
    let engine = engine.clone();
    thread::spawn(move || {
        // The receiver is gone when the interface no longer wants this result.
        let _ = tx.send(work(&engine));
    });
    rx
}

fn finished<T>(rx: &Receiver<T>) -> Option<Result<T>> {
    match rx.try_recv() {
        Ok(result) => Some(Ok(result)),
        Err(TryRecvError::Empty) => None,
        Err(TryRecvError::Disconnected) => Some(Err("internal error".into())),
    }
}

/// Handlers, unlike ignored signals, are not inherited by the programs we start.
struct Signals {
    stop: Arc<AtomicBool>,
    /// Typed on the terminal while an application runs, meant for it.
    interrupt: Arc<AtomicBool>,
}

impl Signals {
    fn register() -> io::Result<Self> {
        let s = Self {
            stop: Arc::default(),
            interrupt: Arc::default(),
        };
        for signal in [SIGTERM, SIGHUP] {
            flag::register(signal, s.stop.clone())?;
        }
        for signal in [SIGINT, SIGQUIT] {
            flag::register(signal, s.interrupt.clone())?;
        }
        Ok(s)
    }
}

/// Owns the terminal; gives it back when dropped, whatever the reason.
struct Screen {
    terminal: DefaultTerminal,
    /// State found at startup, in which applications are started too.
    original: Termios,
}

impl Screen {
    fn enter() -> io::Result<Self> {
        let original = tcgetattr(io::stdin())?;
        // Also installs a panic hook that restores the terminal.
        let terminal = ratatui::try_init()?;
        execute!(io::stdout(), EnableBracketedPaste)?;
        Ok(Self { terminal, original })
    }

    fn leave(&mut self) -> io::Result<()> {
        disable_raw_mode()?;
        execute!(
            io::stdout(),
            DisableBracketedPaste,
            LeaveAlternateScreen,
            Show
        )?;
        tcsetattr(io::stdin(), OptionalActions::Now, &self.original)?;
        Ok(())
    }

    /// Repairs what an application may have left behind.
    fn recover(&self, killed: bool) -> io::Result<()> {
        tcsetattr(io::stdin(), OptionalActions::Now, &self.original)?;
        // Late answers from the terminal and keys typed too much.
        tcflush(io::stdin(), QueueSelector::IFlush)?;
        let mut out = io::stdout().lock();
        if killed {
            out.write_all(b"\x1b[?1049l")?;
        }
        // Mouse, focus and paste reports, key modes, attributes, cursor.
        out.write_all(
            b"\x1b[?1000l\x1b[?1002l\x1b[?1003l\x1b[?1004l\x1b[?1005l\x1b[?1006l\x1b[?1015l\
              \x1b[?2004l\x1b[?1l\x1b>\x1b[=0u\x1b[0m\x1b[?25h",
        )?;
        out.flush()
    }

    fn resume(&mut self) -> io::Result<()> {
        enable_raw_mode()?;
        execute!(io::stdout(), EnterAlternateScreen, EnableBracketedPaste)?;
        // `clear` asks the terminal for the cursor position, and fails when the
        // answer is late. This clears as well, without a question.
        let size = self.terminal.size()?;
        self.terminal.resize((Position::ORIGIN, size).into())
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = self.leave();
    }
}
