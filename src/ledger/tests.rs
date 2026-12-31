use std::collections::BTreeSet;

use proptest::strategy::Strategy;
use proptest::{prop_assert, prop_assert_eq, proptest};

use super::{
    Action, ActionError, Amount, Applied, CheckError, Colour, Date, DateError, Drawing, Filter,
    Heading, HeadingId, House, HouseId, Ledger, Line, Miles, MilesError, Money, MoneyError, Paid,
    Rate, RateError, Rest, Split, Tag, TagId, Trip, TypedDateError, person,
};

fn four_digit_year_date() -> impl Strategy<Value = Date> {
    (1000u16..=9999, 1u8..=12, 1u8..=28).prop_map(|(y, m, d)| Date::new(y, m, d).unwrap())
}

proptest! {
    #[test]
    fn a_shown_date_reads_back_as_itself(date in four_digit_year_date()) {
        prop_assert_eq!(Date::parse(&date.to_string()), Ok(Some(date)));
    }

    #[test]
    fn a_year_first_date_reads_as_year_month_day(date in four_digit_year_date()) {
        let written = format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day());
        prop_assert_eq!(Date::parse(&written), Ok(Some(date)));
    }

    #[test]
    fn a_year_before_1000_is_too_early(year in 0u16..1000, month in 1u8..=12, day in 1u8..=28) {
        prop_assert_eq!(
            Date::parse(&format!("{month}/{day}/{year:04}")),
            Err(TypedDateError::YearTooEarly)
        );
        prop_assert_eq!(
            Date::parse(&format!("{year:04}-{month:02}-{day:02}")),
            Err(TypedDateError::YearTooEarly)
        );
    }
}

#[test]
fn a_blank_date_is_no_date() {
    assert_eq!(Date::parse("   "), Ok(None));
}

#[test]
fn short_years_are_this_century() {
    assert_eq!(
        Date::parse("3/4/26"),
        Ok(Some(Date::new(2026, 3, 4).unwrap()))
    );
}

#[test]
fn bad_dates_say_why() {
    assert_eq!(Date::parse("soon"), Err(TypedDateError::NotADate));
    assert_eq!(Date::parse("2/30/2026"), Err(TypedDateError::NoSuchDay));
    assert_eq!(Date::parse("13/1/2026"), Err(TypedDateError::NoSuchDay));
}

#[test]
fn ids_count_up_and_show_their_number() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "15 Willow Lane");
    let heading = add_heading(&mut ledger, "Labor");
    let added = ledger.apply(adding(line(
        house,
        heading,
        Amount::Money(money(100)),
        "Ana",
    )));
    let Ok(Applied::LineAdded(line)) = added else {
        panic!("expected a new line, got {added:?}");
    };
    assert_eq!(
        (house.into(), heading.into(), line.into()),
        (1u64, 2u64, 3u64)
    );
    assert_eq!(house.to_string(), "house 1");
    assert_eq!(heading.to_string(), "heading 2");
    assert_eq!(line.to_string(), "line 3");
}

#[test]
fn bad_miles_say_why() {
    assert_eq!(Miles::parse(" 12.5 "), Ok(Miles::from_tenths(125)));
    assert_eq!(Miles::parse(".5"), Ok(Miles::from_tenths(5)));
    assert_eq!(Miles::parse("  "), Err(MilesError::Empty));
    assert_eq!(Miles::parse("."), Err(MilesError::NotANumber));
    assert_eq!(Miles::parse("ten"), Err(MilesError::NotANumber));
    assert_eq!(Miles::parse("1.25"), Err(MilesError::TooManyTenths));
    assert_eq!(Miles::parse("429496729.6"), Err(MilesError::TooMany));
    assert_eq!(Miles::parse("0.0"), Ok(Miles::from_tenths(0)));
}

#[test]
fn an_applied_change_leaves_the_ledger_it_came_from() {
    let mut ledger = Ledger::default();
    add_house(&mut ledger, "15 Willow Lane");
    let before = ledger.clone();
    let Ok((next, Applied::HeadingAdded(heading))) =
        ledger.applied(Action::AddHeading(self::heading("Labor")))
    else {
        panic!("the heading was not added");
    };
    assert_eq!(ledger, before);
    assert!(next.heading(heading).is_some());
    assert_eq!(
        ledger.applied(Action::DeleteLine(super::LineId(9))),
        Err(ActionError::NoSuchLine(super::LineId(9)))
    );
}

