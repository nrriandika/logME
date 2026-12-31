//! Daily, weekly and monthly reviews. Everything in a review is a count or a quote of
//! something in a daily file, with a link to the day it came from.

use crate::{
    daily, fsx,
    md::{checksum, contain, Doc, BEGIN, END},
    parse::{task_line, DayLog, Entry, Status, Task},
    settings::Settings,
    vault::{month_days, week_days, week_id},
    Error, Result, Vault,
};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Daily,
    Weekly,
    Monthly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    Created,
    Updated,
    Unchanged,
    /// The generated part was edited by hand. Nothing was written.
    Edited,
}

#[derive(Debug)]
pub struct Tally {
    pub name: String,
    pub entries: usize,
    pub days: usize,
}

/// A task with the days it was seen on in the state being reported.
#[derive(Debug)]
pub struct TaskLine {
    pub task: Task,
    pub dates: Vec<NaiveDate>,
}

#[derive(Debug)]
pub struct Blocker {
    pub text: String,
    pub dates: Vec<NaiveDate>,
    pub resolved: bool,
}

#[derive(Debug)]
pub struct Review {
    pub kind: Kind,
    /// File name without extension: `2027-01-04`, `2027-W01` or `2027-01`.
    pub id: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub days: Vec<DayLog>,
    pub unreadable: Vec<NaiveDate>,
    pub entries: Vec<Entry>,
    pub completed: Vec<TaskLine>,
    pub outstanding: Vec<TaskLine>,
    pub by_project: Vec<Tally>,
    pub by_category: Vec<Tally>,
    pub blockers: Vec<Blocker>,
    pub lessons: Vec<(NaiveDate, String)>,
    pub next: Vec<String>,
    /// What the user wrote under "Reflection" in the weekly reviews of the month.
    pub reflections: Vec<(String, String)>,
    /// Entries per ISO week of the month, without empty weeks.
    pub weeks: Vec<(String, usize)>,
}

const NO_PROJECT: &str = "No project";
const NO_CATEGORY: &str = "No category";

pub fn path(vault: &Vault, kind: Kind, date: NaiveDate) -> PathBuf {
    match kind {
        Kind::Daily => vault.daily(date),
        Kind::Weekly => vault.weekly(date.iso_week()),
        Kind::Monthly => vault.monthly(date.year(), date.month()),
    }
}

/// Collect the period containing `date`.
pub fn build(vault: &Vault, settings: &Settings, kind: Kind, date: NaiveDate) -> Review {
    let (id, range) = match kind {
        Kind::Daily => (date.to_string(), vec![date]),
        Kind::Weekly => (week_id(date.iso_week()), week_days(date)),
        Kind::Monthly => (format!("{}-{:02}", date.year(), date.month()), month_days(date)),
    };
    let (days, unreadable) = daily::load_all(vault, &range);

    let mut entries: Vec<Entry> = days.iter().flat_map(|d| d.entries.iter().cloned()).collect();
    for e in &mut entries {
        e.category = e.category.take().map(|c| settings.current_category(&c).to_owned());
    }
    let (completed, outstanding) = split_tasks(&days);
    let mut review = Review {
        kind,
        id,
        start: range[0],
        end: range[range.len() - 1],
        by_project: tally(&entries, |e| e.project.as_deref().unwrap_or(NO_PROJECT)),
        by_category: tally(&entries, |e| e.category.as_deref().unwrap_or(NO_CATEGORY)),
        blockers: blockers(&days),
        lessons: days.iter().flat_map(|d| d.lessons.iter().map(|l| (d.date, l.clone()))).collect(),
        next: next_priorities(&days, &outstanding),
        completed,
        outstanding,
        entries,
        days,
        unreadable,
        reflections: Vec::new(),
        weeks: Vec::new(),
    };
    if kind == Kind::Monthly {
        let mut weeks: BTreeMap<_, usize> = BTreeMap::new();
        for e in &review.entries {
            *weeks.entry(e.date.iso_week()).or_default() += 1;
        }
        for day in &range {
            weeks.entry(day.iso_week()).or_default();
        }
        for (week, count) in weeks {
            // A week that crosses two months is quoted in the month that holds its Thursday,
            // the same rule ISO 8601 uses for years.
            let thursday = NaiveDate::from_isoywd_opt(week.year(), week.week(), chrono::Weekday::Thu);
            if thursday.is_some_and(|t| t.month() == date.month()) {
                if let Some(text) = reflection(vault, week) {
                    review.reflections.push((week_id(week), text));
                }
            }
            if count > 0 {
                review.weeks.push((week_id(week), count));
            }
        }
    }
    review
}

