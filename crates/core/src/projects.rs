//! A project is a note in the `Projects` folder. Its status lives in the frontmatter.

use crate::{fsx, md::Doc, parse::link_target, vault::files, Error, Result, Vault};
use chrono::NaiveDate;
use serde::Serialize;
use std::{fs, path::PathBuf};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub name: String,
    pub archived: bool,
}

pub fn list(vault: &Vault) -> Vec<Project> {
    let mut all: Vec<_> = files(&vault.projects())
        .into_iter()
        .filter_map(|path| {
            let name = path.file_stem()?.to_str()?.to_owned();
            let status = fsx::read(&path).ok().flatten().and_then(|t| Doc::parse(&t).frontmatter_value("status"));
            Some(Project { name, archived: status.is_some_and(|s| s.eq_ignore_ascii_case("archived")) })
        })
        .collect();
    all.sort_by_key(|p| p.name.to_lowercase());
    all
}

/// Characters Windows forbids in file names or Obsidian forbids in links become spaces.
pub fn clean_name(raw: &str) -> String {
    let safe: String =
        raw.chars().map(|c| if c.is_control() || r#"\/:*?"<>|#^[]"#.contains(c) { ' ' } else { c }).collect();
    let name = safe.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.trim_matches(['.', ' ']).chars().take(100).collect();
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.len() == 4
            && (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.ends_with(|c: char| c.is_ascii_digit()));
    if device {
        format!("{name} project")
    } else {
        name.trim_end_matches(['.', ' ']).to_owned()
    }
}

pub fn path(vault: &Vault, name: &str) -> PathBuf {
    vault.projects().join(format!("{name}.md"))
}

/// Create the project note if there is none. Returns the name that was used.
pub fn ensure(vault: &Vault, name: &str, today: NaiveDate) -> Result<String> {
    let name = clean_name(name);
    if name.is_empty() {
        return Err(Error::Invalid("Enter a project name.".into()));
    }
    let content = format!(
        "---\ntype: project\nstatus: active\ncreated: {today}\ntags: [project]\n---\n\n# {name}\n\n## Goal\n\n## Notes\n"
    );
    fsx::update(&path(vault, &name), |now| Ok(now.is_none().then(|| content.clone())))?;
    Ok(name)
}

pub fn set_archived(vault: &Vault, name: &str, archived: bool) -> Result<()> {
    let path = path(vault, &clean_name(name));
    fsx::update(&path, |text| {
        let text = text.ok_or_else(|| Error::Conflict(format!("There is no project note named {name}.")))?;
        let mut doc = Doc::parse(text);
        doc.set_frontmatter_value("status", if archived { "archived" } else { "active" });
        Ok(Some(doc.render()))
    })
    .map(drop)
}

/// Rename the note and update links to it inside the journal folder. Notes elsewhere in the vault
/// are never touched. Returns how many files had their links updated.
pub fn rename(vault: &Vault, from: &str, to: &str) -> Result<usize> {
    let to = clean_name(to);
    if to.is_empty() {
        return Err(Error::Invalid("Enter a project name.".into()));
    }
    if from == to {
        return Ok(0);
    }
    let (old, new) = (path(vault, &clean_name(from)), path(vault, &to));
    // A change of capitals refers to the same file on Windows.
    if new.exists() && from.to_lowercase() != to.to_lowercase() {
        return Err(Error::Invalid(format!("A project named {to} already exists.")));
    }
    fs::rename(&old, &new).map_err(|e| Error::Io(old, e))?;
    fsx::update(&new, |text| {
        let mut doc = Doc::parse(text.unwrap_or_default());
        let title = doc.headings().into_iter().find(|h| h.level == 1 && h.text == from);
        if let Some(h) = title {
            doc.set(h.line, &format!("# {to}"));
        }
        Ok(Some(doc.render()))
    })?;

    let mut changed = 0;
    let mut failed = 0;
    for file in vault.markdown_files() {
        let result = fsx::update(&file, |text| {
            let text = text.unwrap_or_default();
            // Skip the parse for files that cannot contain the link.
            if !text.contains(from) {
                return Ok(None);
            }
            Ok(Some(relink(text, from, &to)))
        });
        match result {
            Ok(true) => changed += 1,
            Ok(false) => {}
            Err(_) => failed += 1,
        }
    }
    if failed > 0 {
        return Err(Error::Conflict(format!(
            "Renamed, but links in {failed} files could not be updated because the files are locked or unreadable."
        )));
    }
    Ok(changed)
}

fn relink(text: &str, from: &str, to: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("[[") {
        let (before, link) = rest.split_at(at);
        out.push_str(before);
        let end = link.find("]]").filter(|&e| !link[..e].contains('\n'));
        let Some(end) = end else {
            out.push_str("[[");
            rest = &link[2..];
            continue;
        };
        let inner = &link[2..end];
        let target_end = inner.find(['|', '#']).unwrap_or(inner.len());
        let target = &inner[..target_end];
        let folder = target.rfind('/').map_or("", |i| &target[..=i]);
        let ours = folder.is_empty() || folder.ends_with("Projects/");
        if ours && link_target(link) == Some(from) {
            out.push_str(&format!("[[{folder}{to}{}]]", &inner[target_end..]));
        } else {
            out.push_str(&link[..end + 2]);
        }
        rest = &link[end + 2..];
    }
    out.push_str(rest);
    out
}
