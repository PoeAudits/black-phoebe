use black_phoebe::format::{self, DecodeError};
use black_phoebe::ledger::CheckError;

const BOOK: &str = r#"{"app": "black-phoebe", "version": 2,"ledger": {
    "next_id": 6,
    "headings": {"1": {"name": "Labor", "colour": "red", "drawing": "hammer"}},
    "tags": {"4": {"name": "Undecided", "colour": "yellow"}, "5": {"name": "Shared", "colour": "pink"}},
    "houses": {"2": {"name": "15 Willow Lane", "town": "Springfield"}},
    "lines": {"3": {"house": 2, "heading": 1, "amount": {"cents": 100}, "payee": "", "date": null, "note": "", "tags": [4], "added": "2026-03-09"}}
}}"#;

#[test]
fn a_good_book_decodes() {
    assert!(format::decode(BOOK).is_ok());
}

#[test]
fn a_book_from_before_tags_opens_as_the_same_book_with_none() {
    let untagged = BOOK
        .replace(
            r#""tags": {"4": {"name": "Undecided", "colour": "yellow"}, "5": {"name": "Shared", "colour": "pink"}}"#,
            r#""tags": {}"#,
        )
        .replace(r#""tags": [4]"#, r#""tags": []"#);
    let before_tags = untagged
        .replace(r#""version": 2"#, r#""version": 1"#)
        .replace(r#""tags": {},"#, "")
        .replace(r#""tags": [], "#, "");
    assert!(!before_tags.contains("tags"));
    assert_eq!(
        format::decode(&before_tags).unwrap(),
        format::decode(&untagged).unwrap()
    );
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
        decode(&BOOK.replace("\"version\": 2", "\"version\": 0")),
        Some(DecodeError::UnknownVersion(0))
    ));
    assert!(matches!(
        decode(&BOOK.replace("\"version\": 2", "\"version\": 3")),
        Some(DecodeError::NewerVersion {
            found: 3,
            supported: 2
        })
    ));
    assert!(matches!(
        decode(r#"{"app": "black-phoebe", "version": 2}"#),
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
        decode(&BOOK.replace("\"tags\": [4], ", "")),
        Some(DecodeError::BadShape(_))
    ));
    assert!(matches!(
        decode(&BOOK.replace("\"yellow\"", "\"mauve\"")),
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
        broken("\"next_id\": 6", "\"next_id\": 5"),
        Some(CheckError::IdNotBelowNext { id: 5, next: 5 })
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
    assert!(matches!(
        broken("\"Undecided\"", "\" \""),
        Some(CheckError::BlankTagName(_))
    ));
    assert!(matches!(
        broken("\"Undecided\"", "\" SHARED\""),
        Some(CheckError::TagsShareName { .. })
    ));
    assert!(matches!(
        broken("\"tags\": [4]", "\"tags\": [1]"),
        Some(CheckError::LineWithUnknownTag { .. })
    ));
}
