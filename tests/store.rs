use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use black_phoebe::format::DecodeError;
use black_phoebe::ledger::{
    Action, ActionError, Amount, Applied, CheckError, Colour, Date, Drawing, Filter, Heading,
    HeadingId, House, HouseId, Ledger, Line, Miles, Money, Rate, Tag, Trip,
};
use black_phoebe::store::{
    ApplyError, BackupError, OpenError, SaveError, SettingsError, Store, Worry,
};

const VERSION_3_BOOK: &str = r#"{
  "app": "black-phoebe",
  "version": 3,
  "ledger": {
    "next_id": 8,
    "headings": {
      "1": {
        "name": "Labor",
        "colour": "red",
        "drawing": "hammer"
      },
      "2": {
        "name": "Materials",
        "colour": "orange",
        "drawing": "lumber"
      }
    },
    "tags": {
      "3": {
        "name": "Undecided",
        "colour": "yellow"
      }
    },
    "houses": {
      "4": {
        "name": "15 Willow Lane",
        "town": "Springfield"
      }
    },
    "lines": {
      "5": {
        "house": 4,
        "heading": 1,
        "amount": {
          "cents": 2000000
        },
        "payee": "Marco",
        "date": "2025-11-27",
        "note": "thru 11/27",
        "tags": [],
        "added": "2026-03-09"
      },
      "6": {
        "house": 4,
        "heading": 2,
        "amount": {
          "cents": -2550
        },
        "payee": "Home Depot",
        "date": null,
        "note": "returned tile",
        "tags": [
          3
        ],
        "added": "2026-03-09"
      },
      "7": {
        "house": 4,
        "heading": 2,
        "amount": {
          "miles": {
            "tenth_miles": 125,
            "tenth_cents_a_mile": 700
          }
        },
        "payee": "Home Depot",
        "date": null,
        "note": "",
        "tags": [],
        "added": "2026-03-09"
      }
    }
  }
}
"#;

fn book_file(dir: &Path) -> PathBuf {
    dir.join("ledger.json")
}

fn add_house(store: &mut Store, name: &str) -> HouseId {
    let house = House {
        name: name.to_owned(),
        town: "Springfield".to_owned(),
    };
    match store.apply(Action::AddHouse(house)) {
        Ok(Applied::HouseAdded(id)) => id,
        other => panic!("expected a new house, got {other:?}"),
    }
}

fn add_heading(store: &mut Store, name: &str, colour: Colour, drawing: Drawing) -> HeadingId {
    let heading = Heading {
        name: name.to_owned(),
        colour,
        drawing,
    };
    match store.apply(Action::AddHeading(heading)) {
        Ok(Applied::HeadingAdded(id)) => id,
        other => panic!("expected a new heading, got {other:?}"),
    }
}

#[test]
fn a_new_book_starts_empty_and_writes_no_book_file() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("black-phoebe");
    let store = Store::open(folder.clone()).unwrap();
    assert_eq!(store.ledger(), &Ledger::default());
    assert!(!book_file(&folder).exists());
}

#[test]
fn every_change_is_written_in_the_version_3_form() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    let labor = add_heading(&mut store, "Labor", Colour::Red, Drawing::Hammer);
    let materials = add_heading(&mut store, "Materials", Colour::Orange, Drawing::Lumber);
    let undecided = Tag {
        name: "Undecided".to_owned(),
        colour: Colour::Yellow,
    };
    let Ok(Applied::TagAdded(undecided)) = store.apply(Action::AddTag(undecided)) else {
        panic!("the tag was not added");
    };
    let house = add_house(&mut store, "15 Willow Lane");
    for (heading, amount, payee, date, note, tags) in [
        (
            labor,
            Amount::Money(Money::parse("20,000").unwrap()),
            "Marco",
            Some(Date::new(2025, 11, 27).unwrap()),
            "thru 11/27",
            BTreeSet::new(),
        ),
        (
            materials,
            Amount::Money(Money::parse("Credit $25.50").unwrap()),
            "Home Depot",
            None,
            "returned tile",
            BTreeSet::from([undecided]),
        ),
        (
            materials,
            Amount::Miles(Trip {
                miles: Miles::from_tenths(125),
                rate: Rate::from_tenth_cents(700).unwrap(),
            }),
            "Home Depot",
            None,
            "",
            BTreeSet::new(),
        ),
    ] {
        let line = Line {
            house,
            heading,
            amount,
            payee: payee.to_owned(),
            date,
            note: note.to_owned(),
            tags,
        };
        let added = Date::new(2026, 3, 9).unwrap();
        store.apply(Action::AddLine { line, added }).unwrap();
    }
    assert_eq!(
        fs::read_to_string(book_file(dir.path())).unwrap(),
        VERSION_3_BOOK
    );
    assert!(!dir.path().join("ledger.json.tmp").exists());
}

