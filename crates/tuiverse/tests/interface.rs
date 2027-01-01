//! Drives the real binary in a pseudo-terminal, with programs written here.

use std::{
    fs,
    io::{Read, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

const BIN: &str = env!("CARGO_BIN_EXE_tuiverse");

/// A home and a `PATH` of their own: nothing of the host is seen or changed.
struct Sandbox(tempfile::TempDir);

impl Sandbox {
    fn new() -> Self {
        let s = Self(tempfile::tempdir().unwrap());
        fs::create_dir_all(s.path("bin")).unwrap();
        fs::create_dir_all(s.path("config/tuiverse")).unwrap();
        fs::write(
            s.path("config/tuiverse/config.toml"),
            "standard_paths = false\ncatalog_updates = false\n",
        )
        .unwrap();
        s
    }

    fn path(&self, p: &str) -> PathBuf {
        self.0.path().canonicalize().unwrap().join(p)
    }

    fn env(&self) -> Vec<(&'static str, String)> {
        let p = |n: &str| self.path(n).display().to_string();
        vec![
            ("HOME", p("")),
            ("PATH", p("bin")),
            ("TERM", "xterm-256color".into()),
            ("XDG_CONFIG_HOME", p("config")),
            ("XDG_DATA_HOME", p("data")),
            ("XDG_DATA_DIRS", p("none")),
            ("XDG_CACHE_HOME", p("cache")),
            ("XDG_STATE_HOME", p("state")),
            ("OUT", p("out")),
        ]
    }

    fn cli(&self, args: &[&str]) -> std::process::Output {
        let mut c = Command::new(BIN);
        c.args(args).env_clear().envs(self.env()).output().unwrap()
    }

    /// Copies a program. A file this process has open for writing could be
    /// inherited by what another test starts, and Linux would refuse to run it
    /// ("Text file busy"): `cp` has it open instead.
    fn copy(&self, from: &Path, to: &Path) {
        let done = Command::new("cp").arg("-p").args([from, to]).status();
        assert!(done.unwrap().success());
    }

    fn script(&self, path: &Path, body: &str) {
        let draft = path.with_extension("draft");
        fs::write(&draft, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&draft, fs::Permissions::from_mode(0o755)).unwrap();
        self.copy(&draft, path);
        fs::remove_file(draft).unwrap();
    }

    /// Adds a script, declared as a terminal application.
    fn program(&self, name: &str, body: &str) {
        let path = self.path("bin").join(name);
        self.script(&path, body);
        let out = self.cli(&["add", path.to_str().unwrap()]);
        assert!(out.status.success(), "{out:?}");
    }

    fn out(&self) -> String {
        fs::read_to_string(self.path("out")).unwrap_or_default()
    }

    fn open(&self) -> Session {
        self.start(&[BIN])
    }

    fn start(&self, command: &[&str]) -> Session {
        let size = PtySize {
            rows: 24,
            cols: 90,
            pixel_width: 0,
            pixel_height: 0,
        };
        let pty = native_pty_system().openpty(size).unwrap();
        let mut c = CommandBuilder::new(command[0]);
        c.args(&command[1..]);
        c.env_clear();
        c.cwd(self.path(""));
        for (k, v) in self.env() {
            c.env(k, v);
        }
        let child = pty.slave.spawn_command(c).unwrap();
        let screen = Arc::new(Mutex::new(vt100::Parser::new(24, 90, 0)));
        let mut reader = pty.master.try_clone_reader().unwrap();
        let parser = screen.clone();
        thread::spawn(move || {
            let mut buffer = [0; 4096];
            while let Ok(n @ 1..) = reader.read(&mut buffer) {
                parser.lock().unwrap().process(&buffer[..n]);
            }
        });
        let writer = pty.master.take_writer().unwrap();
        // The slave stays open so that the terminal can be examined afterwards.
        Session {
            child,
            screen,
            writer,
            master: pty.master,
            _slave: pty.slave,
        }
    }
}

struct Session {
    child: Box<dyn Child + Send + Sync>,
    screen: Arc<Mutex<vt100::Parser>>,
    writer: Box<dyn Write + Send>,
    master: Box<dyn MasterPty + Send>,
    _slave: Box<dyn portable_pty::SlavePty + Send>,
}

impl Session {
    fn text(&self) -> String {
        self.screen.lock().unwrap().screen().contents()
    }

    /// `f` must release the screen before it returns.
    fn wait(&self, what: &str, f: impl Fn() -> bool) {
        let end = Instant::now() + Duration::from_secs(10);
        while !f() {
            assert!(Instant::now() < end, "timeout: {what}\n{}", self.text());
            thread::sleep(Duration::from_millis(10));
        }
    }

    fn see(&self, text: &str) {
        self.wait(text, || self.text().contains(text));
    }

    fn ready(&self) {
        self.wait("interface", || {
            let text = self.text();
            text.contains("Enter Open") && !text.contains("Looking for apps")
        });
    }

    fn send(&mut self, keys: &str) {
        self.writer.write_all(keys.as_bytes()).unwrap();
        self.writer.flush().unwrap();
    }

    /// Presses the left button on the first place with this text.
    fn click(&mut self, text: &str) {
        // The screen may have been read in the middle of an image.
        self.see(text);
        let screen = self.text();
        let mut lines = screen.lines().enumerate();
        let found = lines.find_map(|(y, l)| Some((l[..l.find(text)?].chars().count(), y)));
        let (x, y) = found.unwrap_or_else(|| panic!("no {text}\n{screen}"));
        let (x, y) = (x + 1, y + 1);
        self.send(&format!("\x1b[<0;{x};{y}M\x1b[<0;{x};{y}m"));
    }

    fn end(&mut self) {
        let end = Instant::now() + Duration::from_secs(10);
        while self.child.try_wait().unwrap().is_none() {
            assert!(Instant::now() < end, "still running\n{}", self.text());
            thread::sleep(Duration::from_millis(10));
        }
        self.wait("normal screen", || !self.alternate());
        self.assert_clean();
    }

    fn alternate(&self) -> bool {
        self.screen.lock().unwrap().screen().alternate_screen()
    }

    /// Terminal as a shell expects to find it.
    fn assert_clean(&self) {
        let t = self.master.get_termios().unwrap();
        let flags = format!("{:?}", t.local_flags);
        assert!(
            flags.contains("ICANON") && flags.contains("ECHO"),
            "{flags}"
        );
        // Its last output may still be on the way.
        self.wait("clean screen", || {
            let p = self.screen.lock().unwrap();
            let s = p.screen();
            let modes = s.hide_cursor() || s.bracketed_paste() || s.application_cursor();
            !modes && s.mouse_protocol_mode() == vt100::MouseProtocolMode::None
        });
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

fn signal(pid: u32, name: &str) {
    let ok = Command::new("kill").args([name, &pid.to_string()]).status();
    assert!(ok.unwrap().success());
}

#[test]
fn search_launch_and_come_back() {
    let s = Sandbox::new();
    // Reads a key itself: the interface must not steal it.
    s.program(
        "alpha",
        "/usr/bin/stty -a >$OUT; echo ALPHA; read x; echo \"got=$x pwd=$PWD\" >>$OUT; exit 3",
    );
    s.program("beta", "echo BETA");
    let mut t = s.open();
    t.ready();
    t.see("beta");
    t.send("/alp\r");
    t.see("ALPHA");
    assert!(!t.alternate());
    t.send("qxz\r");
    t.see("exit code: 3");
    let out = s.out();
    assert!(out.contains("got=qxz"), "{out}");
    assert!(
        out.contains(
            &format!("pwd={}", s.path("").display())
                .trim_end_matches('/')
                .to_owned()
        ),
        "{out}"
    );
    assert!(
        out.contains(" icanon") && out.contains(" echo ") && out.contains("isig"),
        "{out}"
    );
    t.send("\r");
    t.ready_again();
    t.send("q");
    t.end();
    let history = fs::read_to_string(s.path("state/tuiverse/history.jsonl")).unwrap();
    assert!(history.contains("alpha") && history.lines().count() == 1);
}

impl Session {
    fn ready_again(&self) {
        self.wait("interface back", || self.alternate());
        self.see("Enter Open");
    }
}

#[test]
fn quick_output_stays_readable_and_long_runs_return_at_once() {
    let s = Sandbox::new();
    s.program("quick", "echo READ-ME; /usr/bin/sleep 0.2");
    s.program("slow", "/usr/bin/sleep 1.2");
    let mut t = s.open();
    t.ready();
    t.send("/quick\r");
    // The list of results also says "Press Enter".
    t.see("Press Enter to go back");
    t.see("READ-ME");
    t.send("\r");
    t.ready_again();
    t.send("/\x15slow\r");
    t.wait("left", || !t.alternate());
    t.ready_again();
    t.send("q");
    t.end();
}

#[test]
fn terminal_is_repaired_after_a_crash() {
    let s = Sandbox::new();
    s.program(
        "crash",
        "/usr/bin/stty raw -echo; printf '\\033[?1049h\\033[?1000h\\033[?1006h\\033[?2004h\\033[?1h\\033[?25l'; kill -9 $$",
    );
    let mut t = s.open();
    t.ready();
    t.send("/crash\r");
    t.see("ended by signal 9");
    t.assert_clean();
    assert!(!t.alternate());
    t.send("\r");
    t.ready_again();
    t.send("q");
    t.end();
}

#[test]
fn interrupt_is_for_the_application() {
    let s = Sandbox::new();
    s.program(
        "catch",
        "trap 'echo CAUGHT; exit 0' INT; echo UP; while :; do /usr/bin/sleep 0.05; done",
    );
    let mut t = s.open();
    t.ready();
    t.send("/catch\r");
    t.see("UP");
    t.send("\x03");
    t.wait("caught", || t.alternate() || t.text().contains("CAUGHT"));
    // After more than one second, it comes back without asking.
    t.wait("the end", || {
        t.alternate() || t.text().contains("Press Enter")
    });
    if !t.alternate() {
        t.send("\r");
    }
    t.ready_again();
    t.send("\x03");
    t.end();
}

#[test]
fn termination_gives_the_terminal_back() {
    let s = Sandbox::new();
    s.program("alpha", "echo");
    let mut t = s.open();
    t.ready();
    signal(t.child.process_id().unwrap(), "-TERM");
    t.end();
}

#[test]
fn suspend_from_a_shell_and_resume() {
    let s = Sandbox::new();
    s.program(
        "app",
        "echo $$ >$OUT.pid; echo RUNNING; read x; echo \"resumed=$x\" >$OUT; /usr/bin/sleep 1",
    );
    let mut t = s.start(&["/bin/bash", "--norc", "--noprofile", "-i"]);
    t.send(&format!("PS1='$ '; {BIN}\r"));
    t.ready();
    // The interface itself.
    t.send("\x1a");
    // Bash drops what is typed before its prompt.
    let prompt = |t: &Session| t.text().trim_end().ends_with("\n$");
    t.wait("first stop", || t.text().contains("Stopped") && prompt(&t));
    assert!(!t.alternate());
    t.send("fg\r");
    t.ready_again();
    // An application started from it: the shell gets both as one job.
    t.send("/app\r");
    t.see("RUNNING");
    t.send("\x1a");
    t.wait("second stop", || {
        t.text().matches("Stopped").count() == 2 && prompt(&t)
    });
    // The shell may be back before the kernel has stopped the application, which
    // then still takes one key.
    let pid = fs::read_to_string(s.path("out.pid")).unwrap();
    let stat = format!("/proc/{}/stat", pid.trim());
    t.wait("application stopped", || {
        let stat = fs::read_to_string(&stat).unwrap();
        stat.rsplit_once(") ").unwrap().1.starts_with('T')
    });
    t.send("fg\r");
    thread::sleep(Duration::from_millis(200));
    t.send("yes\r");
    t.wait("resumed", || s.out().contains("resumed=yes"));
    t.ready_again();
    t.send("q");
    t.wait("shell", || !t.alternate());
    t.send("exit\r");
    t.end();
}

#[test]
fn launch_command_passes_arguments_untouched() {
    let s = Sandbox::new();
    s.program("args", "printf '%s|' \"$@\"; exit 7");
    let out = s.cli(&["launch", "args", "--json", "$(id)", "a b", "--", ";"]);
    assert_eq!(out.status.code(), Some(7), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "--json|$(id)|a b|--|;|"
    );
    assert!(!s.cli(&["launch", "missing"]).status.success());
}

#[test]
fn favorites_are_shared_with_the_command_line() {
    let s = Sandbox::new();
    s.program("alpha", "echo");
    s.program("beta", "echo");
    let mut t = s.open();
    t.ready();
    t.send("jf");
    t.see("★");
    t.send("q");
    t.end();
    let list = s.cli(&["list", "--json"]);
    let v: serde_json::Value = serde_json::from_slice(&list.stdout).unwrap();
    let favorites: Vec<_> = v["applications"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|a| a["favorite"] == true)
        .map(|a| a["name"].clone())
        .collect();
    assert_eq!(favorites, ["beta"]);
    assert!(s.cli(&["unfavorite", "beta"]).status.success());
}

#[test]
fn without_a_terminal_it_says_so() {
    let s = Sandbox::new();
    let out = s.cli(&[]);
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("needs a terminal"));
    assert!(!Path::new(&s.path("state")).exists());
}

#[test]
fn resizing_redraws() {
    let s = Sandbox::new();
    s.program("alpha", "echo");
    let t = s.open();
    t.ready();
    assert!(!t.text().contains("Files"));
    let size = PtySize {
        rows: 30,
        cols: 120,
        pixel_width: 0,
        pixel_height: 0,
    };
    t.screen.lock().unwrap().screen_mut().set_size(30, 120);
    t.master.resize(size).unwrap();
    t.see("Files");
}

/// No controlling terminal here, so no signal either: the worst case.
#[test]
fn closing_the_window_ends_it() {
    use rustix::{
        pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt},
        termios::{Winsize, tcsetwinsize},
    };
    let s = Sandbox::new();
    let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC).unwrap();
    grantpt(&master).unwrap();
    unlockpt(&master).unwrap();
    let size = Winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    tcsetwinsize(&master, size).unwrap();
    let name = ptsname(&master, Vec::new()).unwrap();
    let slave = fs::File::options()
        .read(true)
        .write(true)
        .open(name.to_str().unwrap())
        .unwrap();
    let mut command = Command::new(BIN);
    command
        .env_clear()
        .envs(s.env())
        .stdin(slave.try_clone().unwrap())
        .stdout(slave.try_clone().unwrap())
        .stderr(slave);
    let mut child = command.spawn().unwrap();
    drop(command);
    let mut master = fs::File::from(master);
    let mut seen = Vec::new();
    while !String::from_utf8_lossy(&seen).contains("Installed") {
        let mut buffer = [0; 4096];
        let n = master.read(&mut buffer).unwrap();
        seen.extend_from_slice(&buffer[..n]);
    }
    drop(master);
    let end = Instant::now() + Duration::from_secs(5);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() > end {
            child.kill().unwrap();
            panic!("still running without a terminal");
        }
        thread::sleep(Duration::from_millis(10));
    }
}

