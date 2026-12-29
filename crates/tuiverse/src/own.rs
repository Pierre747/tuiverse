//! TUIverse updates itself: from its own releases, in the way it was installed.

use std::{fs, io, os::unix::fs::PermissionsExt, path::PathBuf};

use rustix::fs::{Access, access};
use tuiverse_adapters::{download, own};
use tuiverse_core::{store::Updates, text::printable};

use crate::{
    desktop,
    engine::{Engine, Result, download_error, may_write},
    launch, report,
    words::{Text, pair, t},
};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// A newer version, and what installing it takes. Nothing is done yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Own {
    pub version: String,
    /// Name of the file to download.
    asset: String,
    sum: String,
    /// The program in use, to start again.
    pub program: PathBuf,
    /// Installs the package, once its file is added. `None`: replaces `program`.
    command: Option<Vec<String>>,
    /// Where the file goes in the meantime.
    file: PathBuf,
}

impl Own {
    /// From what the last check found.
    pub fn prepare(engine: &Engine) -> Result<Self> {
        if !may_write() {
            return Err(t(Text::SudoHome).to_owned());
        }
        let known = Updates::load(&engine.dirs).tuiverse;
        let release = known.filter(|r| r.is_newer(VERSION));
        let release = release.ok_or_else(|| t(Text::OwnUpToDate).to_owned())?;
        let program = launch::own_file().and_then(|p| fs::canonicalize(p).ok());
        let program = program.ok_or_else(|| t(Text::OwnElsewhere).to_owned())?;

        let arch = std::env::consts::ARCH;
        let wanted = [program.clone()].into();
        let owner = engine.managers().iter().find_map(|m| {
            let mut found = m.owners(&wanted).ok()?;
            let n = *found.files.get(&program)?;
            Some((m.id().0, found.packages.swap_remove(n).name))
        });
        let suse = || own::is_from_zypper(&program);
        let owner = owner.or_else(|| suse().then(|| ("zypper".into(), "tuiverse".into())));
        let (asset, command) = match owner {
            Some((manager, package)) => {
                let command = own::installer(&manager, &package);
                let command = command.ok_or_else(|| pair(t(Text::OwnFrom), &manager))?;
                let kind = match manager.as_str() {
                    "pacman" => "pkg.tar.zst",
                    "apt" => "deb",
                    _ => "rpm",
                };
                let command = command.map_err(|e| report::plan_error(&e))?;
                (format!("tuiverse-{arch}.{kind}"), Some(command))
            }
            None => {
                let system = ["/usr", "/bin", "/sbin", "/nix", "/gnu"];
                let system = system.iter().any(|d| program.starts_with(d))
                    && !program.starts_with("/usr/local");
                let dir = program.parent().filter(|_| !system);
                if !dir.is_some_and(|d| access(d, Access::WRITE_OK).is_ok()) {
                    let place = program.display().to_string();
                    return Err(pair(t(Text::OwnElsewhere), place));
                }
                let asset = match launch::is_appimage() {
                    true => format!("tuiverse-{arch}.AppImage"),
                    false => format!("{}.tar.gz", folder(&release.version)),
                };
                (asset, None)
            }
        };
        let sum = release.sums.get(&asset).cloned();
        Ok(Self {
            sum: sum.ok_or_else(|| pair(t(Text::OwnNoFile), &asset))?,
            file: engine.dirs.cache.join("own").join(&asset),
            version: release.version,
            asset,
            program,
            command,
        })
    }

    fn full_command(&self) -> Option<Vec<String>> {
        let mut command = self.command.clone()?;
        command.push(self.file.to_str()?.to_owned());
        Some(command)
    }

    /// What will happen, before it does.
    pub fn lines(&self) -> Vec<String> {
        let line = |s: &str| format!("  {}", printable(s));
        let mut out = vec![
            format!("{VERSION} → {}", self.version),
            String::new(),
            format!("{} {}", t(Text::OwnDownloads), self.asset),
        ];
        match self.full_command() {
            Some(c) => out.extend([t(Text::OwnRuns).to_owned(), line(&c.join(" "))]),
            None => {
                let program = self.program.display().to_string();
                out.extend([t(Text::OwnReplaces).to_owned(), line(&program)]);
            }
        }
        out
    }

    /// Downloads, checks, then installs on the current terminal.
    pub fn perform(&self, engine: &Engine) -> Result<()> {
        let text = |e: io::Error| e.to_string();
        let dir = self.file.parent().ok_or_else(String::new)?;
        fs::create_dir_all(dir).map_err(text)?;
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(text)?;
        println!("{} {}…", t(Text::OwnDownloading), self.asset);
        let bytes = download::asset(&self.version, &self.asset).map_err(download_error)?;
        fs::write(&self.file, bytes).map_err(text)?;
        let result = self.install(engine);
        let _ = fs::remove_file(&self.file);
        result
    }

    fn install(&self, engine: &Engine) -> Result<()> {
        if own::sha256(&self.file)? != self.sum {
            return Err(pair(t(Text::OwnDamaged), &self.asset));
        }
        if let Some(command) = self.full_command() {
            let done = engine.start(&command).map_err(|e| e.to_string())?;
            return match own::installed(&command, done.status.code()) {
                true => Ok(()),
                false => Err(done.status.to_string()),
            };
        }
        let bytes = match self.asset.ends_with(".AppImage") {
            true => fs::read(&self.file).map_err(|e| e.to_string())?,
            false => own::unpack(&self.file, &format!("{}/tuiverse", folder(&self.version)))?,
        };
        if !bytes.starts_with(b"\x7fELF") {
            return Err(pair(t(Text::OwnDamaged), &self.asset));
        }
        desktop::put(&self.program, &bytes, 0o755).map_err(|e| e.to_string())
    }
}

fn folder(version: &str) -> String {
    format!("tuiverse-{version}-{}-linux", std::env::consts::ARCH)
}
