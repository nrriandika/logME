use crate::{at, date, entry_in, put, read, vault};
use logme_core::{daily::append_entry, projects::*, settings::Settings};

#[test]
fn create_archive_and_keep_user_content() {
    let v = vault();
    let today = date("2027-01-04");
    assert_eq!(ensure(&v, " GIS: Portal/Web ", today).unwrap(), "GIS Portal Web");
    put(&v.projects().join("Bare.md"), "my notes\n");
    ensure(&v, "bare", today).unwrap();
    set_archived(&v, "Bare", true).unwrap();
    assert_eq!(read(&v.projects().join("Bare.md")), "---\nstatus: archived\n---\n\nmy notes\n");
    set_archived(&v, "Bare", false).unwrap();
    let names: Vec<_> = list(&v).into_iter().map(|p| (p.name, p.archived)).collect();
    assert_eq!(names, [("Bare".into(), false), ("GIS Portal Web".into(), false)]);
    assert!(ensure(&v, " ?? ", today).is_err());
    assert_eq!(set_archived(&v, "Nope", true).unwrap_err().code(), "conflict");
}

#[test]
fn names_cannot_leave_the_folder_or_hit_reserved_files() {
    assert_eq!(clean_name("..\\..\\evil"), "evil");
    assert_eq!(clean_name("../../x"), "x");
    assert_eq!(clean_name("a [[b]] #c"), "a b c");
    assert_eq!(clean_name("CON"), "CON project");
    assert_eq!(clean_name("com1.txt"), "com1.txt project");
    assert_eq!(clean_name("Contract"), "Contract");
}

#[test]
fn rename_updates_links_inside_the_journal_only() {
    let v = vault();
    append_entry(
        &v,
        at("2027-01-04 09:00"),
        &entry_in(
            "see [[GIS|g]], [[GIS#Goal]], [[GIS 2]], [[Other/GIS]], [[logME/Projects/GIS]] and [[broken",
            "GIS",
            "C",
        ),
    )
    .unwrap();
    ensure(&v, "GIS", date("2027-01-04")).unwrap();
    let outside = v.dir().join("Personal.md");
    put(&outside, "[[GIS]]");
    assert_eq!(rename(&v, "GIS", "Geo").unwrap(), 1);
    let log = read(&v.daily(date("2027-01-04")));
    assert!(log.contains("Project: [[Geo]]"));
    assert!(
        log.contains("see [[Geo|g]], [[Geo#Goal]], [[GIS 2]], [[Other/GIS]], [[logME/Projects/Geo]] and [[broken"),
        "{log}"
    );
    assert_eq!(read(&outside), "[[GIS]]");
    assert!(read(&v.projects().join("Geo.md")).contains("# Geo"));

    ensure(&v, "Taken", date("2027-01-04")).unwrap();
    assert_eq!(rename(&v, "Geo", "taken").unwrap_err().code(), "invalid");
    rename(&v, "Geo", "GEO").unwrap();
    assert!(list(&v).iter().any(|p| p.name == "GEO"));
}

#[test]
fn categories_keep_their_history() {
    let mut s = Settings { last_category: Some("Learning".into()), ..Settings::default() };
    s.rename_category("Learning", "Training").unwrap();
    assert_eq!(s.current_category("learning"), "Training");
    assert_eq!(s.last_category.as_deref(), Some("Training"));
    assert!(s.rename_category("Training", "meetings").is_err());
    s.archive_category("Meetings", true).unwrap();
    s.add_category("Meetings").unwrap();
    assert!(s.add_category("meetings").is_err() && s.add_category(" — ").is_err());
    assert_eq!(s.categories.iter().filter(|c| c.archived).count(), 0);
}

#[test]
fn settings_from_before_the_rename_are_taken_over_once() {
    let v = vault();
    let (old, new) = (v.dir().join("old/settings.json"), v.dir().join("new/settings.json"));
    Settings::import(&old, &new);
    assert!(!new.exists());
    let mine = Settings { vault: Some("D:/x".into()), shortcut: "Alt+J".into(), ..Settings::default() };
    mine.save(&old).unwrap();
    Settings::import(&old, &new);
    assert_eq!((Settings::load(&new), Settings::load(&old)), (mine.clone(), mine));
    // Later changes in the new file are not overwritten.
    Settings::default().save(&new).unwrap();
    Settings::import(&old, &new);
    assert_eq!(Settings::load(&new), Settings::default());
}

#[test]
fn damaged_settings_are_set_aside() {
    let v = vault();
    let path = v.dir().join("settings.json");
    put(&path, "{ not json");
    assert_eq!(Settings::load(&path), Settings::default());
    assert_eq!(read(&v.dir().join("settings.invalid.json")), "{ not json");
    let s = Settings { auto_carryover: true, ..Settings::default() };
    s.save(&path).unwrap();
    assert_eq!(Settings::load(&path), s);
}
