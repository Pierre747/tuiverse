//! Contract between the engine and package managers. Adapters only read: what
//! would change the system is returned as a [`Plan`], which the user confirms
//! and the interface runs on the real terminal.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
};

use serde::{Deserialize, Serialize};

use crate::model::{ManagerId, Package};

pub trait PackageManager: Send + Sync {
    fn id(&self) -> ManagerId;

    /// Whether it installs the system itself, rather than one user's programs.
    fn system(&self) -> bool {
        false
    }

    /// Whether one operation can install several packages.
    fn installs_many(&self) -> bool {
        false
    }

    /// Says which package owns each of the `wanted` files.
    ///
    /// Ownership must come from the manager's own file lists, never from a
    /// likeness between a package name and a command name.
    fn owners(&self, wanted: &HashSet<PathBuf>) -> Result<Ownership, AdapterError>;

    /// Programs this adapter relies on, as `doctor` shows them.
    fn tools(&self) -> Vec<String> {
        vec![self.id().0]
    }

    /// Packages that can be installed. May use the network.
    fn search(&self, query: &Query) -> Search;

    /// Compares every installed package with what its source offers now. May use
    /// the network, but changes nothing on the system.
    fn check_updates(&self) -> UpdateCheck;

    /// Prepares an operation without starting it. May use the network.
    fn plan(&self, operation: &Operation) -> Result<Plan, PlanError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Operation {
    /// Also rebuilds or updates packages of the AUR. Never mixes the AUR and
    /// repositories: they are not installed by the same program.
    Install {
        manager: ManagerId,
        packages: Vec<Target>,
    },
    /// Everything, or one package if the manager supports it. Arch does not,
    /// for packages of its repositories.
    Upgrade {
        manager: ManagerId,
        #[serde(skip_serializing_if = "Option::is_none")]
        name: Option<String>,
        /// Also the AUR. Means nothing to other managers.
        aur: bool,
    },
    /// `unneeded`: also the dependencies nothing else needs.
    Remove {
        manager: ManagerId,
        name: String,
        unneeded: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Target {
    /// Empty when the manager has only one source.
    pub repository: String,
    pub name: String,
}

impl Operation {
    pub fn manager(&self) -> &ManagerId {
        match self {
            Self::Install { manager, .. }
            | Self::Upgrade { manager, .. }
            | Self::Remove { manager, .. } => manager,
        }
    }

    pub fn install(manager: &ManagerId, repository: &str, name: &str) -> Self {
        Self::Install {
            manager: manager.clone(),
            packages: vec![Target {
                repository: repository.to_owned(),
                name: name.to_owned(),
            }],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    /// May differ from what was asked, for instance without AUR helper.
    pub operation: Operation,
    /// The other form of this operation, if it makes sense here.
    #[serde(skip)]
    pub alternative: Option<Operation>,
    /// Runs before `command`, which is given up if this fails.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first: Option<Vec<String>>,
    /// Program and arguments, started as they are, without a shell.
    pub command: Vec<String>,
    pub changes: Vec<PackageChange>,
    pub notes: Vec<PlanNote>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PackageChange {
    pub name: String,
    pub repository: Option<String>,
    /// `None`: not installed yet.
    pub from: Option<String>,
    /// `None`: removed. Empty: whatever the source offers then.
    pub to: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "detail", rename_all = "snake_case")]
pub enum PlanNote {
    /// The whole system is updated along with the package.
    WithFullUpgrade,
    /// Recipes come from users; this tool shows them and finds dependencies.
    BuiltFromAur { tool: String },
    /// Updates of the repositories wait: a recipe may need them.
    PendingUpdates(usize),
    /// The databases could not be refreshed, so the list may be out of date.
    OldDatabases(String),
    /// The manager could not foresee everything and will ask.
    Incomplete(String),
    /// Anyone publishes there, and nobody reviews it.
    OpenRegistry(String),
    /// Programs that disappear, when there are several.
    RemovedCommands(Vec<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// Answer of the manager, as it is.
    Refused(String),
    Locked(PathBuf),
    AlreadyInstalled {
        name: String,
        version: String,
    },
    NothingToDo,
    NotInstalled(String),
    /// Other packages would be removed along.
    NeededBy(Vec<String>),
    /// Updating one package of the repositories alone breaks the system.
    PartialUpgrade,
    /// This manager updates packages one at a time.
    OneByOne,
    /// Pinned to a version by whoever installed it.
    Pinned(String),
    /// Belongs to the system: these packages are never installed as root.
    NotWritable(PathBuf),
    NotAsRoot,
    MissingTool(String),
    /// Neither `sudo` nor `doas`.
    NoPrivilege,
    NoAurHelper,
    /// Packages of the AUR are never built as root.
    AurAsRoot,
    InvalidName(String),
}

#[derive(Debug, Default, Clone)]
pub struct Query {
    /// Words that must all appear in the name or the description. Plain text:
    /// adapters escape whatever their manager would interpret.
    pub terms: Vec<String>,
    /// Packages wanted by exact name, besides the words.
    pub names: Vec<String>,
}

#[derive(Debug, Default)]
pub struct Search {
    pub found: Vec<Found>,
    pub notices: Vec<Notice>,
}

/// A package offered by a repository.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub manager: ManagerId,
    /// `extra`, `aur`, `flathub`…
    pub repository: String,
    pub name: String,
    /// Empty when only the name could be checked.
    pub version: String,
    pub description: String,
    /// Installed version, whatever its origin.
    pub installed: Option<String>,
    pub votes: Option<u32>,
    pub out_of_date: bool,
}

#[derive(Debug, Default)]
pub struct UpdateCheck {
    /// By package name. A package that could not be compared is absent.
    pub packages: BTreeMap<String, Checked>,
    pub notices: Vec<Notice>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checked {
    /// Version the answer is about: it says nothing about any other one.
    pub installed: String,
    /// `None`: nothing newer.
    pub available: Option<String>,
    /// The manager is configured to leave this package as it is.
    pub ignored: bool,
}

/// Why an answer is incomplete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notice {
    /// A source could not answer.
    Failed { source: String, reason: String },
    /// Only the databases of the system were read, as old as they are.
    NotRefreshed { missing_tool: String },
    /// Installed packages that no available tool can compare.
    NoHelper { packages: usize },
}

#[derive(Debug, Default)]
pub struct Ownership {
    pub packages: Vec<Package>,
    /// File to index in `packages`.
    pub files: HashMap<PathBuf, usize>,
    pub warnings: Vec<AdapterWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdapterWarning {
    /// Repository origin is unknown because these databases are absent.
    MissingRepositoryDatabases(Vec<String>),
    /// The repository list could not be read at all.
    RepositoriesUnavailable(String),
    UnreadableEntry(String),
}

#[derive(Debug, thiserror::Error)]
pub enum AdapterError {
    #[error("{0}: {1}")]
    Io(PathBuf, #[source] std::io::Error),
}
