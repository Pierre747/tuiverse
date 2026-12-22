//! Data model. "Unknown" is always an explicit value, never a guess.

use std::{
    fmt,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

/// What the user sees as one line: a program, however many times it is installed.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Application {
    pub id: AppId,
    pub name: String,
    pub description: Option<String>,
    pub categories: Vec<String>,
    pub homepage: Option<String>,
    pub classification: Classification,
    pub hidden: bool,
    pub favorite: bool,
    /// What starts when nothing more precise is asked for.
    pub default_executable: PathBuf,
    /// Never empty. The copy the `PATH` selects comes first.
    pub installations: Vec<Installation>,
}

impl Application {
    pub fn executables(&self) -> impl Iterator<Item = &Executable> {
        self.installations.iter().flat_map(|i| &i.executables)
    }

    /// Package of the copy that comes first.
    pub fn package(&self) -> Option<&Package> {
        self.installations.first()?.package.as_ref()
    }

    /// A terminal application for certain: the catalog or the user says so. The
    /// rest only contains what such applications are made of.
    pub fn is_certain(&self) -> bool {
        let c = &self.classification;
        let known = matches!(c.confidence, Confidence::Manual | Confidence::Confirmed)
            || c.evidence
                .iter()
                .any(|e| matches!(e, Evidence::CatalogCommandName(_)));
        c.interface.is_terminal_ui() && (known || self.favorite)
    }

    pub fn owns(&self, path: &Path) -> bool {
        self.executables().any(|e| e.path == path)
    }
}

/// Stable key, also used in `library.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AppId {
    /// `lazygit`
    Catalog(String),
    /// `pacman:util-linux/cfdisk`
    Package {
        manager: ManagerId,
        package: String,
        command: String,
    },
    /// `path:/home/me/.local/bin/tool`
    Path(PathBuf),
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Catalog(id) => f.write_str(id),
            Self::Package {
                manager,
                package,
                command,
            } => write!(f, "{}:{package}/{command}", manager.0),
            Self::Path(p) => write!(f, "path:{}", p.display()),
        }
    }
}

impl Serialize for AppId {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for AppId {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Ok(match s.split_once(':') {
            None => Self::Catalog(s),
            Some(("path", p)) => Self::Path(p.into()),
            Some((manager, rest)) => {
                let (package, command) = rest
                    // Commands have no slash; `@scope/name` and Go paths do.
                    .rsplit_once('/')
                    .ok_or_else(|| serde::de::Error::custom("identifier without command"))?;
                Self::Package {
                    manager: ManagerId(manager.into()),
                    package: package.into(),
                    command: command.into(),
                }
            }
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ManagerId(pub String);

/// One concrete copy on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Installation {
    /// `None`: no known package owns these files.
    pub package: Option<Package>,
    /// Never empty.
    pub executables: Vec<Executable>,
}

impl Installation {
    /// The real file rather than one of the links to it.
    pub fn main_executable(&self) -> &Executable {
        let mut all = self.executables.iter();
        all.find(|e| e.path == e.canonical)
            .unwrap_or(&self.executables[0])
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Executable {
    pub command: String,
    pub path: PathBuf,
    /// Final target once symbolic links are resolved.
    pub canonical: PathBuf,
    /// `false` when found in a well-known directory missing from the `PATH`.
    pub in_path: bool,
    /// The file that runs instead when the bare command is typed.
    pub shadowed_by: Option<PathBuf>,
}

/// Package metadata as recorded by its manager.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Package {
    pub manager: ManagerId,
    pub name: String,
    pub version: Option<String>,
    pub repository: Repository,
    pub description: Option<String>,
    pub homepage: Option<String>,
    pub architecture: Option<String>,
    pub licenses: Vec<String>,
    pub dependencies: Vec<String>,
    pub provides: Vec<String>,
    pub installed_size: Option<u64>,
    /// Seconds since the Unix epoch.
    pub installed_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "name", rename_all = "snake_case")]
pub enum Repository {
    Known(String),
    /// Absent from every configured repository: AUR, local build, dropped package.
    Foreign,
    /// Repository databases are missing, so nothing can be concluded.
    Unknown,
}

/// Two independent axes: what the program is, and how sure we are.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Classification {
    pub interface: Interface,
    pub confidence: Confidence,
    /// Everything that was observed, including what did not decide.
    pub evidence: Vec<Evidence>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interface {
    Tui,
    Hybrid,
    Cli,
    Gui,
    Unknown,
}

impl Interface {
    pub fn is_terminal_ui(self) -> bool {
        matches!(self, Self::Tui | Self::Hybrid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    Manual,
    Confirmed,
    Probable,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum Evidence {
    UserOverride,
    /// Package and command both match this catalog entry.
    CatalogMatch(String),
    /// Same command name as this entry, but no package proves it is the same program.
    CatalogCommandName(String),
    /// Listed among the commands that only look like an application.
    KnownNotApp(String),
    /// Desktop entry with `Terminal=true`.
    DesktopTerminal(PathBuf),
    /// Desktop entry with `Terminal=false`.
    DesktopGraphical(PathBuf),
    /// Imported function that starts full-screen mode.
    CursesFunction(String),
    TuiFramework(String),
    /// The package of this script depends on a TUI library.
    TuiDependency(String),
    AlternateScreen,
    /// Not enough alone: `less`, `tput` and `fdisk` do that too.
    TerminfoOnly,
    Script(String),
    Unreadable,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_round_trip() {
        for id in [
            AppId::Catalog("lazygit".into()),
            AppId::Path("/home/me/a:b/c".into()),
            AppId::Package {
                manager: ManagerId("pacman".into()),
                package: "util-linux".into(),
                command: "cfdisk".into(),
            },
        ] {
            let json = serde_json::to_string(&id).unwrap();
            assert_eq!(serde_json::from_str::<AppId>(&json).unwrap(), id);
        }
    }
}