#[test]
fn a_version_2_book_loads_with_its_totals() {
    let dir = tempfile::tempdir().unwrap();
    let written = VERSION_3_BOOK.replace("\"version\": 3", "\"version\": 2");
    fs::write(book_file(dir.path()), written).unwrap();
    let store = Store::open(dir.path().to_owned()).unwrap();
    let houses = store.houses_by_recency();
    assert_eq!(houses.len(), 1);
    let (id, house) = houses[0];
    assert_eq!(house.name, "15 Willow Lane");
    let totals = store.ledger().totals(&Filter::house(id));
    assert_eq!(totals.basis().to_string(), "$19,983.25");
    let (materials, _) = store
        .ledger()
        .headings()
        .find(|(_, heading)| heading.name == "Materials")
        .unwrap();
    assert_eq!(totals.heading(materials).money.to_string(), "Credit $16.75");
}

#[test]
fn a_rejected_change_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    let blank = House {
        name: " ".to_owned(),
        town: String::new(),
    };
    assert!(matches!(
        store.apply(Action::AddHouse(blank)),
        Err(ApplyError::Rejected(ActionError::Breaks(
            CheckError::BlankHouseName(_)
        )))
    ));
    assert!(!book_file(dir.path()).exists());
}

#[test]
fn a_change_that_cannot_be_saved_is_not_made() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    fs::create_dir(dir.path().join("ledger.json.tmp")).unwrap();
    let house = House {
        name: "15 Willow Lane".to_owned(),
        town: "Springfield".to_owned(),
    };
    assert!(matches!(
        store.apply(Action::AddHouse(house)),
        Err(ApplyError::NotSaved(SaveError::WriteTemp { .. }))
    ));
    assert_eq!(store.ledger(), &Ledger::default());
}

#[test]
fn opening_a_house_does_not_write_the_book() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    let first = add_house(&mut store, "15 Willow Lane");
    let second = add_house(&mut store, "8 Elm");
    fs::remove_file(book_file(dir.path())).unwrap();
    fs::create_dir(book_file(dir.path())).unwrap();
    assert!(store.open_house(first));
    let order: Vec<HouseId> = store
        .houses_by_recency()
        .iter()
        .map(|(id, _)| *id)
        .collect();
    assert_eq!(order, vec![first, second]);
    assert!(book_file(dir.path()).is_dir());
}

#[test]
fn the_opening_order_is_kept_outside_the_book_and_survives_a_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let (first, second) = {
        let mut store = Store::open(dir.path().to_owned()).unwrap();
        let first = add_house(&mut store, "15 Willow Lane");
        let second = add_house(&mut store, "8 Elm");
        assert!(store.open_house(first));
        (first, second)
    };
    let book = fs::read_to_string(book_file(dir.path())).unwrap();
    assert!(!book.contains("recent"));
    let store = Store::open(dir.path().to_owned()).unwrap();
    let order: Vec<HouseId> = store
        .houses_by_recency()
        .iter()
        .map(|(id, _)| *id)
        .collect();
    assert_eq!(order, vec![first, second]);
}

#[test]
fn a_damaged_settings_file_never_blocks_anything() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("settings.json"), "{ not json").unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    fs::remove_file(dir.path().join("settings.json")).unwrap();
    fs::create_dir(dir.path().join("settings.json.tmp")).unwrap();
    let house = add_house(&mut store, "15 Willow Lane");
    assert!(store.open_house(house));
    assert!(book_file(dir.path()).exists());
}

#[test]
fn a_second_copy_cannot_open_the_book_until_the_first_closes() {
    let dir = tempfile::tempdir().unwrap();
    let first = Store::open(dir.path().to_owned()).unwrap();
    assert!(matches!(
        Store::open(dir.path().to_owned()),
        Err(OpenError::AlreadyOpen(_))
    ));
    drop(first);
    assert!(Store::open(dir.path().to_owned()).is_ok());
}

#[test]
fn a_book_from_a_newer_app_is_refused_and_left_alone() {
    let newer = VERSION_3_BOOK.replace("\"version\": 3", "\"version\": 4");
    let dir = tempfile::tempdir().unwrap();
    fs::write(book_file(dir.path()), &newer).unwrap();
    assert!(matches!(
        Store::open(dir.path().to_owned()),
        Err(OpenError::BadBook {
            source: DecodeError::NewerVersion {
                found: 4,
                supported: 3
            },
            ..
        })
    ));
    assert_eq!(fs::read_to_string(book_file(dir.path())).unwrap(), newer);
}

#[test]
fn an_unreadable_book_is_a_read_error() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(book_file(dir.path())).unwrap();
    assert!(matches!(
        Store::open(dir.path().to_owned()),
        Err(OpenError::Read { .. })
    ));
}

fn copy_on(dir: &Path, day: Date) -> PathBuf {
    dir.join(format!("ledger.{}.json", String::from(day)))
}

#[test]
fn the_first_save_of_the_day_keeps_a_copy_of_the_book_before_it() {
    let dir = tempfile::tempdir().unwrap();
    let today_copy = copy_on(dir.path(), Date::today().unwrap());
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    add_house(&mut store, "1 First");
    assert!(!today_copy.exists());
    let before = fs::read_to_string(book_file(dir.path())).unwrap();
    add_house(&mut store, "2 Second");
    add_house(&mut store, "3 Third");
    assert_eq!(fs::read_to_string(today_copy).unwrap(), before);
    assert!(store.worry().is_none());
}

