use proptest::strategy::Strategy;
use proptest::{prop_assert, prop_assert_eq, proptest};

use crate::ledger::{HouseId, Split};

use super::{
    Miles, Money, count, key, page_of, percent, short, shown_name, split_cents, typed_miles,
    typed_money, whole,
};

#[test]
fn a_blank_name_shows_as_no_name() {
    assert_eq!(shown_name(""), "No name");
    assert_eq!(shown_name("   "), "No name");
    assert_eq!(shown_name("  Ollie Pratt "), "Ollie Pratt");
}

#[test]
fn one_of_a_thing_is_singular() {
    assert_eq!(count(1, "heading", "headings"), "1 heading");
    assert_eq!(count(0, "heading", "headings"), "0 headings");
    assert_eq!(count(12, "line", "lines"), "12 lines");
}

fn money() -> impl Strategy<Value = Money> {
    (-99_999_999_999i64..99_999_999_999).prop_map(|cents| Money::from_cents(cents).unwrap())
}

fn credit() -> impl Strategy<Value = Money> {
    (-99_999_999_999i64..=-50).prop_map(|cents| Money::from_cents(cents).unwrap())
}

proptest! {
    #[test]
    fn money_is_never_shown_with_a_minus_sign(money in money()) {
        prop_assert!(!whole(money).contains('-'));
        let (dollars, cents) = split_cents(money);
        prop_assert!(!dollars.contains('-') && !cents.contains('-'));
    }

    #[test]
    fn credits_say_credit(money in credit()) {
        prop_assert!(whole(money).starts_with("Credit $"));
        prop_assert!(split_cents(money).0.starts_with("Credit $"));
    }

    #[test]
    fn whole_dollars_round_to_the_nearest_dollar(money in money()) {
        let shown: String = whole(money).chars().filter(char::is_ascii_digit).collect();
        let dollars: u64 = shown.parse().unwrap();
        prop_assert_eq!(dollars, (money.cents().unsigned_abs() + 50) / 100);
    }

    #[test]
    fn split_cents_puts_the_amount_back_together(money in money()) {
        let (dollars, cents) = split_cents(money);
        prop_assert_eq!(format!("{dollars}{cents}"), money.to_string());
    }

    #[test]
    fn typed_money_reads_back_as_its_size(
        money in money().prop_filter("not zero", |money| money.cents() != 0),
    ) {
        let back = Money::parse(&typed_money(money)).unwrap();
        prop_assert_eq!(back.cents(), money.cents().abs());
    }

    #[test]
    fn typed_miles_read_back_as_themselves(tenths in 1u32..u32::MAX) {
        let miles = Miles::from_tenths(tenths);
        prop_assert_eq!(Miles::parse(&typed_miles(miles)), Ok(miles));
    }

    #[test]
    fn a_percent_is_between_0_and_100(
        cents in proptest::collection::vec(-1_000_000i64..1_000_000, 1..12),
    ) {
        let parts: Vec<Money> = cents.iter().map(|c| Money::from_cents(*c).unwrap()).collect();
        let split = Split::of(parts.iter().copied());
        for part in parts {
            let shown = percent(split.share(part));
            let number: String = shown.chars().filter(char::is_ascii_digit).collect();
            prop_assert!(number.parse::<u32>().unwrap() <= 100);
            prop_assert_eq!(shown == "0%", part.cents() <= 0);
        }
    }
}

#[test]
fn tiny_shares_are_not_rounded_to_nothing() {
    let of_a_thousand = |cents: i64| {
        let parts = [cents, 1000 - cents].map(|c| Money::from_cents(c).unwrap());
        percent(Split::of(parts).share(parts[0]))
    };
    assert_eq!(of_a_thousand(1), "<1%");
    assert_eq!(of_a_thousand(0), "0%");
    assert_eq!(of_a_thousand(500), "50%");
}

#[test]
fn short_totals_round_to_a_few_figures() {
    let short_of = |cents| short(Money::from_cents(cents).unwrap());
    assert_eq!(short_of(95_049), "$950");
    assert_eq!(short_of(12_470_234), "$125k");
    assert_eq!(short_of(99_960_000), "$1.00M");
    assert_eq!(short_of(123_456_789), "$1.23M");
    assert_eq!(short_of(-500), "Credit $5");
    assert_eq!(short_of(-12_470_234), "Credit $125k");
    assert_eq!(short_of(-40), "$0");
}

proptest! {
    #[test]
    fn a_key_is_its_kind_and_the_number(kind in "[a-z-]{1,12}", number in 0u64..u64::MAX) {
        let id: HouseId = serde_json::from_value(number.into()).unwrap();
        prop_assert_eq!(key(&kind, id), format!("{kind}/{number}"));
    }

    #[test]
    fn pages_count_from_one(page in 0usize..500, extra in 0usize..500) {
        let pages = page + extra + 1;
        prop_assert_eq!(page_of(page, pages), format!("Page {} of {pages}", page + 1));
    }
}