fn reflection(vault: &Vault, week: chrono::IsoWeek) -> Option<String> {
    let doc = Doc::parse(&fsx::read(&vault.weekly(week)).ok()??);
    let text: Vec<_> = doc.section("Reflection")?.map(|i| doc.text(i)).collect();
    Some(text.join("\n").trim().to_owned()).filter(|t| !t.is_empty())
}

fn tally<'a>(entries: &'a [Entry], name: impl Fn(&'a Entry) -> &'a str) -> Vec<Tally> {
    let mut groups: BTreeMap<&str, (usize, BTreeSet<NaiveDate>)> = BTreeMap::new();
    for e in entries {
        let group = groups.entry(name(e)).or_default();
        group.0 += 1;
        group.1.insert(e.date);
    }
    let mut all: Vec<_> = groups
        .into_iter()
        .map(|(name, (entries, days))| Tally { name: name.to_owned(), entries, days: days.len() })
        .collect();
    all.sort_by_key(|t| std::cmp::Reverse(t.entries));
    all
}

/// The last known state of each task decides whether it is completed or outstanding, so a
/// task carried through the week is counted once.
fn split_tasks(days: &[DayLog]) -> (Vec<TaskLine>, Vec<TaskLine>) {
    let mut order: Vec<String> = Vec::new();
    let mut seen: BTreeMap<String, Vec<&Task>> = BTreeMap::new();
    for task in days.iter().flat_map(|d| &d.tasks) {
        let key = task.key();
        let states = seen.entry(key.clone()).or_default();
        if states.is_empty() {
            order.push(key);
        }
        states.push(task);
    }
    let (mut completed, mut outstanding) = (Vec::new(), Vec::new());
    for key in order {
        let states = &seen[&key];
        let last = states[states.len() - 1];
        let group = match last.status {
            Status::Done => &mut completed,
            Status::Open | Status::Moved => &mut outstanding,
            Status::Cancelled => continue,
        };
        let mut dates: Vec<_> = match last.status {
            Status::Done => states.iter().filter(|t| t.status == Status::Done).map(|t| t.date).collect(),
            _ => vec![states[0].date],
        };
        dates.dedup();
        group.push(TaskLine { task: last.clone(), dates });
    }
    let rank = |t: &TaskLine| t.task.priority.unwrap_or(4);
    completed.sort_by_key(rank);
    outstanding.sort_by_key(rank);
    (completed, outstanding)
}

fn blockers(days: &[DayLog]) -> Vec<Blocker> {
    let mut found: Vec<(String, Blocker)> = Vec::new();
    for day in days {
        for raw in &day.blockers {
            let (done, text) = strip_checkbox(raw);
            let key: String = text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
            match found.iter_mut().find(|(k, _)| *k == key) {
                Some((_, b)) => {
                    if b.dates.last() != Some(&day.date) {
                        b.dates.push(day.date);
                    }
                    b.resolved = done;
                }
                None => found.push((key, Blocker { text: text.to_owned(), dates: vec![day.date], resolved: done })),
            }
        }
    }
    let mut all: Vec<_> = found.into_iter().map(|(_, b)| b).collect();
    all.sort_by_key(|b| std::cmp::Reverse(b.dates.len()));
    all
}