#[test]
fn a_new_heading_looks_unlike_the_ones_before_it() {
    let mut ledger = Ledger::default();
    assert_eq!(ledger.unused_look(), (Colour::Red, Drawing::Keys));
    for (colour, drawing) in Colour::ALL
        .into_iter()
        .zip(Drawing::ALL.into_iter().cycle())
    {
        let made = ledger.apply(Action::AddHeading(Heading {
            name: format!("{colour:?}"),
            colour,
            drawing,
        }));
        assert!(made.is_ok());
        let (next_colour, next_drawing) = ledger.unused_look();
        assert!(ledger.headings().all(|(_, h)| h.colour != next_colour) || colour == Colour::Grey);
        assert!(
            ledger.headings().all(|(_, h)| h.drawing != next_drawing)
                || ledger.headings().count() >= Drawing::ALL.len()
        );
    }
    assert_eq!(ledger.unused_look(), (Colour::Blue, Drawing::Keys));
}

fn money(cents: i64) -> Money {
    Money::from_cents(cents).unwrap()
}

fn heading(name: &str) -> Heading {
    Heading {
        name: name.to_owned(),
        colour: Colour::Blue,
        drawing: Drawing::Hammer,
    }
}

fn line(house: HouseId, heading: HeadingId, amount: Amount, payee: &str) -> Line {
    Line {
        house,
        heading,
        amount,
        payee: payee.to_owned(),
        date: None,
        note: String::new(),
        tags: BTreeSet::new(),
    }
}

fn add_house(ledger: &mut Ledger, name: &str) -> HouseId {
    let house = House {
        name: name.to_owned(),
        town: " Springfield ".to_owned(),
    };
    match ledger.apply(Action::AddHouse(house)) {
        Ok(Applied::HouseAdded(id)) => id,
        other => panic!("expected a new house, got {other:?}"),
    }
}

fn add_heading(ledger: &mut Ledger, name: &str) -> HeadingId {
    match ledger.apply(Action::AddHeading(heading(name))) {
        Ok(Applied::HeadingAdded(id)) => id,
        other => panic!("expected a new heading, got {other:?}"),
    }
}

fn adding(line: Line) -> Action {
    Action::AddLine {
        line,
        added: Date::new(2026, 3, 9).unwrap(),
    }
}

fn add_line(ledger: &mut Ledger, line: Line) {
    let added = ledger.apply(adding(line));
    assert!(matches!(added, Ok(Applied::LineAdded(_))), "{added:?}");
}

#[test]
fn a_new_ledger_is_empty() {
    let ledger = Ledger::default();
    assert_eq!(ledger.houses().count(), 0);
    assert_eq!(ledger.headings().count(), 0);
    assert_eq!(ledger.totals(&Filter::default()).basis(), Money::default());
    assert_eq!(ledger.check(), Ok(()));
}

#[test]
fn a_new_house_is_trimmed() {
    let mut ledger = Ledger::default();
    let id = add_house(&mut ledger, "  Maple Ridge ");
    let house = ledger.house(id).unwrap();
    assert_eq!(house.name, "Maple Ridge");
    assert_eq!(house.town, "Springfield");
}

#[test]
fn a_house_needs_a_name() {
    let mut ledger = Ledger::default();
    let house = House {
        name: "   ".to_owned(),
        town: "Springfield".to_owned(),
    };
    let refused = ledger.apply(Action::AddHouse(house));
    assert!(matches!(
        refused,
        Err(ActionError::Breaks(CheckError::BlankHouseName(_)))
    ));
    assert_eq!(ledger, Ledger::default());
}

#[test]
fn editing_a_heading_shows_on_every_line_under_it() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "15 Willow Lane");
    let labor = add_heading(&mut ledger, "Labor");
    let amount = Amount::Money(money(100));
    add_line(&mut ledger, line(house, labor, amount, "Marco"));
    add_line(&mut ledger, line(house, labor, amount, "Ray"));
    let renamed = Heading {
        name: " Labour ".to_owned(),
        colour: Colour::Green,
        drawing: Drawing::Handshake,
    };
    assert_eq!(
        ledger.apply(Action::EditHeading(labor, renamed)),
        Ok(Applied::HeadingEdited(labor))
    );
    let shown: Vec<&Heading> = ledger
        .lines(&Filter::default())
        .filter_map(|(_, line)| ledger.heading(line.heading))
        .collect();
    let expected = Heading {
        name: "Labour".to_owned(),
        colour: Colour::Green,
        drawing: Drawing::Handshake,
    };
    assert_eq!(shown, [&expected, &expected]);
}

