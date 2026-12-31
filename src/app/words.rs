use std::path::Path;

use crate::format::DecodeError;
use crate::ledger::{
    ActionError, CheckError, Colour, Date, Drawing, Join, Ledger, Line, Miles, MilesError, Money,
    MoneyError, RateError, Share, Tagged, TypedDateError, Wanted,
};
use crate::location::LocationError;
use crate::sorting::ReplyError;
use crate::store::{ApplyError, BackupError, OpenError, SettingsError, SettleError, Worry};

pub fn whole(money: Money) -> String {
    let dollars = money.rounded_dollars();
    credited(money, dollars, format!("${}", Money::grouped(dollars)))
}

fn credited(money: Money, dollars: u64, shown: String) -> String {
    match money.is_credit() && dollars > 0 {
        true => format!("Credit {shown}"),
        false => shown,
    }
}

pub fn split_cents(money: Money) -> (String, String) {
    let prefix = match money.is_credit() {
        true => "Credit ",
        false => "",
    };
    (
        format!("{prefix}${}", Money::grouped(money.dollars())),
        format!(".{:02}", money.cents_part()),
    )
}

pub fn percent(share: Share) -> String {
    match share.thousandths() {
        _ if share.is_none() => "0%".to_owned(),
        0..10 => "<1%".to_owned(),
        tenths => format!("{}%", (tenths + 5) / 10),
    }
}

pub fn count(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

pub fn lines(n: usize) -> String {
    count(n, "line", "lines")
}

pub fn total_of(shown: usize) -> String {
    match shown {
        1 => "Total of this 1 line ".to_owned(),
        n => format!("Total of these {n} lines "),
    }
}

pub fn showing(shown: usize, all: usize, tags: &str, search: &str, kept: bool) -> String {
    let search = search.trim();
    let mut said = format!("Showing {shown} of {}", lines(all));
    if !search.is_empty() {
        said.push_str(&format!(" that say \u{201c}{search}\u{201d}"));
    }
    if !search.is_empty() && !tags.is_empty() {
        said.push(',');
    }
    if !tags.is_empty() {
        said.push(' ');
        said.push_str(tags);
    }
    if kept {
        said.push_str(", and the ones you just pressed");
    }
    said
}

pub fn by_tags(ledger: &Ledger, tagged: &Tagged) -> String {
    let (join, tags) = match tagged {
        Tagged::Any => return String::new(),
        Tagged::Untagged => return "with no tags".to_owned(),
        Tagged::Chosen { join, tags } => (join, tags),
    };
    let names = |side: Wanted| {
        tags.iter()
            .filter(|(_, wanted)| **wanted == side)
            .filter_map(|(id, _)| ledger.tag(*id))
            .map(|tag| tag.name.as_str())
            .collect::<Vec<_>>()
    };
    let with = names(Wanted::With).join(match join {
        Join::Either => " or ",
        Join::Both => " and ",
    });
    let without = names(Wanted::Without).join(" or ");
    match (with.as_str(), without.as_str()) {
        ("", "") => String::new(),
        (with, "") => format!("with {with}"),
        ("", without) => format!("without {without}"),
        (with, without) => format!("with {with}, but without {without}"),
    }
}

pub fn payees(n: usize) -> String {
    count(n, "payee", "payees")
}

pub fn shown_name(name: &str) -> String {
    match name.trim() {
        "" => "No name".to_owned(),
        name => name.to_owned(),
    }
}

pub fn short(money: Money) -> String {
    let dollars = money.rounded_dollars();
    let shown = match dollars {
        0..1_000 => format!("${dollars}"),
        1_000..999_500 => format!("${}k", (dollars + 500) / 1_000),
        _ => {
            let hundredths = (dollars + 5_000) / 10_000;
            format!("${}.{:02}M", hundredths / 100, hundredths % 100)
        }
    };
    credited(money, dollars, shown)
}

pub fn day_name(date: Date) -> String {
    jiff::civil::Date::from(date)
        .strftime("%A, %B %-d")
        .to_string()
}

pub fn typed_money(money: Money) -> String {
    format!("{}.{:02}", money.dollars(), money.cents_part())
}

pub fn typed_miles(miles: Miles) -> String {
    format!("{}.{}", miles.tenths() / 10, miles.tenths() % 10)
}

pub fn miles_problem(error: &MilesError) -> &'static str {
    match error {
        MilesError::Empty => "Type how many miles it was.",
        MilesError::NotANumber => "Type the miles as a number, like 12.5.",
        MilesError::MisplacedComma => "Check the comma. Type 1,250.5, or leave the comma out.",
        MilesError::TooManyTenths => "Use at most one number after the dot.",
        MilesError::TooMany => "That is too many miles.",
    }
}

pub fn rate_problem(error: &RateError) -> &'static str {
    match error {
        RateError::Empty => "Type how much each mile is worth, like 0.70.",
        RateError::NotANumber => "Type the dollars for each mile as a number, like 0.70.",
        RateError::TooManyDigits => "Use at most three numbers after the dot, like 0.725.",
        RateError::TooMuch => "That is a lot for one mile. Type 70 cents as 0.70.",
    }
}

