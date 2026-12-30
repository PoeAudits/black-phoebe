use black_phoebe::format::{self, DecodeError};
use black_phoebe::ledger::{CheckError, Filter};

const BOOK: &str = r#"{"app": "black-phoebe", "version": 3,"ledger": {
    "next_id": 6,
    "headings": {"1": {"name": "Labor", "colour": "red", "drawing": "hammer"}},
    "tags": {"4": {"name": "Undecided", "colour": "yellow"}, "5": {"name": "Shared", "colour": "pink"}},
    "houses": {"2": {"name": "15 Willow Lane", "town": "Springfield"}},
    "lines": {"3": {"house": 2, "heading": 1, "amount": {"cents": 100}, "payee": "", "date": null, "note": "", "tags": [4], "added": "2026-03-09"}}
}}"#;

#[test]
fn a_good_book_decodes_with_everything_in_it() {
    let ledger = format::decode(BOOK.as_bytes()).unwrap();
    let (house, _) = ledger.houses().next().unwrap();
    assert_eq!(ledger.house(house).unwrap().name, "15 Willow Lane");
    assert_eq!(ledger.house(house).unwrap().town, "Springfield");
    let tags: Vec<_> = ledger.tags().map(|(_, tag)| tag.name.as_str()).collect();
    assert_eq!(tags, ["Undecided", "Shared"]);
    let lines: Vec<_> = ledger.lines(&Filter::house(house)).collect();
    let [(id, line)] = lines[..] else {
        panic!("the book has one line, not {lines:?}");
    };
    assert_eq!(line.amount.to_string(), "$1.00");
    assert_eq!(ledger.heading(line.heading).unwrap().name, "Labor");
    assert_eq!(ledger.day(id).unwrap().to_string(), "3/9/2026");
    assert_eq!(line.tags.len(), 1);
}

#[test]
fn each_kind_of_bad_file_has_its_own_error() {
    let decode = |text: &str| format::decode(text.as_bytes()).err();
    assert!(matches!(
        format::decode(&[0xff, 0xfe, 0x00]).err(),
        Some(DecodeError::NotText(_))
    ));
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
        decode(&BOOK.replace("\"version\": 3", "\"version\": 0")),
        Some(DecodeError::UnknownVersion(0))
    ));
    assert!(matches!(
        decode(&BOOK.replace("\"version\": 3", "\"version\": 4")),
        Some(DecodeError::NewerVersion {
            found: 4,
            supported: 3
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
    let broken = |from: &str, to: &str| match format::decode(BOOK.replace(from, to).as_bytes()) {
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