#[test]
fn a_heading_needs_a_name_when_added_or_edited() {
    let mut ledger = Ledger::default();
    assert!(matches!(
        ledger.apply(Action::AddHeading(heading(" "))),
        Err(ActionError::Breaks(CheckError::BlankHeadingName(_)))
    ));
    let labor = add_heading(&mut ledger, "Labor");
    let before = ledger.clone();
    assert_eq!(
        ledger.apply(Action::EditHeading(labor, heading(""))),
        Err(ActionError::Breaks(CheckError::BlankHeadingName(labor)))
    );
    assert_eq!(ledger, before);
}

#[test]
fn editing_a_missing_heading_is_refused() {
    let mut other = Ledger::default();
    let stranger = add_heading(&mut other, "stranger");
    let mut ledger = Ledger::default();
    assert_eq!(
        ledger.apply(Action::EditHeading(stranger, heading("Labor"))),
        Err(ActionError::NoSuchHeading(stranger))
    );
    assert_eq!(ledger, Ledger::default());
}

#[test]
fn a_line_needs_its_house_and_heading() {
    let mut other = Ledger::default();
    add_house(&mut other, "padding");
    add_heading(&mut other, "padding");
    let stranger_house = add_house(&mut other, "elsewhere");
    let stranger_heading = add_heading(&mut other, "elsewhere");
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "15 Willow Lane");
    let labor = add_heading(&mut ledger, "Labor");
    let before = ledger.clone();
    let amount = Amount::Money(money(100));
    assert!(matches!(
        ledger.apply(adding(line(stranger_house, labor, amount, ""))),
        Err(ActionError::Breaks(CheckError::LineWithoutHouse { house, .. })) if house == stranger_house
    ));
    assert!(matches!(
        ledger.apply(adding(line(house, stranger_heading, amount, ""))),
        Err(ActionError::Breaks(CheckError::LineWithoutHeading { heading, .. })) if heading == stranger_heading
    ));
    assert_eq!(ledger, before);
}

fn driven(tenths: u32) -> Amount {
    Amount::Miles(Trip {
        miles: Miles::from_tenths(tenths),
        rate: Rate::from_tenth_cents(700).unwrap(),
    })
}

#[test]
fn a_rate_is_typed_in_dollars_a_mile() {
    let rate = |tenth_cents| Rate::from_tenth_cents(tenth_cents).unwrap();
    assert_eq!(Rate::parse(" 0.725 "), Ok(rate(725)));
    assert_eq!(Rate::parse("$.7"), Ok(rate(700)));
    assert_eq!(Rate::parse("1"), Ok(rate(1_000)));
    assert_eq!(Rate::parse(""), Err(RateError::Empty));
    assert_eq!(Rate::parse("0"), Err(RateError::Empty));
    assert_eq!(Rate::parse("seventy"), Err(RateError::NotANumber));
    assert_eq!(Rate::parse("0.7255"), Err(RateError::TooManyDigits));
    assert_eq!(Rate::parse("72.5"), Err(RateError::TooMuch));
    assert_eq!(rate(725).to_string(), "0.725");
}

#[test]
fn miles_are_worth_their_rate_to_the_nearest_cent() {
    let trip = |tenths, rate| Trip {
        miles: Miles::from_tenths(tenths),
        rate: Rate::from_tenth_cents(rate).unwrap(),
    };
    assert_eq!(trip(125, 725).worth(), money(906));
    assert_eq!(trip(125, 725).to_string(), "12.5 mi · $9.06");
    assert_eq!(trip(125, 0).worth(), Money::default());
    assert_eq!(trip(125, 0).to_string(), "12.5 mi · no rate");
    assert!(trip(u32::MAX, Rate::LIMIT - 1).worth().is_expense());
}

#[test]
fn a_credit_subtracts_and_mileage_counts_in_the_basis() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "15 Willow Lane");
    let labor = add_heading(&mut ledger, "Labor");
    let materials = add_heading(&mut ledger, "Materials");
    let trips = add_heading(&mut ledger, "Trips");
    for (heading, amount) in [
        (labor, Amount::Money(money(2_000_000))),
        (materials, Amount::Money(money(10_000))),
        (materials, Amount::Money(money(-2_550))),
        (trips, driven(125)),
        (trips, driven(40)),
        (trips, Amount::Mileage(money(136_710))),
    ] {
        add_line(&mut ledger, line(house, heading, amount, "Marco"));
    }
    let totals = ledger.totals(&Filter::house(house));
    assert_eq!(totals.heading(labor).money, money(2_000_000));
    assert_eq!(totals.heading(materials).money, money(7_450));
    assert_eq!(totals.heading(trips).money, money(137_865));
    assert_eq!(totals.basis(), money(2_145_315));
}

