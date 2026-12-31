use super::*;
use crate::ledger::{Action, Applied, House};
use crate::sorting::{Choice, Item, Part, Put, Sorting, Topic, Written};
use crate::store::{SORTING, Store};

const HOUSE: &str = "12 Sample Street";

fn sorting(house: &str) -> Sorting {
    let line = |before: &str, words: &str, after: &str, cents: i64| Written {
        house: house.to_owned(),
        page: 2,
        under: "Repairs".to_owned(),
        before: before.to_owned(),
        text: words.to_owned(),
        after: after.to_owned(),
        mark: None,
        money: Money::from_cents(cents).unwrap_or_default(),
        heading: "Repairs".to_owned(),
        payee: "Marco/Dana".to_owned(),
        note: String::new(),
        tags: Vec::new(),
    };
    let to = |name: &str, part: Part| Put {
        payee: Some(name.to_owned()),
        part,
        ..Put::default()
    };
    let choice = |label: &str, adds: Vec<Put>| Choice {
        label: label.to_owned(),
        adds,
    };
    let item = |lines: Vec<Written>| Item {
        hint: "They worked together on these.".to_owned(),
        about: String::new(),
        apart: lines.len() > 1,
        lines,
        choices: vec![
            choice(
                "Half each",
                vec![to("Marco", Part::FirstHalf), to("Dana", Part::SecondHalf)],
            ),
            choice("Leave it out", Vec::new()),
        ],
        people: vec!["Marco".to_owned(), "Dana".to_owned()],
        answer: None,
    };
    let topic = |title: &str, items: Vec<Item>| Topic {
        title: title.to_owned(),
        ask: "Each of these is one amount for two people. Who got how much?".to_owned(),
        items,
    };
    Sorting {
        topics: vec![
            topic(
                "Two people on one line",
                vec![
                    item(vec![
                        line("Paint: $20", "$800.01 – Marco/Dana", "Nails: $8", 80_001),
                        line("Nails: $8", "$400 – Marco/Dana", "Glue: $6", 40_000),
                    ]),
                    item(vec![line("Glue: $6", "Marco/Dana: $140", "", 14_000)]),
                ],
            ),
            topic(
                "What was it for?",
                vec![item(vec![line("", "$90 – Marco/Dana", "Tape: $3", 9_000)])],
            ),
        ],
    }
}

fn folder(headings: &[&str]) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    let mut store = Store::open(folder.path().to_path_buf()).unwrap();
    let house = House {
        name: HOUSE.to_owned(),
        town: String::new(),
    };
    let added = store.apply(Action::AddHouse(house)).unwrap();
    assert!(matches!(added, Applied::HouseAdded(_)));
    for name in headings {
        let heading = Heading {
            name: (*name).to_owned(),
            colour: Colour::Red,
            drawing: Drawing::Hammer,
        };
        store.apply(Action::AddHeading(heading)).unwrap();
    }
    let list = serde_json::to_string(&sorting(HOUSE)).unwrap();
    std::fs::write(folder.path().join(SORTING), list).unwrap();
    folder
}

fn sorting_page(folder: &Path) -> Runtime<State> {
    let mut rt = started_in(folder);
    tap(&mut rt, "sort-out");
    rt
}

fn paid(rt: &Runtime<State>) -> Vec<(String, String)> {
    let paid = lines(rt).into_iter();
    paid.map(|line| (line.payee, line.amount.to_string()))
        .collect()
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    let expected = expected.iter();
    expected
        .map(|(who, much)| ((*who).to_owned(), (*much).to_owned()))
        .collect()
}

#[test]
fn a_book_without_a_list_shows_nothing_to_sort_out() {
    let (rt, _) = runtime(Fill::Few);
    assert!(rt.find("sort-out").is_none());
}

#[test]
fn a_ticked_answer_goes_in_the_book_and_can_be_changed() {
    let folder = folder(&["Repairs"]);
    let mut rt = sorting_page(folder.path());
    worded(&rt, "Page 2, under Repairs");
    assert!(rt.find("save-answer/0/0").is_none());
    tap(&mut rt, "choice-0/0/0");
    tap(&mut rt, "save-answer/0/0");
    let halves = pairs(&[
        ("Marco", "$400.01"),
        ("Dana", "$400.00"),
        ("Marco", "$200.00"),
        ("Dana", "$200.00"),
    ]);
    assert_eq!(paid(&rt), halves);
    drop(rt);
    let mut rt = sorting_page(folder.path());
    assert_eq!(shown_text(&rt, "said/0/0").as_deref(), Some("Half each"));
    tap(&mut rt, "change/0/0");
    assert!(lines(&rt).is_empty());
    tap(&mut rt, "choice-1/0/0");
    tap(&mut rt, "save-answer/0/0");
    assert!(lines(&rt).is_empty());
    assert_eq!(
        shown_text(&rt, "result/0/0").as_deref(),
        Some("Left out of the book")
    );
}

