//! Contract between the engine and package managers. Read-only for now:
//! operations that modify the system come in phase 4.

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
};

use serde::{Deserialize, Serialize};

use crate::model::{ManagerId, Package};

pub trait PackageManager: Send + Sync {
    fn id(&self) -> ManagerId;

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
    /// `extra`, `aur`…
    pub repository: String,
    pub name: String,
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