#[test]
fn editing_a_line_moves_it_to_another_house_and_heading_in_its_old_place() {
    let mut ledger = Ledger::default();
    let pike = add_house(&mut ledger, "Pike");
    let wren = add_house(&mut ledger, "Wren");
    let labor = add_heading(&mut ledger, "Labor");
    let materials = add_heading(&mut ledger, "Materials");
    for payee in ["Marco", "Home Depot", "Ace"] {
        add_line(
            &mut ledger,
            line(pike, labor, Amount::Money(money(1_000)), payee),
        );
    }
    let ids: Vec<_> = ledger.lines(&Filter::default()).map(|(id, _)| id).collect();
    let moved = line(wren, materials, Amount::Money(money(12_345)), "Home Depot");
    assert_eq!(
        ledger.apply(Action::EditLine(ids[1], moved.clone())),
        Ok(Applied::LineEdited(ids[1]))
    );
    let now: Vec<_> = ledger.lines(&Filter::default()).collect();
    assert_eq!(now.iter().map(|(id, _)| *id).collect::<Vec<_>>(), ids);
    assert_eq!(now[1].1, &moved);
    assert_eq!(ledger.totals(&Filter::house(pike)).basis(), money(2_000));
    assert_eq!(
        ledger.totals(&Filter::house(wren)).heading(materials).money,
        money(12_345)
    );
}

#[test]
fn a_line_moves_to_its_date_and_back_to_its_added_day_when_the_date_is_cleared() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "Pike");
    let labor = add_heading(&mut ledger, "Labor");
    let undated = |payee: &str| line(house, labor, Amount::Money(money(1_000)), payee);
    for payee in ["Marco", "Ace", "Ray"] {
        add_line(&mut ledger, undated(payee));
    }
    let order = |ledger: &Ledger| -> Vec<String> {
        ledger
            .lines(&Filter::default())
            .map(|(_, line)| line.payee.clone())
            .collect()
    };
    assert_eq!(order(&ledger), ["Marco", "Ace", "Ray"]);
    let (ace, _) = ledger.lines(&Filter::payee("Ace")).next().unwrap();
    for (date, wanted) in [
        (Date::new(2025, 1, 2).ok(), ["Ace", "Marco", "Ray"]),
        (Date::new(2027, 1, 2).ok(), ["Marco", "Ray", "Ace"]),
        (None, ["Marco", "Ace", "Ray"]),
    ] {
        let edited = Line {
            date,
            ..undated("Ace")
        };
        assert!(ledger.apply(Action::EditLine(ace, edited)).is_ok());
        assert_eq!(order(&ledger), wanted);
        assert_eq!(ledger.payees(), ["Ray", "Ace", "Marco"]);
    }
}

#[test]
fn a_line_cannot_be_moved_to_a_house_that_is_not_there() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "Pike");
    let labor = add_heading(&mut ledger, "Labor");
    add_line(
        &mut ledger,
        line(house, labor, Amount::Money(money(500)), "Marco"),
    );
    let id = ledger
        .lines(&Filter::default())
        .map(|(id, _)| id)
        .next()
        .unwrap();
    let before = ledger.clone();
    let stranger = HouseId(999);
    assert!(matches!(
        ledger.apply(Action::EditLine(id, line(stranger, labor, Amount::Money(money(500)), ""))),
        Err(ActionError::Breaks(CheckError::LineWithoutHouse { house, .. })) if house == stranger
    ));
    assert_eq!(ledger, before);
}

#[test]
fn totals_for_one_house_leave_out_the_others() {
    let mut ledger = Ledger::default();
    let a = add_house(&mut ledger, "a");
    let b = add_house(&mut ledger, "b");
    let acquisition = add_heading(&mut ledger, "Acquisition");
    for (house, cents) in [(a, 100), (b, 900)] {
        add_line(
            &mut ledger,
            line(house, acquisition, Amount::Money(money(cents)), ""),
        );
    }
    assert_eq!(ledger.totals(&Filter::house(a)).basis(), money(100));
    assert_eq!(ledger.totals(&Filter::default()).basis(), money(1_000));
}

#[test]
fn a_running_total_for_a_person_is_added_up_from_their_lines() {
    let mut ledger = Ledger::default();
    let a = add_house(&mut ledger, "a");
    let b = add_house(&mut ledger, "b");
    let labor = add_heading(&mut ledger, "Labor");
    for (house, cents, payee) in [
        (a, 100, "Marco"),
        (b, 200, "  marco "),
        (a, 400, "Ray"),
        (b, 800, "MARCO"),
    ] {
        add_line(
            &mut ledger,
            line(house, labor, Amount::Money(money(cents)), payee),
        );
    }
    assert_eq!(ledger.totals(&Filter::payee("marco")).basis(), money(1_100));
    let marco_at_b = Filter {
        house: Some(b),
        ..Filter::payee("Marco")
    };
    assert_eq!(ledger.totals(&marco_at_b).basis(), money(1_000));
}

