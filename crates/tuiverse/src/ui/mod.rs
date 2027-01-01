//! Full-screen interface: event loop and terminal ownership.
//!
//! [`state`] decides, without touching the terminal; [`view`] draws. No thread
//! reads the keyboard: while an application runs, all keys are for it.

mod dashboard;
mod input;
mod keys;
mod motion;
mod sky;
mod state;
mod theme;
mod view;

use std::{
    env,
    io::{self, BufRead, Write},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::{Duration, Instant},
};

use ratatui::{
    DefaultTerminal,
    crossterm::{
        cursor::Show,
        event::{
            self, DisableBracketedPaste, DisableFocusChange, EnableBracketedPaste,
            EnableFocusChange, Event, KeyEventKind,
        },
        execute,
        style::Print,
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
    store::{Announced, Downloaded, History, Library, Snapshot, Updates},
    text::printable,
};

use crate::{
    copies::Copies,
    desktop::{self, Menu},
    engine::{Engine, Hit, Result, Scan},
    launch::{self, Outcome, Request},
    own::{Own, VERSION},
    report,
    words::{Text, pair, t},
};
use keys::Keymap;
use motion::Motion;
use state::{Action, Change, State};
use theme::Theme;

/// Shorter than this, output was probably meant to be read.
const BRIEF: Duration = Duration::from_secs(1);

/// Clicks and the wheel. Crossterm would also ask for every movement.
const MOUSE_ON: &str = "\x1b[?1000h\x1b[?1006h";
const MOUSE_OFF: &str = "\x1b[?1006l\x1b[?1000l";

/// Mistakes in the settings only the interface uses.
pub fn check_config(engine: &Engine) -> Result<()> {
    Theme::new(&engine.config)?;
    Keymap::new(&engine.config.keys).map(|_| ())
}

pub fn run(engine: Engine) -> Result<()> {
    let library = Library::load(&engine.dirs).map_err(|e| e.to_string())?;
    let engine = Arc::new(engine);
    let mut state = State::new(History::load(&engine.dirs), Updates::load(&engine.dirs));
    if let Some(m) = engine.system() {
        state.system = m.id();
    }
    let far = env::var_os("SSH_CONNECTION").is_some() || env::var_os("SSH_TTY").is_some();
    state.motion = Motion::new(engine.config.animations.unwrap_or(!far));
    state.keys = Keymap::new(&engine.config.keys)?;
    let theme = Theme::new(&engine.config)?;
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
    if let Some(copies) = Copies::to_tell(&engine) {
        state.popup = Some(state::Popup::Copies(Box::new(copies)));
    } else if let Some(menu) = Menu::new(&engine.dirs).filter(|m| m.is_useful(&engine.dirs)) {
        state.popup = Some(state::Popup::Menu {
            copies: menu.copies(),
            replaces: menu.copies() && menu.program.exists(),
        });
    } else if engine.catalog_updates().is_none() {
        state.popup = Some(state::Popup::Catalog);
    }
    let error = |e: io::Error| e.to_string();
    let signals = Signals::register().map_err(error)?;
    watch_window(signals.stop.clone());
    let mut screen = Screen::enter(engine.config.mouse).map_err(error)?;
    event_loop(&engine, &mut state, &theme, &signals, &mut screen).map_err(error)
}

fn event_loop(
    engine: &Arc<Engine>,
    state: &mut State,
    theme: &Theme,
    signals: &Signals,
    screen: &mut Screen,
) -> io::Result<()> {
    // Replaced by one with the new catalog, once downloaded.
    let engine = &mut engine.clone();
    let mut scan = Some(start(engine, scan_all));
    // Every day without a word, unless something changed. On demand, tells all.
    let mut told = false;
    let daily = engine.catalog_updates() == Some(true) && engine.catalog_is_old();
    let mut catalog = daily.then(|| start(engine, Engine::refresh_catalog));
    state.refreshing = daily;
    let mut search: Option<Receiver<Hits>> = None;
    let mut check: Option<Receiver<Checks>> = None;
    let mut plan: Option<Receiver<Result<Plan>>> = None;
    let mut upstream: Option<Receiver<(String, Result<Announced>)>> = None;
    state.scanning = true;
    let mut dirty = true;
    let mut drawn = Instant::now();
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
        // Not under an open window: it may be about an entry that changes.
        if state.popup.is_none()
            && let Some(result) = catalog.as_ref().and_then(finished)
        {
            catalog = None;
            state.refreshing = false;
            dirty = true;
            match result.and_then(|r| r) {
                Ok(new) => {
                    if new.is_some() {
                        *engine = Arc::new(engine.renewed());
                        state.renew_catalog(engine);
                        // One already running knows the old catalog only.
                        scan = Some(start(engine, scan_all));
                        state.scanning = true;
                    }
                    if told || new.as_ref().is_some_and(|n| !n.is_empty()) {
                        let total = engine.catalog.offered().count();
                        state.success = Some(report::refreshed(new.as_deref(), total));
                    }
                }
                Err(e) if told => state.message = Some(e),
                Err(_) => {}
            }
            told = false;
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
            drawn = Instant::now();
        }
        // Also how often a finished scan and signals are noticed.
        let busy = scan.is_some()
            || search.is_some()
            || check.is_some()
            || plan.is_some()
            || upstream.is_some()
            || catalog.is_some();
        let wait = Duration::from_millis(if busy { 50 } else { 250 });
        let next = state.motion.next();
        if !event::poll(next.map_or(wait, |n| n.min(wait)))? {
            dirty = next.is_some_and(|n| drawn.elapsed() >= n);
            continue;
        }
        dirty = true;
        state.motion.touch();
        let action = match event::read()? {
            Event::Key(key) if key.kind != KeyEventKind::Release => state.key(key),
            Event::Mouse(event) => state.mouse(event),
            Event::Paste(text) => state.paste(&text),
            Event::FocusLost => {
                state.motion.focused = false;
                Action::None
            }
            Event::FocusGained => {
                state.motion.focused = true;
                Action::None
            }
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
                // An earlier search still running is simply forgotten.
                search = Some(start(engine, move |e| e.search(&text)));
            }
            Action::CheckUpdates => {
                if check.is_none() {
                    let waiting = state.waiting.clone();
                    check = Some(start(engine, move |e| e.check_updates(&waiting)));
                    state.checking = true;
                }
            }
            Action::Menu(yes) => {
                let done = match Menu::new(&engine.dirs) {
                    Some(menu) if yes => menu.add().map(drop),
                    _ => desktop::refuse(&engine.dirs),
                };
                match done {
                    Ok(()) if yes => state.success = Some(t(Text::MenuDone).into()),
                    Ok(()) => {}
                    Err(e) => state.message = Some(e.to_string()),
                }
                if engine.catalog_updates().is_none() {
                    state.popup = Some(state::Popup::Catalog);
                }
            }
            Action::RefreshCatalog => match engine.catalog_updates() {
                Some(true) if catalog.is_none() => {
                    told = true;
                    catalog = Some(start(engine, Engine::refresh_catalog));
                    state.refreshing = true;
                }
                Some(true) => told = true,
                // Refused in the settings, or impossible here.
                Some(false) if !engine.may_ask_catalog() => {
                    if scan.is_none() {
                        scan = Some(start(engine, scan_all));
                        state.scanning = true;
                    }
                }
                _ => state.popup = Some(state::Popup::Catalog),
            },
            Action::CatalogUpdates(yes) => {
                if let Err(e) = Downloaded::want(&engine.dirs, yes) {
                    state.message = Some(e.to_string());
                }
                if yes && catalog.is_none() {
                    told = true;
                    catalog = Some(start(engine, Engine::refresh_catalog));
                    state.refreshing = true;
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
                let done = result.as_ref().is_ok_and(|o| o.status.success());
                if done {
                    state.performed(&plan);
                }
                screen.recover(result.as_ref().is_ok_and(|o| o.status.signal().is_some()))?;
                signals.interrupt.store(false, Ordering::Relaxed);
                if !signals.stop.load(Ordering::Relaxed) {
                    // There is always something to read here.
                    report_end(&plan.command[0], result, true)?;
                }
                screen.resume()?;
                if done {
                    state.succeeded(&plan);
                }
                // What was installed may have changed, even after a failure.
                scan = Some(start(engine, scan_all));
                state.scanning = true;
            }
            Action::PrepareOwn => match Own::prepare(engine) {
                Ok(own) => state.popup = Some(state::Popup::Own(Box::new(own))),
                Err(e) => state.message = Some(e),
            },
            Action::Copies(copies, yes) => {
                let done = match yes {
                    true => copies.delete(engine),
                    false => copies.keep(&engine.dirs).map_err(|e| e.to_string()),
                };
                match done {
                    Ok(()) if yes && copies.new.version != VERSION => {
                        // This program is the one deleted: the other takes over.
                        screen.leave()?;
                        let why = launch::replace(&Request::plain(&copies.new.path));
                        screen.resume()?;
                        state.message = Some(why);
                    }
                    Ok(()) if yes => state.success = Some(t(Text::CopiesDeleted).into()),
                    Ok(()) => {}
                    Err(e) => state.message = Some(e),
                }
                // There may be a third one.
                if let Some(copies) = Copies::to_tell(engine).filter(|_| yes) {
                    state.popup = Some(state::Popup::Copies(Box::new(copies)));
                } else if engine.catalog_updates().is_none() {
                    state.popup = Some(state::Popup::Catalog);
                }
            }
            Action::UpdateOwn(own) => {
                screen.leave()?;
                let mut result = own.perform(engine);
                if result.is_ok() {
                    // Only returns if the new version does not start.
                    result = Err(launch::replace(&Request::plain(&own.program)));
                }
                screen.recover(false)?;
                signals.interrupt.store(false, Ordering::Relaxed);
                if let Err(e) = result
                    && !signals.stop.load(Ordering::Relaxed)
                {
                    wait_enter(&pair(t(Text::OwnFailed), printable(&e)))?;
                }
                screen.resume()?;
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
                    report_end(&program, result, false)?;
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
fn report_end(program: &str, result: io::Result<Outcome>, always: bool) -> io::Result<()> {
    let text = match result {
        Ok(o) if !always && o.status.success() && o.duration >= BRIEF => return Ok(()),
        Ok(o) => match (o.status.code(), o.status.signal()) {
            (Some(0), _) => None,
            (Some(code), _) => Some(pair(t(Text::Exited), code)),
            (_, Some(signal)) => Some(format!("{} {signal}", t(Text::Killed))),
            _ => None,
        },
        Err(e) => Some(pair(t(Text::LaunchFailed), e)),
    };
    let text = text.map(|text| format!("{} – {text}", printable(program)));
    wait_enter(&text.unwrap_or_default())
}

fn wait_enter(text: &str) -> io::Result<()> {
    let mut out = io::stdout().lock();
    writeln!(out)?;
    if !text.is_empty() {
        writeln!(out, "{text}")?;
    }
    write!(out, "{}", t(Text::PressEnter))?;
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
    mouse: bool,
}

impl Screen {
    fn enter(mouse: bool) -> io::Result<Self> {
        let original = tcgetattr(io::stdin())?;
        // Also installs a panic hook that restores the terminal.
        let terminal = ratatui::try_init()?;
        let screen = Self {
            terminal,
            original,
            mouse,
        };
        screen.listen()?;
        Ok(screen)
    }

    /// Asks the terminal to tell more than keys.
    fn listen(&self) -> io::Result<()> {
        execute!(io::stdout(), EnableBracketedPaste, EnableFocusChange)?;
        if self.mouse {
            execute!(io::stdout(), Print(MOUSE_ON))?;
        }
        Ok(())
    }

    fn leave(&mut self) -> io::Result<()> {
        disable_raw_mode()?;
        execute!(
            io::stdout(),
            Print(MOUSE_OFF),
            DisableFocusChange,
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
        execute!(io::stdout(), EnterAlternateScreen)?;
        self.listen()?;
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