fn strip_checkbox(item: &str) -> (bool, &str) {
    let rest = item.strip_prefix('[').and_then(|r| {
        let mut chars = r.chars();
        let mark = chars.next()?;
        Some((mark, chars.as_str().strip_prefix(']')?.trim()))
    });
    rest.map_or((false, item), |(mark, text)| (mark.eq_ignore_ascii_case(&'x'), text))
}

/// The most recent "Tomorrow's Focus", then high and medium priority work still open.
fn next_priorities(days: &[DayLog], outstanding: &[TaskLine]) -> Vec<String> {
    let mut next = Vec::new();
    let mut keys = BTreeSet::new();
    let focus = days.iter().rev().find(|d| !d.tomorrow.is_empty());
    for item in focus.into_iter().flat_map(|d| &d.tomorrow) {
        let task = task_line(&format!("- {item}"));
        if task.as_ref().is_some_and(|t| matches!(t.status, Status::Done | Status::Cancelled)) {
            continue;
        }
        let task = task.or_else(|| task_line(&format!("- [ ] {item}")));
        let Some(task) = task else { continue };
        if keys.insert(task.key()) {
            next.push(describe(&task));
        }
    }
    for t in outstanding.iter().filter(|t| t.task.priority.is_some_and(|p| p <= 2)) {
        if keys.insert(t.task.key()) {
            next.push(describe(&t.task));
        }
    }
    next
}

fn describe(task: &Task) -> String {
    let mut text = task.text.clone();
    if let Some(p) = &task.project {
        let _ = write!(text, " [[{p}]]");
    }
    match task.priority {
        Some(1) => text.push_str(" (high)"),
        Some(2) => text.push_str(" (medium)"),
        Some(3) => text.push_str(" (low)"),
        _ => {}
    }
    text
}

fn tagged(entry: &Entry, tags: &[&str]) -> bool {
    entry.tags.iter().any(|t| tags.contains(&t.as_str()))
}

fn is_win(e: &Entry) -> bool {
    tagged(e, &["win", "achievement", "milestone"])
}

fn is_impact(e: &Entry) -> bool {
    tagged(e, &["impact", "business-impact"])
}

fn is_improvement(e: &Entry) -> bool {
    tagged(e, &["improvement", "performance", "optimization"]) || is_measured_change(&e.body)
}

fn is_learning(e: &Entry) -> bool {
    tagged(e, &["learning", "training", "course", "certification"])
        || e.category.as_deref().is_some_and(|c| c.eq_ignore_ascii_case("learning"))
}

/// A verb of change together with "from 2.4s to 180ms", "2.4s -> 180ms", "40%" or "3x".
/// Both are required: "meeting from 9 to 10" is not an improvement.
pub fn is_measured_change(text: &str) -> bool {
    const VERBS: [&str; 26] = [
        "reduced",
        "reduces",
        "reducing",
        "improved",
        "improves",
        "increased",
        "decreased",
        "faster",
        "cut",
        "dropped",
        "optimized",
        "optimised",
        "sped",
        "speedup",
        "lowered",
        "shortened",
        "saved",
        "accelerated",
        "berkurang",
        "mengurangi",
        "turun",
        "menurunkan",
        "meningkat",
        "meningkatkan",
        "mempercepat",
        "dioptimalkan",
    ];
    let lower = text.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().map(|w| w.trim_matches(|c: char| ",.;()\"'".contains(c))).collect();
    if !words.iter().any(|w| VERBS.contains(w)) {
        return false;
    }
    let number = |w: &str| {
        w.trim_start_matches(['~', '<', '>', '$']).starts_with(|c: char| c.is_ascii_digit()) && !w.contains(':')
    };
    let near = |i: usize| words[i..].iter().take(2).any(|w| number(w));
    let has = |i: usize, options: &[&str]| words.get(i).is_some_and(|w| options.contains(w));
    (0..words.len()).any(|i| {
        let range = has(i, &["from", "dari"])
            && near(i + 1)
            && (i + 2..i + 6).any(|j| has(j, &["to", "ke", "menjadi"]) && near(j + 1));
        let arrow = i > 0 && has(i, &["->", "→"]) && near(i.saturating_sub(2)) && near(i + 1);
        let ratio = number(words[i]) && (words[i].ends_with('%') || words[i].ends_with('x'));
        range || arrow || ratio
    })
}

