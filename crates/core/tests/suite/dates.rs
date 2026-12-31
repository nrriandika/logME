use crate::{at, date, entry, read, vault};
use chrono::Datelike;
use logme_core::{
    daily::append_entry,
    vault::{month_days, week_days, week_id},
};

#[test]
fn entries_around_midnight_go_to_their_own_day() {
    let v = vault();
    let a = append_entry(&v, at("2026-12-31 23:59"), &entry("last")).unwrap();
    let b = append_entry(&v, at("2027-01-01 00:00"), &entry("first")).unwrap();
    assert!(a.path.ends_with("logME/Daily/2026/12/2026-12-31.md"));
    assert!(b.path.ends_with("logME/Daily/2027/01/2027-01-01.md"));
    assert!(read(&a.path).contains("### 23:59") && !read(&a.path).contains("first"));
    assert!(read(&b.path).contains("### 00:00"));
    assert!(read(&b.path).contains("# Friday, 1 January 2027"));
}

#[test]
fn iso_weeks_at_year_boundaries() {
    // 1 January 2027 is a Friday and belongs to the last week of 2026.
    assert_eq!(week_id(date("2027-01-01").iso_week()), "2026-W53");
    assert_eq!(week_id(date("2027-01-04").iso_week()), "2027-W01");
    // 30 December 2024 already belongs to 2025.
    assert_eq!(week_id(date("2024-12-30").iso_week()), "2025-W01");
    let v = vault();
    assert!(v.weekly(date("2027-01-01").iso_week()).ends_with("Weekly/2026/2026-W53.md"));
    assert!(v.monthly(2027, 1).ends_with("Monthly/2027/2027-01.md"));
}

#[test]
fn weeks_and_months_have_the_right_days() {
    let week = week_days(date("2027-01-03"));
    assert_eq!((week[0], week[6]), (date("2026-12-28"), date("2027-01-03")));
    assert_eq!(month_days(date("2028-02-10")).len(), 29);
    assert_eq!(month_days(date("2027-12-31")).len(), 31);
}

#[test]
fn only_well_placed_daily_files_are_listed() {
    let v = vault();
    append_entry(&v, at("2027-01-04 09:00"), &entry("x")).unwrap();
    append_entry(&v, at("2026-12-31 09:00"), &entry("x")).unwrap();
    crate::put(&v.root().join("Daily/2027/01/notes.md"), "x");
    crate::put(&v.root().join("Daily/2027/02/2027-01-05.md"), "x");
    assert_eq!(v.days(), [date("2027-01-04"), date("2026-12-31")]);
}
