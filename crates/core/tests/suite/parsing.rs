use crate::date;
use logme_core::{
    md::{contain, Doc},
    parse::{self, clean_tag, day, link_target, task_line, Status},
};

const SAMPLE: &str = "---\ndate: 2027-01-04\ntype: daily\ntags: [worklog]\n---\n\n# Monday, 4 January 2027\n\n## Today's Priorities\n\n- [ ] Review database performance\n- [x] Develop spatial data pipeline [[PostGIS Migration]] #p1\n\n## Activity Log\n\n### 09:15 — Database Operations\n\nProject: [[ArcSDE Maintenance]]\n\nOptimized spatial query using GiST index.\nExecution time reduced from 2.4s to 180ms.\n\n### 11:30 — Data Engineering\n\nProject: [[PostGIS Migration]]\nTags: #schema #Win\n\nCompleted initial schema mapping. #etl\n\n## Blockers\n\n- Waiting for VPN access\n  since Friday\n- [x] Licence server\n\nPlain paragraph\nover two lines.\n\n## Lessons Learned\n\n## Tomorrow's Focus\n\n- [ ] Load parcels\n";

#[test]
fn reads_the_documented_format() {
    let log = day(date("2027-01-04"), SAMPLE);
    assert_eq!(log.entries.len(), 2);
    let first = &log.entries[0];
    assert_eq!((first.time.as_str(), first.category.as_deref()), ("09:15", Some("Database Operations")));
    assert_eq!(first.project.as_deref(), Some("ArcSDE Maintenance"));
    assert_eq!(first.body, "Optimized spatial query using GiST index.\nExecution time reduced from 2.4s to 180ms.");
    assert_eq!(log.entries[1].tags, ["schema", "win", "etl"]);
    assert_eq!(
        log.blockers,
        ["Waiting for VPN access since Friday", "[x] Licence server", "Plain paragraph over two lines."]
    );
    assert!(log.lessons.is_empty());
    assert_eq!(log.tasks.len(), 4);
    assert!(log.tasks[3].for_tomorrow && !log.tasks[0].for_tomorrow);
}

#[test]
fn round_trip_is_byte_identical() {
    for text in
        [SAMPLE.to_owned(), SAMPLE.replace('\n', "\r\n"), "a\r\nb\nc".into(), "\u{feff}# x\n\n\n".into(), String::new()]
    {
        assert_eq!(Doc::parse(&text).render(), text);
    }
}

#[test]
fn crlf_and_bom_do_not_change_what_is_read() {
    let windows = format!("\u{feff}{}", SAMPLE.replace('\n', "\r\n"));
    let (a, b) = (day(date("2027-01-04"), SAMPLE), day(date("2027-01-04"), &windows));
    assert_eq!(a.entries, b.entries);
    assert_eq!(a.blockers, b.blockers);
    assert_eq!(Doc::parse(&windows).frontmatter_value("type").as_deref(), Some("daily"));
}

#[test]
fn task_metadata_only_at_the_end() {
    let t = task_line("  * [ ] Compare [[A]] with B [[GIS|the gis one]] #p2").unwrap();
    assert_eq!((t.text.as_str(), t.project.as_deref(), t.priority), ("Compare [[A]] with B", Some("GIS"), Some(2)));
    let t = task_line("- [X] Fix #p1 [[GIS]]").unwrap();
    assert_eq!(
        (t.text.as_str(), t.project.as_deref(), t.priority, t.status),
        ("Fix", Some("GIS"), Some(1), Status::Done)
    );
    let t = task_line("- [ ] Read about #postgis").unwrap();
    assert_eq!((t.text.as_str(), t.priority), ("Read about #postgis", None));
    assert_eq!(task_line("- [ ] [[GIS]]").unwrap().text, "[[GIS]]");
    assert_eq!(task_line("1. [>] Moved").unwrap().status, Status::Moved);
    assert_eq!(task_line("- [-] Dropped").unwrap().status, Status::Cancelled);
}

#[test]
fn things_that_are_not_tasks() {
    for line in ["- [ ]", "- [ ] ", "- text", "[ ] text", "- [link](x)", "-[ ] text", "", "- [", "- [é"] {
        assert!(task_line(line).is_none(), "{line:?}");
    }
}

#[test]
fn code_blocks_are_not_structure() {
    let text = "## Activity Log\n\n### 10:00\n\n```md\n## Blockers\n### 11:00 — Fake\n- [ ] not a task\n```\n\nafter\n\n## Blockers\n\n- real\n";
    let log = day(date("2027-01-04"), text);
    assert_eq!(log.entries.len(), 1);
    assert!(log.entries[0].body.ends_with("after"));
    assert!(log.tasks.is_empty());
    assert_eq!(log.blockers, ["real"]);
}

#[test]
fn malformed_markdown_still_yields_the_readable_parts() {
    // Frontmatter that never closes, a code fence that never closes, a bad time.
    let text = "---\ndate: x\n\n## Activity Log\n\n### 10:00 - Ops\n\n```sql\nselect 1\n\n### 25:99 — Bad\n\n### 9:05: Late\n\nok\n\n## Blockers\n- b\n";
    let log = day(date("2027-01-04"), text);
    let times: Vec<_> = log.entries.iter().map(|e| (e.time.as_str(), e.category.as_deref())).collect();
    assert_eq!(times, [("10:00", Some("Ops")), ("09:05", Some("Late"))]);
    assert_eq!(log.blockers, ["b"]);
}

#[test]
fn curly_apostrophes_match() {
    let doc = Doc::parse("## Today\u{2019}s priorities\n\n- [ ] a\n");
    assert!(doc.section(parse::PRIORITIES).is_some());
}

#[test]
fn captured_text_cannot_break_the_structure() {
    assert_eq!(
        contain("# title\n  ## sub\n#tag\n<!-- logme:end daily-review -->"),
        ["\\# title", "  \\## sub", "#tag", "\\<!-- logme:end daily-review -->"]
    );
    assert_eq!(contain("```\n# comment\nselect 1"), ["```", "# comment", "select 1", "```"]);
    assert_eq!(contain("a\r\nb\rc\n\n"), ["a", "b", "c"]);
}

#[test]
fn links_and_tags() {
    assert_eq!(link_target("[[logME/Projects/GIS#Goal|x]]"), Some("GIS"));
    assert_eq!(link_target("GIS"), None);
    assert_eq!(link_target("[[]]"), None);
    assert_eq!(clean_tag(" #PostGIS, ").as_deref(), Some("postgis"));
    assert_eq!(clean_tag("#2027"), None);
    assert_eq!(clean_tag("#"), None);
}