/// First paragraph on one line. Long entries stay readable in the daily file.
fn quote(body: &str) -> String {
    let mut lines =
        body.lines().map(str::trim).skip_while(|l| l.is_empty() || l.starts_with("```") || l.starts_with("~~~"));
    let mut text = lines.next().unwrap_or("(no text)").to_owned();
    for line in lines.take_while(|l| !l.is_empty() && !l.starts_with("```") && crate::md::list_item(l).is_none()) {
        text.push(' ');
        text.push_str(line);
    }
    text
}

fn links(dates: &[NaiveDate]) -> String {
    dates.iter().map(|d| format!("[[{d}]]")).collect::<Vec<_>>().join(", ")
}

fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

struct Out(String);

impl Out {
    fn section(&mut self, title: &str, items: Vec<String>, empty: &str) {
        let _ = write!(self.0, "## {title}\n\n");
        self.items(items, empty);
    }

    fn items(&mut self, items: Vec<String>, empty: &str) {
        if items.is_empty() {
            let _ = write!(self.0, "_{empty}_\n\n");
        } else {
            for item in items {
                let _ = writeln!(self.0, "- {item}");
            }
            self.0.push('\n');
        }
    }

    fn table(&mut self, label: &str, rows: &[Tally]) {
        if rows.is_empty() {
            return;
        }
        let _ = write!(self.0, "| {label} | Entries | Days |\n| --- | ---: | ---: |\n");
        for r in rows {
            let _ = writeln!(self.0, "| {} | {} | {} |", r.name.replace('|', "\\|"), r.entries, r.days);
        }
        self.0.push('\n');
    }
}

impl Review {
    pub fn is_empty(&self) -> bool {
        self.days.iter().all(|d| {
            d.entries.is_empty()
                && d.tasks.is_empty()
                && d.blockers.is_empty()
                && d.lessons.is_empty()
                && d.tomorrow.is_empty()
        })
    }

    pub fn title(&self) -> String {
        match self.kind {
            Kind::Daily => crate::vault::long_date(self.start),
            Kind::Weekly => {
                let week = self.start.iso_week();
                format!("Week {}, {}", week.week(), week.year())
            }
            Kind::Monthly => self.start.format("%B %Y").to_string(),
        }
    }

    /// Everything, for the preview in the app.
    pub fn markdown(&self) -> String {
        match self.kind {
            Kind::Daily => self.daily(true),
            Kind::Weekly => self.weekly(),
            Kind::Monthly => self.monthly(),
        }
    }

    fn quotes(&self, keep: impl Fn(&Entry) -> bool) -> Vec<String> {
        let project = |e: &Entry| e.project.as_ref().map(|p| format!(" [[{p}]]")).unwrap_or_default();
        self.entries
            .iter()
            .filter(|e| keep(e))
            .map(|e| format!("{}{} ([[{}]])", quote(&e.body), project(e), e.date))
            .collect()
    }

    fn done(&self) -> Vec<String> {
        self.completed.iter().map(|t| format!("{} ({})", describe(&t.task), links(&t.dates))).collect()
    }

    fn open(&self) -> Vec<String> {
        self.outstanding.iter().map(|t| format!("{} (since [[{}]])", describe(&t.task), t.dates[0])).collect()
    }

