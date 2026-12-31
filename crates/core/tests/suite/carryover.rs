use crate::{at, date, entry, put, read, vault};
use logme_core::{carryover, daily};

const TODAY: &str = "2027-01-05";

#[test]
fn moves_open_tasks_once() {
    let v = vault();
    put(
        &v.daily(date("2027-01-04")),
        "## Today's Priorities\n\n- [ ] A #p1\n- [x] B\n- [-] C\n\n## Tomorrow's Focus\n\n- [ ] D [[GIS]]\n",
    );
    put(&v.daily(date("2027-01-02")), "- [ ] a #p2\n- [ ] Old\n");
    assert_eq!(carryover::run(&v, date(TODAY)).unwrap(), 3);
    let today = read(&v.daily(date(TODAY)));
    // The newest wording of a repeated task wins.
    assert!(
        today.contains("## Today's Priorities\n\n- [ ] Old\n- [ ] A #p1\n- [ ] D [[GIS]]\n\n## Activity Log"),
        "{today}"
    );
    assert_eq!(
        read(&v.daily(date("2027-01-04"))),
        "## Today's Priorities\n\n- [>] A #p1\n- [x] B\n- [-] C\n\n## Tomorrow's Focus\n\n- [>] D [[GIS]]\n"
    );
    assert_eq!(read(&v.daily(date("2027-01-02"))), "- [>] a #p2\n- [>] Old\n");

    assert_eq!(carryover::run(&v, date(TODAY)).unwrap(), 0);
    assert_eq!(read(&v.daily(date(TODAY))), today);
}

#[test]
fn a_run_that_stopped_halfway_can_be_repeated() {
    let v = vault();
    let (old, new) = (v.daily(date("2027-01-04")), v.daily(date(TODAY)));
    put(&old, "- [ ] A\n- [ ] B\n");
    carryover::run(&v, date(TODAY)).unwrap();
    let copied = read(&new);
    // As if the process ended before the originals were marked.
    put(&old, "- [ ] A\n- [ ] B\n");
    assert_eq!(carryover::run(&v, date(TODAY)).unwrap(), 0);
    assert_eq!(read(&new), copied);
    assert_eq!(read(&old), "- [>] A\n- [>] B\n");
}

#[test]
fn over_several_days_and_deletions_are_respected() {
    let v = vault();
    put(&v.daily(date("2027-01-04")), "- [ ] A\n- [ ] B\n");
    carryover::run(&v, date(TODAY)).unwrap();
    let path = v.daily(date(TODAY));
    put(&path, &read(&path).replace("- [ ] A\n", ""));
    assert_eq!(carryover::run(&v, date("2027-01-06")).unwrap(), 1);
    let third = read(&v.daily(date("2027-01-06")));
    assert!(third.contains("- [ ] B") && !third.contains("- [ ] A"));
}

#[test]
fn already_done_today_is_not_added_again() {
    let v = vault();
    put(&v.daily(date("2027-01-04")), "- [ ] Standup\n");
    put(&v.daily(date(TODAY)), "- [x] standup\n");
    assert_eq!(carryover::run(&v, date(TODAY)).unwrap(), 0);
    assert_eq!(read(&v.daily(date(TODAY))), "- [x] standup\n");
    assert_eq!(read(&v.daily(date("2027-01-04"))), "- [>] Standup\n");
}

#[test]
fn sub_items_travel_with_their_task() {
    let v = vault();
    let old = v.daily(date("2027-01-04"));
    put(&old, "- [ ] Parent\n\t- [x] finished\n\t- [ ] open\n\t- a note\n- [x] Closed\n\t- [ ] straggler\n");
    assert_eq!(carryover::run(&v, date(TODAY)).unwrap(), 2);
    assert!(read(&v.daily(date(TODAY))).contains("- [ ] Parent\n\t- [ ] open\n\t- a note\n- [ ] straggler\n"));
    assert_eq!(
        read(&old),
        "- [>] Parent\n\t- [x] finished\n\t- [>] open\n\t- a note\n- [x] Closed\n\t- [>] straggler\n"
    );
    assert_eq!(carryover::run(&v, date(TODAY)).unwrap(), 0);
}

#[test]
fn nothing_to_carry_creates_nothing() {
    let v = vault();
    daily::append_entry(&v, at("2027-01-04 09:00"), &entry("x")).unwrap();
    put(&v.daily(date("2026-11-01")), "- [ ] too old\n");
    put(&v.daily(date("2027-01-03")), "```\n- [ ] sample\n```\n");
    assert_eq!(carryover::run(&v, date(TODAY)).unwrap(), 0);
    assert!(!v.daily(date(TODAY)).exists());
}

#[test]
fn an_unreadable_day_does_not_block_the_others() {
    let v = vault();
    put(&v.daily(date("2027-01-04")), "- [ ] A\n");
    std::fs::write(v.daily(date("2027-01-03")), [0xff, 0xfe]).unwrap();
    assert_eq!(carryover::run(&v, date(TODAY)).unwrap(), 1);
}
