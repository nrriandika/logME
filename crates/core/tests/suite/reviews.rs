use crate::{at, date, no_temp_files, put, read, vault, TestVault};
use logme_core::{
    reviews::{self, is_measured_change, Kind, Outcome},
    settings::Settings,
};

fn week() -> TestVault {
    let v = vault();
    let day = |d: &str, text: &str| put(&v.daily(date(d)), text);
    day("2027-01-03", "### 09:00 — Meetings\n\nSunday of the week before\n");
    day("2027-01-04", "- [ ] Load parcels [[Migration]] #p1\n- [ ] Write docs #p2\n\n## Activity Log\n\n### 09:15 — Database Operations\n\nProject: [[ArcSDE]]\n\nQuery time reduced from 2.4s to 180ms.\n\n### 11:00 — Data Engineering\n\nProject: [[Migration]]\nTags: #win\n\nSchema mapping complete.\n\nSecond paragraph.\n\n## Blockers\n\n- VPN is down.\n- One-off\n");
    day("2027-01-05", "- [ ] Load parcels [[Migration]] #p1\n\n### 10:00\n\nNo labels here\n\n## Blockers\n\n- vpn is down\n\n## Lessons Learned\n\n- Vacuum after bulk loads\n");
    day("2027-01-10", "- [x] Load parcels [[Migration]] #p1\n\n### 23:59 — Database Operations\n\nProject: [[ArcSDE]]\n\nSunday work\n\n## Tomorrow's Focus\n\n- [ ] Write docs #p2\n- Call vendor\n- [x] Already done\n");
    day("2027-01-11", "### 00:00 — Meetings\n\nNext week\n");
    v
}

#[test]
fn week_covers_monday_to_sunday_and_counts_each_task_once() {
    let v = week();
    let r = reviews::build(&v, &Settings::default(), Kind::Weekly, date("2027-01-06"));
    assert_eq!((r.id.as_str(), r.entries.len()), ("2027-W01", 4));
    let projects: Vec<_> = r.by_project.iter().map(|t| (t.name.as_str(), t.entries, t.days)).collect();
    assert_eq!(projects, [("ArcSDE", 2, 2), ("Migration", 1, 1), ("No project", 1, 1)]);
    let categories: Vec<_> = r.by_category.iter().map(|t| (t.name.as_str(), t.entries)).collect();
    assert_eq!(categories, [("Database Operations", 2), ("Data Engineering", 1), ("No category", 1)]);
    // Carried from Monday to Sunday, done once.
    let done: Vec<_> = r.completed.iter().map(|t| t.task.text.as_str()).collect();
    assert_eq!(done, ["Load parcels", "Already done"]);
    assert_eq!(r.outstanding.len(), 1);
    assert_eq!(r.outstanding[0].dates, [date("2027-01-04")]);
    assert_eq!(r.blockers[0].dates, [date("2027-01-04"), date("2027-01-05")]);
    assert_eq!(r.next, ["Write docs (medium)", "Call vendor"]);
}

#[test]
fn weekly_file_quotes_and_links() {
    let v = week();
    let r = reviews::build(&v, &Settings::default(), Kind::Weekly, date("2027-01-04"));
    assert_eq!(reviews::write(&v, &r, at("2027-01-10 18:00"), None).unwrap(), Outcome::Created);
    let text = read(&v.weekly(chrono::Datelike::iso_week(&date("2027-01-04"))));
    for part in [
        "type: weekly\nweek: 2027-W01\nstart: 2027-01-04\nend: 2027-01-10\n",
        "# Week 1, 2027",
        "4 entries on 3 days.",
        "- Schema mapping complete. [[Migration]] ([[2027-01-04]])\n- Completed: Load parcels [[Migration]] (high) ([[2027-01-10]])",
        "| ArcSDE | 2 | 2 |",
        "## Recurring blockers\n\n- VPN is down. ([[2027-01-04]], [[2027-01-05]])\n",
        "## Technical improvements\n\n- Query time reduced from 2.4s to 180ms. [[ArcSDE]] ([[2027-01-04]])\n",
        "## Lessons learned\n\n- Vacuum after bulk loads ([[2027-01-05]])",
        "## Reflection\n",
    ] {
        assert!(text.contains(part), "missing {part:?} in\n{text}");
    }
    // Checkboxes in a review would show up as duplicate tasks in Obsidian.
    assert!(!text.contains("- [ ]") && !text.contains("- [x]"));
    no_temp_files(&v);
}

