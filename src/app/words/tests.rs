use proptest::strategy::Strategy;
use proptest::{prop_assert, prop_assert_eq, proptest};

use super::{
    Date, DateTextError, Money, key, page_of, parse_date, percent, short, split_cents, whole,
};

fn money() -> impl Strategy<Value = Money> {
    (-99_999_999_999i64..99_999_999_999).prop_map(|cents| Money::from_cents(cents).unwrap())
}

fn credit() -> impl Strategy<Value = Money> {
    (-99_999_999_999i64..=-50).prop_map(|cents| Money::from_cents(cents).unwrap())
}

fn four_digit_year_date() -> impl Strategy<Value = Date> {
    (1000u16..=9999, 1u8..=12, 1u8..=28).prop_map(|(y, m, d)| Date::new(y, m, d).unwrap())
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
    fn a_shown_date_reads_back_as_itself(date in four_digit_year_date()) {
        prop_assert_eq!(parse_date(&date.to_string()), Ok(Some(date)));
    }

    #[test]
    fn a_year_first_date_reads_as_year_month_day(date in four_digit_year_date()) {
        let written = format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day());
        prop_assert_eq!(parse_date(&written), Ok(Some(date)));
    }

    #[test]
    fn a_year_before_1000_is_too_early(year in 0u16..1000, month in 1u8..=12, day in 1u8..=28) {
        prop_assert_eq!(
            parse_date(&format!("{month}/{day}/{year:04}")),
            Err(DateTextError::YearTooEarly)
        );
        prop_assert_eq!(
            parse_date(&format!("{year:04}-{month:02}-{day:02}")),
            Err(DateTextError::YearTooEarly)
        );
    }

    #[test]
    fn a_percent_is_between_0_and_100(part in 0i64..1_000_000, extra in 0i64..1_000_000) {
        let shown = percent(part, part + extra);
        let number: String = shown.chars().filter(char::is_ascii_digit).collect();
        if let Ok(value) = number.parse::<u32>() {
            prop_assert!(value <= 100);
        }
    }
}

#[test]
fn a_blank_date_is_no_date() {
    assert_eq!(parse_date("   "), Ok(None));
}

#[test]
fn short_years_are_this_century() {
    assert_eq!(
        parse_date("3/4/26"),
        Ok(Some(Date::new(2026, 3, 4).unwrap()))
    );
}

#[test]
fn bad_dates_say_why() {
    assert_eq!(parse_date("soon"), Err(DateTextError::NotADate));
    assert_eq!(parse_date("2/30/2026"), Err(DateTextError::NoSuchDay));
    assert_eq!(parse_date("13/1/2026"), Err(DateTextError::NoSuchDay));
}

#[test]
fn tiny_shares_are_not_rounded_to_nothing() {
    assert_eq!(percent(1, 1000), "<1%");
    assert_eq!(percent(0, 1000), "0%");
    assert_eq!(percent(500, 1000), "50%");
}

#[test]
fn short_totals_round_to_a_few_figures() {
    let short_of = |cents| short(Money::from_cents(cents).unwrap());
    assert_eq!(short_of(95_049), "$950");
    assert_eq!(short_of(12_470_234), "$125k");
    assert_eq!(short_of(99_960_000), "$1.00M");
    assert_eq!(short_of(142_250_283), "$1.42M");
    assert_eq!(short_of(-500), "Credit $5");
    assert_eq!(short_of(-12_470_234), "Credit $125k");
    assert_eq!(short_of(-40), "$0");
}

proptest! {
    #[test]
    fn a_key_is_its_kind_and_the_id_number(kind in "[a-z-]{1,12}", number in 0u64..u64::MAX) {
        prop_assert_eq!(key(&kind, format!("line {number}")), format!("{kind}/{number}"));
    }

    #[test]
    fn pages_count_from_one(page in 0usize..500, extra in 0usize..500) {
        let pages = page + extra + 1;
        prop_assert_eq!(page_of(page, pages), format!("Page {} of {pages}", page + 1));
    }
}
