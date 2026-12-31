use std::fmt;

use serde::{Deserialize, Serialize};

use super::Money;
use super::decimal::{self, DecimalError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Amount {
    #[serde(rename = "cents")]
    Money(Money),
    #[serde(rename = "mileage_cents")]
    Mileage(Money),
    #[serde(rename = "miles", alias = "tenth_miles")]
    Miles(Trip),
}

impl Amount {
    pub fn money(self) -> Money {
        match self {
            Amount::Money(money) | Amount::Mileage(money) => money,
            Amount::Miles(trip) => trip.worth(),
        }
    }

    pub fn is_mileage(self) -> bool {
        match self {
            Amount::Mileage(_) | Amount::Miles(_) => true,
            Amount::Money(_) => false,
        }
    }

    pub fn is_nothing(self) -> bool {
        match self {
            Amount::Money(money) => money == Money::default(),
            Amount::Mileage(money) => !money.is_expense(),
            Amount::Miles(trip) => trip.miles == Miles::default(),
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

impl fmt::Display for Miles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{} mi", self.0 / 10, self.0 % 10)
    }
}

impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Amount::Money(money) | Amount::Mileage(money) => money.fmt(f),
            Amount::Miles(trip) => trip.fmt(f),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "SavedTrip")]
pub struct Trip {
    #[serde(rename = "tenth_miles")]
    pub miles: Miles,
    #[serde(rename = "tenth_cents_a_mile")]
    pub rate: Rate,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum SavedTrip {
    WithoutRate(Miles),
    WithRate {
        tenth_miles: Miles,
        tenth_cents_a_mile: Rate,
    },
}

impl From<SavedTrip> for Trip {
    fn from(saved: SavedTrip) -> Trip {
        match saved {
            SavedTrip::WithoutRate(miles) => Trip {
                miles,
                rate: Rate::default(),
            },
            SavedTrip::WithRate {
                tenth_miles: miles,
                tenth_cents_a_mile: rate,
            } => Trip { miles, rate },
        }
    }
}

impl Trip {
    pub fn worth(self) -> Money {
        let hundredths = u64::from(self.miles.0) * u64::from(self.rate.0);
        i64::try_from((hundredths + 50) / 100)
            .ok()
            .and_then(|cents| Money::from_cents(cents).ok())
            .unwrap_or_default()
    }
}

impl fmt::Display for Trip {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.rate.is_none() {
            true => write!(f, "{} · no rate", self.miles),
            false => write!(f, "{} · {}", self.miles, self.worth()),
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "u32")]
pub struct Rate(u32);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RateError {
    #[error("no rate was typed")]
    Empty,
    #[error("the rate is not a number")]
    NotANumber,
    #[error("the rate has more than three digits after the dot")]
    TooManyDigits,
    #[error("the rate is not below $10 a mile")]
    TooMuch,
}

impl Rate {
    pub const LIMIT: u32 = 10_000;

    pub fn from_tenth_cents(tenth_cents: u32) -> Result<Rate, RateError> {
        match tenth_cents < Self::LIMIT {
            true => Ok(Rate(tenth_cents)),
            false => Err(RateError::TooMuch),
        }
    }

    pub fn parse(text: &str) -> Result<Rate, RateError> {
        let text = text.trim();
        let text = text.strip_prefix('$').unwrap_or(text);
        if text.is_empty() {
            return Err(RateError::Empty);
        }
        let tenth_cents = decimal::parse(text, 3).map_err(|error| match error {
            DecimalError::NotANumber | DecimalError::MisplacedComma => RateError::NotANumber,
            DecimalError::TooManyPlaces => RateError::TooManyDigits,
            DecimalError::TooBig => RateError::TooMuch,
        })?;
        match u32::try_from(tenth_cents) {
            Ok(0) => Err(RateError::Empty),
            Ok(tenth_cents) => Rate::from_tenth_cents(tenth_cents),
            Err(_) => Err(RateError::TooMuch),
        }
    }

    pub fn is_none(self) -> bool {
        self.0 == 0
    }
}

impl TryFrom<u32> for Rate {
    type Error = RateError;

    fn try_from(tenth_cents: u32) -> Result<Rate, RateError> {
        Rate::from_tenth_cents(tenth_cents)
    }
}

impl fmt::Display for Rate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{:03}", self.0 / 1_000, self.0 % 1_000)
    }
}