/// Opened with the mouse: no terminal, but a desktop.
#[test]
fn opened_from_a_file_manager() {
    let s = Sandbox::new();
    let file = s.path("downloaded");
    s.copy(Path::new(BIN), &file);
    // It stands for a terminal, and says what it was asked to run.
    let fake = s.path("bin/konsole");
    s.script(&fake, "echo \"$@\" >\"$OUT\"");
    let start = |display: &str| {
        let mut c = Command::new(&file);
        c.env_clear().envs(s.env()).env("DISPLAY", display);
        c.stdin(std::process::Stdio::null()).output().unwrap()
    };
    assert!(!start("").status.success(), "no desktop: no window");
    assert_eq!(s.out(), "");
    assert!(start(":0").status.success());
    assert_eq!(s.out(), format!("-e {}\n", file.display()));

    // In that window, it offers to join the menu.
    let command = ["/usr/bin/env", "DISPLAY=:0", file.to_str().unwrap()];
    let mut w = s.start(&command);
    w.see("applications menu?");
    w.send("\r");
    w.see("is now in your");
    let entry = s.path("data/applications/tuiverse.desktop");
    let copy = s.path(".local/bin/tuiverse");
    let text = fs::read_to_string(&entry).unwrap();
    assert!(text.contains(&format!("Exec=\"{}\"", copy.display())));
    // By its full path: a desktop that is running finds no other.
    let icon = s.path("data/icons/hicolor/256x256/apps/tuiverse.png");
    assert!(text.contains(&format!("\nIcon={}\n", icon.display())));
    assert!(fs::read(&icon).unwrap().starts_with(b"\x89PNG"));
    assert_eq!(fs::read(&copy).unwrap(), fs::read(&file).unwrap());
    assert_ne!(fs::metadata(&copy).unwrap().permissions().mode() & 0o111, 0);
    let out = s.cli(&["menu", "--remove"]);
    assert!(out.status.success() && !entry.exists() && !copy.exists());
    assert!(!icon.exists());
}