#[test]
fn payees_are_suggested_once_each_most_recent_first_in_his_wording() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "15 Willow Lane");
    let labor = add_heading(&mut ledger, "Labor");
    for payee in ["Home  Depot", "Marco", " ", "home depot", "Lowe's", "MARCO"] {
        add_line(
            &mut ledger,
            line(house, labor, Amount::Money(money(1)), payee),
        );
    }
    assert_eq!(ledger.payees(), ["MARCO", "Lowe's", "home depot"]);
    let kept: Vec<&str> = ledger
        .lines(&Filter::default())
        .map(|(_, line)| line.payee.as_str())
        .collect();
    assert_eq!(kept[0], "Home  Depot");
}

#[test]
fn money_shows_credits_as_words_not_minus_signs() {
    assert_eq!(money(2_000_000).to_string(), "$20,000.00");
    assert_eq!(money(-125_050).to_string(), "Credit $1,250.50");
    assert_eq!(money(5).to_string(), "$0.05");
    assert_eq!(money(123_456_789).to_string(), "$1,234,567.89");
}

#[test]
fn money_reads_what_he_types() {
    assert_eq!(Money::parse("20,000"), Ok(money(2_000_000)));
    assert_eq!(Money::parse(" $1,234.56 "), Ok(money(123_456)));
    assert_eq!(Money::parse("12.5"), Ok(money(1_250)));
    assert_eq!(Money::parse(".75"), Ok(money(75)));
    assert_eq!(Money::parse("credit $25"), Ok(money(-2_500)));
    assert_eq!(Money::parse("-5"), Ok(money(-500)));
    assert_eq!(Money::parse("-$1,250.75"), Ok(money(-125_075)));
    assert_eq!(Money::parse("1,234,567"), Ok(money(123_456_700)));
}

#[test]
fn a_comma_is_read_only_where_it_marks_thousands() {
    for typed in [
        "12,50",
        "1,25",
        "1,2345",
        "1234,567",
        "1,,250",
        ",250",
        "1,250,",
        "1.25,0",
        "-12,50",
        "credit $12,50",
    ] {
        assert_eq!(
            Money::parse(typed),
            Err(MoneyError::MisplacedComma(typed.to_owned())),
            "{typed}"
        );
    }
    assert_eq!(Miles::parse("1,250.5"), Ok(Miles::from_tenths(12_505)));
    assert_eq!(Miles::parse("12,5"), Err(MilesError::MisplacedComma));
    assert_eq!(Miles::parse("0,250"), Err(MilesError::MisplacedComma));
    assert_eq!(
        Money::parse("0,250"),
        Err(MoneyError::MisplacedComma("0,250".to_owned()))
    );
}

#[test]
fn a_line_is_kept_without_the_spaces_around_its_words() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "15 Willow Lane");
    let labor = add_heading(&mut ledger, "Labor");
    let typed = Line {
        note: " two  doors \n".to_owned(),
        ..line(house, labor, Amount::Money(money(100)), "  Home  Depot ")
    };
    add_line(&mut ledger, typed.clone());
    let (id, kept) = ledger.lines(&Filter::default()).next().unwrap();
    assert_eq!(kept.payee, "Home  Depot");
    assert_eq!(kept.note, "two  doors");
    ledger.apply(Action::EditLine(id, typed)).unwrap();
    assert_eq!(ledger.line(id).unwrap().payee, "Home  Depot");
}

#[test]
fn shares_are_of_what_was_paid_and_credits_take_none() {
    let split = Split::of([money(1_000), money(-500), money(3_000)]);
    assert_eq!(split.whole(), money(4_000));
    assert_eq!(split.share(money(1_000)).thousandths(), 250);
    assert!(split.share(money(-500)).is_none());
    assert!(Split::of([money(-5)]).share(money(-5)).is_none());
}

#[test]
fn the_rest_keep_what_was_paid_apart_from_what_came_back() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "15 Willow Lane");
    let labor = add_heading(&mut ledger, "Labor");
    for (payee, cents) in [("Top", 900), ("Ana", 100), ("Ben", -200), ("Ben", 50)] {
        add_line(
            &mut ledger,
            line(house, labor, Amount::Money(money(cents)), payee),
        );
    }
    assert_eq!(
        ledger.recipients(&Filter::house(house), 1).rest,
        Some(Rest {
            people: 2,
            lines: 3,
            net_paid: money(100),
            net_credit: money(-150),
        })
    );
}

