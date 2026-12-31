use crate::{at, date, entry, entry_in, no_temp_files, put, read, vault};
use logme_core::{
    daily::{add_item, append_entry, load, set_task_done, NewEntry, NewItem},
    parse::{Status, ACTIVITY, BLOCKERS, PRIORITIES, TOMORROW},
    Vault,
};
use std::fs;

fn task(text: &str) -> NewItem {
    NewItem { text: text.into(), task: true, ..NewItem::default() }
}

#[test]
fn first_capture_creates_the_documented_file() {
    let v = vault();
    let new = entry_in(
        "Optimized spatial query using GiST index.\nExecution time reduced from 2.4s to 180ms.",
        "ArcSDE Maintenance",
        "Database Operations",
    );
    let saved = append_entry(&v, at("2027-01-04 09:15"), &new).unwrap();
    assert_eq!(
        read(&saved.path),
        "---\ndate: 2027-01-04\ntype: daily\ntags: [worklog]\n---\n\n# Monday, 4 January 2027\n\n## Today's Priorities\n\n## Activity Log\n\n### 09:15 — Database Operations\n\nProject: [[ArcSDE Maintenance]]\n\nOptimized spatial query using GiST index.\nExecution time reduced from 2.4s to 180ms.\n\n## Blockers\n\n## Lessons Learned\n\n## Tomorrow's Focus\n"
    );
    no_temp_files(&v);
}

#[test]
fn appending_keeps_every_existing_byte() {
    let v = vault();
    let before = "---\ndate: 2027-01-04\ncustom:   {weird: yaml}\n---\n\n# My own title\n\nintro *text*   \n\n## Activity Log\n\n### 08:00 — Ops\n\nfirst\n\n\n\n## Blockers\n\t- odd   indent\n\n## My Section\n| a|b |\n";
    let path = v.daily(date("2027-01-04"));
    for text in [before.to_owned(), before.replace('\n', "\r\n")] {
        put(&path, &text);
        append_entry(&v, at("2027-01-04 09:15"), &entry("second")).unwrap();
        let after = read(&path);
        let eol = if text.contains('\r') { "\r\n" } else { "\n" };
        let added = format!("{eol}### 09:15{eol}{eol}second{eol}");
        assert_eq!(after.replacen(&added, "", 1), text);
        assert_eq!(load(&v, date("2027-01-04")).unwrap().entries.len(), 2);
        assert_eq!(after.contains('\r'), text.contains('\r'));
    }
}

#[test]
fn missing_sections_are_restored_in_order() {
    let v = vault();
    let path = v.daily(date("2027-01-04"));
    put(&path, "# Notes\n\nmine\n\n## Lessons Learned\n\n- a");
    append_entry(&v, at("2027-01-04 09:15"), &entry("done")).unwrap();
    add_item(&v, date("2027-01-04"), BLOCKERS, &NewItem { text: "stuck".into(), ..NewItem::default() }).unwrap();
    add_item(&v, date("2027-01-04"), TOMORROW, &task("later")).unwrap();
    assert_eq!(
        read(&path),
        "# Notes\n\nmine\n\n## Activity Log\n\n### 09:15\n\ndone\n\n## Blockers\n\n- stuck\n\n## Lessons Learned\n\n- a\n\n## Tomorrow's Focus\n\n- [ ] later\n"
    );
}

#[test]
fn blank_file_gets_the_template_and_custom_templates_are_used() {
    let v = vault();
    put(&v.daily(date("2027-01-04")), "\n  \n");
    put(&v.template(), "# {{title}} ({{date}})\n\n## Standup\n\n## Activity Log\n");
    append_entry(&v, at("2027-01-04 09:15"), &entry("x")).unwrap();
    assert_eq!(
        read(&v.daily(date("2027-01-04"))),
        "# Monday, 4 January 2027 (2027-01-04)\n\n## Standup\n\n## Activity Log\n\n### 09:15\n\nx\n"
    );
}

#[test]
fn saving_twice_in_a_minute_writes_once() {
    let v = vault();
    let new = NewEntry { tags: vec!["#Win".into(), "bad tag!".into(), "".into()], ..entry_in("a\n\n- b", "P", "C") };
    assert!(!append_entry(&v, at("2027-01-04 09:15"), &new).unwrap().duplicate);
    assert!(append_entry(&v, at("2027-01-04 09:15"), &new).unwrap().duplicate);
    assert!(!append_entry(&v, at("2027-01-04 09:16"), &new).unwrap().duplicate);
    assert!(!append_entry(&v, at("2027-01-04 09:16"), &entry("other")).unwrap().duplicate);
    let log = load(&v, date("2027-01-04")).unwrap();
    assert_eq!(log.entries.len(), 3);
    assert_eq!(log.entries[0].tags, ["win", "bad"]);
}

