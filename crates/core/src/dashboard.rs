//! What the Today, Logs and Projects screens show.

use crate::{
    daily, fsx,
    parse::{self, DayLog, Entry, Status, Task},
    projects,
    settings::Settings,
    vault::week_days,
    Result, Vault,
};
use chrono::{Duration, NaiveDate};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

const WINDOW: i64 = crate::carryover::LOOKBACK;
const RECENT: usize = 8;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Count {
    pub name: String,
    pub count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRow {
    pub name: String,
    pub archived: bool,
    /// Entries in the last 30 days.
    pub entries: usize,
    pub open_tasks: usize,
    pub last_entry: Option<NaiveDate>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Dashboard {
    pub today: DayLog,
    /// Entries from before today, newest first.
    pub recent: Vec<Entry>,
    /// Open tasks from earlier days, oldest first.
    pub unfinished: Vec<Task>,
    pub projects: Vec<ProjectRow>,
    pub week: Vec<(NaiveDate, usize)>,
    pub week_categories: Vec<Count>,
    /// How many projects have an entry this week.
    pub week_projects: usize,
    pub unreadable: Vec<NaiveDate>,
}

pub fn build(vault: &Vault, settings: &Settings, today: NaiveDate) -> Result<Dashboard> {
    let dates: Vec<_> = (0..=WINDOW).rev().map(|n| today - Duration::days(n)).collect();
    let (mut days, unreadable) = daily::load_all(vault, &dates);

    let open = latest_open(&days);
    let projects = project_rows(vault, &days, &open);
    let week: Vec<_> = week_days(today)
        .into_iter()
        .map(|d| (d, days.iter().find(|x| x.date == d).map_or(0, |x| x.entries.len())))
        .collect();
    let mut week_categories: Vec<Count> = Vec::new();
    let mut week_projects = HashSet::new();
    for e in days.iter().filter(|d| d.date >= week[0].0).flat_map(|d| &d.entries) {
        week_projects.extend(e.project.as_deref().map(str::to_lowercase));
        let name = e.category.as_deref().map_or("No category", |c| settings.current_category(c));
        match week_categories.iter_mut().find(|c| c.name == name) {
            Some(c) => c.count += 1,
            None => week_categories.push(Count { name: name.to_owned(), count: 1 }),
        }
    }
    week_categories.sort_by(|a, b| b.count.cmp(&a.count).then_with(|| a.name.cmp(&b.name)));

    let current = match days.last() {
        Some(d) if d.date == today => days.pop().unwrap_or_default(),
        _ => DayLog { date: today, ..DayLog::default() },
    };
    let recent = days.iter().rev().flat_map(|d| d.entries.iter().rev()).take(RECENT).cloned().collect();
    Ok(Dashboard {
        unfinished: open.into_iter().filter(|t| t.date < today).collect(),
        today: current,
        recent,
        projects,
        week,
        week_categories,
        week_projects: week_projects.len(),
        unreadable,
    })
}

/// Tasks whose most recent mention is still open.
fn latest_open(days: &[DayLog]) -> Vec<Task> {
    let mut latest: HashMap<String, &Task> = HashMap::new();
    for task in days.iter().flat_map(|d| &d.tasks) {
        latest.insert(task.key(), task);
    }
    let mut open: Vec<_> = latest.into_values().filter(|t| t.status == Status::Open).cloned().collect();
    open.sort_by_key(|t| (t.date, t.line));
    open
}

fn project_rows(vault: &Vault, days: &[DayLog], open: &[Task]) -> Vec<ProjectRow> {
    projects::list(vault)
        .into_iter()
        .map(|p| {
            let same = |name: &Option<String>| name.as_ref().is_some_and(|n| n.to_lowercase() == p.name.to_lowercase());
            let mine = || days.iter().flat_map(|d| &d.entries).filter(|e| same(&e.project));
            ProjectRow {
                entries: mine().count(),
                last_entry: mine().map(|e| e.date).max(),
                open_tasks: open.iter().filter(|t| same(&t.project)).count(),
                name: p.name,
                archived: p.archived,
            }
        })
        .collect()
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogRow {
    pub date: NaiveDate,
    pub entries: usize,
    /// Lines that contain the search text.
    pub matches: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogPage {
    pub rows: Vec<LogRow>,
    pub more: bool,
}

/// Days newest first. With a query, only days that contain it.
pub fn logs(vault: &Vault, query: &str, skip: usize, take: usize) -> LogPage {
    let query = query.trim().to_lowercase();
    let mut rows = vault
        .days()
        .into_iter()
        .filter_map(|date| {
            // The unfiltered list only reads the files it is about to show.
            if query.is_empty() {
                return Some((date, None));
            }
            let text = fsx::read(&vault.daily(date)).ok()??;
            text.to_lowercase().contains(&query).then_some((date, Some(text)))
        })
        .skip(skip);
    let page: Vec<_> = rows.by_ref().take(take).collect();
    let more = rows.next().is_some();
    let rows = page
        .into_iter()
        .map(|(date, text)| {
            let text = text.or_else(|| fsx::read(&vault.daily(date)).ok().flatten()).unwrap_or_default();
            let hit = |l: &&str| !query.is_empty() && l.to_lowercase().contains(&query);
            LogRow {
                date,
                entries: parse::day(date, &text).entries.len(),
                matches: text.lines().filter(hit).take(3).map(|l| l.trim().to_owned()).collect(),
            }
        })
        .collect();
    LogPage { rows, more }
}
