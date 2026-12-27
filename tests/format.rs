use black_phoebe::format::{self, DecodeError};
use black_phoebe::ledger::CheckError;

const BOOK: &str = r#"{"app": "black-phoebe", "version": 1, "ledger": {
    "next_id": 4,
    "headings": {"1": {"name": "Labor", "colour": "red", "drawing": "hammer"}},
    "houses": {"2": {"name": "15 Willow Lane", "town": "Springfield"}},
    "lines": {"3": {"house": 2, "heading": 1, "amount": {"cents": 100}, "payee": "", "date": null, "note": "", "added": "2026-03-09"}}
}}"#;

#[test]
fn a_good_book_decodes() {
    assert!(format::decode(BOOK).is_ok());
}

#[test]
fn each_kind_of_bad_file_has_its_own_error() {
    let decode = |text: &str| format::decode(text).err();
    assert!(matches!(
        decode("{ not json"),
        Some(DecodeError::NotJson(_))
    ));
    assert!(matches!(
        decode(&BOOK.replace("black-phoebe", "other")),
        Some(DecodeError::NotABook)
    ));
    assert!(matches!(
        decode(r#"{"app": "black-phoebe", "ledger": {}}"#),
        Some(DecodeError::NoVersion)
    ));
    assert!(matches!(
        decode(&BOOK.replace("\"version\": 1", "\"version\": 0")),
        Some(DecodeError::UnknownVersion(0))
    ));
    assert!(matches!(
        decode(&BOOK.replace("\"version\": 1", "\"version\": 2")),
        Some(DecodeError::NewerVersion {
            found: 2,
            supported: 1
        })
    ));
    assert!(matches!(
        decode(r#"{"app": "black-phoebe", "version": 1}"#),
        Some(DecodeError::NoLedger)
    ));
    assert!(matches!(
        decode(&BOOK.replace("\"hammer\"", "\"saw\"")),
        Some(DecodeError::BadShape(_))
    ));
    assert!(matches!(
        decode(&BOOK.replace(", \"added\": \"2026-03-09\"", "")),
        Some(DecodeError::BadShape(_))
    ));
    assert!(matches!(
        decode(&BOOK.replace("{\"cents\": 100}", "{\"cents\": 100000000000001}")),
        Some(DecodeError::BadShape(_))
    ));
}

#[test]
fn a_book_that_breaks_a_rule_names_the_rule() {
    let broken = |from: &str, to: &str| match format::decode(&BOOK.replace(from, to)) {
        Err(DecodeError::BreaksRule(rule)) => Some(rule),
        _ => None,
    };
    assert!(matches!(
        broken("\"next_id\": 4", "\"next_id\": 3"),
        Some(CheckError::IdNotBelowNext { id: 3, next: 3 })
    ));
    assert!(matches!(
        broken("\"3\": {\"house\"", "\"2\": {\"house\""),
        Some(CheckError::IdUsedTwice(2))
    ));
    assert!(matches!(
        broken("\"15 Willow Lane\"", "\"  \""),
        Some(CheckError::BlankHouseName(_))
    ));
    assert!(matches!(
        broken("\"Labor\"", "\"\""),
        Some(CheckError::BlankHeadingName(_))
    ));
    assert!(matches!(
        broken("\"house\": 2", "\"house\": 1"),
        Some(CheckError::LineWithoutHouse { .. })
    ));
    assert!(matches!(
        broken("\"heading\": 1", "\"heading\": 2"),
        Some(CheckError::LineWithoutHeading { .. })
    ));
}
