use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DateError {
    #[error("{0} is not a year between 1 and 9999")]
    YearOutOfRange(u16),
    #[error("{0} is not a month")]
    MonthOutOfRange(u8),
    #[error("{month}/{day}/{year} is not a day of that month")]
    DayOutOfRange { year: u16, month: u8, day: u8 },
    #[error("\"{0}\" is not a date written as YYYY-MM-DD")]
    NotIsoDate(String),
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum When {
    #[default]
    Undated,
    On(Date),
    #[serde(rename = "thru")]
    Through(Date),
}

impl Date {
    pub fn new(year: u16, month: u8, day: u8) -> Result<Date, DateError> {
        if !(1..=9999).contains(&year) {
            return Err(DateError::YearOutOfRange(year));
        }
        let leap =
            year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
        let days = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 if leap => 29,
            2 => 28,
            _ => return Err(DateError::MonthOutOfRange(month)),
        };
        if !(1..=days).contains(&day) {
            return Err(DateError::DayOutOfRange { year, month, day });
        }
        Ok(Date { year, month, day })
    }

    pub fn year(self) -> u16 {
        self.year
    }

    pub fn month(self) -> u8 {
        self.month
    }

    pub fn day(self) -> u8 {
        self.day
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
        format!("{:04}-{:02}-{:02}", date.year, date.month, date.day)
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}/{}", self.month, self.day, self.year)
    }
}

impl fmt::Display for When {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            When::Undated => Ok(()),
            When::On(date) => write!(f, "{date}"),
            When::Through(date) => write!(f, "thru {date}"),
        }
    }
}