    fn intro(&self) -> Out {
        let mut out = Out(String::new());
        if self.kind != Kind::Daily {
            let _ = write!(
                out.0,
                "{} on {}.\n\n",
                count(self.entries.len(), "entry", "entries"),
                count(self.entries.iter().map(|e| e.date).collect::<BTreeSet<_>>().len(), "day", "days"),
            );
        }
        if !self.unreadable.is_empty() {
            let _ = write!(out.0, "**Incomplete:** these days could not be read: {}.\n\n", links(&self.unreadable));
        }
        out
    }

    /// `full` repeats the sections that the daily file already contains.
    fn daily(&self, full: bool) -> String {
        let mut out = self.intro();
        let activities = self
            .entries
            .iter()
            .map(|e| {
                let label = e.project.as_ref().map(|p| format!("[[{p}]]")).or_else(|| e.category.clone());
                format!("{} {}{}", e.time, label.map(|l| format!("{l}: ")).unwrap_or_default(), quote(&e.body))
            })
            .collect();
        let tasks = |list: &[TaskLine]| list.iter().map(|t| describe(&t.task)).collect::<Vec<_>>();
        out.section("Activities completed", activities, "No activity recorded.");
        out.section("Completed tasks", tasks(&self.completed), "No completed tasks.");
        let unfinished: Vec<_> =
            self.outstanding.iter().filter(|t| !t.task.for_tomorrow).map(|t| describe(&t.task)).collect();
        out.section("Unfinished tasks", unfinished, "Nothing left open.");
        if full {
            out.section("Blockers", self.blockers.iter().map(|b| b.text.clone()).collect(), "No blockers recorded.");
            out.section("Lessons learned", self.lessons.iter().map(|l| l.1.clone()).collect(), "No lessons recorded.");
            let tomorrow = self.days.iter().flat_map(|d| &d.tomorrow).map(|t| strip_checkbox(t).1.to_owned());
            out.section("Priorities for tomorrow", tomorrow.collect(), "Nothing planned yet.");
        }
        out.0
    }

    fn weekly(&self) -> String {
        let mut out = self.intro();
        let mut wins = self.quotes(is_win);
        wins.extend(
            self.completed
                .iter()
                .filter(|t| t.task.priority == Some(1))
                .map(|t| format!("Completed: {} ({})", describe(&t.task), links(&t.dates))),
        );
        out.section("Key accomplishments", wins, "No entries tagged #win and no high-priority tasks completed.");

        out.0.push_str("## Activity breakdown\n\n");
        out.table("Project", &self.by_project);
        out.table("Category", &self.by_category);
        if self.entries.is_empty() {
            out.0.push_str("_No activity recorded._\n\n");
        }
        out.section("Completed tasks", self.done(), "No completed tasks.");
        out.section("Outstanding tasks", self.open(), "Nothing left open.");

        let (repeated, once): (Vec<_>, Vec<_>) = self.blockers.iter().partition(|b| b.dates.len() > 1);
        let line =
            |b: &&Blocker| format!("{} ({}){}", b.text, links(&b.dates), if b.resolved { ", resolved" } else { "" });
        out.section(
            "Recurring blockers",
            repeated.iter().map(line).collect(),
            "No blocker was recorded on more than one day.",
        );
        if !once.is_empty() {
            out.0.push_str("### Recorded once\n\n");
            out.items(once.iter().map(line).collect(), "");
        }
        out.section(
            "Technical improvements",
            self.quotes(is_improvement),
            "No entries tagged #improvement or reporting a before and after measurement.",
        );
        out.section("Lessons learned", self.lesson_lines(), "No lessons recorded.");
        out.section("Next week's priorities", self.next.clone(), "Nothing planned yet.");
        out.0
    }

    fn lesson_lines(&self) -> Vec<String> {
        self.lessons.iter().map(|(d, l)| format!("{l} ([[{d}]])")).collect()
    }

