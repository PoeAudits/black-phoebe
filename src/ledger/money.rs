use std::fmt;
use std::iter::Sum;
use std::ops::Add;

use serde::{Deserialize, Serialize};

use super::decimal::{self, DecimalError};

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
    #[error("\"{0}\" has a comma that does not mark thousands")]
    MisplacedComma(String),
    #[error("\"{0}\" has more than two digits of cents")]
    TooManyCentsDigits(String),
    #[error("the amount is zero")]
    Zero,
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
        let digits = rest.strip_prefix('$').unwrap_or(rest);
        let magnitude = decimal::parse(digits, 2).map_err(|error| match error {
            DecimalError::NotANumber => MoneyError::NotAnAmount(trimmed.to_owned()),
            DecimalError::MisplacedComma => MoneyError::MisplacedComma(trimmed.to_owned()),
            DecimalError::TooManyPlaces => MoneyError::TooManyCentsDigits(trimmed.to_owned()),
            DecimalError::TooBig => MoneyError::OutOfRange,
        })?;
        match i64::try_from(magnitude).map_err(|_| MoneyError::OutOfRange)? {
            0 => Err(MoneyError::Zero),
            cents if credit => Money::from_cents(-cents),
            cents => Money::from_cents(cents),
        }
    }

    pub fn as_credit(self) -> Money {
        Money(-self.0.abs())
    }

    pub fn cents(self) -> i64 {
        self.0
    }

    pub fn is_credit(self) -> bool {
        self.0 < 0
    }

    pub fn dollars(self) -> u64 {
        self.0.unsigned_abs() / 100
    }

    pub fn cents_part(self) -> u64 {
        self.0.unsigned_abs() % 100
    }

    pub fn rounded_dollars(self) -> u64 {
        (self.0.unsigned_abs() + 50) / 100
    }

    pub fn grouped(dollars: u64) -> String {
        let digits = dollars.to_string();
        let mut grouped = String::new();
        for (i, digit) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                grouped.push(',');
            }
            grouped.push(digit);
        }
        grouped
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
        let prefix = if self.is_credit() { "Credit " } else { "" };
        write!(
            f,
            "{prefix}${}.{:02}",
            Money::grouped(self.dollars()),
            self.cents_part()
        )
    }
}
