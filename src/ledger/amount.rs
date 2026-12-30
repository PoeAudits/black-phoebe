use std::fmt;
use std::iter::Sum;
use std::ops::Add;

use serde::{Deserialize, Serialize};

use super::Money;
use super::decimal::{self, DecimalError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Amount {
    #[serde(rename = "cents")]
    Money(Money),
    #[serde(rename = "mileage_cents")]
    Mileage(Money),
    #[serde(rename = "tenth_miles")]
    Miles(Miles),
}

impl Amount {
    pub fn is_nothing(self) -> bool {
        match self {
            Amount::Money(money) => money == Money::default(),
            Amount::Mileage(money) => !money.is_expense(),
            Amount::Miles(miles) => miles == Miles::default(),
        }
    }
}

#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Miles(u32);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MilesError {
    #[error("no miles were typed")]
    Empty,
    #[error("the miles are not a number")]
    NotANumber,
    #[error("the miles have a comma that does not mark thousands")]
    MisplacedComma,
    #[error("the miles have more than one digit after the dot")]
    TooManyTenths,
    #[error("the miles are too many to keep")]
    TooMany,
}

impl Miles {
    pub fn from_tenths(tenths: u32) -> Miles {
        Miles(tenths)
    }

    pub fn parse(text: &str) -> Result<Miles, MilesError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(MilesError::Empty);
        }
        let tenths = decimal::parse(text, 1).map_err(|error| match error {
            DecimalError::NotANumber => MilesError::NotANumber,
            DecimalError::MisplacedComma => MilesError::MisplacedComma,
            DecimalError::TooManyPlaces => MilesError::TooManyTenths,
            DecimalError::TooBig => MilesError::TooMany,
        })?;
        u32::try_from(tenths)
            .map(Miles)
            .map_err(|_| MilesError::TooMany)
    }

    pub fn tenths(self) -> u32 {
        self.0
    }
}

impl Add for Miles {
    type Output = Miles;

    fn add(self, other: Miles) -> Miles {
        Miles(self.0.saturating_add(other.0))
    }
}

impl Sum for Miles {
    fn sum<I: Iterator<Item = Miles>>(iter: I) -> Miles {
        iter.fold(Miles::default(), Add::add)
    }
}

impl fmt::Display for Miles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{} mi", self.0 / 10, self.0 % 10)
    }
}

impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Amount::Money(money) | Amount::Mileage(money) => money.fmt(f),
            Amount::Miles(miles) => miles.fmt(f),
        }
    }
}