    fn monthly(&self) -> String {
        let mut out = self.intro();
        let mut wins = self.quotes(is_win);
        wins.extend(
            self.completed
                .iter()
                .filter(|t| t.task.priority == Some(1))
                .map(|t| format!("Completed: {} ({})", describe(&t.task), links(&t.dates))),
        );
        out.section("Major achievements", wins, "No entries tagged #win and no high-priority tasks completed.");

        out.0.push_str("## Project progress\n\n");
        for p in self.by_project.iter().filter(|p| p.name != NO_PROJECT) {
            let of = |t: &&TaskLine| t.task.project.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(&p.name));
            let latest = self.entries.iter().rev().find(|e| e.project.as_deref() == Some(&p.name));
            let _ = write!(
                out.0,
                "### [[{}]]\n\n- Entries: {} on {}\n- Tasks completed: {}, still open: {}\n",
                p.name,
                p.entries,
                count(p.days, "day", "days"),
                self.completed.iter().filter(of).count(),
                self.outstanding.iter().filter(of).count(),
            );
            if let Some(e) = latest {
                let _ = writeln!(out.0, "- Latest: {} ([[{}]])", quote(&e.body), e.date);
            }
            out.0.push('\n');
        }
        if self.by_project.iter().all(|p| p.name == NO_PROJECT) {
            out.0.push_str("_No entries were linked to a project._\n\n");
        }
        out.section(
            "Engineering improvements",
            self.quotes(is_improvement),
            "No entries tagged #improvement or reporting a before and after measurement.",
        );
        out.section("Business impact", self.quotes(is_impact), "No entries tagged #impact.");

        out.0.push_str("## Professional development\n\n");
        let mut growth = self.quotes(is_learning);
        growth.extend(self.lesson_lines().into_iter().map(|l| format!("Lesson: {l}")));
        out.items(growth, "No learning entries or lessons recorded.");

        out.0.push_str("## Activity breakdown\n\n");
        out.table("Category", &self.by_category);
        out.0.push_str("| Week | Entries |\n| --- | ---: |\n");
        for (week, count) in &self.weeks {
            let _ = writeln!(out.0, "| [[{week}]] | {count} |");
        }
        out.0.push('\n');
        if !self.reflections.is_empty() {
            out.0.push_str("## From the weekly reviews\n\n");
            for (week, text) in &self.reflections {
                let quoted: Vec<_> = text.lines().map(|l| format!("> {l}").trim_end().to_owned()).collect();
                let _ = write!(out.0, "[[{week}]]:\n\n{}\n\n", quoted.join("\n"));
            }
        }
        out.0
    }
}