/// Installed by `cargo install`, or put there by hand: nothing to copy, but the
/// menu still needs its entry and its icon.
#[test]
fn a_program_of_the_path_joins_the_menu() {
    let s = Sandbox::new();
    let file = s.path("bin/tuiverse");
    s.copy(Path::new(BIN), &file);
    let command = ["/usr/bin/env", "DISPLAY=:0", file.to_str().unwrap()];
    let mut w = s.start(&command);
    w.see("applications menu?");
    assert!(!w.text().contains("copies the program"));
    w.send("\r");
    w.see("is now in your");
    let entry = s.path("data/applications/tuiverse.desktop");
    let text = fs::read_to_string(&entry).unwrap();
    assert!(text.contains(&format!("Exec=\"{}\"", file.display())));
    assert!(
        s.path("data/icons/hicolor/256x256/apps/tuiverse.png")
            .exists()
    );
    assert!(!s.path(".local/bin/tuiverse").exists());
    let out = s.cli(&["menu", "--remove"]);
    assert!(out.status.success() && !entry.exists() && file.exists());
}

/// An AppImage in `~/.local/bin`, then a package: the old one opens first.
#[test]
fn an_old_copy_is_told_and_deleted() {
    let s = Sandbox::new();
    let file = s.path("bin/tuiverse");
    s.copy(Path::new(BIN), &file);
    let old = s.path("old/tuiverse");
    fs::create_dir(s.path("old")).unwrap();
    let body = "\x7fELF Name=TUIverse\ncatalog-1.1.0.json";
    fs::write(&old, body).unwrap();
    let both = format!(
        "PATH={}:{}",
        s.path("old").display(),
        s.path("bin").display()
    );
    let command = ["/usr/bin/env", &both, file.to_str().unwrap()];
    let entry = s.path("data/applications/tuiverse.desktop");
    fs::create_dir_all(entry.parent().unwrap()).unwrap();
    fs::write(&entry, format!("[X]\nExec=\"{}\"\n", old.display())).unwrap();

    // Enter deletes nothing. Kept, it is not told again.
    let mut w = s.start(&command);
    w.see("An old TUIverse is still here");
    w.see("1.1.0");
    w.see("Your terminal opens the old one.");
    w.send("\r");
    w.see("Delete it");
    w.send("\x1b");
    w.wait("closed", || !w.text().contains("Delete it"));
    w.send("q");
    w.end();
    let mut w = s.start(&command);
    w.see("No terminal application found.");
    assert!(!w.text().contains("An old TUIverse"));
    w.send("q");
    w.end();
    let out = Command::new(command[0])
        .args(&command[1..])
        .arg("doctor")
        .env_clear()
        .envs(s.env())
        .env("PATH", s.path("bin"))
        .output();
    let out = String::from_utf8(out.unwrap().stdout).unwrap();
    assert!(out.contains("(1.1.0): old copy of TUIverse"), "{out}");

    // Another old one: told again.
    fs::write(&old, body.replace("1.1.0", "1.1.1")).unwrap();
    let mut w = s.start(&command);
    w.see("1.1.1");
    w.send("y");
    w.see("Old copy deleted");
    assert!(!old.exists() && file.exists());
    let text = fs::read_to_string(&entry).unwrap();
    assert!(text.contains(&format!("Exec=\"{}\"", file.display())));
    w.send("q");
    w.end();
}