#[test]
fn a_failed_copy_does_not_stop_the_save_and_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    add_house(&mut store, "1 First");
    let mut blocker = copy_on(dir.path(), Date::today().unwrap()).into_os_string();
    blocker.push(".tmp");
    fs::create_dir(&blocker).unwrap();
    add_house(&mut store, "2 Second");
    assert!(matches!(
        store.worry(),
        Some(Worry::Backup(BackupError::Copy { .. }))
    ));
    let reopened = {
        drop(store);
        Store::open(dir.path().to_owned()).unwrap()
    };
    assert_eq!(reopened.ledger().houses().count(), 2);
}

fn settings_file(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}

#[test]
fn no_settings_yet_is_no_problem() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().to_owned()).unwrap();
    assert!(store.worry().is_none());
}

#[test]
fn settings_that_cannot_be_read_open_the_book_and_say_so() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(settings_file(dir.path())).unwrap();
    let store = Store::open(dir.path().to_owned()).unwrap();
    assert!(matches!(
        store.worry(),
        Some(Worry::Settings(SettingsError::Read { .. }))
    ));
}

#[test]
fn settings_that_are_not_settings_open_the_book_and_say_so() {
    let dir = tempfile::tempdir().unwrap();
    let houses = {
        let mut store = Store::open(dir.path().to_owned()).unwrap();
        let first = add_house(&mut store, "1 First");
        let second = add_house(&mut store, "2 Second");
        vec![first, second]
    };
    fs::write(settings_file(dir.path()), "not json").unwrap();
    let store = Store::open(dir.path().to_owned()).unwrap();
    assert!(matches!(
        store.worry(),
        Some(Worry::Settings(SettingsError::Parse { .. }))
    ));
    assert_eq!(store.houses_by_recency().len(), houses.len());
}

#[test]
fn settings_that_cannot_be_written_still_save_the_change_and_say_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    fs::create_dir(dir.path().join("settings.json.tmp")).unwrap();
    add_house(&mut store, "1 First");
    assert!(matches!(
        store.worry(),
        Some(Worry::Settings(SettingsError::Write(
            SaveError::WriteTemp { .. }
        )))
    ));
    let reopened = {
        drop(store);
        Store::open(dir.path().to_owned()).unwrap()
    };
    assert_eq!(reopened.ledger().houses().count(), 1);
}

#[test]
fn a_settings_write_that_works_again_clears_the_problem() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    let blocker = dir.path().join("settings.json.tmp");
    fs::create_dir(&blocker).unwrap();
    let first = add_house(&mut store, "1 First");
    assert!(store.worry().is_some());
    fs::remove_dir(&blocker).unwrap();
    add_house(&mut store, "2 Second");
    assert!(store.open_house(first));
    assert!(store.worry().is_none());
}

#[test]
fn a_house_that_is_not_in_the_book_does_not_open() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    let house = add_house(&mut store, "1 First");
    let stranger = serde_json::from_str("999").unwrap();
    assert!(!store.open_house(stranger));
    assert_eq!(store.houses_by_recency()[0].0, house);
}

#[test]
fn a_dismissed_worry_is_gone_until_it_happens_again() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(settings_file(dir.path())).unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    assert!(store.worry().is_some());
    store.dismiss_worry();
    assert!(store.worry().is_none());
    add_house(&mut store, "1 First");
    assert!(matches!(store.worry(), Some(Worry::Settings(_))));
}

#[cfg(unix)]
#[test]
fn a_change_whose_folder_cannot_be_flushed_is_made_and_worried_about() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    let allow = |mode| fs::set_permissions(dir.path(), fs::Permissions::from_mode(mode)).unwrap();
    allow(0o300);
    let unreadable = fs::File::open(dir.path()).is_err();
    let house = House {
        name: "1 First".to_owned(),
        town: String::new(),
    };
    let applied = store.apply(Action::AddHouse(house));
    allow(0o700);
    assert!(applied.is_ok(), "{applied:?}");
    assert_eq!(store.ledger().houses().count(), 1);
    if unreadable {
        let worries: Vec<bool> = std::iter::from_fn(|| {
            let unflushed = store.worry().map(|w| matches!(w, Worry::Unflushed { .. }));
            store.dismiss_worry();
            unflushed
        })
        .collect();
        assert!(worries.contains(&true), "{worries:?}");
    }
}

#[test]
fn miles_written_before_there_were_rates_still_open() {
    let dir = tempfile::tempdir().unwrap();
    let written = VERSION_3_BOOK.replace("\"version\": 3", "\"version\": 2").replace(
        "\"miles\": {\n            \"tenth_miles\": 125,\n            \"tenth_cents_a_mile\": 700\n          }",
        "\"tenth_miles\": 125",
    );
    assert!(!written.contains("a_mile"));
    fs::write(book_file(dir.path()), written).unwrap();
    let store = Store::open(dir.path().to_owned()).unwrap();
    let (_, line) = store.ledger().lines(&Filter::default()).last().unwrap();
    assert_eq!(line.amount.to_string(), "12.5 mi · no rate");
}