/// Write the review into its file. Text outside the generated block is never changed.
///
/// `replace_edits` allows overwriting a block the user edited by hand. The previous file
/// is first copied into the given folder.
pub fn write(vault: &Vault, review: &Review, now: NaiveDateTime, replace_edits: Option<&Path>) -> Result<Outcome> {
    if review.is_empty() {
        return Err(Error::Invalid("There is nothing in the daily logs for this period yet.".into()));
    }
    let (id, body) = match review.kind {
        Kind::Daily => {
            // One level deeper, because this block sits inside the daily file.
            let nested = format!("\n\n{}", review.daily(false)).replace("\n## ", "\n### ");
            ("daily-review", format!("## Daily Review{nested}"))
        }
        Kind::Weekly => ("weekly-review", review.weekly()),
        Kind::Monthly => ("monthly-review", review.monthly()),
    };
    // Quoted text must not be able to end the block early.
    let body = body.trim_end().replace("<!-- logme:", "<!-- logme").replace("<!-- workos:", "<!-- workos");
    let mut block = vec![format!("{BEGIN}{id} {} -->", checksum(&body))];
    block.extend(body.lines().map(str::to_owned));
    block.push(format!("{END}{id} -->"));

    let path = path(vault, review.kind, review.start);
    let mut outcome = Outcome::Unchanged;
    let wrote = fsx::update(&path, |text| {
        let Some(text) = text.filter(|t| !t.trim().is_empty()) else {
            outcome = Outcome::Created;
            return Ok(Some(new_file(review, &block)));
        };
        outcome = Outcome::Updated;
        let mut doc = Doc::parse(text);
        match doc.block(id) {
            Some(range) => {
                let inner: Vec<_> = (range.start + 1..range.end - 1).map(|i| doc.text(i)).collect();
                let edited = !doc.text(range.start).contains(&checksum(&inner.join("\n")));
                if edited {
                    let Some(backups) = replace_edits else {
                        outcome = Outcome::Edited;
                        return Ok(None);
                    };
                    let name = format!("{} {}.md", review.id, now.format("%Y%m%d-%H%M%S"));
                    fsx::update(&backups.join(name), |_| Ok(Some(text.to_owned())))?;
                }
                let at = range.start;
                let ends_file = range.end == doc.lines.len() && !text.ends_with('\n');
                doc.lines.drain(range);
                doc.insert(at, &block);
                if ends_file {
                    let last = at + block.len() - 1;
                    let bare = doc.text(last).len();
                    doc.lines[last].truncate(bare);
                }
            }
            None if doc.has_marker(id) => {
                return Err(Error::Conflict(format!(
                    "The generated section in {}.md has lost one of its markers. Delete the comment that is left of the two, then try again.",
                    review.id
                )))
            }
            None => {
                let mut new = block.clone();
                if doc.lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    new.insert(0, String::new());
                }
                let end = doc.lines.len();
                doc.insert(end, &new);
            }
        }
        Ok(Some(doc.render()))
    })?;
    Ok(if wrote || outcome == Outcome::Edited { outcome } else { Outcome::Unchanged })
}

fn new_file(review: &Review, block: &[String]) -> String {
    let front = match review.kind {
        Kind::Weekly => format!("type: weekly\nweek: {}\nstart: {}\nend: {}", review.id, review.start, review.end),
        _ => format!("type: monthly\nmonth: {}", review.id),
    };
    format!(
        "---\n{front}\ntags: [worklog, review]\n---\n\n# {}\n\n{}\n\n## Reflection\n",
        review.title(),
        block.join("\n")
    )
}

/// Generate last week's and last month's review if they were never made. Existing files
/// are left alone. Returns the ids that were created.
pub fn catch_up(vault: &Vault, settings: &Settings, now: NaiveDateTime) -> Result<Vec<String>> {
    let today = now.date();
    let last_week = today - Duration::days(7);
    let last_month = month_days(today)[0] - Duration::days(1);
    let mut created = Vec::new();
    for (kind, date) in [(Kind::Weekly, last_week), (Kind::Monthly, last_month)] {
        if path(vault, kind, date).exists() {
            continue;
        }
        let review = build(vault, settings, kind, date);
        // Do not write an incomplete review nobody asked for.
        if !review.is_empty() && review.unreadable.is_empty() && write(vault, &review, now, None)? == Outcome::Created {
            created.push(review.id);
        }
    }
    Ok(created)
}

/// Add text to the part of a weekly or monthly review that is never regenerated.
pub fn add_reflection(vault: &Vault, kind: Kind, date: NaiveDate, text: &str) -> Result<()> {
    if text.trim().is_empty() {
        return Err(Error::Invalid("Write something before saving.".into()));
    }
    fsx::update(&path(vault, kind, date), |now| {
        let now = now.ok_or_else(|| Error::Invalid("Generate the review first.".into()))?;
        let mut doc = Doc::parse(now);
        if doc.section("Reflection").is_none() {
            let end = doc.lines.len();
            doc.insert(end, &[String::new(), "## Reflection".into()]);
        }
        let section = doc.section("Reflection").unwrap_or(doc.lines.len()..doc.lines.len());
        doc.append_to(section, &contain(text), false);
        Ok(Some(doc.render()))
    })
    .map(drop)
}