/// How later versions will recognize this one.
#[test]
fn the_program_holds_its_version() {
    let own = fs::read(BIN).unwrap();
    let holds = |text: &str| own.windows(text.len()).any(|w| w == text.as_bytes());
    assert!(holds(catalog_file()) && holds("Name=TUIverse\n"));
}

/// The old one is open, a newer one is elsewhere: it takes over.
#[test]
fn an_old_copy_gives_way_to_the_new_one() {
    let s = Sandbox::new();
    let own = s.path("bin/tuiverse");
    s.copy(Path::new(BIN), &own);
    fs::create_dir(s.path("new")).unwrap();
    // Not a real program: the system hands it to a shell.
    let new = s.path("new/tuiverse");
    let body = "\x7fELF Name=TUIverse\necho new >\"$OUT\" # catalog-99.0.0.json\n";
    fs::write(&new, body).unwrap();
    fs::set_permissions(&new, fs::Permissions::from_mode(0o755)).unwrap();
    let config = format!("extra_paths = [{:?}]\n", s.path("new"));
    let path = s.path("config/tuiverse/config.toml");
    let all = fs::read_to_string(&path).unwrap() + &config;
    fs::write(path, all).unwrap();
    let mut w = s.start(&[own.to_str().unwrap()]);
    w.see("99.0.0");
    w.send("y");
    w.wait("the new one", || s.out() == "new\n");
    assert!(!own.exists() && new.exists());
}

