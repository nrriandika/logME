//! Preferences. Stored outside the vault; losing them loses no work.

use crate::{fsx, Error, Result};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

const DEFAULT_CATEGORIES: [&str; 9] = [
    "Database Operations",
    "Data Engineering",
    "Spatial Engineering",
    "Software Development",
    "Research & Development",
    "Automation",
    "Documentation",
    "Meetings",
    "Learning",
];

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Category {
    pub name: String,
    pub archived: bool,
    /// Earlier names. Old logs keep the name they were written with and reviews count
    /// them under the current one.
    pub former: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub vault: Option<PathBuf>,
    pub shortcut: String,
    /// `system`, `light` or `dark`.
    pub theme: String,
    /// `compact`, `default` or `comfortable`.
    pub density: String,
    /// Show only the icons in the sidebar.
    pub sidebar_collapsed: bool,
    pub categories: Vec<Category>,
    pub last_project: Option<String>,
    pub last_category: Option<String>,
    pub auto_carryover: bool,
    pub auto_reviews: bool,
    /// The last day missing reviews were looked for.
    pub reviewed: Option<NaiveDate>,
    /// The last day automatic carryover ran.
    pub carried: Option<NaiveDate>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            vault: None,
            shortcut: "Ctrl+Alt+W".into(),
            theme: "system".into(),
            density: "default".into(),
            sidebar_collapsed: false,
            categories: DEFAULT_CATEGORIES
                .iter()
                .map(|n| Category { name: (*n).into(), ..Category::default() })
                .collect(),
            last_project: None,
            last_category: None,
            auto_carryover: false,
            auto_reviews: true,
            reviewed: None,
            carried: None,
        }
    }
}

impl Settings {
    /// An unreadable file is kept next to the new one instead of being overwritten.
    pub fn load(path: &Path) -> Settings {
        let Ok(Some(text)) = fsx::read(path) else { return Settings::default() };
        serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = fs::rename(path, path.with_extension("invalid.json"));
            Settings::default()
        })
    }

    /// Take over the settings from before the application was renamed. Only on a first start,
    /// and the old file is left alone.
    pub fn import(old: &Path, path: &Path) {
        if !path.exists() && old.is_file() {
            // Without them the user only has to choose the vault again.
            let _ = Settings::load(old).save(path);
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        let text = serde_json::to_string_pretty(self).map_err(|e| Error::Invalid(e.to_string()))?;
        fsx::update(path, |_| Ok(Some(text.clone()))).map(drop)
    }

    fn position(&self, name: &str) -> Option<usize> {
        self.categories.iter().position(|c| c.name.eq_ignore_ascii_case(name))
    }

    pub fn add_category(&mut self, name: &str) -> Result<()> {
        let name = category_name(name)?;
        match self.position(&name) {
            Some(i) if self.categories[i].archived => self.categories[i].archived = false,
            Some(_) => return Err(Error::Invalid(format!("{name} already exists."))),
            None => self.categories.push(Category { name, ..Category::default() }),
        }
        Ok(())
    }

    pub fn rename_category(&mut self, from: &str, to: &str) -> Result<()> {
        let to = category_name(to)?;
        let at = self.position(from).ok_or_else(|| Error::Invalid(format!("There is no category {from}.")))?;
        if self.position(&to).is_some_and(|other| other != at) {
            return Err(Error::Invalid(format!("{to} already exists.")));
        }
        let category = &mut self.categories[at];
        let old = std::mem::replace(&mut category.name, to.clone());
        category.former.retain(|f| *f != to);
        if old != to && !category.former.contains(&old) {
            category.former.push(old.clone());
        }
        if self.last_category.as_deref() == Some(&old) {
            self.last_category = Some(to);
        }
        Ok(())
    }

    pub fn archive_category(&mut self, name: &str, archived: bool) -> Result<()> {
        let at = self.position(name).ok_or_else(|| Error::Invalid(format!("There is no category {name}.")))?;
        self.categories[at].archived = archived;
        if archived && self.last_category.as_deref() == Some(name) {
            self.last_category = None;
        }
        Ok(())
    }

    /// The current name of a category found in a log.
    pub fn current_category<'a>(&'a self, name: &'a str) -> &'a str {
        let same = |a: &String| a.eq_ignore_ascii_case(name);
        self.categories
            .iter()
            .find(|c| same(&c.name))
            .or_else(|| self.categories.iter().find(|c| c.former.iter().any(same)))
            .map_or(name, |c| &c.name)
    }
}

fn category_name(raw: &str) -> Result<String> {
    let name = crate::daily::one_line(raw);
    let name = name.trim_matches(|c: char| c.is_whitespace() || "—–-:#".contains(c)).to_owned();
    if name.is_empty() {
        return Err(Error::Invalid("Enter a category name.".into()));
    }
    Ok(name)
}