#[test]
fn one_recipient_too_many_is_shown_and_two_become_the_rest() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "15 Willow Lane");
    let labor = add_heading(&mut ledger, "Labor");
    let filter = Filter::house(house);
    let mut found = Vec::new();
    for (payee, cents) in [("Ana", 400), ("Ben", 300), ("Cy", 200), ("Di", 100)] {
        add_line(
            &mut ledger,
            line(house, labor, Amount::Money(money(cents)), payee),
        );
        let who = ledger.recipients(&filter, 2);
        assert_eq!(who.lines, who.people.len());
        assert_eq!(who.split.whole(), ledger.totals(&filter).basis());
        found.push((who.shown, who.rest.map(|rest| rest.people)));
    }
    assert_eq!(found, [(1, None), (2, None), (3, None), (2, Some(2))]);
}

#[test]
fn only_recipients_with_a_share_are_drawn() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "15 Willow Lane");
    let labor = add_heading(&mut ledger, "Labor");
    for (payee, cents) in [
        ("Ana", 400),
        ("Ben", 300),
        ("Cy", 100),
        ("Cy", -100),
        ("Di", -100),
    ] {
        add_line(
            &mut ledger,
            line(house, labor, Amount::Money(money(cents)), payee),
        );
    }
    let who = ledger.recipients(&Filter::house(house), 7);
    assert_eq!((who.shown, who.drawn), (4, 2));
}

#[test]
fn money_names_each_way_it_cannot_read() {
    assert_eq!(Money::parse("  "), Err(MoneyError::Empty));
    assert_eq!(Money::parse("0.00"), Ok(money(0)));
    assert_eq!(
        Money::parse("ten"),
        Err(MoneyError::NotAnAmount("ten".to_owned()))
    );
    assert_eq!(
        Money::parse("credit -5"),
        Err(MoneyError::NotAnAmount("credit -5".to_owned()))
    );
    assert_eq!(
        Money::parse("1.234"),
        Err(MoneyError::TooManyCentsDigits("1.234".to_owned()))
    );
    assert_eq!(
        Money::parse("10,000,000,000.01"),
        Err(MoneyError::OutOfRange)
    );
    assert_eq!(
        Money::parse("99999999999999999999"),
        Err(MoneyError::OutOfRange)
    );
    assert_eq!(
        Money::from_cents(-Money::LIMIT_CENTS - 1),
        Err(MoneyError::OutOfRange)
    );
}

#[test]
fn miles_show_tenths() {
    assert_eq!(Miles::from_tenths(0).to_string(), "0.0 mi");
    assert_eq!(Miles::from_tenths(1_234).to_string(), "123.4 mi");
}

#[test]
fn dates_know_their_months() {
    assert!(Date::new(2024, 2, 29).is_ok());
    assert_eq!(
        Date::new(2025, 2, 29),
        Err(DateError::DayOutOfRange {
            year: 2025,
            month: 2,
            day: 29
        })
    );
    assert_eq!(Date::new(2025, 13, 1), Err(DateError::MonthOutOfRange(13)));
    assert_eq!(Date::new(0, 1, 1), Err(DateError::YearOutOfRange(0)));
    assert_eq!(Date::new(2025, 11, 27).unwrap().to_string(), "11/27/2025");
}

#[test]
fn paid_joins_spellings_of_one_payee_and_counts_mileage() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "15 Willow Lane");
    let labor = add_heading(&mut ledger, "Labor");
    for (payee, amount) in [
        ("Home  Depot", Amount::Money(money(1_000))),
        ("home depot ", Amount::Money(money(250))),
        ("Me", driven(40)),
    ] {
        add_line(&mut ledger, line(house, labor, amount, payee));
    }
    let paid = ledger.paid(&Filter::house(house));
    assert_eq!(paid.len(), 2);
    assert_eq!((paid[1].name.as_str(), paid[1].paid), ("Me", money(280)));
    assert_eq!(paid[0].name, "home depot");
    assert_eq!(paid[0].paid, money(1_250));
    assert_eq!(paid[0].credit, Money::default());
    assert_eq!(paid[0].lines, 2);
    assert_eq!(paid[0].heading, labor);
}

