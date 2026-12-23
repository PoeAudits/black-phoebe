use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use proptest::collection::vec;
use proptest::prop_assert_eq;
use proptest::test_runner::{Config, TestRunner};

use super::{Date, Kept, copies, keep};

const BOOK: &str = "ledger.json";

fn day(offset: i64) -> Date {
    let civil = jiff::civil::date(2026, 1, 1)
        .checked_add(jiff::Span::new().days(offset))
        .unwrap();
    Date::new(
        u16::try_from(civil.year()).unwrap(),
        u8::try_from(civil.month()).unwrap(),
        u8::try_from(civil.day()).unwrap(),
    )
    .unwrap()
}

fn on_disk(dir: &Path) -> BTreeMap<Date, String> {
    copies(dir, BOOK)
        .unwrap()
        .into_iter()
        .map(|(date, path)| (date, fs::read_to_string(path).unwrap()))
        .collect()
}

#[test]
fn no_book_means_no_copy() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(keep(dir.path(), BOOK, day(0)).unwrap(), Kept::NoBookYet);
    assert!(on_disk(dir.path()).is_empty());
}

#[test]
fn the_first_save_of_a_day_copies_the_book_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(BOOK), "monday").unwrap();
    let Kept::Made { copy, removed } = keep(dir.path(), BOOK, day(0)).unwrap() else {
        panic!("no copy was made");
    };
    assert_eq!(copy, dir.path().join("ledger.2026-01-01.json"));
    assert!(removed.is_empty());
    fs::write(dir.path().join(BOOK), "monday, later").unwrap();
    assert_eq!(
        keep(dir.path(), BOOK, day(0)).unwrap(),
        Kept::AlreadyMade(copy)
    );
    assert_eq!(
        on_disk(dir.path()),
        BTreeMap::from([(day(0), "monday".to_owned())])
    );
}

#[test]
fn a_fourth_day_removes_the_oldest_copy() {
    let dir = tempfile::tempdir().unwrap();
    for offset in [0, 2, 5] {
        fs::write(dir.path().join(BOOK), format!("day {offset}")).unwrap();
        keep(dir.path(), BOOK, day(offset)).unwrap();
    }
    fs::write(dir.path().join(BOOK), "day 9").unwrap();
    let Kept::Made { removed, .. } = keep(dir.path(), BOOK, day(9)).unwrap() else {
        panic!("no copy was made");
    };
    assert_eq!(removed, vec![dir.path().join("ledger.2026-01-01.json")]);
    assert_eq!(
        on_disk(dir.path()).into_keys().collect::<Vec<_>>(),
        vec![day(2), day(5), day(9)]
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
        keep(dir.path(), BOOK, day(offset)).unwrap();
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
        keep(dir.path(), BOOK, day(0)),
        Err(super::BackupError::Copy { .. })
    ));
}

#[test]
fn a_copy_named_for_a_day_not_on_the_calendar_fails_with_a_named_error() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("ledger.2026-02-30.json"), "book").unwrap();
    assert!(matches!(
        copies(dir.path(), BOOK),
        Err(super::BackupError::CopyDay { .. })
    ));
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
            keep(dir.path(), BOOK, today).unwrap();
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