fn named(line: &Line, blank: &str) -> String {
    match line.payee.as_str() {
        "" => blank.to_owned(),
        payee => payee.to_owned(),
    }
}

pub fn delete_question(line: &Line) -> String {
    format!(
        "Delete {}, {}? This can't be undone.",
        named(line, "this line"),
        line.amount
    )
}

pub fn deleted(line: &Line) -> String {
    format!("{}, {}, was deleted.", named(line, "The line"), line.amount)
}

pub fn moved(line: &Line, house: &str) -> String {
    format!(
        "{}, {}, is now in {house}.",
        named(line, "The line"),
        line.amount
    )
}

pub fn missing_house() -> String {
    "That house is not in the book any more.".to_owned()
}

pub fn missing_line() -> String {
    "That line is not in the book any more, so nothing was changed.".to_owned()
}

pub fn missing_heading() -> String {
    "That heading is not in the book any more, so nothing was changed.".to_owned()
}

pub fn missing_tag() -> String {
    "That tag is not in the book any more, so nothing was changed.".to_owned()
}

pub fn missing_payee() -> String {
    "No line has that name any more, so nothing was changed.".to_owned()
}

pub fn renaming(count: usize, houses: usize) -> String {
    format!(
        "This changes {} in {}.",
        lines(count),
        self::count(houses, "house", "houses")
    )
}

pub fn joining(name: &str, count: usize) -> String {
    format!(
        "{name} is already in the book, on {}. The two become one name.",
        lines(count)
    )
}

pub fn renamed(from: &str, to: &str, count: usize) -> String {
    format!("{from} is now {to}, on {}.", lines(count))
}

pub fn delete_tag_question(name: &str, tagged: usize) -> String {
    match tagged {
        0 => format!("Delete the tag {name}? No line has it."),
        1 => format!("Delete the tag {name}? It comes off 1 line. The line stays."),
        _ => format!("Delete the tag {name}? It comes off {tagged} lines. The lines stay."),
    }
}

pub fn deleted_tag(name: &str) -> String {
    format!("The tag {name} was deleted.")
}

pub fn tagged(lines: usize) -> String {
    match lines {
        0 => "On no lines yet".to_owned(),
        _ => format!("On {}", self::lines(lines)),
    }
}

pub fn also_in_other_houses(others: usize) -> String {
    format!(
        "Also used in {}. It will change there too.",
        count(others, "other house", "other houses")
    )
}

pub fn no_today() -> String {
    "This computer's date could not be read, so nothing was saved. Check the date in the computer's settings, then save again.".to_owned()
}

pub fn date_problem(error: &TypedDateError) -> &'static str {
    match error {
        TypedDateError::NotADate => "Write the date like 12/20/2026.",
        TypedDateError::NoSuchDay => "That day is not on the calendar.",
        TypedDateError::YearTooEarly => "That year is too early. Check it, like 12/20/2026.",
    }
}

pub fn worry(worry: &Worry) -> &'static str {
    match worry {
        Worry::Unflushed { .. } => {
            "Your work was saved, but this computer could not make sure it will last. Check that its disk is working."
        }
        Worry::Backup(BackupError::RemoveOld { .. } | BackupError::ListFolder { .. }) => {
            "Old spare copies of the book could not be cleared away. Your work is still saved."
        }
        Worry::Backup(_) => {
            "Today's spare copy of the book could not be made. Your work is still saved."
        }
        Worry::Settings(SettingsError::Read { .. } | SettingsError::Parse { .. }) => {
            "The order of recent houses could not be read, so they are shown in the usual order. Your work is safe."
        }
        Worry::Settings(SettingsError::Encode(_) | SettingsError::Write(_)) => {
            "The order of recent houses could not be saved. Your work is still saved."
        }
        Worry::Sorting(_) => {
            "The list of lines to sort out could not be read, so it is not shown. Your book is safe."
        }
    }
}

pub fn money_problem(error: &MoneyError) -> &'static str {
    match error {
        MoneyError::Empty => "Type how much it was.",
        MoneyError::NotAnAmount(_) => "Type the amount as a number, like 125.50.",
        MoneyError::MisplacedComma(_) => {
            "Check the comma. Type 1,250.00, or use a dot for cents, like 12.50."
        }
        MoneyError::TooManyCentsDigits(_) => "Use at most two numbers after the dot.",
        MoneyError::OutOfRange => "That amount is too big.",
    }
}

pub fn apply_problem(error: &ApplyError) -> String {
    match error {
        ApplyError::Rejected(ActionError::NoSuchHeading(_)) => missing_heading(),
        ApplyError::Rejected(ActionError::NoSuchTag(_)) => missing_tag(),
        ApplyError::Rejected(ActionError::NoSuchLine(_)) => missing_line(),
        ApplyError::Rejected(ActionError::NoSuchPayee(_)) => missing_payee(),
        ApplyError::Rejected(ActionError::BlankPayee) => NAME_THE_PAYEE.to_owned(),
        ApplyError::Rejected(ActionError::ZeroAmount) => ABOVE_ZERO.to_owned(),
        ApplyError::Rejected(ActionError::Breaks(check)) => check_problem(check).to_owned(),
        ApplyError::NotSaved(save) => format!(
            "That could not be saved, so nothing was changed. Try again in a moment. ({save})"
        ),
    }
}