proptest! {
    #[test]
    fn paid_groups_every_dollar_of_a_house_by_payee(
        rows in proptest::collection::vec((0usize..2, 0usize..6, 0i64..500_000, 0usize..3, proptest::bool::ANY), 0..40)
    ) {
        let mut ledger = Ledger::default();
        let house = add_house(&mut ledger, "Pike");
        let other = add_house(&mut ledger, "Wren");
        let headings = [add_heading(&mut ledger, "Labor"), add_heading(&mut ledger, "Materials")];
        let spellings = ["Home Depot", "  home   depot ", "HOME DEPOT", "Ace", "ace ", ""];
        for (h, who, size, kind, credit) in &rows {
            let cents = if *credit { -size } else { *size };
            let (at, amount) = match kind {
                0 => (house, Amount::Money(money(cents))),
                1 => (house, driven(u32::try_from(*size).unwrap())),
                _ => (other, Amount::Money(money(cents))),
            };
            add_line(&mut ledger, line(at, headings[*h], amount, spellings[*who]));
        }
        let filter = Filter::house(house);
        let paid = ledger.paid(&filter);
        let money_lines: Vec<(HeadingId, String, Money)> = ledger
            .lines(&filter)
            .map(|(_, l)| (l.heading, person(&l.payee), l.amount.money()))
            .collect();
        prop_assert_eq!(paid.iter().map(Paid::net).sum::<Money>(), ledger.totals(&filter).basis());
        prop_assert_eq!(paid.iter().map(|p| p.lines).sum::<usize>(), money_lines.len());
        for pair in paid.windows(2) {
            prop_assert!(pair[0].net().cents() >= pair[1].net().cents());
            prop_assert!(pair[0].person != pair[1].person);
        }
        for a in &paid {
            prop_assert_eq!(&a.person, &person(&a.name));
            let theirs: Vec<(HeadingId, Money)> = money_lines
                .iter()
                .filter(|(_, who, _)| *who == a.person)
                .map(|(h, _, m)| (*h, *m))
                .collect();
            prop_assert_eq!(a.lines, theirs.len());
            prop_assert_eq!(a.paid, theirs.iter().map(|(_, m)| *m).filter(|m| !m.is_credit()).sum::<Money>());
            prop_assert_eq!(a.credit, theirs.iter().map(|(_, m)| *m).filter(|m| m.is_credit()).sum::<Money>());
            prop_assert!(!a.paid.is_credit());
            let under = |h: HeadingId| theirs.iter().filter(|(at, _)| *at == h).map(|(_, m)| *m).sum::<Money>();
            let most = under(a.heading);
            prop_assert!(theirs.iter().any(|(h, _)| *h == a.heading));
            for (h, _) in &theirs {
                prop_assert!(under(*h).cents() < most.cents() || (under(*h) == most && *h >= a.heading));
            }
        }
        for heading in headings {
            let narrow = Filter { heading: Some(heading), ..filter.clone() };
            for p in ledger.paid(&narrow) {
                prop_assert_eq!(p.heading, heading);
            }
        }
    }

    #[test]
    fn money_reads_back_what_it_shows(cents in -Money::LIMIT_CENTS..=Money::LIMIT_CENTS) {
        let shown = money(cents).to_string();
        prop_assert_eq!(Money::parse(&shown), Ok(money(cents)));
    }

    #[test]
    fn a_date_survives_its_file_form(year in 1u16..=9999, month in 1u8..=12, day in 1u8..=31) {
        if let Ok(date) = Date::new(year, month, day) {
            prop_assert_eq!(Date::try_from(String::from(date)), Ok(date));
        }
    }

    #[test]
    fn a_date_survives_the_calendar(year in 1u16..=9999, month in 1u8..=12, day in 1u8..=31) {
        if let Ok(date) = Date::new(year, month, day) {
            prop_assert_eq!((date.year(), date.month(), date.day()), (year, month, day));
            prop_assert_eq!(Date::try_from(jiff::civil::Date::from(date)), Ok(date));
        }
    }
}

fn tag(name: &str) -> Tag {
    Tag {
        name: name.to_owned(),
        colour: Colour::Yellow,
    }
}

fn add_tag(ledger: &mut Ledger, name: &str) -> TagId {
    match ledger.apply(Action::AddTag(tag(name))) {
        Ok(Applied::TagAdded(id)) => id,
        other => panic!("expected a new tag, got {other:?}"),
    }
}

#[test]
fn a_new_ledger_has_no_tags() {
    assert_eq!(Ledger::default().tags().count(), 0);
}

