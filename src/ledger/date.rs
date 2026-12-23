use std::fmt;

use jiff::civil;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Date(civil::Date);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DateError {
    #[error("{0} is not a year between 1 and 9999")]
    YearOutOfRange(i32),
    #[error("{0} is not a month")]
    MonthOutOfRange(u8),
    #[error("{month}/{day}/{year} is not a day of that month")]
    DayOutOfRange { year: u16, month: u8, day: u8 },
    #[error("\"{0}\" is not a date written as YYYY-MM-DD")]
    NotIsoDate(String),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TypedDateError {
    #[error("the text is not a date")]
    NotADate,
    #[error("the day is not on the calendar")]
    NoSuchDay,
    #[error("the year is before 1000")]
    YearTooEarly,
}

impl Date {
    pub fn new(year: u16, month: u8, day: u8) -> Result<Date, DateError> {
        let out_of_year = || DateError::YearOutOfRange(i32::from(year));
        if !(1..=9999).contains(&year) {
            return Err(out_of_year());
        }
        let no_month = || DateError::MonthOutOfRange(month);
        if !(1..=12).contains(&month) {
            return Err(no_month());
        }
        let no_day = || DateError::DayOutOfRange { year, month, day };
        civil::Date::new(
            i16::try_from(year).map_err(|_| out_of_year())?,
            i8::try_from(month).map_err(|_| no_month())?,
            i8::try_from(day).map_err(|_| no_day())?,
        )
        .map(Date)
        .map_err(|_| no_day())
    }

    pub fn parse(text: &str) -> Result<Option<Date>, TypedDateError> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(None);
        }
        let parts: Vec<&str> = text.split(['/', '-', '.']).map(str::trim).collect();
        let (month, day, year) = match parts[..] {
            [year, month, day] if year.len() == 4 => (month, day, year),
            [month, day, year] => (month, day, year),
            _ => return Err(TypedDateError::NotADate),
        };
        let number = |part: &str| part.parse::<u16>().map_err(|_| TypedDateError::NotADate);
        let year = match (year.len(), number(year)?) {
            (2, short) => 2000 + short,
            (4, full) if full >= 1000 => full,
            (4, _) => return Err(TypedDateError::YearTooEarly),
            _ => return Err(TypedDateError::NotADate),
        };
        let month = u8::try_from(number(month)?).map_err(|_| TypedDateError::NoSuchDay)?;
        let day = u8::try_from(number(day)?).map_err(|_| TypedDateError::NoSuchDay)?;
        Date::new(year, month, day)
            .map(Some)
            .map_err(|_| TypedDateError::NoSuchDay)
    }

    pub fn today() -> Result<Date, DateError> {
        Date::try_from(jiff::Zoned::now().date())
    }

    pub fn year(self) -> u16 {
        self.0.year().unsigned_abs()
    }

    pub fn month(self) -> u8 {
        self.0.month().unsigned_abs()
    }

    pub fn day(self) -> u8 {
        self.0.day().unsigned_abs()
    }
}

impl TryFrom<civil::Date> for Date {
    type Error = DateError;

    fn try_from(date: civil::Date) -> Result<Date, DateError> {
        match date.year() {
            1.. => Ok(Date(date)),
            year => Err(DateError::YearOutOfRange(i32::from(year))),
        }
    }
}

impl From<Date> for civil::Date {
    fn from(date: Date) -> civil::Date {
        date.0
    }
}

impl TryFrom<String> for Date {
    type Error = DateError;

    fn try_from(text: String) -> Result<Date, DateError> {
        let not_iso = || DateError::NotIsoDate(text.clone());
        let parts: Vec<&str> = text.split('-').collect();
        let [year, month, day] = parts[..] else {
            return Err(not_iso());
        };
        if year.len() != 4 || month.len() != 2 || day.len() != 2 {
            return Err(not_iso());
        }
        Date::new(
            year.parse().map_err(|_| not_iso())?,
            month.parse().map_err(|_| not_iso())?,
            day.parse().map_err(|_| not_iso())?,
        )
    }
}

impl From<Date> for String {
    fn from(date: Date) -> String {
        format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}/{}", self.month(), self.day(), self.year())
    }
}