/// A first installation creates `~/.local/bin`. The application is found
/// without restarting, and opens with the word the catalog gives.
#[test]
fn a_directory_created_meanwhile_is_read() {
    let s = Sandbox::new();
    let config = format!(
        "standard_paths = false\ncatalog_updates = false\nextra_paths = [{:?}]\n",
        s.path("later")
    );
    fs::write(s.path("config/tuiverse/config.toml"), config).unwrap();
    let mut w = s.open();
    w.see("No terminal application found.");
    fs::create_dir(s.path("later")).unwrap();
    s.script(
        &s.path("later/qbit-ops"),
        "echo \"<$*>\" >\"$OUT\"; sleep 3",
    );
    w.send("r");
    w.see("qbit-ops");
    w.send("\r");
    w.wait("the application", || s.out() == "<tui>\n");
    // The same on the command line, unless arguments are given.
    s.cli(&["launch", "qbit-ops"]);
    assert_eq!(s.out(), "<tui>\n");
    s.cli(&["launch", "qbit-ops", "--", "status"]);
    assert_eq!(s.out(), "<status>\n");
}

/// Whatever package manager the host has, the interface stays usable.
#[test]
fn searching_repositories_does_not_block() {
    let s = Sandbox::new();
    s.program("alpha", "echo");
    let mut t = s.open();
    t.ready();
    t.send("/no-such-package-anywhere");
    t.see("Not here?");
    t.send("\r");
    t.wait("the answer", || !t.text().contains("Searching online"));
    t.send("\t");
    t.see("Terminal apps you can install");
    // The search is over, and the list of the first tab is back.
    t.send("1ojj\r");
    t.see("Nothing opened yet.");
    t.send("q");
    t.end();
}

