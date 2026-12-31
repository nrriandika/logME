//! Moving unfinished tasks from earlier days to today.

use crate::{
    daily::{self, find_line, with_mark},
    fsx,
    md::Doc,
    parse::{task_line, Status, PRIORITIES},
    Result, Vault,
};
use chrono::{Duration, NaiveDate};
use std::collections::HashSet;

/// Days searched for unfinished tasks.
pub const LOOKBACK: i64 = 30;

struct Block {
    date: NaiveDate,
    key: String,
    /// The task and its sub-items, without the parts that are already finished.
    lines: Vec<String>,
    /// Lines in the source file to mark as moved.
    marks: Vec<(usize, String)>,
}

/// Move every open task from the lookback window to `today`. Returns how many were added.
///
/// The copy is written before the originals are marked, and tasks already on today's list
/// are not added again, so an interrupted run can simply be repeated.
pub fn run(vault: &Vault, today: NaiveDate) -> Result<usize> {
    let mut blocks = Vec::new();
    for date in (1..=LOOKBACK).rev().map(|n| today - Duration::days(n)) {
        // One unreadable day must not stop the others from being carried.
        if let Ok(Some(text)) = fsx::read(&vault.daily(date)) {
            blocks.extend(open_blocks(date, &Doc::parse(&text)));
        }
    }
    if blocks.is_empty() {
        return Ok(0);
    }

    let mut added = 0;
    daily::edit(vault, today, |doc| {
        let prose = doc.prose();
        let mut present: HashSet<String> = (0..doc.lines.len())
            .filter(|&i| prose[i])
            .filter_map(|i| task_line(doc.text(i)))
            .map(|t| t.key())
            .collect();
        // Newest wording first, then restored to oldest-first for writing.
        let mut fresh: Vec<&Block> = blocks.iter().rev().filter(|b| present.insert(b.key.clone())).collect();
        fresh.reverse();
        added = fresh.len();
        let lines: Vec<_> = fresh.iter().flat_map(|b| b.lines.iter().cloned()).collect();
        if !lines.is_empty() {
            let section = daily::ensure_section(doc, PRIORITIES);
            doc.append_to(section, &lines, true);
        }
        Ok(())
    })?;

    for day in blocks.chunk_by(|a, b| a.date == b.date) {
        fsx::update(&vault.daily(day[0].date), |text| {
            let Some(text) = text else { return Ok(None) };
            let mut doc = Doc::parse(text);
            for (line, raw) in day.iter().flat_map(|b| &b.marks) {
                if let (Some(at), Some(moved)) = (find_line(&doc, *line, raw), with_mark(raw, '>')) {
                    doc.set(at, &moved);
                }
            }
            Ok(Some(doc.render()))
        })?;
    }
    Ok(added)
}

fn open_blocks(date: NaiveDate, doc: &Doc) -> Vec<Block> {
    let prose = doc.prose();
    let indent = |i: usize| doc.text(i).len() - doc.text(i).trim_start().len();
    let mut blocks = Vec::new();
    let mut i = 0;
    while i < doc.lines.len() {
        let task = task_line(doc.text(i)).filter(|t| prose[i] && t.status == Status::Open);
        let Some(task) = task else {
            i += 1;
            continue;
        };
        let depth = indent(i);
        let mut block =
            Block { date, key: task.key(), lines: vec![doc.text(i)[depth..].to_owned()], marks: vec![(i, task.raw)] };
        i += 1;
        while i < doc.lines.len() && prose[i] && !doc.is_blank(i) && indent(i) > depth {
            match task_line(doc.text(i)) {
                Some(child) if child.status != Status::Open => {}
                child => {
                    block.lines.push(doc.text(i)[depth..].to_owned());
                    block.marks.extend(child.map(|c| (i, c.raw)));
                }
            }
            i += 1;
        }
        blocks.push(block);
    }
    blocks
}
