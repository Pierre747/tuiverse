//! Contract between the engine and package managers. Read-only for now:
//! operations that modify the system come in phase 4.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

use crate::model::{ManagerId, Package};

pub trait PackageManager: Send + Sync {
    fn id(&self) -> ManagerId;

    /// Says which package owns each of the `wanted` files.
    ///
    /// Ownership must come from the manager's own file lists, never from a
    /// likeness between a package name and a command name.
    fn owners(&self, wanted: &HashSet<PathBuf>) -> Result<Ownership, AdapterError>;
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