#[test]
fn a_profile_is_saved_used_and_kept_private() {
    let s = Sandbox::new();
    s.program(
        "alpha",
        "for a; do echo \"arg=$a\"; done >$OUT; echo \"token=$TOKEN pwd=$PWD\" >>$OUT",
    );
    let mut t = s.open();
    t.ready();
    // Arguments, directory, variables, name.
    t.send("a--fast 'two words'\t\x15/\tTOKEN=s3cret\thome\x13");
    t.see("profile saved");
    t.send("\r");
    t.wait("launched", || s.out().contains("token="));
    let expected = "arg=--fast\narg=two words\ntoken=s3cret pwd=/\n";
    assert_eq!(s.out(), expected);
    // What is typed before the question is dropped.
    t.see("Press Enter to go back");
    t.send("\r");
    t.ready_again();
    t.send("q");
    t.end();

    fs::remove_file(s.path("out")).unwrap();
    let out = s.cli(&["launch", "--profile", "home", "alpha"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(s.out(), expected);
    s.cli(&["launch", "--profile", "home", "alpha", "--", "-x"]);
    assert!(s.out().contains("arg=two words\narg=-x\n"), "{}", s.out());
    assert!(
        !s.cli(&["launch", "--profile", "no", "alpha"])
            .status
            .success()
    );

    let library = s.path("data/tuiverse/library.toml");
    let mode = fs::metadata(&library).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    for args in [
        &["export"][..],
        &["export", "--notes"],
        &["info", "alpha"],
        &["info", "alpha", "--json"],
        &["log"],
    ] {
        let out = s.cli(args);
        assert!(out.status.success(), "{out:?}");
        assert!(
            !String::from_utf8_lossy(&out.stdout).contains("s3cret"),
            "{args:?}"
        );
    }
    let history = fs::read_to_string(s.path("state/tuiverse/history.jsonl")).unwrap();
    assert!(!history.contains("s3cret") && !history.contains("fast"));
}

#[test]
fn notes_collections_and_dashboard() {
    let s = Sandbox::new();
    s.program("alpha", ":");
    s.program("beta", ":");
    assert!(s.cli(&["tag", "beta", "work"]).status.success());
    let mut t = s.open();
    t.ready();
    t.send("ntry this one\r");
    t.wait("note saved", || {
        s.cli(&["note", "alpha"]).stdout == b"try this one\n"
    });
    t.send("thome, work\r");
    t.wait("collections saved", || {
        let out = s.cli(&["list", "--collection", "home"]).stdout;
        String::from_utf8(out).unwrap().contains("alpha")
    });
    t.send("/#home");
    t.wait("only one", || !t.text().contains("beta"));
    t.send("\x15#work");
    t.see("beta");
    // The text of a note is searched too.
    t.send("\x15try");
    t.wait("only one", || {
        !t.text().contains("beta") && t.text().contains("alpha")
    });
    t.send("\x1b");
    thread::sleep(Duration::from_millis(100));
    t.send("D");
    t.see("Last scan");
    t.send("q");
    t.wait("closed", || !t.text().contains("Last scan"));
    t.send("q");
    t.end();
    assert!(s.cli(&["untag", "alpha", "home"]).status.success());
    let out = s.cli(&["list", "--collection", "home"]).stdout;
    assert!(!String::from_utf8(out).unwrap().contains("alpha"));
}

#[test]
fn settings_of_the_interface() {
    let s = Sandbox::new();
    s.program("alpha", ":");
    let config = s.path("config/tuiverse/config.toml");
    let base = fs::read_to_string(&config).unwrap();
    let set = |more: &str| fs::write(&config, format!("{base}{more}")).unwrap();
    set(
        "colors = \"light\"\nicons = \"unicode\"\n[keys]\nquit = \"Q\"\n[theme]\naccent = \"#aa00aa\"\n",
    );
    let mut t = s.open();
    t.ready();
    t.see("Q quit");
    t.send("q");
    thread::sleep(Duration::from_millis(200));
    assert!(t.alternate(), "q does nothing any more");
    t.send("Q");
    t.end();
    for (bad, message) in [
        ("[keys]\nquit = \"d\"\n", "same key"),
        ("[keys]\nexplode = \"d\"\n", "Unknown command"),
        ("[theme]\naccent = \"purplish\"\n", "Not a color"),
    ] {
        set(bad);
        let t = s.open();
        t.see(message);
        let out = s.cli(&["doctor"]).stdout;
        assert!(String::from_utf8(out).unwrap().contains(message), "{bad}");
    }
}

/// The mouse as a terminal reports it, on what is really on the screen.
#[test]
fn everything_can_be_clicked() {
    let s = Sandbox::new();
    s.program("alpha", "echo ALPHA");
    s.program("beta", "echo BETA; read x");
    let mut t = s.open();
    t.ready();
    assert_eq!(
        t.screen.lock().unwrap().screen().mouse_protocol_mode(),
        vt100::MouseProtocolMode::PressRelease
    );
    t.click("beta");
    t.see("▌  beta");
    t.click("Enter Open");
    t.wait("beta runs", || !t.alternate() && t.text().contains("BETA"));
    // The application starts with a terminal that reports nothing.
    t.assert_clean();
    t.send("\r");
    t.see("Press Enter to go back");
    t.send("\r");
    t.ready_again();
    t.click("Catalog");
    t.see("○ Available");
    t.click("Installed ");
    t.see("▌  alpha");
    t.click("? help");
    t.see("open the app");
    t.click("Esc Close");
    t.wait("closed", || !t.text().contains("open the app"));
    t.send("q");
    t.end();
}

/// Without animations, nothing is written while nothing happens.
#[test]
fn still_when_asked() {
    let s = Sandbox::new();
    s.program("alpha", ":");
    let config = s.path("config/tuiverse/config.toml");
    let base = fs::read_to_string(&config).unwrap();
    // `language` used to exist: older files still work.
    let more = "animations = false\nmouse = false\nlanguage = \"fr\"\n";
    fs::write(&config, format!("{base}{more}")).unwrap();
    let mut t = s.open();
    t.ready();
    let image = || t.screen.lock().unwrap().screen().contents_formatted();
    thread::sleep(Duration::from_millis(300));
    let before = image();
    thread::sleep(Duration::from_millis(500));
    assert!(before == image(), "something moved");
    assert_eq!(
        t.screen.lock().unwrap().screen().mouse_protocol_mode(),
        vt100::MouseProtocolMode::None
    );
    t.send("q");
    t.end();
}

#[test]
fn asks_once_before_downloading_the_catalog() {
    let tools = ["/usr/bin/curl", "/usr/bin/wget"];
    if !tools.iter().any(|p| std::path::Path::new(p).exists()) {
        return; // Then there is nothing to ask.
    }
    let s = Sandbox::new();
    s.program("alpha", "true");
    fs::write(
        s.path("config/tuiverse/config.toml"),
        "standard_paths = false\n",
    )
    .unwrap();
    let mut t = s.open();
    t.see("Keep the catalog up to date?");
    t.send("\x1b");
    t.ready();
    t.send("q");
    t.end();
    let answer = fs::read_to_string(s.path("state/tuiverse/catalog-updates"));
    assert_eq!(answer.unwrap(), "no");
    assert!(!s.path("cache/tuiverse").join(catalog_file()).exists());

    let mut t = s.open();
    t.ready();
    assert!(!t.text().contains("Keep the catalog"));
    // Asked again only where one looks for it.
    t.send("2r");
    t.see("Keep the catalog up to date?");
    t.send("n");
    t.wait("closed", || !t.text().contains("Keep the catalog"));
    t.send("q");
    t.end();
}

fn catalog_file() -> &'static str {
    concat!("catalog-", env!("CARGO_PKG_VERSION"), ".json")
}

#[test]
fn uses_the_downloaded_catalog() {
    let s = Sandbox::new();
    let text = tuiverse_core::catalog::Catalog::embedded().publish();
    let text = text.replace("\"name\":\"btop++\"", "\"name\":\"Btop of tomorrow\"");
    let file = s.path("cache/tuiverse").join(catalog_file());
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    let name = || {
        let out = s.cli(&["info", "btop"]);
        String::from_utf8(out.stdout).unwrap()
    };
    let before = name();
    fs::write(&file, &text).unwrap();
    assert!(name().starts_with("Btop of tomorrow"), "{}", name());
    // Damaged, it does not count.
    fs::write(&file, &text[..text.len() / 2]).unwrap();
    assert_eq!(name(), before);
}
