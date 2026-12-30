use std::collections::BTreeSet;

use proptest::collection::btree_set;
use proptest::prelude::{Just, any, prop_assert_eq, prop_oneof, proptest};
use proptest::sample::select;

use super::super::super::add_heading::HeadingDraft;
use super::super::super::tags::TagDraft;
use super::{
    Amount, Draft, HeadingId, HouseId, Kind, Line, LineDraft, LineDraftError, Miles, Money, TagId,
};
use crate::ledger::{Action, Applied, Colour, Drawing, Heading, House, Ledger, Tag};

fn house_and_heading() -> (HouseId, HeadingId) {
    let mut ledger = Ledger::default();
    let Ok(Applied::HouseAdded(house)) = ledger.apply(Action::AddHouse(House {
        name: "14 Wren Lane".to_owned(),
        town: String::new(),
    })) else {
        panic!("the house was not added");
    };
    let Ok(Applied::HeadingAdded(heading)) = ledger.apply(Action::AddHeading(Heading {
        name: "Repairs".to_owned(),
        colour: Colour::Orange,
        drawing: Drawing::Hammer,
    })) else {
        panic!("the heading was not added");
    };
    (house, heading)
}

fn tag_id() -> TagId {
    let Ok(Applied::TagAdded(id)) = Ledger::default().apply(Action::AddTag(Tag {
        name: "Undecided".to_owned(),
        colour: Colour::Yellow,
    })) else {
        panic!("the tag was not added");
    };
    id
}

proptest! {
    #[test]
    fn a_tag_opened_for_editing_is_unchanged_until_he_changes_it(
        name in "[A-Za-z&]([A-Za-z& ]{0,20}[A-Za-z&])?",
        colour in select(Colour::ALL.to_vec()),
    ) {
        let tag = Tag { name, colour };
        prop_assert_eq!(TagDraft::from_tag(&tag).made(), Ok(tag));
    }

    #[test]
    fn a_heading_opened_for_editing_is_unchanged_until_he_changes_it(
        name in "[A-Za-z&]([A-Za-z& ]{0,20}[A-Za-z&])?",
        colour in select(Colour::ALL.to_vec()),
        drawing in select(Drawing::ALL.to_vec()),
    ) {
        let heading = Heading { name, colour, drawing };
        prop_assert_eq!(HeadingDraft::from_heading(&heading).made(), Ok(heading));
    }

    #[test]
    fn a_typed_credit_saves_as_a_credit_whichever_way_the_toggle_points(
        cents in 1..=Money::LIMIT_CENTS,
        toggled in any::<bool>(),
        mark in prop_oneof![Just(""), Just("-"), Just("Credit "), Just("credit $")],
    ) {
        let (house, heading) = house_and_heading();
        let mut draft = LineDraft::new(house, Some(heading));
        draft.choose(if toggled { Kind::Credit } else { Kind::Expense });
        draft
            .amount
            .replace_text(format!("{mark}{}.{:02}", cents / 100, cents % 100));
        draft.date.replace_text("12/20/2026");
        let credit = toggled || !mark.is_empty();
        let expected = if credit { -cents } else { cents };
        let Ok(line) = draft.made() else {
            panic!("the draft did not make a line");
        };
        prop_assert_eq!(line.amount, Amount::Money(Money::from_cents(expected).unwrap()));
        prop_assert_eq!(draft.kind() == Kind::Credit, credit);
    }

    #[test]
    fn a_draft_with_only_tags_counts_as_typed(ids in btree_set(any::<u64>(), 0..5)) {
        let mut draft = LineDraft::new(house_and_heading().0, None);
        let untouched = draft.value();
        draft.tags = serde_json::from_value(serde_json::to_value(&ids).unwrap()).unwrap();
        prop_assert_eq!(draft.tags.len(), ids.len());
        prop_assert_eq!(draft.value() != untouched, !ids.is_empty());
    }
}

#[test]
fn a_line_comes_back_as_the_draft_it_was_made_from() {
    let (house, heading) = house_and_heading();
    let line = Line {
        house,
        heading,
        amount: Amount::Miles(Miles::from_tenths(125)),
        payee: "Ollie Pratt".to_owned(),
        date: None,
        note: "Gutters".to_owned(),
        tags: BTreeSet::from([tag_id()]),
    };
    let draft = LineDraft::from_line(&line);
    assert_eq!(draft.kind(), Kind::Miles);
    assert_eq!(draft.made(), Ok(line));
}

#[test]
fn a_draft_without_a_heading_says_so() {
    let (house, _) = house_and_heading();
    let mut draft = LineDraft::new(house, None);
    draft.amount.replace_text("12.00");
    assert_eq!(draft.made(), Err(LineDraftError::NoHeading));
}
