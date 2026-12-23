use std::path::Path;

use crate::ledger::{ActionError, Amount, CheckError, Date, Line, Miles, Money, MoneyError};
use crate::location::LocationError;
use crate::store::{ApplyError, OpenError, SettingsError};

pub fn whole(money: Money) -> String {
    let dollars = (money.cents().unsigned_abs() + 50) / 100;
    if money.is_credit() && dollars > 0 {
        return format!("Credit ${}", commas(dollars));
    }
    format!("${}", commas(dollars))
}

pub fn split_cents(money: Money) -> (String, String) {
    let shown = money.to_string();
    match shown.rsplit_once('.') {
        Some((dollars, cents)) => (dollars.to_owned(), format!(".{cents}")),
        None => (shown, String::new()),
    }
}

fn commas(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

pub fn percent(part: i64, whole: i64) -> String {
    if whole <= 0 || part <= 0 {
        return "0%".to_owned();
    }
    let tenths = part.saturating_mul(1000) / whole;
    if tenths < 10 {
        return "<1%".to_owned();
    }
    format!("{}%", (tenths + 5) / 10)
}

pub fn lines(count: usize) -> String {
    match count {
        1 => "1 line".to_owned(),
        n => format!("{n} lines"),
    }
}

pub fn payees(count: usize) -> String {
    match count {
        1 => "1 payee".to_owned(),
        n => format!("{n} payees"),
    }
}

pub fn short(money: Money) -> String {
    let dollars = (money.cents().unsigned_abs() + 50) / 100;
    let shown = match dollars {
        0..1_000 => format!("${dollars}"),
        1_000..999_500 => format!("${}k", (dollars + 500) / 1_000),
        _ => {
            let hundredths = (dollars + 5_000) / 10_000;
            format!("${}.{:02}M", hundredths / 100, hundredths % 100)
        }
    };
    match money.is_credit() && dollars > 0 {
        true => format!("Credit {shown}"),
        false => shown,
    }
}

pub fn day_name(date: Date) -> Option<String> {
    let year = i16::try_from(date.year()).ok()?;
    let month = i8::try_from(date.month()).ok()?;
    let day = i8::try_from(date.day()).ok()?;
    let civil = jiff::civil::Date::new(year, month, day).ok()?;
    Some(civil.strftime("%A, %B %-d").to_string())
}

pub fn typed_money(money: Money) -> String {
    let cents = money.cents().unsigned_abs();
    format!("{}.{:02}", cents / 100, cents % 100)
}

pub fn typed_miles(miles: Miles) -> String {
    format!("{}.{}", miles.tenths() / 10, miles.tenths() % 10)
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MilesTextError {
    #[error("Type how many miles it was.")]
    Empty,
    #[error("Type the miles as a number, like 12.5.")]
    NotANumber,
    #[error("Use at most one number after the dot.")]
    TooManyTenths,
    #[error("That is too many miles.")]
    TooMany,
    #[error("Type miles above zero.")]
    Zero,
}

pub fn parse_miles(text: &str) -> Result<Miles, MilesTextError> {
    let text = text.trim();
    if text.is_empty() {
        return Err(MilesTextError::Empty);
    }
    let (whole, tenth) = text.split_once('.').unwrap_or((text, ""));
    if tenth.len() > 1 {
        return Err(MilesTextError::TooManyTenths);
    }
    let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    if (whole.is_empty() && tenth.is_empty()) || !all_digits(whole) || !all_digits(tenth) {
        return Err(MilesTextError::NotANumber);
    }
    let number = |s: &str| match s {
        "" => Ok(0),
        digits => digits.parse::<u32>().map_err(|_| MilesTextError::TooMany),
    };
    let tenth = number(tenth)?;
    let tenths = number(whole)?
        .checked_mul(10)
        .and_then(|t| t.checked_add(tenth))
        .ok_or(MilesTextError::TooMany)?;
    if tenths == 0 {
        return Err(MilesTextError::Zero);
    }
    Ok(Miles::from_tenths(tenths))
}

pub fn amount(amount: Amount) -> String {
    match amount {
        Amount::Money(money) => money.to_string(),
        Amount::Miles(miles) => miles.to_string(),
    }
}

fn named(line: &Line) -> String {
    match line.payee.as_str() {
        "" => "this line".to_owned(),
        payee => payee.to_owned(),
    }
}

pub fn delete_question(line: &Line) -> String {
    format!(
        "Delete {}, {}? This can't be undone.",
        named(line),
        amount(line.amount)
    )
}

pub fn deleted(line: &Line) -> String {
    let payee = match line.payee.as_str() {
        "" => "The line".to_owned(),
        payee => payee.to_owned(),
    };
    format!("{payee}, {}, was deleted.", amount(line.amount))
}

pub fn missing_line() -> String {
    "That line is not in the book any more, so nothing was changed.".to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DateTextError {
    #[error("Write the date like 12/20/2026.")]
    NotADate,
    #[error("That day is not on the calendar.")]
    NoSuchDay,
    #[error("That year is too early. Write it with four numbers, like 2026.")]
    YearTooEarly,
}

pub fn parse_date(text: &str) -> Result<Option<Date>, DateTextError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let parts: Vec<&str> = text.split(['/', '-', '.']).map(str::trim).collect();
    let (month, day, year) = match parts[..] {
        [year, month, day] if year.len() == 4 => (month, day, year),
        [month, day, year] => (month, day, year),
        _ => return Err(DateTextError::NotADate),
    };
    let number = |part: &str| part.parse::<u16>().map_err(|_| DateTextError::NotADate);
    let year = match (year.len(), number(year)?) {
        (2, short) => 2000 + short,
        (4, full) if full >= 1000 => full,
        (4, _) => return Err(DateTextError::YearTooEarly),
        _ => return Err(DateTextError::NotADate),
    };
    let month = u8::try_from(number(month)?).map_err(|_| DateTextError::NoSuchDay)?;
    let day = u8::try_from(number(day)?).map_err(|_| DateTextError::NoSuchDay)?;
    Date::new(year, month, day)
        .map(Some)
        .map_err(|_| DateTextError::NoSuchDay)
}

pub fn settings_problem(error: &SettingsError) -> &'static str {
    match error {
        SettingsError::Read { .. } | SettingsError::Parse { .. } => {
            "The order of recent houses could not be read, so they are shown in the usual order. Your work is safe."
        }
        SettingsError::Encode(_) | SettingsError::Write(_) => {
            "The order of recent houses could not be saved. Your work is still saved."
        }
    }
}

pub fn money_problem(error: &MoneyError) -> &'static str {
    match error {
        MoneyError::Empty => "Type how much it was.",
        MoneyError::NotAnAmount(_) => "Type the amount as a number, like 125.50.",
        MoneyError::TooManyCentsDigits(_) => "Use at most two numbers after the dot.",
        MoneyError::OutOfRange => "That amount is too big.",
    }
}

