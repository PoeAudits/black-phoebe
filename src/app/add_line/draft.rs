use std::collections::BTreeSet;

use rune::TextEdit;

use super::super::form::{Draft, Form};
use super::super::page::{Back, Page};
use super::super::words;
use crate::ledger::{
    Amount, Date, HeadingId, HouseId, Line, LineId, Miles, MilesError, Money, MoneyError, Rate,
    RateError, TagId, Trip, TypedDateError,
};

pub(in crate::app) type LineForm = Form<LineDraft>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum LineTarget {
    New,
    Stored { id: LineId, from: Back },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Kind {
    Expense,
    Credit,
    Mileage(Unit),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Unit {
    Dollars,
    Miles,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AmountPick {
    Whole,
    Pressed,
    Caret,
}

pub(in crate::app) struct LineDraft {
    pub(in crate::app) house: HouseId,
    pub(in crate::app) amount: TextEdit,
    amount_pick: AmountPick,
    kind: Kind,
    pub(in crate::app) rate: TextEdit,
    pub(in crate::app) payee: TextEdit,
    pub(in crate::app) date: TextEdit,
    pub(in crate::app) note: TextEdit,
    pub(in crate::app) heading: Option<HeadingId>,
    lent: Option<Lent>,
    pub(in crate::app) tags: BTreeSet<TagId>,
}

struct Lent {
    before: Option<HeadingId>,
    heading: HeadingId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) struct LineValue {
    house: HouseId,
    amount: Result<Amount, String>,
    payee: String,
    date: Result<Option<Date>, String>,
    note: String,
    heading: Option<HeadingId>,
    tags: BTreeSet<TagId>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(in crate::app) enum LineDraftError {
    #[error("{}", words::money_problem(.0))]
    Amount(MoneyError),
    #[error("{}", words::miles_problem(.0))]
    Miles(MilesError),
    #[error("{}", words::rate_problem(.0))]
    Rate(RateError),
    #[error("{}", words::ABOVE_ZERO)]
    ZeroAmount,
    #[error("{}", words::date_problem(.0))]
    Date(TypedDateError),
    #[error("Pick a heading.")]
    NoHeading,
}

impl LineValue {
    pub(super) fn heading(&self) -> Option<HeadingId> {
        self.heading
    }

    #[cfg(test)]
    pub(in crate::app) fn amount(&self) -> Option<&Amount> {
        self.amount.as_ref().ok()
    }
}

impl LineDraft {
    pub(in crate::app) fn new(house: HouseId, heading: Option<HeadingId>) -> LineDraft {
        LineDraft {
            house,
            amount: TextEdit::default(),
            amount_pick: AmountPick::Whole,
            kind: Kind::Expense,
            rate: TextEdit::default(),
            payee: TextEdit::default(),
            date: TextEdit::default(),
            note: TextEdit::default(),
            heading,
            lent: None,
            tags: BTreeSet::new(),
        }
    }

    pub(in crate::app) fn from_line(line: &Line) -> LineDraft {
        let rate = match line.amount {
            Amount::Miles(trip) if !trip.rate.is_none() => trip.rate.to_string(),
            Amount::Miles(_) | Amount::Money(_) | Amount::Mileage(_) => String::new(),
        };
        let (kind, amount) = match line.amount {
            Amount::Money(money) if money.is_credit() => (Kind::Credit, words::typed_money(money)),
            Amount::Money(money) => (Kind::Expense, words::typed_money(money)),
            Amount::Mileage(money) => (Kind::Mileage(Unit::Dollars), words::typed_money(money)),
            Amount::Miles(trip) => (Kind::Mileage(Unit::Miles), words::typed_miles(trip.miles)),
        };
        LineDraft {
            amount: TextEdit::new(amount),
            kind,
            rate: TextEdit::new(rate),
            payee: TextEdit::new(line.payee.clone()),
            date: TextEdit::new(line.date.map(|d| d.to_string()).unwrap_or_default()),
            note: TextEdit::new(line.note.clone()),
            tags: line.tags.clone(),
            ..LineDraft::new(line.house, Some(line.heading))
        }
    }

    pub(super) fn offer_rate(&mut self, rate: Option<Rate>) {
        if let (true, Some(rate)) = (self.rate.text.trim().is_empty(), rate) {
            self.rate.replace_text(rate.to_string());
        }
    }

    pub(super) fn trip(&self) -> Result<Trip, LineDraftError> {
        Ok(Trip {
            miles: Miles::parse(&self.amount.text).map_err(LineDraftError::Miles)?,
            rate: Rate::parse(&self.rate.text).map_err(LineDraftError::Rate)?,
        })
    }

    fn pick_whole_amount(&mut self) {
        self.amount.set_selection(0, self.amount.text.len());
    }

    pub(in crate::app) fn focus_amount(&mut self) {
        self.amount.focused = true;
        self.amount_focused(true);
    }

    pub(in crate::app) fn amount_focused(&mut self, focused: bool) {
        self.amount_pick = match (focused, self.amount_pick) {
            (true, AmountPick::Pressed) => AmountPick::Pressed,
            (false, _) | (true, AmountPick::Whole | AmountPick::Caret) => AmountPick::Whole,
        };
        if focused {
            self.pick_whole_amount();
        }
    }

    pub(in crate::app) fn amount_pressed(&mut self) {
        self.amount_pick = match self.amount_pick {
            AmountPick::Whole => AmountPick::Pressed,
            AmountPick::Pressed | AmountPick::Caret => AmountPick::Caret,
        };
    }

    pub(in crate::app) fn amount_caret_moved(&mut self) {
        if self.amount_pick == AmountPick::Pressed && self.amount.anchor == self.amount.focus {
            self.pick_whole_amount();
        }
    }

    pub(in crate::app) fn amount_typed(&mut self) {
        self.amount_pick = AmountPick::Caret;
    }

    fn typed_credit(&self) -> Option<Money> {
        Money::parse(&self.amount.text)
            .ok()
            .filter(|money| money.is_credit())
    }

    pub(in crate::app) fn kind(&self) -> Kind {
        match self.kind {
            Kind::Expense if self.typed_credit().is_some() => Kind::Credit,
            kind => kind,
        }
    }

    pub(super) fn lend_heading(&mut self, heading: HeadingId) {
        self.lent = Some(Lent {
            before: self.heading.replace(heading),
            heading,
        });
    }

    pub(in crate::app) fn choose(&mut self, kind: Kind) {
        self.kind = kind;
        if !matches!(kind, Kind::Mileage(_))
            && let Some(lent) = self.lent.take()
            && self.heading == Some(lent.heading)
        {
            self.heading = lent.before;
        }
        if kind == Kind::Expense
            && let Some(credit) = self.typed_credit()
        {
            self.amount.replace_text(words::typed_money(credit));
        }
    }

    pub(in crate::app) fn toggle_tag(&mut self, tag: TagId) {
        if !self.tags.remove(&tag) {
            self.tags.insert(tag);
        }
    }

    fn amount(&self) -> Result<Amount, LineDraftError> {
        let text = &self.amount.text;
        let amount = match self.kind() {
            Kind::Mileage(Unit::Dollars) => Money::parse(text)
                .map(Amount::Mileage)
                .map_err(LineDraftError::Amount),
            Kind::Mileage(Unit::Miles) => self.trip().map(Amount::Miles),
            Kind::Expense => Money::parse(text)
                .map(Amount::Money)
                .map_err(LineDraftError::Amount),
            Kind::Credit => Money::parse(text)
                .map(|money| Amount::Money(money.as_credit()))
                .map_err(LineDraftError::Amount),
        }?;
        match amount.is_nothing() {
            true => Err(LineDraftError::ZeroAmount),
            false => Ok(amount),
        }
    }
}

impl Draft for LineDraft {
    type Value = LineValue;
    type Made = Line;
    type Problem = LineDraftError;
    type Target = LineTarget;

    fn value(&self) -> LineValue {
        let said = |edit: &TextEdit| edit.text.trim().to_owned();
        LineValue {
            house: self.house,
            amount: self.amount().map_err(|_| match self.kind() {
                Kind::Mileage(Unit::Miles) => {
                    format!("{} at {}", said(&self.amount), said(&self.rate))
                }
                Kind::Mileage(Unit::Dollars) | Kind::Expense | Kind::Credit => said(&self.amount),
            }),
            payee: said(&self.payee),
            date: Date::parse(&self.date.text).map_err(|_| said(&self.date)),
            note: said(&self.note),
            heading: self.heading,
            tags: self.tags.clone(),
        }
    }

    fn made(&self) -> Result<Line, LineDraftError> {
        let amount = self.amount()?;
        let date = Date::parse(&self.date.text).map_err(LineDraftError::Date)?;
        let heading = self.heading.ok_or(LineDraftError::NoHeading)?;
        Ok(Line {
            house: self.house,
            heading,
            amount,
            payee: self.payee.text.clone(),
            date,
            note: self.note.text.clone(),
            tags: self.tags.clone(),
        }
        .tidied())
    }

    fn form(page: &mut Page) -> Option<&mut LineForm> {
        match page {
            Page::Line(form) => Some(form),
            _ => None,
        }
    }
}

impl LineForm {
    pub(in crate::app) fn forget_tag(&mut self, tag: TagId) {
        self.draft.tags.remove(&tag);
        self.start.tags.remove(&tag);
    }
}

#[cfg(test)]
mod tests;
