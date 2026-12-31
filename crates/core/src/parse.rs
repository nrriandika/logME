//! Turning a daily file into entries, tasks and notes.

use crate::md::{checksum, heading, list_item, Doc};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub date: NaiveDate,
    pub time: String,
    pub category: Option<String>,
    pub project: Option<String>,
    /// Lowercase, without `#`. Includes tags written inside the text.
    pub tags: Vec<String>,
    /// Only the tags on the `Tags:` line.
    pub listed_tags: Vec<String>,
    pub body: String,
    /// The heading's line and a checksum of the whole entry. Used to find it again.
    pub line: usize,
    pub key: String,
    /// The first line of the body, and the line after the last one with text.
    #[serde(skip)]
    pub body_start: usize,
    #[serde(skip)]
    pub end: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Open,
    Done,
    Moved,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub date: NaiveDate,
    pub line: usize,
    /// The whole line as it is in the file. Used to find it again when toggling.
    pub raw: String,
    pub text: String,
    pub status: Status,
    pub priority: Option<u8>,
    pub project: Option<String>,
    /// Written under "Tomorrow's Focus", so not due on the day it was written.
    pub for_tomorrow: bool,
}

impl Task {
    /// Identifies the same task across days.
    pub fn key(&self) -> String {
        let words: Vec<_> = self.text.split_whitespace().collect();
        let project = self.project.as_deref().unwrap_or_default();
        format!("{}|{}", words.join(" "), project).to_lowercase()
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayLog {
    pub date: NaiveDate,
    pub exists: bool,
    pub entries: Vec<Entry>,
    pub tasks: Vec<Task>,
    pub blockers: Vec<String>,
    pub lessons: Vec<String>,
    pub tomorrow: Vec<String>,
}

pub const PRIORITIES: &str = "Today's Priorities";
pub const ACTIVITY: &str = "Activity Log";
pub const BLOCKERS: &str = "Blockers";
pub const LESSONS: &str = "Lessons Learned";
pub const TOMORROW: &str = "Tomorrow's Focus";
/// In the order they appear in a daily file.
pub const SECTIONS: [&str; 5] = [PRIORITIES, ACTIVITY, BLOCKERS, LESSONS, TOMORROW];

pub fn day(date: NaiveDate, text: &str) -> DayLog {
    let doc = Doc::parse(text);
    DayLog {
        date,
        exists: true,
        entries: entries(date, &doc),
        tasks: tasks(date, &doc),
        blockers: notes(&doc, BLOCKERS),
        lessons: notes(&doc, LESSONS),
        tomorrow: notes(&doc, TOMORROW),
    }
}

pub(crate) fn entries(date: NaiveDate, doc: &Doc) -> Vec<Entry> {
    let headings = doc.headings();
    let mut found = Vec::new();
    for (n, h) in headings.iter().enumerate() {
        let Some((time, category)) = (h.level == 3).then(|| entry_heading(&h.text)).flatten() else { continue };
        let mut end = headings[n + 1..].iter().find(|x| x.level <= 3).map_or(doc.lines.len(), |x| x.line);
        if let Some(i) = (h.line..end).find(|&i| crate::md::begins_block(doc.text(i))) {
            end = i;
        }
        let mut project = None;
        let mut tags = Vec::new();
        let mut start = h.line + 1;
        while start < end {
            let line = doc.text(start).trim();
            if let Some(value) = line.strip_prefix("Project:").filter(|_| project.is_none()) {
                project = Some(link_target(value.trim()).unwrap_or(value.trim()).to_owned()).filter(|p| !p.is_empty());
            } else if let Some(value) = line.strip_prefix("Tags:") {
                push_tags(&mut tags, value);
            } else if !line.is_empty() {
                break;
            }
            start += 1;
        }
        let body: Vec<_> = (start..end).map(|i| doc.text(i)).collect();
        let body = body.join("\n").trim_end().to_owned();
        let listed_tags = tags.clone();
        push_tags(&mut tags, &body);
        while doc.is_blank(end - 1) {
            end -= 1;
        }
        let key = checksum(&doc.lines[h.line..end].concat());
        found.push(Entry {
            date,
            time,
            category,
            project,
            tags,
            listed_tags,
            body,
            line: h.line,
            key,
            body_start: start.min(end),
            end,
        });
    }
    found
}

/// `09:15 — Category`, also accepting `-`, `–` or `:` as the separator.
fn entry_heading(text: &str) -> Option<(String, Option<String>)> {
    let split = text.find(|c: char| !(c.is_ascii_digit() || c == ':')).unwrap_or(text.len());
    let (hour, minute) = text[..split].trim_end_matches(':').split_once(':')?;
    let (h, m): (u32, u32) = (hour.parse().ok()?, minute.parse().ok()?);
    if h > 23 || m > 59 || minute.len() != 2 {
        return None;
    }
    let category = text[split..].trim_matches(|c: char| c.is_whitespace() || "—–-:".contains(c));
    Some((format!("{h:02}:{m:02}"), (!category.is_empty()).then(|| category.to_owned())))
}

fn tasks(date: NaiveDate, doc: &Doc) -> Vec<Task> {
    let prose = doc.prose();
    let tomorrow = doc.section(TOMORROW).unwrap_or(0..0);
    (0..doc.lines.len())
        .filter(|&i| prose[i])
        .filter_map(|i| {
            let mut task = task_line(doc.text(i))?;
            task.date = date;
            task.line = i;
            task.for_tomorrow = tomorrow.contains(&i);
            Some(task)
        })
        .collect()
}

/// `- [ ] Text [[Project]] #p1`. A checkbox without text is not a task.
pub fn task_line(raw: &str) -> Option<Task> {
    let item = list_item(raw.trim_start())?;
    let mut chars = item.strip_prefix('[')?.chars();
    let status = match chars.next()? {
        ' ' => Status::Open,
        '>' => Status::Moved,
        '-' => Status::Cancelled,
        _ => Status::Done,
    };
    let mut text = chars.as_str().strip_prefix(']')?.trim();
    let mut priority = None;
    let mut project = None;
    // Only markers at the end are metadata. A link in the middle is part of the sentence.
    loop {
        if let Some((rest, p)) = text.rsplit_once("#p").filter(|(r, _)| r.is_empty() || r.ends_with(' ')) {
            if let ("1" | "2" | "3", None) = (p, priority) {
                priority = p.parse().ok();
                text = rest.trim_end();
                continue;
            }
        }
        if project.is_none() && text.ends_with("]]") {
            if let Some(at) = text.rfind("[[").filter(|&at| at > 0) {
                project = link_target(&text[at..]).map(str::to_owned);
                text = text[..at].trim_end();
                continue;
            }
        }
        break;
    }
    (!text.is_empty()).then(|| Task {
        date: NaiveDate::default(),
        line: 0,
        raw: raw.to_owned(),
        text: text.to_owned(),
        status,
        priority,
        project,
        for_tomorrow: false,
    })
}

/// Items of a free-form section: one per top-level bullet or paragraph.
fn notes(doc: &Doc, section: &str) -> Vec<String> {
    let mut items: Vec<String> = Vec::new();
    let mut joinable = false;
    for i in doc.section(section).unwrap_or(0..0) {
        let line = doc.text(i);
        let t = line.trim();
        if t.is_empty() || t.starts_with("<!--") || t.starts_with("%%") || heading(t).is_some() {
            joinable = false;
            continue;
        }
        let bullet = list_item(t).filter(|_| !line.starts_with([' ', '\t']));
        match (bullet, items.last_mut().filter(|_| joinable)) {
            (None, Some(last)) => {
                last.push(' ');
                last.push_str(t);
            }
            (b, _) => items.push(b.unwrap_or(t).to_owned()),
        }
        joinable = true;
    }
    items.retain(|i| !matches!(i.as_str(), "" | "-" | "[ ]" | "[x]"));
    items
}

/// `[[Folder/Name#Heading|Shown]]` gives `Name`.
pub fn link_target(text: &str) -> Option<&str> {
    let inner = text.strip_prefix("[[")?.split("]]").next()?;
    let target = inner.split(['|', '#']).next()?;
    let name = target.rsplit('/').next()?.trim();
    (!name.is_empty()).then_some(name)
}

fn push_tags(tags: &mut Vec<String>, text: &str) {
    for word in text.split(|c: char| c.is_whitespace() || c == ',') {
        if let Some(tag) = word.strip_prefix('#').and_then(clean_tag) {
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
    }
}

/// Obsidian tags allow letters, digits, `_`, `-` and `/`, and need one non-digit.
pub fn clean_tag(raw: &str) -> Option<String> {
    let raw = raw.trim().trim_start_matches('#');
    let end = raw.find(|c: char| !(c.is_alphanumeric() || "_-/".contains(c))).unwrap_or(raw.len());
    let tag = &raw[..end];
    tag.chars().any(|c| !c.is_ascii_digit()).then(|| tag.to_lowercase())
}
