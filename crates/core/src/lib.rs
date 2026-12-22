//! Discovery engine. Knows nothing about the user interface nor about any
//! concrete package manager: those plug in through [`adapter::PackageManager`].
//!
//! Nothing in this crate ever executes a discovered program.

pub mod adapter;
pub mod binary;
pub mod catalog;
pub mod classify;
pub mod desktop;
pub mod inventory;
pub mod model;
pub mod path_scan;
pub mod selection;
pub mod store;
pub mod text;