#[test]
fn text_that_looks_like_structure_stays_in_its_entry() {
    let v = vault();
    let text = "## Blockers\n### 10:00 — Fake\n```sql\nselect 1";
    append_entry(&v, at("2027-01-04 09:15"), &entry(text)).unwrap();
    append_entry(&v, at("2027-01-04 09:20"), &entry("next")).unwrap();
    let log = load(&v, date("2027-01-04")).unwrap();
    assert_eq!(log.entries.iter().map(|e| e.time.as_str()).collect::<Vec<_>>(), ["09:15", "09:20"]);
    assert!(log.blockers.is_empty());
}

#[test]
fn empty_capture_is_refused_without_touching_the_vault() {
    let v = vault();
    assert_eq!(append_entry(&v, at("2027-01-04 09:15"), &entry(" \n ")).unwrap_err().code(), "invalid");
    assert!(!v.daily(date("2027-01-04")).exists());
}

#[test]
fn unreadable_daily_file_is_left_alone_and_the_entry_goes_to_the_inbox() {
    let v = vault();
    let path = v.daily(date("2027-01-04"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, [0xff, 0xfe, b'a', 0]).unwrap();
    for _ in 0..2 {
        let saved = append_entry(&v, at("2027-01-04 09:15"), &entry("keep me")).unwrap();
        assert!(saved.inbox_reason.is_some());
        assert!(saved.path.starts_with(v.inbox()) && read(&saved.path).contains("keep me"));
    }
    assert_eq!(fs::read(&path).unwrap(), [0xff, 0xfe, b'a', 0]);
    assert_eq!(fs::read_dir(v.inbox()).unwrap().count(), 2);
}

#[test]
fn a_journal_from_before_the_rename_keeps_its_folder() {
    let dir = tempfile::tempdir().unwrap();
    put(&dir.path().join("WorkOS/Daily/2027/01/2027-01-04.md"), "### 08:00\n\nold\n");
    let v = Vault::open(dir.path()).unwrap();
    v.prepare().unwrap();
    append_entry(&v, at("2027-01-04 09:15"), &entry("new")).unwrap();
    assert_eq!(load(&v, date("2027-01-04")).unwrap().entries.len(), 2);
    assert!(v.root().ends_with("WorkOS") && !dir.path().join("logME").exists());

    // Renaming the folder by hand is enough to switch.
    fs::rename(dir.path().join("WorkOS"), dir.path().join("logME")).unwrap();
    let v = Vault::open(dir.path()).unwrap();
    assert_eq!(load(&v, date("2027-01-04")).unwrap().entries.len(), 2);
}

#[cfg(windows)]
#[test]
fn paths_for_obsidian_are_spelled_as_on_disk() {
    use logme_core::vault::on_disk;
    let dir = tempfile::tempdir().unwrap();
    put(&dir.path().join("My Vault/workOS/.obsidian/app.json"), "{}");
    let v = Vault::open(dir.path().join("my vault")).unwrap();
    let saved = append_entry(&v, at("2027-01-04 09:15"), &entry("x")).unwrap();
    assert!(
        on_disk(&saved.path).ends_with("My Vault/workOS/Daily/2027/01/2027-01-04.md"),
        "{:?}",
        on_disk(&saved.path)
    );
    assert!(v.is_obsidian());

    let lower = dir.path().join("my vault/workos/daily/2027/01/2027-01-04.md");
    assert_eq!(on_disk(&lower), on_disk(&saved.path));
    // Parts that do not exist are kept as they are.
    assert!(on_disk(&v.dir().join("NoPe/x.md")).ends_with("My Vault/NoPe/x.md"));
}

#[test]
fn deleted_folders_come_back_but_a_missing_vault_is_not_created() {
    let v = vault();
    fs::remove_dir_all(v.root()).unwrap();
    append_entry(&v, at("2027-01-04 09:15"), &entry("x")).unwrap();
    assert!(v.daily(date("2027-01-04")).exists());

    let gone = v.dir().join("not-there");
    assert_eq!(Vault::open(&gone).unwrap_err().code(), "vault-missing");
    assert!(!gone.exists());
}

#[test]
fn tasks_can_be_added_and_ticked() {
    let v = vault();
    let day = date("2027-01-04");
    let full = NewItem { text: " Review  indexes ".into(), task: true, priority: Some(1), project: Some("GIS".into()) };
    add_item(&v, day, PRIORITIES, &full).unwrap();
    add_item(&v, day, PRIORITIES, &task("Second")).unwrap();
    assert!(read(&v.daily(day))
        .contains("## Today's Priorities\n\n- [ ] Review indexes [[GIS]] #p1\n- [ ] Second\n\n## Activity Log"));
    assert_eq!(add_item(&v, day, PRIORITIES, &task("second")).unwrap_err().code(), "invalid");
    assert_eq!(add_item(&v, day, ACTIVITY, &task("x")).unwrap_err().code(), "invalid");

    let t = load(&v, day).unwrap().tasks[0].clone();
    set_task_done(&v, day, t.line, &t.raw, true).unwrap();
    let ticked = load(&v, day).unwrap().tasks[0].clone();
    assert_eq!(ticked.status, Status::Done);
    set_task_done(&v, day, ticked.line, &ticked.raw, false).unwrap();
    assert_eq!(load(&v, day).unwrap().tasks[0].raw, t.raw);
}