#[test]
fn regenerating_keeps_the_users_text() {
    let v = week();
    let s = Settings::default();
    let now = at("2027-01-10 18:00");
    let path = v.weekly(chrono::Datelike::iso_week(&date("2027-01-04")));
    let write = || reviews::write(&v, &reviews::build(&v, &s, Kind::Weekly, date("2027-01-04")), now, None).unwrap();
    write();
    reviews::add_reflection(&v, Kind::Weekly, date("2027-01-04"), "# Good week").unwrap();
    let mine = read(&path).replace("# Week 1, 2027\n", "# Week 1, 2027\n\nMy intro\n");
    put(&path, &mine);
    assert_eq!(write(), Outcome::Unchanged);
    assert_eq!(read(&path), mine);

    put(&v.daily(date("2027-01-06")), "### 08:00 — Learning\n\nRead the PostGIS manual\n");
    assert_eq!(write(), Outcome::Updated);
    let text = read(&path);
    assert!(text.contains("5 entries on 4 days.") && text.contains("My intro") && text.contains("\\# Good week"));
}

#[test]
fn hand_edits_in_the_generated_part_need_confirmation() {
    let v = week();
    let s = Settings::default();
    let now = at("2027-01-10 18:00");
    let path = v.weekly(chrono::Datelike::iso_week(&date("2027-01-04")));
    let build = || reviews::build(&v, &s, Kind::Weekly, date("2027-01-04"));
    reviews::write(&v, &build(), now, None).unwrap();
    // Line endings alone are not an edit.
    let crlf = read(&path).replace('\n', "\r\n");
    put(&path, &crlf);
    assert_ne!(reviews::write(&v, &build(), now, None).unwrap(), Outcome::Edited);

    let edited = read(&path).replace("Schema mapping complete.", "Schema mapping complete!");
    put(&path, &edited);
    assert_eq!(reviews::write(&v, &build(), now, None).unwrap(), Outcome::Edited);
    assert_eq!(read(&path), edited);

    let backups = v.dir().join("backups");
    assert_eq!(reviews::write(&v, &build(), now, Some(&backups)).unwrap(), Outcome::Updated);
    assert!(!read(&path).contains("complete!"));
    assert_eq!(read(&backups.join("2027-W01 20270110-180000.md")), edited);

    // A missing marker makes the end of the block unknowable.
    let broken = read(&path).replace("<!-- logme:end weekly-review -->", "");
    put(&path, &broken);
    assert_eq!(reviews::write(&v, &build(), now, Some(&backups)).unwrap_err().code(), "conflict");
    assert_eq!(read(&path), broken);
}

#[test]
fn blocks_from_before_the_rename_are_replaced_not_repeated() {
    let v = week();
    let s = Settings::default();
    let now = at("2027-01-10 18:00");
    for kind in [Kind::Daily, Kind::Weekly] {
        let path = reviews::path(&v, kind, date("2027-01-04"));
        let write = || reviews::write(&v, &reviews::build(&v, &s, kind, date("2027-01-04")), now, None).unwrap();
        write();
        let current = read(&path);
        put(&path, &current.replace("<!-- logme:", "<!-- workos:"));
        assert_eq!(write(), Outcome::Updated);
        assert_eq!(read(&path), current);
    }
}

#[test]
fn an_existing_note_without_markers_is_added_to() {
    let v = week();
    let path = v.monthly(2027, 1);
    put(&path, "my month");
    let r = reviews::build(&v, &Settings::default(), Kind::Monthly, date("2027-01-15"));
    reviews::write(&v, &r, at("2027-02-01 08:00"), None).unwrap();
    assert!(read(&path).starts_with("my month\n\n<!-- logme:begin monthly-review "));
}

#[test]
fn month_uses_only_its_days_and_includes_weekly_reflections() {
    let v = week();
    let s = Settings::default();
    put(&v.daily(date("2026-12-31")), "### 09:00 — Learning\n\nDecember\n");
    put(&v.daily(date("2027-01-31")), "### 09:00 — Learning\n\nLast day. Saved the team a day per release. #impact\n");
    put(&v.daily(date("2027-02-01")), "### 09:00 — Learning\n\nFebruary\n");
    reviews::write(&v, &reviews::build(&v, &s, Kind::Weekly, date("2027-01-04")), at("2027-01-10 18:00"), None)
        .unwrap();
    reviews::add_reflection(&v, Kind::Weekly, date("2027-01-04"), "Focus paid off.\n\nLess meetings.").unwrap();
    let r = reviews::build(&v, &s, Kind::Monthly, date("2027-01-15"));
    let text = r.markdown();
    assert_eq!(r.entries.len(), 7);
    assert!(!text.contains("December") && !text.contains("February"));
    assert!(text.contains("### [[ArcSDE]]\n\n- Entries: 2 on 2 days\n- Tasks completed: 0, still open: 0\n- Latest: Sunday work ([[2027-01-10]])"));
    assert!(text.contains("[[2027-W01]]:\n\n> Focus paid off.\n>\n> Less meetings."));
    assert!(
        text.contains("## Business impact\n\n- Last day. Saved the team a day per release. #impact ([[2027-01-31]])")
    );
    assert!(text.contains("| [[2026-W53]] | 1 |"));
}