#[test]
fn lines_answered_one_at_a_time_can_be_split_by_amount() {
    let folder = folder(&["Repairs"]);
    let mut rt = sorting_page(folder.path());
    assert!(rt.find("choice-split/0/0").is_none());
    tap(&mut rt, "part/0/0");
    tap(&mut rt, "choice-split/0/1");
    type_words(&mut rt, "250");
    type_into(&mut rt, "part-1/0/1", "100");
    tap(&mut rt, "save-answer/0/1");
    worded(&rt, "The parts need to add up to $400.00.");
    assert!(lines(&rt).is_empty());
    rt.update(|s, _| {
        let Page::Sort(page) = &mut s.page else {
            panic!("not on the sorting page");
        };
        for draft in page.drafts.values_mut() {
            draft.people[1].amount.replace_text("150");
        }
    });
    tap(&mut rt, "save-answer/0/1");
    assert_eq!(
        paid(&rt),
        pairs(&[("Marco", "$250.00"), ("Dana", "$150.00")])
    );
}

#[test]
fn a_written_answer_is_kept_and_adds_nothing() {
    let folder = folder(&["Repairs"]);
    let mut rt = sorting_page(folder.path());
    tap(&mut rt, "choice-words/0/1");
    type_words(&mut rt, "Ask Marco");
    tap(&mut rt, "save-answer/0/1");
    assert!(lines(&rt).is_empty());
    drop(rt);
    let rt = sorting_page(folder.path());
    assert_eq!(shown_text(&rt, "said/0/1").as_deref(), Some("“Ask Marco”"));
    let sorting = rt.state.store().unwrap().sorting().unwrap();
    assert_eq!(sorting.waiting(None).lines, 4);
}

#[test]
fn an_unsaved_answer_asks_before_it_is_lost() {
    let folder = folder(&["Repairs"]);
    let mut rt = sorting_page(folder.path());
    tap(&mut rt, "choice-words/0/1");
    type_words(&mut rt, "Ask");
    tap(&mut rt, "topic/1");
    tap(&mut rt, "topic/0");
    worded(&rt, "Ask");
    assert!(!close_window(&mut rt));
    assert!(rt.find("leave-question").is_some());
    tap(&mut rt, "leave-discard");
}

#[test]
fn an_answer_for_a_missing_heading_changes_nothing() {
    let folder = folder(&["Other"]);
    let mut rt = sorting_page(folder.path());
    tap(&mut rt, "choice-0/0/0");
    tap(&mut rt, "save-answer/0/0");
    assert!(problem_shown(&rt));
    assert!(lines(&rt).is_empty());
    let sorting = rt.state.store().unwrap().sorting().unwrap();
    assert_eq!(sorting.waiting(None).lines, 4);
}

#[test]
fn the_list_goes_away_when_every_line_is_settled() {
    let folder = folder(&["Repairs"]);
    let mut rt = sorting_page(folder.path());
    for (topic, item) in [(0, 0), (0, 1), (1, 0)] {
        if topic == 1 {
            tap(&mut rt, "next-topic");
        }
        tap(&mut rt, &format!("choice-0/{topic}/{item}"));
        tap(&mut rt, &format!("save-answer/{topic}/{item}"));
    }
    tap(&mut rt, "back");
    assert!(rt.find("sort-out").is_none());
}

#[test]
fn a_broken_list_leaves_the_book_open() {
    let folder = folder(&["Repairs"]);
    std::fs::write(folder.path().join(SORTING), "{").unwrap();
    let rt = started_in(folder.path());
    assert!(rt.find("notice").is_some());
    assert!(rt.find("sort-out").is_none());
    assert!(rt.find("add-house").is_some());
}

#[test]
fn the_sorting_page_fits_the_smallest_window() {
    let folder = folder(&["Repairs"]);
    let mut rt = sorting_page(folder.path());
    rt.set_viewport((1180.0, 760.0), 1.0);
    settle(&mut rt);
    tap(&mut rt, "choice-split/0/1");
    for key in ["item/0/0", "part-1/0/1"] {
        let [x, _, w, _] = rect(&rt, key);
        assert!(x + w <= 1180.0 - 24.0, "{key} ends at {}", x + w);
    }
}
