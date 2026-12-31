//! Changes to a daily file: new entries, list items and task state.

use crate::{
    fsx,
    md::{contain, Doc},
    parse::{self, DayLog, Status, ACTIVITY, SECTIONS},
    projects::clean_name,
    vault::{long_date, DAILY_TEMPLATE},
    Error, Result, Vault,
};
use chrono::{NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NewEntry {
    pub text: String,
    pub project: Option<String>,
    pub category: Option<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Saved {
    pub date: NaiveDate,
    pub time: String,
    pub path: PathBuf,
    /// The same entry was already saved in this minute, so nothing was written.
    pub duplicate: bool,
    /// Why the entry went to `Inbox/` instead of the daily file.
    pub inbox_reason: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct NewItem {
    pub text: String,
    pub task: bool,
    pub priority: Option<u8>,
    pub project: Option<String>,
}

pub fn load(vault: &Vault, date: NaiveDate) -> Result<DayLog> {
    Ok(match fsx::read(&vault.daily(date))? {
        Some(text) => parse::day(date, &text),
        None => DayLog { date, ..DayLog::default() },
    })
}

/// Load every day that has a readable file, keeping the order given. Files that cannot be
/// read are returned separately so that a review can say it is incomplete.
pub fn load_all(vault: &Vault, dates: &[NaiveDate]) -> (Vec<DayLog>, Vec<NaiveDate>) {
    let mut days = Vec::new();
    let mut unreadable = Vec::new();
    for &date in dates {
        match load(vault, date) {
            Ok(day) if day.exists => days.push(day),
            Ok(_) => {}
            Err(_) => unreadable.push(date),
        }
    }
    (days, unreadable)
}

/// Append an activity to the day of `now`. If the daily file cannot be changed, the entry
/// goes to its own file in `Inbox/` so it is never lost.
pub fn append_entry(vault: &Vault, now: NaiveDateTime, new: &NewEntry) -> Result<Saved> {
    if new.text.trim().is_empty() {
        return Err(Error::Invalid("Write something before saving.".into()));
    }
    let time = now.format("%H:%M").to_string();
    let category = new.category.as_deref().map(one_line).filter(|c| !c.is_empty());
    let project = new.project.as_deref().map(clean_name).filter(|p| !p.is_empty());
    let mut tags: Vec<_> = new.tags.iter().filter_map(|t| parse::clean_tag(t)).collect();
    tags.dedup();
    let body = contain(&new.text);

    let mut lines = vec![match &category {
        Some(c) => format!("### {time} — {c}"),
        None => format!("### {time}"),
    }];
    if let Some(p) = &project {
        lines.extend([String::new(), format!("Project: [[{p}]]")]);
    }
    if !tags.is_empty() {
        if project.is_none() {
            lines.push(String::new());
        }
        let tags: Vec<_> = tags.iter().map(|t| format!("#{t}")).collect();
        lines.push(format!("Tags: {}", tags.join(" ")));
    }
    lines.push(String::new());
    lines.extend_from_slice(&body);

    let date = now.date();
    let path = vault.daily(date);
    let mut duplicate = false;
    let result = edit(vault, date, |doc| {
        let body = body.join("\n");
        duplicate = parse::day(date, &doc.render())
            .entries
            .iter()
            .any(|e| e.time == time && e.category == category && e.project == project && e.body.trim() == body.trim());
        if !duplicate {
            let section = ensure_section(doc, ACTIVITY);
            doc.append_to(section, &lines, false);
        }
        Ok(())
    });
    let mut saved = Saved { date, time, path, duplicate, inbox_reason: None };
    match result {
        Ok(_) => Ok(saved),
        Err(e @ (Error::NotUtf8(_) | Error::Busy(_) | Error::Io(..))) => {
            saved.path = to_inbox(vault, now, &lines)?;
            saved.inbox_reason = Some(e.to_string());
            Ok(saved)
        }
        Err(e) => Err(e),
    }
}

fn to_inbox(vault: &Vault, now: NaiveDateTime, lines: &[String]) -> Result<PathBuf> {
    let stem = now.format("%Y-%m-%d %H%M%S").to_string();
    let content = format!("---\ndate: {}\ntype: inbox\ntags: [worklog]\n---\n\n{}\n", now.date(), lines.join("\n"));
    for n in 1..100 {
        let name = if n == 1 { format!("{stem}.md") } else { format!("{stem} {n}.md") };
        let path = vault.inbox().join(name);
        if fsx::update(&path, |now| Ok(now.is_none().then(|| content.clone())))? {
            return Ok(path);
        }
    }
    Err(Error::Busy(vault.inbox()))
}

/// Make sure the day has a file, for opening it in Obsidian before anything was captured.
pub fn create(vault: &Vault, date: NaiveDate) -> Result<PathBuf> {
    edit(vault, date, |_| Ok(()))?;
    Ok(vault.daily(date))
}

/// Add a bullet or a task to the end of a section.
pub fn add_item(vault: &Vault, date: NaiveDate, section: &str, new: &NewItem) -> Result<()> {
    let name = SECTIONS
        .iter()
        .find(|s| **s == section && **s != ACTIVITY)
        .ok_or_else(|| Error::Invalid(format!("Unknown section: {section}")))?;
    let text = one_line(&new.text);
    if text.is_empty() {
        return Err(Error::Invalid("Write something before adding.".into()));
    }
    let mut line = if new.task { format!("- [ ] {text}") } else { format!("- {text}") };
    if let Some(p) = new.project.as_deref().map(clean_name).filter(|p| !p.is_empty()) {
        line.push_str(&format!(" [[{p}]]"));
    }
    if let Some(p @ 1..=3) = new.priority {
        line.push_str(&format!(" #p{p}"));
    }
    let key = new.task.then(|| parse::task_line(&line).map(|t| t.key())).flatten();
    edit(vault, date, |doc| {
        let range = ensure_section(doc, name);
        if let Some(key) = &key {
            let open = |i| parse::task_line(doc.text(i)).filter(|t| t.status == Status::Open);
            if range.clone().filter_map(open).any(|t| &t.key() == key) {
                return Err(Error::Invalid("That task is already on the list.".into()));
            }
        }
        doc.append_to(range, std::slice::from_ref(&line), true);
        Ok(())
    })
    .map(drop)
}

/// Tick or untick the task the user saw. `raw` is its full line; `line` tells identical
/// lines apart. Refused when the line is no longer there.
pub fn set_task_done(vault: &Vault, date: NaiveDate, line: usize, raw: &str, done: bool) -> Result<()> {
    let gone = || Error::Conflict("That task was changed outside logME. The list has been reloaded.".into());
    fsx::update(&vault.daily(date), |text| {
        let mut doc = Doc::parse(text.ok_or_else(gone)?);
        let at = find_line(&doc, line, raw).ok_or_else(gone)?;
        let marked = with_mark(raw, if done { 'x' } else { ' ' }).ok_or_else(gone)?;
        doc.set(at, &marked);
        Ok(Some(doc.render()))
    })
    .map(drop)
}

pub(crate) fn find_line(doc: &Doc, hint: usize, raw: &str) -> Option<usize> {
    let same = |&i: &usize| doc.text(i) == raw;
    Some(hint).filter(|&i| i < doc.lines.len()).filter(same).or_else(|| {
        let mut all = (0..doc.lines.len()).filter(same);
        all.next().filter(|_| all.next().is_none())
    })
}

pub(crate) fn with_mark(raw: &str, mark: char) -> Option<String> {
    parse::task_line(raw)?;
    let open = raw.find('[')?;
    let close = open + raw[open..].find(']')?;
    Some(format!("{}[{mark}{}", &raw[..open], &raw[close..]))
}

/// Edit a daily file, creating it from the template when it is missing or blank.
pub(crate) fn edit<F>(vault: &Vault, date: NaiveDate, mut change: F) -> Result<bool>
where
    F: FnMut(&mut Doc) -> Result<()>,
{
    let template = fsx::read(&vault.template()).ok().flatten().filter(|t| !t.trim().is_empty());
    let template = template.as_deref().unwrap_or(DAILY_TEMPLATE);
    fsx::update(&vault.daily(date), |text| {
        let text = match text {
            Some(t) if !t.trim_start_matches('\u{feff}').trim().is_empty() => t.to_owned(),
            _ => template
                .replace("{{date}}", &date.format("%Y-%m-%d").to_string())
                .replace("{{title}}", &long_date(date)),
        };
        let mut doc = Doc::parse(&text);
        change(&mut doc)?;
        Ok(Some(doc.render()))
    })
}

/// The section's body, adding the heading in its usual place if the user removed it.
pub(crate) fn ensure_section(doc: &mut Doc, name: &str) -> std::ops::Range<usize> {
    if let Some(range) = doc.section(name) {
        return range;
    }
    let position = SECTIONS.iter().position(|s| *s == name).unwrap_or(SECTIONS.len());
    let at = SECTIONS[position..]
        .iter()
        .find_map(|s| doc.section(s).map(|r| r.start - 1))
        .or_else(|| doc.block("daily-review").map(|b| b.start))
        .unwrap_or(doc.lines.len());
    let mut new = vec![format!("## {name}")];
    if at < doc.lines.len() {
        new.push(String::new());
    }
    if at > 0 && !doc.is_blank(at - 1) {
        new.insert(0, String::new());
    }
    doc.insert(at, &new);
    doc.section(name).unwrap_or(doc.lines.len()..doc.lines.len())
}

pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
