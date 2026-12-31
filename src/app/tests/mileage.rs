use super::*;
use crate::ledger::{Miles, Rate, Trip};

fn drive(rt: &mut Runtime<State>, unit: &str, typed: &str) {
    tap(rt, "mileage");
    tap(rt, unit);
    type_into(rt, "amount", typed);
    if unit == "miles" {
        type_into(rt, "rate", "0.725");
    }
}

fn amounts(rt: &Runtime<State>) -> Vec<Amount> {
    lines(rt).into_iter().map(|line| line.amount).collect()
}

#[test]
fn mileage_in_dollars_or_in_miles_counts_in_the_basis() {
    let (mut rt, house, headings) = bare_book(&["Repairs", "Trips"]);
    add_money(&mut rt, house, headings[0], "Hilltop", 10_000);
    for (unit, typed) in [("dollars", "1,367.10"), ("miles", "12.5")] {
        rt.update(|s, _| s.start_line(house, Some(headings[1])));
        drive(&mut rt, unit, typed);
        tap(&mut rt, "save");
    }
    let dollars = Amount::Mileage(Money::from_cents(136_710).unwrap());
    let miles = Amount::Miles(Trip {
        miles: Miles::from_tenths(125),
        rate: Rate::from_tenth_cents(725).unwrap(),
    });
    assert_eq!(amounts(&rt), [money(10_000), dollars, miles]);
    let ledger = rt.state.store().unwrap().ledger();
    let totals = ledger.totals(&Filter::house(house));
    assert_eq!(totals.basis().to_string(), "$1,476.16");
    assert_eq!(totals.heading(headings[1]).money.to_string(), "$1,376.16");
    worded(&rt, "12.5 mi · $9.06");
    assert!(!texts(&rt).iter().any(|said| said.contains("apart")));
}

#[test]
fn the_dollars_a_mile_are_asked_for_once_and_then_offered() {
    let (mut rt, house, headings) = bare_book(&["Trips"]);
    rt.update(|s, _| s.start_line(house, Some(headings[0])));
    settle(&mut rt);
    tap(&mut rt, "mileage");
    tap(&mut rt, "miles");
    type_into(&mut rt, "amount", "100");
    tap(&mut rt, "save");
    worded(&rt, "Type how much each mile is worth, like 0.70.");
    type_into(&mut rt, "rate", "0.7");
    worded(&rt, "comes to $70.00");
    tap(&mut rt, "save");
    rt.update(|s, _| s.start_line(house, None));
    settle(&mut rt);
    tap(&mut rt, "mileage");
    assert_eq!(line_form(&rt).draft.rate.text, "0.700");
    type_into(&mut rt, "amount", "10");
    worded(&rt, "comes to $7.00");
}

#[test]
fn mileage_starts_in_dollars_and_then_as_it_was_last_written() {
    let (mut rt, house, headings) = bare_book(&["Repairs", "Trips"]);
    add_money(&mut rt, house, headings[0], "Hilltop", 10_000);
    rt.update(|s, _| s.start_line(house, Some(headings[1])));
    settle(&mut rt);
    tap(&mut rt, "mileage");
    assert_eq!(line_form(&rt).draft.kind(), Kind::Mileage(Unit::Dollars));
    drive(&mut rt, "miles", "8");
    tap(&mut rt, "save");
    rt.update(|s, _| s.start_line(house, None));
    settle(&mut rt);
    assert_eq!(line_form(&rt).draft.heading, Some(headings[0]));
    tap(&mut rt, "mileage");
    assert_eq!(line_form(&rt).draft.kind(), Kind::Mileage(Unit::Miles));
    assert_eq!(line_form(&rt).draft.heading, Some(headings[1]));
}

#[test]
fn choosing_mileage_leaves_a_heading_picked_by_hand() {
    let (mut rt, house, headings) = bare_book(&["Repairs", "Trips", "Other"]);
    rt.update(|s, _| s.start_line(house, Some(headings[1])));
    drive(&mut rt, "dollars", "8");
    tap(&mut rt, "save");
    rt.update(|s, _| s.start_line(house, None));
    tap(&mut rt, &words::key("pick", headings[2]));
    tap(&mut rt, "mileage");
    assert_eq!(line_form(&rt).draft.heading, Some(headings[2]));
}

#[test]
fn mileage_in_dollars_must_be_above_zero() {
    let (mut rt, house, headings) = bare_book(&["Trips"]);
    for typed in ["0", "-5"] {
        rt.update(|s, _| s.start_line(house, Some(headings[0])));
        drive(&mut rt, "dollars", typed);
        tap(&mut rt, "save");
        worded(&rt, words::ABOVE_ZERO);
        rt.update(|s, _| s.show_book(house, None));
    }
    assert!(lines(&rt).is_empty());
}

#[test]
fn an_edited_mileage_line_opens_in_its_own_unit() {
    let (mut rt, house, headings) = bare_book(&["Trips"]);
    rt.update(|s, _| s.start_line(house, Some(headings[0])));
    drive(&mut rt, "dollars", "548");
    tap(&mut rt, "save");
    let row = first_panel_line(&rt);
    tap(&mut rt, &row);
    assert_eq!(line_form(&rt).draft.kind(), Kind::Mileage(Unit::Dollars));
    assert_eq!(line_form(&rt).draft.amount.text, "548.00");
}

#[test]
fn the_amount_can_be_typed_right_after_choosing_mileage() {
    let (mut rt, house, headings) = bare_book(&["Trips"]);
    rt.update(|s, _| s.start_line(house, Some(headings[0])));
    tap(&mut rt, "mileage");
    type_words(&mut rt, "42.50");
    assert_eq!(line_form(&rt).draft.amount.text, "42.50");
    rt.update(|s, _| s.start_line(house, Some(headings[0])));
    settle(&mut rt);
    tap(&mut rt, "mileage");
    tap(&mut rt, "miles");
    type_words(&mut rt, "120");
    assert_eq!(line_form(&rt).draft.amount.text, "120");
}

#[test]
fn the_tags_and_headings_stay_inside_the_smallest_window() {
    let mut rt = adding_a_line();
    rt.set_viewport((1180.0, 760.0), 1.0);
    settle(&mut rt);
    let ledger = rt.state.store().unwrap().ledger();
    let picks = ledger.headings().map(|(id, _)| words::key("pick", id));
    for key in picks.chain(["new-tag".to_owned(), "edit-tags".to_owned()]) {
        let [x, _, w, _] = rect(&rt, &key);
        assert!(x + w <= 1180.0 - 24.0, "{key} ends at {}", x + w);
    }
}

#[test]
fn going_back_to_an_expense_goes_back_to_its_heading() {
    let (mut rt, house, headings) = bare_book(&["Trips", "Repairs"]);
    rt.update(|s, _| s.start_line(house, Some(headings[0])));
    drive(&mut rt, "dollars", "548");
    tap(&mut rt, "save");
    rt.update(|s, _| s.start_line(house, Some(headings[1])));
    settle(&mut rt);
    tap(&mut rt, "mileage");
    assert_eq!(line_form(&rt).draft.heading, Some(headings[0]));
    tap(&mut rt, "expense");
    assert_eq!(line_form(&rt).draft.heading, Some(headings[1]));
}
