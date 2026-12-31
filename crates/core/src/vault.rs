use crate::{fsx, Error, Result};
use chrono::{Datelike, Duration, IsoWeek, NaiveDate};
use std::{
    fs,
    path::{Component, Path, PathBuf, Prefix},
};

const FOLDERS: [&str; 7] = ["Daily", "Weekly", "Monthly", "Projects", "Knowledge", "Inbox", "Templates"];

pub const DAILY_TEMPLATE: &str = "---
date: {{date}}
type: daily
tags: [worklog]
---

# {{title}}

## Today's Priorities

## Activity Log

## Blockers

## Lessons Learned

## Tomorrow's Focus
";

const FOLDER: &str = "logME";
/// What the folder was called before the application was renamed.
const OLD_FOLDER: &str = "WorkOS";

/// An Obsidian vault. Every path logME touches comes from here and is inside one folder.
#[derive(Debug, Clone)]
pub struct Vault {
    dir: PathBuf,
    root: PathBuf,
}

impl Vault {
    /// Fails when the folder is missing. It is never created, because a missing vault
    /// usually means an unplugged drive or a typo.
    pub fn open(dir: impl Into<PathBuf>) -> Result<Vault> {
        let dir = dir.into();
        if !dir.is_dir() {
            return Err(Error::VaultMissing(dir));
        }
        // An existing journal stays where it is. Moving it would break links that contain the
        // folder name, and the folder may itself be registered in Obsidian as a vault.
        let old = dir.join(OLD_FOLDER);
        let new = dir.join(FOLDER);
        Ok(Vault { root: if old.is_dir() && !new.is_dir() { old } else { new }, dir })
    }

    /// Create any missing folders and the daily template.
    pub fn prepare(&self) -> Result<()> {
        for folder in FOLDERS {
            let path = self.root.join(folder);
            fs::create_dir_all(&path).map_err(|e| Error::Io(path, e))?;
        }
        fsx::update(&self.template(), |now| Ok(now.is_none().then(|| DAILY_TEMPLATE.to_owned())))?;
        Ok(())
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn is_obsidian(&self) -> bool {
        // The journal folder can be a vault of its own.
        [&self.dir, &self.root].iter().any(|d| d.join(".obsidian").is_dir())
    }

    pub fn template(&self) -> PathBuf {
        self.root.join("Templates").join("Daily.md")
    }

    pub fn daily(&self, date: NaiveDate) -> PathBuf {
        self.root
            .join("Daily")
            .join(date.format("%Y").to_string())
            .join(date.format("%m").to_string())
            .join(format!("{}.md", date.format("%Y-%m-%d")))
    }

    pub fn weekly(&self, week: IsoWeek) -> PathBuf {
        self.root.join("Weekly").join(week.year().to_string()).join(format!("{}.md", week_id(week)))
    }

    pub fn monthly(&self, year: i32, month: u32) -> PathBuf {
        self.root.join("Monthly").join(year.to_string()).join(format!("{year}-{month:02}.md"))
    }

    pub fn projects(&self) -> PathBuf {
        self.root.join("Projects")
    }

    pub fn inbox(&self) -> PathBuf {
        self.root.join("Inbox")
    }

    /// Dates that have a daily file, newest first.
    pub fn days(&self) -> Vec<NaiveDate> {
        let mut days: Vec<_> = subfolders(&self.root.join("Daily"))
            .iter()
            .flat_map(|year| subfolders(year))
            .flat_map(|month| files(&month))
            .filter_map(|f| {
                let date = NaiveDate::parse_from_str(f.file_stem()?.to_str()?, "%Y-%m-%d").ok()?;
                // Ignore a file in the wrong month: writes would go to the right one.
                (self.daily(date) == f).then_some(date)
            })
            .collect();
        days.sort_unstable_by(|a, b| b.cmp(a));
        days
    }

    /// Every Markdown file inside the journal folder.
    pub fn markdown_files(&self) -> Vec<PathBuf> {
        let mut found = Vec::new();
        let mut pending = vec![self.root.clone()];
        while let Some(dir) = pending.pop() {
            found.extend(files(&dir));
            pending.extend(subfolders(&dir));
        }
        found
    }
}

/// The path spelled as it is on disk. Windows ignores capitals in paths, but Obsidian compares
/// them as text when it looks for the vault a note belongs to.
pub fn on_disk(path: &Path) -> PathBuf {
    let mut real = PathBuf::new();
    for part in path.components() {
        match part {
            Component::Prefix(p) if matches!(p.kind(), Prefix::Disk(_)) => {
                real.push(p.as_os_str().to_ascii_uppercase())
            }
            Component::Normal(name) => {
                let wanted = name.to_string_lossy().to_lowercase();
                let names: Vec<_> = entries(&real)
                    .map(|e| e.file_name())
                    .filter(|n| n.to_string_lossy().to_lowercase() == wanted)
                    .collect();
                let exact = names.iter().any(|n| n == name);
                real.push(names.first().filter(|_| !exact).map_or(name, |n| n.as_os_str()));
            }
            other => real.push(other),
        }
    }
    real
}

fn entries(dir: &Path) -> impl Iterator<Item = fs::DirEntry> {
    fs::read_dir(dir).into_iter().flatten().flatten()
}

fn subfolders(dir: &Path) -> Vec<PathBuf> {
    // `file_type` does not follow links, so a junction cannot lead outside the vault.
    entries(dir).filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect()
}

pub fn files(dir: &Path) -> Vec<PathBuf> {
    entries(dir)
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| {
            p.extension().is_some_and(|x| x.eq_ignore_ascii_case("md"))
                && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
        })
        .collect()
}

/// `2027-W01`. The year is the ISO year, so 1 January 2027 belongs to `2026-W53`.
pub fn week_id(week: IsoWeek) -> String {
    format!("{}-W{:02}", week.year(), week.week())
}

/// Monday to Sunday of the week containing `date`.
pub fn week_days(date: NaiveDate) -> Vec<NaiveDate> {
    let monday = date - Duration::days(i64::from(date.weekday().num_days_from_monday()));
    (0..7).map(|d| monday + Duration::days(d)).collect()
}

pub fn month_days(date: NaiveDate) -> Vec<NaiveDate> {
    let first = date.with_day(1).expect("every month has a first day");
    first.iter_days().take_while(|d| d.month() == first.month()).collect()
}

pub fn long_date(date: NaiveDate) -> String {
    date.format("%A, %-d %B %Y").to_string()
}
