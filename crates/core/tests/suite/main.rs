//! One test binary, so the suite links once and every test runs in parallel.
//! Every test works in its own temporary vault.

mod carryover;
mod daily;
mod dashboard;
mod dates;
mod external_edits;
mod parsing;
mod projects;
mod reviews;

use chrono::{NaiveDate, NaiveDateTime};
use logme_core::{daily::NewEntry, Vault};
use std::{fs, path::Path};

pub struct TestVault {
    pub vault: Vault,
    _dir: tempfile::TempDir,
}

impl std::ops::Deref for TestVault {
    type Target = Vault;
    fn deref(&self) -> &Vault {
        &self.vault
    }
}

pub fn vault() -> TestVault {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::open(dir.path()).unwrap();
    vault.prepare().unwrap();
    TestVault { vault, _dir: dir }
}

pub fn date(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

pub fn at(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
}

pub fn entry(text: &str) -> NewEntry {
    NewEntry { text: text.into(), ..NewEntry::default() }
}

pub fn entry_in(text: &str, project: &str, category: &str) -> NewEntry {
    NewEntry { text: text.into(), project: Some(project.into()), category: Some(category.into()), tags: vec![] }
}

pub fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

pub fn put(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

pub fn no_temp_files(vault: &Vault) {
    fn walk(dir: &Path) {
        for e in fs::read_dir(dir).unwrap().flatten() {
            assert!(!e.file_name().to_string_lossy().starts_with(".logme-tmp"), "left behind: {:?}", e.path());
            if e.path().is_dir() {
                walk(&e.path());
            }
        }
    }
    walk(vault.dir());
}