#[test]
fn a_tag_can_keep_its_name_but_not_take_another_tags() {
    let mut ledger = Ledger::default();
    let first = add_tag(&mut ledger, "Undecided");
    let second = add_tag(&mut ledger, "Shared");
    let respelled = ledger.apply(Action::EditTag(first, tag(" UNDECIDED ")));
    assert_eq!(respelled, Ok(Applied::TagEdited(first)));
    assert_eq!(ledger.tag(first), Some(&tag("UNDECIDED")));
    let before = ledger.clone();
    assert_eq!(
        ledger.apply(Action::EditTag(second, tag("undecided"))),
        Err(ActionError::Breaks(CheckError::TagsShareName {
            first,
            second
        }))
    );
    assert_eq!(ledger, before);
}

#[test]
fn a_tag_needs_a_name_when_added_or_edited() {
    let mut ledger = Ledger::default();
    let id = add_tag(&mut ledger, "Undecided");
    let before = ledger.clone();
    for action in [Action::AddTag(tag("  ")), Action::EditTag(id, tag(""))] {
        assert!(matches!(
            ledger.apply(action),
            Err(ActionError::Breaks(CheckError::BlankTagName(_)))
        ));
        assert_eq!(ledger, before);
    }
}

#[test]
fn a_tag_that_is_not_in_the_book_is_refused_everywhere() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "15 Willow Lane");
    let labor = add_heading(&mut ledger, "Labor");
    let gone = add_tag(&mut ledger, "Undecided");
    assert!(ledger.apply(Action::DeleteTag(gone)).is_ok());
    let before = ledger.clone();
    for action in [
        Action::EditTag(gone, tag("Shared")),
        Action::DeleteTag(gone),
    ] {
        assert_eq!(ledger.apply(action), Err(ActionError::NoSuchTag(gone)));
    }
    let tagged = Line {
        tags: BTreeSet::from([gone]),
        ..line(house, labor, Amount::Money(money(100)), "Marco")
    };
    assert!(matches!(
        ledger.apply(adding(tagged)),
        Err(ActionError::Breaks(CheckError::LineWithUnknownTag { tag, .. })) if tag == gone
    ));
    assert_eq!(ledger, before);
}

#[test]
fn a_new_tag_starts_in_a_colour_no_other_tag_has_until_all_are_used() {
    let mut ledger = Ledger::default();
    for n in 0..Colour::ALL.len() {
        let colour = ledger.unused_tag_colour();
        assert!(ledger.tags().all(|(_, t)| t.colour != colour));
        let name = format!("tag {n}");
        assert!(ledger.apply(Action::AddTag(Tag { name, colour })).is_ok());
    }
    assert_eq!(ledger.unused_tag_colour(), Colour::Yellow);
}

#[test]
fn a_search_finds_a_line_by_anything_it_shows() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "Wren Street");
    let materials = add_heading(&mut ledger, "Materials");
    let labor = add_heading(&mut ledger, "Labor");
    let undecided = add_tag(&mut ledger, "Undecided");
    let nails = Line {
        note: "Nails for O\u{2019}Dell\u{2019}s porch".to_owned(),
        date: Date::new(2026, 5, 12).ok(),
        tags: BTreeSet::from([undecided]),
        ..line(
            house,
            materials,
            Amount::Money(money(128_450)),
            "Hilltop Supply",
        )
    };
    add_line(&mut ledger, nails.clone());
    let refund = Amount::Money(money(-8_412));
    add_line(&mut ledger, line(house, labor, refund, "Marco"));
    let drive = driven(184);
    add_line(&mut ledger, line(house, labor, drive, "Dana"));
    let found = |words: &str| {
        let filter = Filter {
            words: words.to_owned(),
            ..Filter::house(house)
        };
        ledger
            .lines(&filter)
            .map(|(_, line)| line.payee.clone())
            .collect::<Vec<_>>()
    };
    for words in [
        "hilltop",
        "NAILS",
        "O'Dell's",
        "o\u{2019}dell\u{2019}s",
        "materials",
        "undecided",
        "1284.50",
        "1,284.50",
        "$1,284.50",
        "$1284.50",
        "5/12/2026",
        "  porch   hill ",
        "undecided 1284 materials 5/12 supply",
        "hilltop, 1,284.50, undecided",
    ] {
        assert_eq!(found(words), ["Hilltop Supply"], "{words}");
    }
    assert_eq!(found("credit"), ["Marco"]);
    assert_eq!(found("credit $84.12"), ["Marco"]);
    assert_eq!(found("18.4 mi"), ["Dana"]);
    assert_eq!(found("3/9/2026"), Vec::<String>::new());
    assert_eq!(found("labor"), ["Marco", "Dana"]);
    assert_eq!(found("hilltop marco"), Vec::<String>::new());
}
