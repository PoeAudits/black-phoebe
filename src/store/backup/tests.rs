use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use proptest::collection::vec;
use proptest::prop_assert_eq;
use proptest::test_runner::{Config, TestRunner};

use super::{BOOK, BackupError, Date, EXTENSION, STEM, copies, keep};

fn day(offset: i64) -> Date {
    jiff::civil::date(2026, 1, 1)
        .checked_add(jiff::Span::new().days(offset))
        .unwrap()
        .try_into()
        .unwrap()
}

fn on_disk(dir: &Path) -> BTreeMap<Date, String> {
    copies(dir)
        .unwrap()
        .into_iter()
        .map(|(date, path)| (date, fs::read_to_string(path).unwrap()))
        .collect()
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn copies_are_named_after_the_book() {
    assert_eq!(format!("{STEM}.{EXTENSION}"), BOOK);
}

#[test]
fn no_book_means_no_copy() {
    let dir = tempfile::tempdir().unwrap();
    keep(dir.path(), day(0)).unwrap();
    assert!(names(dir.path()).is_empty());
}

#[test]
fn the_first_save_of_a_day_copies_the_book_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(BOOK), "monday").unwrap();
    keep(dir.path(), day(0)).unwrap();
    fs::write(dir.path().join(BOOK), "monday, later").unwrap();
    keep(dir.path(), day(0)).unwrap();
    assert_eq!(names(dir.path()), ["ledger.2026-01-01.json", BOOK]);
    assert_eq!(
        fs::read_to_string(dir.path().join("ledger.2026-01-01.json")).unwrap(),
        "monday"
    );
}

#[test]
fn a_fourth_day_removes_the_oldest_copy() {
    let dir = tempfile::tempdir().unwrap();
    for offset in [0, 2, 5, 9] {
        fs::write(dir.path().join(BOOK), format!("day {offset}")).unwrap();
        keep(dir.path(), day(offset)).unwrap();
    }
    assert_eq!(
        names(dir.path()),
        [
            "ledger.2026-01-03.json",
            "ledger.2026-01-06.json",
            "ledger.2026-01-10.json",
            BOOK
        ]
    );
}

#[test]
fn other_files_beside_the_book_are_left_alone() {
    let dir = tempfile::tempdir().unwrap();
    for name in [
        "settings.json",
        "ledger.lock",
        "ledger.json.tmp",
        "ledger.notes.json",
    ] {
        fs::write(dir.path().join(name), "keep me").unwrap();
    }
    for offset in 0..6 {
        fs::write(dir.path().join(BOOK), "book").unwrap();
        keep(dir.path(), day(offset)).unwrap();
    }
    for name in [
        "settings.json",
        "ledger.lock",
        "ledger.json.tmp",
        "ledger.notes.json",
    ] {
        assert_eq!(
            fs::read_to_string(dir.path().join(name)).unwrap(),
            "keep me"
        );
    }
}

#[test]
fn a_book_that_cannot_be_copied_fails_with_a_named_error() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join(BOOK)).unwrap();
    assert!(matches!(
        keep(dir.path(), day(0)),
        Err(BackupError::Copy { .. })
    ));
}

#[test]
fn a_file_named_for_a_day_not_on_the_calendar_is_not_a_copy() {
    let dir = tempfile::tempdir().unwrap();
    let odd = dir.path().join("ledger.2026-02-30.json");
    fs::write(&odd, "keep me").unwrap();
    for offset in 0..5 {
        fs::write(dir.path().join(BOOK), "book").unwrap();
        keep(dir.path(), day(offset)).unwrap();
    }
    assert_eq!(copies(dir.path()).unwrap().len(), 3);
    assert_eq!(fs::read_to_string(odd).unwrap(), "keep me");
}

#[test]
fn old_copies_are_removed_even_when_todays_copy_is_already_made() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(BOOK), "book").unwrap();
    for offset in 0..3 {
        keep(dir.path(), day(offset)).unwrap();
    }
    fs::write(dir.path().join("ledger.2025-12-01.json"), "old").unwrap();
    keep(dir.path(), day(2)).unwrap();
    assert_eq!(copies(dir.path()).unwrap().len(), 3);
}

#[test]
fn copies_are_the_book_before_the_first_save_of_each_of_the_last_three_days() {
    let few = Config {
        cases: 3,
        ..Config::default()
    };
    let saves = vec((0i64..3, proptest::option::of("[a-z]{1,8}")), 1..40);
    let outcome = TestRunner::new(few).run(&saves, |saves| {
        let dir = tempfile::tempdir().unwrap();
        let mut model: BTreeMap<Date, String> = BTreeMap::new();
        let mut book: Option<String> = None;
        let mut offset = 0;
        for (gap, text) in saves {
            offset += gap;
            let today = day(offset);
            keep(dir.path(), today).unwrap();
            if let Some(before) = &book
                && !model.contains_key(&today)
            {
                model.insert(today, before.clone());
                while model.len() > 3 {
                    model.pop_first();
                }
            }
            if let Some(text) = text {
                fs::write(dir.path().join(BOOK), &text).unwrap();
                book = Some(text);
            }
            prop_assert_eq!(on_disk(dir.path()), model.clone());
        }
        Ok(())
    });
    assert!(outcome.is_ok(), "{outcome:?}");
}
