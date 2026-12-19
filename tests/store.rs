use std::fs;
use std::io;
use std::path::Path;

use black_phoebe::ledger::{
    Action, ActionError, Applied, Date, Filter, Heading, HouseId, Ledger, Line, Money, When,
};
use black_phoebe::store::{ApplyError, OpenError, SaveError, Store};

const VERSION_1_BOOK: &str = r#"{
  "app": "black-phoebe",
  "version": 1,
  "ledger": {
    "next_id": 4,
    "houses": {
      "1": {
        "name": "15 Willow Lane",
        "town": "Springfield",
        "opened": 1,
        "lines": {
          "2": {
            "heading": "labor",
            "amount": 4795200,
            "payee": "Marco",
            "when": {
              "thru": "2025-11-27"
            },
            "note": ""
          },
          "3": {
            "heading": "materials",
            "amount": -2550,
            "payee": "Home Depot",
            "when": "undated",
            "note": "returned tile"
          }
        }
      }
    }
  }
}
"#;

fn book_file(dir: &Path) -> std::path::PathBuf {
    dir.join("ledger.json")
}

fn open_with(text: &str) -> io::Result<Result<Store, OpenError>> {
    let dir = tempfile::tempdir()?;
    fs::write(book_file(dir.path()), text)?;
    Ok(Store::open(dir.path().to_owned()))
}

fn add_house(store: &mut Store, name: &str, town: &str) -> HouseId {
    let action = Action::AddHouse {
        name: name.to_owned(),
        town: town.to_owned(),
    };
    match store.apply(action) {
        Ok(Applied::HouseAdded(id)) => id,
        other => panic!("expected a new house, got {other:?}"),
    }
}

#[test]
fn with_no_file_the_book_starts_empty_and_nothing_is_written() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("black-phoebe");
    let store = Store::open(folder.clone()).unwrap();
    assert_eq!(store.ledger(), &Ledger::default());
    assert!(!folder.exists());
}

#[test]
fn every_change_is_written_in_the_version_1_form() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    let house = add_house(&mut store, "15 Willow Lane", "Springfield");
    for line in [
        Line {
            heading: Heading::Labor,
            amount: Money::parse("47,952").unwrap(),
            payee: "Marco".to_owned(),
            when: When::Through(Date::new(2025, 11, 27).unwrap()),
            note: String::new(),
        },
        Line {
            heading: Heading::Materials,
            amount: Money::parse("Credit $25.50").unwrap(),
            payee: "Home Depot".to_owned(),
            when: When::Undated,
            note: "returned tile".to_owned(),
        },
    ] {
        store.apply(Action::AddLine { house, line }).unwrap();
    }
    assert_eq!(
        fs::read_to_string(book_file(dir.path())).unwrap(),
        VERSION_1_BOOK
    );
    assert!(!dir.path().join("ledger.json.tmp").exists());
}

#[test]
fn a_version_1_book_loads_with_its_totals() {
    let store = open_with(VERSION_1_BOOK).unwrap().unwrap();
    let houses = store.ledger().houses_by_recency();
    assert_eq!(houses.len(), 1);
    let (id, house) = houses[0];
    assert_eq!(house.name, "15 Willow Lane");
    let totals = store.ledger().totals(&Filter::house(id));
    assert_eq!(totals.basis().to_string(), "$47,926.50");
    assert_eq!(
        totals.heading(Heading::Materials).to_string(),
        "Credit $25.50"
    );
}

#[test]
fn a_rejected_change_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path().to_owned()).unwrap();
    let blank = Action::AddHouse {
        name: " ".to_owned(),
        town: String::new(),
    };
    assert!(matches!(
        store.apply(blank),
        Err(ApplyError::Rejected(ActionError::BlankHouseName))
    ));
    assert!(!book_file(dir.path()).exists());
}

#[test]
fn a_change_that_cannot_be_saved_is_not_made() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("black-phoebe");
    let mut store = Store::open(folder.clone()).unwrap();
    fs::write(&folder, "in the way").unwrap();
    let action = Action::AddHouse {
        name: "15 Willow Lane".to_owned(),
        town: "Springfield".to_owned(),
    };
    assert!(matches!(
        store.apply(action),
        Err(ApplyError::NotSaved(SaveError::CreateDir { .. }))
    ));
    assert_eq!(store.ledger(), &Ledger::default());
}

#[test]
fn a_book_from_a_newer_app_is_refused_and_left_alone() {
    let newer = VERSION_1_BOOK.replace("\"version\": 1", "\"version\": 2");
    let dir = tempfile::tempdir().unwrap();
    fs::write(book_file(dir.path()), &newer).unwrap();
    assert!(matches!(
        Store::open(dir.path().to_owned()),
        Err(OpenError::NewerVersion {
            found: 2,
            supported: 1
        })
    ));
    assert_eq!(fs::read_to_string(book_file(dir.path())).unwrap(), newer);
}

#[test]
fn each_kind_of_bad_file_has_its_own_error() -> io::Result<()> {
    assert!(matches!(
        open_with("{ not json")?,
        Err(OpenError::NotJson(_))
    ));
    assert!(matches!(
        open_with(r#"{"app": "other", "version": 1, "ledger": {}}"#)?,
        Err(OpenError::NotABook)
    ));
    assert!(matches!(
        open_with(r#"{"app": "black-phoebe", "ledger": {}}"#)?,
        Err(OpenError::NoVersion)
    ));
    assert!(matches!(
        open_with(r#"{"app": "black-phoebe", "version": 0, "ledger": {}}"#)?,
        Err(OpenError::UnknownVersion(0))
    ));
    assert!(matches!(
        open_with(r#"{"app": "black-phoebe", "version": 1}"#)?,
        Err(OpenError::NoLedger)
    ));
    assert!(matches!(
        open_with(&VERSION_1_BOOK.replace("\"next_id\": 4", "\"next_id\": 3"))?,
        Err(OpenError::BadLedger(_))
    ));
    assert!(matches!(
        open_with(
            r#"{"app": "black-phoebe", "version": 1, "ledger": {"next_id": 9, "houses": {
                "1": {"name": "a", "town": "", "opened": 1, "lines": {"3": {"heading": "labor", "amount": 1, "payee": "", "when": "undated", "note": ""}}},
                "2": {"name": "b", "town": "", "opened": 2, "lines": {"3": {"heading": "labor", "amount": 1, "payee": "", "when": "undated", "note": ""}}}
            }}}"#
        )?,
        Err(OpenError::BadLedger(_))
    ));
    assert!(matches!(
        open_with(&VERSION_1_BOOK.replace("4795200", "100000000000001"))?,
        Err(OpenError::BadLedger(_))
    ));
    Ok(())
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
