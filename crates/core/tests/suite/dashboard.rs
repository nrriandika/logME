use crate::{date, put, vault};
use logme_core::{dashboard, projects, settings::Settings};

#[test]
fn shows_today_recent_and_unfinished() {
    let v = vault();
    let today = date("2027-01-06");
    projects::ensure(&v, "GIS", today).unwrap();
    put(&v.daily(date("2027-01-04")), "- [ ] A [[GIS]]\n- [>] Dropped\n- [ ] Finished later\n\n### 09:00 — Learning\n\nProject: [[gis]]\n\nfirst\n\n### 10:00\n\nsecond\n");
    put(&v.daily(date("2027-01-05")), "- [x] Finished later\n");
    put(&v.daily(today), "- [ ] Today\n\n### 08:00 — Learning\n\nnow\n");
    std::fs::write(v.daily(date("2027-01-02")), [0xff, 0xfe]).unwrap();
    let d = dashboard::build(&v, &Settings::default(), today).unwrap();
    assert_eq!(d.today.entries.len(), 1);
    assert_eq!(d.recent.iter().map(|e| e.body.as_str()).collect::<Vec<_>>(), ["second", "first"]);
    assert_eq!(d.unfinished.iter().map(|t| t.text.as_str()).collect::<Vec<_>>(), ["A"]);
    assert_eq!((d.projects[0].entries, d.projects[0].open_tasks), (1, 1));
    assert_eq!(d.week.iter().map(|w| w.1).collect::<Vec<_>>(), [2, 0, 1, 0, 0, 0, 0]);
    assert_eq!((d.week_categories[0].name.as_str(), d.week_categories[0].count), ("Learning", 2));
    assert_eq!(d.week_projects, 1);
    assert_eq!(d.unreadable, [date("2027-01-02")]);
}

#[test]
fn works_on_an_empty_vault() {
    let v = vault();
    let d = dashboard::build(&v, &Settings::default(), date("2027-01-06")).unwrap();
    assert!(!d.today.exists && d.recent.is_empty() && d.projects.is_empty());
    assert!(dashboard::logs(&v, "", 0, 10).rows.is_empty());
}

#[test]
fn log_search_and_paging() {
    let v = vault();
    for n in 1..=5 {
        put(
            &v.daily(date(&format!("2027-01-0{n}"))),
            &format!("### 09:00\n\nDay {n} {}\n", if n % 2 == 1 { "GiST index" } else { "" }),
        );
    }
    let page = dashboard::logs(&v, "", 0, 2);
    assert!(page.more && page.rows[0].date == date("2027-01-05") && page.rows[0].entries == 1);
    let page = dashboard::logs(&v, " gist ", 1, 5);
    assert_eq!(page.rows.iter().map(|r| r.date).collect::<Vec<_>>(), [date("2027-01-03"), date("2027-01-01")]);
    assert_eq!(page.rows[0].matches, ["Day 3 GiST index"]);
    assert!(!page.more);
}