pub fn settle_problem(error: &SettleError) -> String {
    match error {
        SettleError::Reply(reply) => reply_problem(reply),
        SettleError::NoSuchHouse(name) => {
            format!("No house in the book is called {name}, so nothing was added.")
        }
        SettleError::NoSuchHeading(name) => {
            format!("No heading in the book is called {name}, so nothing was added.")
        }
        SettleError::NoSuchTag(name) => {
            format!("No tag in the book is called {name}, so nothing was added.")
        }
        SettleError::ChangedSince => {
            "The lines from this answer were changed in the book since, so change them there instead."
                .to_owned()
        }
        SettleError::Rejected(_) => {
            "Something in the book did not add up, so nothing was saved.".to_owned()
        }
        SettleError::NotSaved(save) => format!(
            "That could not be saved, so nothing was changed. Try again in a moment. ({save})"
        ),
    }
}

pub fn reply_problem(error: &ReplyError) -> String {
    match error {
        ReplyError::NoSuchQuestion | ReplyError::NoSuchChoice | ReplyError::NotOneLine => {
            "That question is not in the list any more, so nothing was changed.".to_owned()
        }
        ReplyError::UnfinishedSplit => "Type a name and an amount for each person.".to_owned(),
        ReplyError::DoesNotAddUp(whole) => format!("The parts need to add up to {whole}."),
        ReplyError::NoWords => "Write your answer first.".to_owned(),
    }
}

pub const NO_PAGE_PICTURE: &str =
    "The picture of the whole page could not be opened. Look for the line in your Word document.";
pub const PICK_AN_ANSWER: &str = "Tick an answer first.";
pub const ABOVE_ZERO: &str = "Type an amount above zero.";
pub const NAME_THE_HOUSE: &str = "Give the house a name.";
pub const NAME_THE_HEADING: &str = "Give the heading a name.";
pub const NAME_THE_PAYEE: &str = "Type a name.";
pub const NAME_THE_TAG: &str = "Give the tag a name.";

fn check_problem(error: &CheckError) -> &'static str {
    match error {
        CheckError::BlankHouseName(_) => NAME_THE_HOUSE,
        CheckError::BlankHeadingName(_) => NAME_THE_HEADING,
        CheckError::BlankTagName(_) => NAME_THE_TAG,
        CheckError::TagsShareName { .. } => "You already have a tag with that name.",
        CheckError::LineWithUnknownTag { .. } => {
            "One of the tags is not in the book any more, so nothing was saved."
        }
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
        OpenError::BadBook {
            source: DecodeError::NewerVersion { .. },
            ..
        } => Trouble {
            words: "This book was made by a newer Black Phoebe.",
            hint: "Nothing was changed. Update Black Phoebe on this computer, then open it again."
                .to_owned(),
        },
        OpenError::BadBook { path, .. } => Trouble {
            words: "The book could not be read.",
            hint: format!(
                "Nothing was changed. Copies from the last few days are kept beside it, in {}.",
                folder(path)
            ),
        },
        OpenError::Read { .. } => Trouble {
            words: "The book could not be opened.",
            hint: error.to_string(),
        },
        OpenError::CreateDir { .. } | OpenError::OpenLock { .. } | OpenError::Lock { .. } => {
            Trouble {
                words: "The book's folder could not be opened.",
                hint: error.to_string(),
            }
        }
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

pub fn key(kind: &str, id: impl Into<u64>) -> String {
    format!("{kind}/{}", id.into())
}

pub fn colour(colour: Colour) -> &'static str {
    match colour {
        Colour::Red => "Red",
        Colour::Orange => "Orange",
        Colour::Yellow => "Yellow",
        Colour::Green => "Green",
        Colour::Teal => "Teal",
        Colour::Blue => "Blue",
        Colour::Purple => "Purple",
        Colour::Pink => "Pink",
        Colour::Brown => "Brown",
        Colour::Grey => "Grey",
    }
}

pub fn drawing(drawing: Drawing) -> &'static str {
    match drawing {
        Drawing::Keys => "Keys",
        Drawing::Hammer => "Hammer",
        Drawing::Bank => "Bank",
        Drawing::Lumber => "Lumber",
        Drawing::Handshake => "Handshake",
        Drawing::Papers => "Papers",
        Drawing::Coins => "Coins",
        Drawing::Bulb => "Bulb",
        Drawing::Car => "Car",
    }
}

pub fn choice_key(kind: &str, name: &str) -> String {
    format!("{kind}/{}", name.to_lowercase())
}

pub fn page_of(page: usize, pages: usize) -> String {
    format!("Page {} of {}", page + 1, pages.max(1))
}

fn folder(path: &Path) -> String {
    path.parent().unwrap_or(path).display().to_string()
}

#[cfg(test)]
mod tests;
