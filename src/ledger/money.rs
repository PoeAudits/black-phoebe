use std::fmt;
use std::iter::Sum;
use std::ops::Add;

use serde::{Deserialize, Serialize};

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(try_from = "i64", into = "i64")]
pub struct Money(i64);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MoneyError {
    #[error("an amount can be at most $10,000,000,000.00")]
    OutOfRange,
    #[error("type an amount, such as 1,250.00")]
    Empty,
    #[error("\"{0}\" is not an amount of money")]
    NotAnAmount(String),
    #[error("\"{0}\" has more than two digits of cents")]
    TooManyCentsDigits(String),
}

impl Money {
    pub const LIMIT_CENTS: i64 = 1_000_000_000_000;

    pub fn from_cents(cents: i64) -> Result<Money, MoneyError> {
        if cents.unsigned_abs() > Self::LIMIT_CENTS.unsigned_abs() {
            return Err(MoneyError::OutOfRange);
        }
        Ok(Money(cents))
    }

    pub fn parse(text: &str) -> Result<Money, MoneyError> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Err(MoneyError::Empty);
        }
        let (credit, rest) = match trimmed.get(..6) {
            Some(head) if head.eq_ignore_ascii_case("credit") => (true, &trimmed[6..]),
            _ => match trimmed.strip_prefix('-') {
                Some(rest) => (true, rest),
                None => (false, trimmed),
            },
        };
        let rest = rest.trim_start();
        let digits: String = rest.strip_prefix('$').unwrap_or(rest).replace(',', "");
        let not_an_amount = || MoneyError::NotAnAmount(trimmed.to_owned());
        let (whole, fraction) = digits.split_once('.').unwrap_or((&digits, ""));
        if fraction.len() > 2 {
            return Err(MoneyError::TooManyCentsDigits(trimmed.to_owned()));
        }
        let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        if (whole.is_empty() && fraction.is_empty()) || !all_digits(whole) || !all_digits(fraction)
        {
            return Err(not_an_amount());
        }
        let dollars: i64 = if whole.is_empty() {
            0
        } else {
            whole.parse().map_err(|_| MoneyError::OutOfRange)?
        };
        let cents: i64 = format!("{fraction:0<2}")
            .parse()
            .map_err(|_| not_an_amount())?;
        let magnitude = dollars
            .checked_mul(100)
            .and_then(|d| d.checked_add(cents))
            .ok_or(MoneyError::OutOfRange)?;
        Money::from_cents(if credit { -magnitude } else { magnitude })
    }

    pub fn cents(self) -> i64 {
        self.0
    }

    pub fn is_credit(self) -> bool {
        self.0 < 0
    }
}

impl TryFrom<i64> for Money {
    type Error = MoneyError;

    fn try_from(cents: i64) -> Result<Money, MoneyError> {
        Money::from_cents(cents)
    }
}

impl From<Money> for i64 {
    fn from(money: Money) -> i64 {
        money.0
    }
}

impl Add for Money {
    type Output = Money;

    fn add(self, other: Money) -> Money {
        Money(self.0.saturating_add(other.0))
    }
}

impl Sum for Money {
    fn sum<I: Iterator<Item = Money>>(iter: I) -> Money {
        iter.fold(Money::default(), Add::add)
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let magnitude = self.0.unsigned_abs();
        let dollars = (magnitude / 100).to_string();
        let mut grouped = String::new();
        for (i, digit) in dollars.chars().enumerate() {
            if i > 0 && (dollars.len() - i).is_multiple_of(3) {
                grouped.push(',');
            }
            grouped.push(digit);
        }
        let prefix = if self.is_credit() { "Credit " } else { "" };
        write!(f, "{prefix}${grouped}.{:02}", magnitude % 100)
    }
}