#[test]
fn empty_sections_say_so_instead_of_inventing_content() {
    let v = vault();
    put(&v.daily(date("2027-01-04")), "### 09:00\n\nOrdinary day\n");
    let text = reviews::build(&v, &Settings::default(), Kind::Monthly, date("2027-01-04")).markdown();
    for part in [
        "No entries tagged #win",
        "No entries tagged #impact",
        "No entries tagged #improvement",
        "No entries were linked to a project",
    ] {
        assert!(text.contains(part), "{part}");
    }
    let empty = reviews::build(&v, &Settings::default(), Kind::Weekly, date("2027-03-01"));
    assert_eq!(reviews::write(&v, &empty, at("2027-03-07 09:00"), None).unwrap_err().code(), "invalid");
}

#[test]
fn unreadable_days_are_named() {
    let v = week();
    std::fs::write(v.daily(date("2027-01-07")), [0xff, 0xfe]).unwrap();
    let text = reviews::build(&v, &Settings::default(), Kind::Weekly, date("2027-01-04")).markdown();
    assert!(text.contains("**Incomplete:** these days could not be read: [[2027-01-07]]."));
}

#[test]
fn daily_review_goes_into_the_daily_file_and_is_not_read_back() {
    let v = week();
    let s = Settings::default();
    let day = date("2027-01-04");
    let before = read(&v.daily(day));
    let r = reviews::build(&v, &s, Kind::Daily, day);
    assert!(r.markdown().contains("## Blockers\n\n- VPN is down.\n- One-off"));
    reviews::write(&v, &r, at("2027-01-04 17:00"), None).unwrap();
    let after = read(&v.daily(day));
    assert!(after.starts_with(&before));
    assert!(after.contains("## Daily Review\n\n### Activities completed\n\n- 09:15 [[ArcSDE]]: Query time"));
    let again = reviews::build(&v, &s, Kind::Daily, day);
    assert_eq!((again.entries.len(), again.outstanding.len()), (2, 2));
    assert_eq!(reviews::write(&v, &again, at("2027-01-04 17:01"), None).unwrap(), Outcome::Unchanged);

    // Later captures and notes still land in their own sections.
    use logme_core::daily::{add_item, append_entry, NewItem};
    append_entry(&v, at("2027-01-04 18:00"), &crate::entry("late")).unwrap();
    add_item(&v, day, "Tomorrow's Focus", &NewItem { text: "next".into(), task: true, ..NewItem::default() }).unwrap();
    let r = reviews::build(&v, &s, Kind::Daily, day);
    assert_eq!((r.entries.len(), r.days[0].tomorrow.len()), (3, 1));
    assert_eq!(reviews::write(&v, &r, at("2027-01-04 18:01"), None).unwrap(), Outcome::Updated);
}

#[test]
fn catch_up_creates_missing_reviews_once() {
    let v = week();
    let s = Settings::default();
    let now = at("2027-02-01 08:00");
    put(&v.daily(date("2027-01-28")), "### 09:00\n\nx\n");
    assert_eq!(reviews::catch_up(&v, &s, now).unwrap(), ["2027-W04", "2027-01"]);
    put(&v.monthly(2027, 1), "mine");
    assert!(reviews::catch_up(&v, &s, now).unwrap().is_empty());
    assert_eq!(read(&v.monthly(2027, 1)), "mine");
}

#[test]
fn renamed_categories_are_counted_together() {
    let v = week();
    let mut s = Settings::default();
    s.rename_category("Database Operations", "Databases").unwrap();
    let r = reviews::build(&v, &s, Kind::Weekly, date("2027-01-04"));
    assert_eq!((r.by_category[0].name.as_str(), r.by_category[0].entries), ("Databases", 2));
}

#[test]
fn measured_changes() {
    for yes in [
        "Execution time reduced from 2.4s to 180ms.",
        "Optimized the join (2.4s -> 180ms)",
        "Tile rendering is 3x faster",
        "Improved cache hit rate by 40%",
        "Waktu query turun dari 12 detik menjadi 2 detik",
    ] {
        assert!(is_measured_change(yes), "{yes}");
    }
    for no in [
        "Meeting from 9 to 10",
        "Improved the docs",
        "Migrated data from 2019 to 2023",
        "Reduced scope after the 14:00 call",
        "",
    ] {
        assert!(!is_measured_change(no), "{no}");
    }
}
