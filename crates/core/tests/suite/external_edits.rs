//! Obsidian, or anything else, changing files while logME is working on them.

use crate::{at, date, entry, no_temp_files, put, read, vault};
use logme_core::{
    daily::{append_entry, load, set_task_done},
    fsx,
};
use std::{
    fs,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

#[test]
fn edit_between_read_and_write_is_merged_not_lost() {
    let v = vault();
    let path = v.daily(date("2027-01-04"));
    put(&path, "one\n");
    let mut runs = 0;
    fsx::update(&path, |text| {
        runs += 1;
        let text = text.unwrap().to_owned();
        if runs == 1 {
            fs::write(&path, "one\nfrom obsidian\n").unwrap();
        }
        Ok(Some(text + "from logme\n"))
    })
    .unwrap();
    assert_eq!((runs, read(&path).as_str()), (2, "one\nfrom obsidian\nfrom logme\n"));
    no_temp_files(&v);
}

#[test]
fn file_created_or_deleted_meanwhile() {
    let v = vault();
    let path = v.daily(date("2027-01-04"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut first = true;
    fsx::update(&path, |text| {
        if std::mem::take(&mut first) {
            fs::write(&path, "theirs\n").unwrap();
        }
        Ok(Some(format!("{}ours\n", text.unwrap_or_default())))
    })
    .unwrap();
    assert_eq!(read(&path), "theirs\nours\n");

    let mut first = true;
    fsx::update(&path, |text| {
        if std::mem::take(&mut first) {
            fs::remove_file(&path).unwrap();
        }
        Ok(Some(format!("{}again\n", text.unwrap_or_default())))
    })
    .unwrap();
    assert_eq!(read(&path), "again\n");
}

#[test]
fn a_file_that_never_settles_is_reported_not_overwritten() {
    let v = vault();
    let path = v.daily(date("2027-01-04"));
    put(&path, "0");
    let mut n = 0;
    let result = fsx::update(&path, |_| {
        n += 1;
        fs::write(&path, n.to_string()).unwrap();
        Ok(Some("ours".into()))
    });
    assert_eq!(result.unwrap_err().code(), "busy");
    assert_eq!(read(&path), n.to_string());
    no_temp_files(&v);
}

#[test]
fn another_writer_appending_at_the_same_time_loses_nothing() {
    let v = vault();
    let day = date("2027-01-04");
    append_entry(&v, at("2027-01-04 00:00"), &entry("start")).unwrap();
    let path = v.daily(day);
    let stop = Arc::new(AtomicBool::new(false));
    // Appends in place with an open handle, like an editor that does not rename.
    let writer = thread::spawn({
        let (path, stop) = (path.clone(), stop.clone());
        move || {
            use std::io::Write;
            let mut written = 0;
            while !stop.load(Ordering::Relaxed) && written < 200 {
                if let Ok(mut f) = fs::OpenOptions::new().append(true).open(&path) {
                    if f.write_all(format!("- external {written}.\n").as_bytes()).is_ok() {
                        written += 1;
                    }
                }
                thread::sleep(Duration::from_millis(3));
            }
            written
        }
    });
    let mut in_daily = 0;
    for minute in 1..60 {
        let now = at(&format!("2027-01-04 10:{minute:02}"));
        in_daily += usize::from(append_entry(&v, now, &entry("mine")).unwrap().inbox_reason.is_none());
    }
    stop.store(true, Ordering::Relaxed);
    let written = writer.join().unwrap();
    let text = read(&path);
    let missing: Vec<_> = (0..written).filter(|n| !text.contains(&format!("- external {n}.\n"))).collect();
    assert!(missing.is_empty(), "lost external lines {missing:?} of {written}");
    assert_eq!(load(&v, day).unwrap().entries.len(), in_daily + 1);
    let inbox = fs::read_dir(v.inbox()).unwrap().count();
    assert_eq!(in_daily + inbox, 59);
    assert!(written > 0);
}

#[test]
fn concurrent_writers_in_the_app_keep_every_entry() {
    let v = vault();
    thread::scope(|s| {
        for t in 0..4 {
            let vault = &v.vault;
            s.spawn(move || {
                for m in 0..8 {
                    let now = at(&format!("2027-01-04 1{t}:{m:02}"));
                    append_entry(vault, now, &entry(&format!("t{t} m{m}"))).unwrap();
                }
            });
        }
    });
    let daily = load(&v, date("2027-01-04")).unwrap().entries.len();
    assert_eq!(daily + fs::read_dir(v.inbox()).unwrap().count(), 32);
}

#[test]
fn toggling_follows_a_moved_task_and_refuses_a_changed_one() {
    let v = vault();
    let day = date("2027-01-04");
    let path = v.daily(day);
    put(&path, "## Today's Priorities\n\n- [ ] A\n- [ ] B\n");
    let b = load(&v, day).unwrap().tasks[1].clone();

    put(&path, "new first line\n\n## Today's Priorities\n\n- [ ] B\n- [ ] A\n");
    set_task_done(&v, day, b.line, &b.raw, true).unwrap();
    assert_eq!(read(&path), "new first line\n\n## Today's Priorities\n\n- [x] B\n- [ ] A\n");

    let before = "## Today's Priorities\n\n- [ ] B reworded\n";
    put(&path, before);
    assert_eq!(set_task_done(&v, day, b.line, &b.raw, true).unwrap_err().code(), "conflict");
    // Two identical lines and a stale position: refusing beats guessing.
    let twins = "x\n- [ ] B\n- [ ] B\n";
    put(&path, twins);
    assert_eq!(set_task_done(&v, day, 0, &b.raw, true).unwrap_err().code(), "conflict");
    assert_eq!(read(&path), twins);
}

#[cfg(windows)]
#[test]
fn a_locked_file_is_waited_for_then_the_entry_goes_to_the_inbox() {
    use std::os::windows::fs::OpenOptionsExt;
    let v = vault();
    append_entry(&v, at("2027-01-04 09:00"), &entry("first")).unwrap();
    let path = v.daily(date("2027-01-04"));
    let lock = |ms| {
        let file = fs::OpenOptions::new().read(true).share_mode(0).open(&path).unwrap();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(ms));
            drop(file);
        })
    };
    let short = lock(60);
    assert!(append_entry(&v, at("2027-01-04 09:01"), &entry("second")).unwrap().inbox_reason.is_none());
    short.join().unwrap();

    let started = Instant::now();
    let long = lock(4000);
    let saved = append_entry(&v, at("2027-01-04 09:02"), &entry("third")).unwrap();
    assert!(saved.inbox_reason.is_some() && read(&saved.path).contains("third"));
    assert!(started.elapsed() < Duration::from_secs(3));
    long.join().unwrap();
    assert_eq!(load(&v, date("2027-01-04")).unwrap().entries.len(), 2);
}

#[cfg(windows)]
#[test]
fn creation_time_survives_an_update() {
    let v = vault();
    append_entry(&v, at("2027-01-04 09:00"), &entry("a")).unwrap();
    let path = v.daily(date("2027-01-04"));
    let created = fs::metadata(&path).unwrap().created().unwrap();
    thread::sleep(Duration::from_millis(30));
    append_entry(&v, at("2027-01-04 09:01"), &entry("b")).unwrap();
    assert_eq!(fs::metadata(&path).unwrap().created().unwrap(), created);
}
