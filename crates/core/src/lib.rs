//! Rules for how logME reads and writes a vault. No UI and no clock in here:
//! callers pass the current time in, which keeps date handling testable.

pub mod carryover;
pub mod daily;
pub mod dashboard;
pub mod error;
pub mod fsx;
pub mod md;
pub mod parse;
pub mod projects;
pub mod reviews;
pub mod settings;
pub mod vault;

pub use error::{Error, Result};
pub use vault::Vault;