pub fn apply_problem(error: &ApplyError) -> String {
    match error {
        ApplyError::Rejected(ActionError::NoSuchHouse(_)) => {
            "That house is not in the book any more, so nothing was saved.".to_owned()
        }
        ApplyError::Rejected(ActionError::NoSuchHeading(_)) => {
            "That heading is not in the book any more, so nothing was saved.".to_owned()
        }
        ApplyError::Rejected(ActionError::NoSuchLine(_)) => missing_line(),
        ApplyError::Rejected(ActionError::Breaks(check)) => check_problem(check).to_owned(),
        ApplyError::NotSaved(save) => format!(
            "That could not be saved, so nothing was changed. Try again in a moment. ({save})"
        ),
    }
}

fn check_problem(error: &CheckError) -> &'static str {
    match error {
        CheckError::BlankHouseName(_) => "The house needs a name.",
        CheckError::BlankHeadingName(_) => "The heading needs a name.",
        CheckError::LineWithoutHouse { .. }
        | CheckError::LineWithoutHeading { .. }
        | CheckError::IdNotBelowNext { .. }
        | CheckError::IdUsedTwice(_) => {
            "Something in the book did not add up, so nothing was saved."
        }
    }
}

pub struct Trouble {
    pub words: &'static str,
    pub hint: String,
}

pub fn open_problem(error: &OpenError) -> Trouble {
    match error {
        OpenError::AlreadyOpen(_) => Trouble {
            words: "The book is already open in another window.",
            hint: "Close the other window, then press Try again.".to_owned(),
        },
        OpenError::BadBook { path, .. } => Trouble {
            words: "The book could not be read.",
            hint: format!(
                "Nothing was changed. Copies from the last few days are kept beside it, in {}.",
                folder(path)
            ),
        },
        OpenError::CreateDir { .. }
        | OpenError::OpenLock { .. }
        | OpenError::Lock { .. }
        | OpenError::Read { .. } => Trouble {
            words: "The book's folder could not be opened.",
            hint: error.to_string(),
        },
    }
}

pub fn location_problem(error: &LocationError) -> Trouble {
    Trouble {
        words: "There is nowhere to keep the book on this computer.",
        hint: error.to_string(),
    }
}

pub fn agent_location_problem(error: &LocationError) -> Trouble {
    match error {
        LocationError::NoHome | LocationError::HomeNotAbsolute(_) => Trouble {
            words: "A scripted run needs its own folder for the book.",
            hint: "Set XDG_DATA_HOME to an absolute path, such as a new temporary folder, so the run never opens the real book.".to_owned(),
        },
    }
}

pub fn key(kind: &str, id: impl std::fmt::Display) -> String {
    let shown = id.to_string();
    let number = shown.rsplit(' ').next().unwrap_or(&shown);
    format!("{kind}/{number}")
}

pub fn page_of(page: usize, pages: usize) -> String {
    format!("Page {} of {}", page + 1, pages.max(1))
}

fn folder(path: &Path) -> String {
    path.parent().unwrap_or(path).display().to_string()
}

#[cfg(test)]
mod tests;
