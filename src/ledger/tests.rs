use proptest::prop_assert_eq;
use proptest::proptest;

use super::{
    Action, ActionError, Applied, Date, DateError, Filter, Heading, HouseId, Ledger, Line, Money,
    MoneyError, When,
};

fn money(cents: i64) -> Money {
    Money::from_cents(cents).unwrap()
}

fn line(heading: Heading, cents: i64) -> Line {
    Line {
        heading,
        amount: money(cents),
        payee: "Marco".to_owned(),
        when: When::Undated,
        note: String::new(),
    }
}

fn add_house(ledger: &mut Ledger, name: &str) -> HouseId {
    let action = Action::AddHouse {
        name: name.to_owned(),
        town: "Springfield".to_owned(),
    };
    match ledger.apply(action) {
        Ok(Applied::HouseAdded(id)) => id,
        other => panic!("expected a new house, got {other:?}"),
    }
}

fn names(ledger: &Ledger) -> Vec<String> {
    ledger
        .houses_by_recency()
        .into_iter()
        .map(|(_, house)| house.name.clone())
        .collect()
}

#[test]
fn a_new_ledger_is_empty() {
    let ledger = Ledger::default();
    assert!(ledger.houses_by_recency().is_empty());
    assert_eq!(ledger.totals(&Filter::default()).basis(), Money::default());
}

#[test]
fn a_new_house_is_trimmed_and_comes_first() {
    let mut ledger = Ledger::default();
    add_house(&mut ledger, "15 Willow Lane");
    let id = add_house(&mut ledger, "  Maple Ridge ");
    assert_eq!(names(&ledger), ["Maple Ridge", "15 Willow Lane"]);
    assert_eq!(ledger.house(id).map(|h| h.town.as_str()), Some("Springfield"));
}

#[test]
fn a_house_needs_a_name() {
    let mut ledger = Ledger::default();
    let action = Action::AddHouse {
        name: "   ".to_owned(),
        town: "Springfield".to_owned(),
    };
    assert_eq!(ledger.apply(action), Err(ActionError::BlankHouseName));
    assert_eq!(ledger, Ledger::default());
}

#[test]
fn opening_a_house_puts_it_first() {
    let mut ledger = Ledger::default();
    let willow = add_house(&mut ledger, "15 Willow Lane");
    add_house(&mut ledger, "Maple Ridge");
    assert_eq!(
        ledger.apply(Action::OpenHouse(willow)),
        Ok(Applied::HouseOpened(willow))
    );
    assert_eq!(names(&ledger), ["15 Willow Lane", "Maple Ridge"]);
}

#[test]
fn a_line_for_a_missing_house_changes_nothing() {
    let mut ledger = Ledger::default();
    let mut other = Ledger::default();
    add_house(&mut other, "elsewhere");
    let stranger = add_house(&mut other, "stranger");
    let before = ledger.clone();
    let action = Action::AddLine {
        house: stranger,
        line: line(Heading::Labor, 100),
    };
    assert_eq!(
        ledger.apply(action),
        Err(ActionError::UnknownHouse(stranger))
    );
    assert_eq!(ledger, before);
}

#[test]
fn a_credit_subtracts_from_its_heading_and_the_basis() {
    let mut ledger = Ledger::default();
    let house = add_house(&mut ledger, "15 Willow Lane");
    for (heading, cents) in [
        (Heading::Labor, 4_795_200),
        (Heading::Materials, 10_000),
        (Heading::Materials, -2_550),
    ] {
        let added = ledger.apply(Action::AddLine {
            house,
            line: line(heading, cents),
        });
        assert!(matches!(added, Ok(Applied::LineAdded(_))));
    }
    let totals = ledger.totals(&Filter::house(house));
    assert_eq!(totals.heading(Heading::Labor), money(4_795_200));
    assert_eq!(totals.heading(Heading::Materials), money(7_450));
    assert_eq!(totals.heading(Heading::Utilities), Money::default());
    assert_eq!(totals.basis(), money(4_802_650));
}

#[test]
fn totals_for_one_house_leave_out_the_others() {
    let mut ledger = Ledger::default();
    let a = add_house(&mut ledger, "a");
    let b = add_house(&mut ledger, "b");
    for (house, cents) in [(a, 100), (b, 900)] {
        ledger
            .apply(Action::AddLine {
                house,
                line: line(Heading::Acquisition, cents),
            })
            .unwrap();
    }
    assert_eq!(ledger.totals(&Filter::house(a)).basis(), money(100));
    assert_eq!(ledger.totals(&Filter::default()).basis(), money(1_000));
}

#[test]
fn money_shows_credits_as_words_not_minus_signs() {
    assert_eq!(money(4_795_200).to_string(), "$47,952.00");
    assert_eq!(money(-125_050).to_string(), "Credit $1,250.50");
    assert_eq!(money(5).to_string(), "$0.05");
    assert_eq!(money(142_250_283).to_string(), "$1,422,502.83");
}

#[test]
fn money_reads_what_he_types() {
    assert_eq!(Money::parse("47,952"), Ok(money(4_795_200)));
    assert_eq!(Money::parse(" $1,833.33 "), Ok(money(183_333)));
    assert_eq!(Money::parse("12.5"), Ok(money(1_250)));
    assert_eq!(Money::parse(".75"), Ok(money(75)));
    assert_eq!(Money::parse("credit $25"), Ok(money(-2_500)));
}

#[test]
fn money_names_each_way_it_cannot_read() {
    assert_eq!(Money::parse("  "), Err(MoneyError::Empty));
    assert_eq!(
        Money::parse("ten"),
        Err(MoneyError::NotAnAmount("ten".to_owned()))
    );
    assert_eq!(
        Money::parse("-5"),
        Err(MoneyError::NotAnAmount("-5".to_owned()))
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
}

#[test]
fn a_running_total_reads_thru_its_date() {
    let date = Date::new(2025, 11, 27).unwrap();
    assert_eq!(When::Through(date).to_string(), "thru 11/27/2025");
    assert_eq!(When::On(date).to_string(), "11/27/2025");
    assert_eq!(When::Undated.to_string(), "");
}

#[test]
fn every_heading_has_its_own_label() {
    let mut labels: Vec<&str> = Heading::ALL.iter().map(|h| h.label()).collect();
    labels.sort_unstable();
    labels.dedup();
    assert_eq!(labels.len(), Heading::ALL.len());
}

proptest! {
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
}
