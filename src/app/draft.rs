use std::collections::BTreeSet;

use rune::TextEdit;

use super::words;
use crate::ledger::{
    Amount, Colour, Date, Drawing, Heading, HeadingId, House, HouseId, Line, Miles, MilesError,
    Money, MoneyError, Tag, TagId, TypedDateError, blank,
};

pub(super) trait Draft {
    type Value: PartialEq;

    fn value(&self) -> Self::Value;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Expense,
    Credit,
    Miles,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AmountPick {
    Whole,
    Pressed,
    Caret,
}

pub(super) struct LineDraft {
    pub(super) house: HouseId,
    pub(super) amount: TextEdit,
    amount_pick: AmountPick,
    kind: Kind,
    pub(super) payee: TextEdit,
    pub(super) date: TextEdit,
    pub(super) note: TextEdit,
    pub(super) heading: Option<HeadingId>,
    pub(super) tags: BTreeSet<TagId>,
    pub(super) every_tag: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct LineValue {
    house: HouseId,
    amount: Result<Amount, String>,
    payee: String,
    date: Result<Option<Date>, String>,
    note: String,
    heading: Option<HeadingId>,
    pub(super) tags: BTreeSet<TagId>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(super) enum LineDraftError {
    #[error("{}", words::money_problem(.0))]
    Amount(MoneyError),
    #[error("{}", words::miles_problem(.0))]
    Miles(MilesError),
    #[error("{}", words::ABOVE_ZERO)]
    ZeroAmount,
    #[error("{}", words::date_problem(.0))]
    Date(TypedDateError),
    #[error("Pick a heading.")]
    NoHeading,
}

#[cfg(test)]
impl LineValue {
    pub(super) fn amount(&self) -> Option<&Amount> {
        self.amount.as_ref().ok()
    }
}

impl LineDraft {
    pub(super) fn new(house: HouseId, heading: Option<HeadingId>) -> LineDraft {
        LineDraft {
            house,
            amount: TextEdit::default(),
            amount_pick: AmountPick::Whole,
            kind: Kind::Expense,
            payee: TextEdit::default(),
            date: TextEdit::default(),
            note: TextEdit::default(),
            heading,
            tags: BTreeSet::new(),
            every_tag: false,
        }
    }

    pub(super) fn from_line(line: &Line) -> LineDraft {
        let (kind, amount) = match line.amount {
            Amount::Money(money) if money.is_credit() => (Kind::Credit, words::typed_money(money)),
            Amount::Money(money) => (Kind::Expense, words::typed_money(money)),
            Amount::Miles(miles) => (Kind::Miles, words::typed_miles(miles)),
        };
        LineDraft {
            amount: TextEdit::new(amount),
            kind,
            payee: TextEdit::new(line.payee.clone()),
            date: TextEdit::new(line.date.map(|d| d.to_string()).unwrap_or_default()),
            note: TextEdit::new(line.note.clone()),
            tags: line.tags.clone(),
            ..LineDraft::new(line.house, Some(line.heading))
        }
    }

    fn pick_whole_amount(&mut self) {
        self.amount.set_selection(0, self.amount.text.len());
    }

    pub(super) fn focus_amount(&mut self) {
        self.amount.focused = true;
        self.amount_focused(true);
    }

    pub(super) fn amount_focused(&mut self, focused: bool) {
        self.amount_pick = match (focused, self.amount_pick) {
            (true, AmountPick::Pressed) => AmountPick::Pressed,
            (false, _) | (true, AmountPick::Whole | AmountPick::Caret) => AmountPick::Whole,
        };
        if focused {
            self.pick_whole_amount();
        }
    }

    pub(super) fn amount_pressed(&mut self) {
        self.amount_pick = match self.amount_pick {
            AmountPick::Whole => AmountPick::Pressed,
            AmountPick::Pressed | AmountPick::Caret => AmountPick::Caret,
        };
    }

    pub(super) fn amount_caret_moved(&mut self) {
        if self.amount_pick == AmountPick::Pressed && self.amount.anchor == self.amount.focus {
            self.pick_whole_amount();
        }
    }

    pub(super) fn amount_typed(&mut self) {
        self.amount_pick = AmountPick::Caret;
    }

    fn typed_credit(&self) -> Option<Money> {
        Money::parse(&self.amount.text)
            .ok()
            .filter(|money| money.is_credit())
    }

    pub(super) fn kind(&self) -> Kind {
        match self.kind {
            Kind::Expense if self.typed_credit().is_some() => Kind::Credit,
            kind => kind,
        }
    }

    pub(super) fn choose(&mut self, kind: Kind) {
        self.kind = kind;
        if kind == Kind::Expense
            && let Some(credit) = self.typed_credit()
        {
            self.amount.replace_text(words::typed_money(credit));
        }
    }

    pub(super) fn toggle_tag(&mut self, tag: TagId) {
        if !self.tags.remove(&tag) {
            self.tags.insert(tag);
        }
    }

    fn amount(&self) -> Result<Amount, LineDraftError> {
        let text = &self.amount.text;
        let amount = match self.kind() {
            Kind::Miles => Miles::parse(text)
                .map(Amount::Miles)
                .map_err(LineDraftError::Miles),
            Kind::Expense => Money::parse(text)
                .map(Amount::Money)
                .map_err(LineDraftError::Amount),
            Kind::Credit => Money::parse(text)
                .map(|money| Amount::Money(money.as_credit()))
                .map_err(LineDraftError::Amount),
        }?;
        match amount.is_zero() {
            true => Err(LineDraftError::ZeroAmount),
            false => Ok(amount),
        }
    }

    pub(super) fn line(&self) -> Result<Line, LineDraftError> {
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
}

impl Draft for LineDraft {
    type Value = LineValue;

    fn value(&self) -> LineValue {
        let said = |edit: &TextEdit| edit.text.trim().to_owned();
        LineValue {
            house: self.house,
            amount: self.amount().map_err(|_| said(&self.amount)),
            payee: said(&self.payee),
            date: Date::parse(&self.date.text).map_err(|_| said(&self.date)),
            note: said(&self.note),
            heading: self.heading,
            tags: self.tags.clone(),
        }
    }
}

pub(super) struct HeadingDraft {
    pub(super) name: TextEdit,
    pub(super) colour: Colour,
    pub(super) drawing: Drawing,
}

impl HeadingDraft {
    pub(super) fn new((colour, drawing): (Colour, Drawing)) -> HeadingDraft {
        HeadingDraft {
            name: focused(),
            colour,
            drawing,
        }
    }

    pub(super) fn from_heading(heading: &Heading) -> HeadingDraft {
        HeadingDraft {
            name: TextEdit::new(heading.name.clone()),
            colour: heading.colour,
            drawing: heading.drawing,
        }
    }

    pub(super) fn heading(&self) -> Option<Heading> {
        Some(self.value()).filter(|heading| !blank(&heading.name))
    }
}

impl Draft for HeadingDraft {
    type Value = Heading;

    fn value(&self) -> Heading {
        Heading {
            name: self.name.text.clone(),
            colour: self.colour,
            drawing: self.drawing,
        }
        .tidied()
    }
}

pub(super) struct TagDraft {
    pub(super) name: TextEdit,
    pub(super) colour: Colour,
}

impl TagDraft {
    pub(super) fn new(colour: Colour) -> TagDraft {
        TagDraft {
            name: focused(),
            colour,
        }
    }

    pub(super) fn from_tag(tag: &Tag) -> TagDraft {
        TagDraft {
            name: TextEdit::new(tag.name.clone()),
            colour: tag.colour,
        }
    }

    pub(super) fn tag(&self) -> Option<Tag> {
        Some(self.value()).filter(|tag| !blank(&tag.name))
    }
}

impl Draft for TagDraft {
    type Value = Tag;

    fn value(&self) -> Tag {
        Tag {
            name: self.name.text.clone(),
            colour: self.colour,
        }
        .tidied()
    }
}

pub(super) struct HouseDraft {
    pub(super) name: TextEdit,
    pub(super) town: TextEdit,
}

impl HouseDraft {
    pub(super) fn new() -> HouseDraft {
        HouseDraft {
            name: focused(),
            town: TextEdit::default(),
        }
    }

    pub(super) fn house(&self) -> Option<House> {
        Some(self.value()).filter(|house| !blank(&house.name))
    }
}

impl Draft for HouseDraft {
    type Value = House;

    fn value(&self) -> House {
        House {
            name: self.name.text.clone(),
            town: self.town.text.clone(),
        }
        .tidied()
    }
}

fn focused() -> TextEdit {
    let mut edit = TextEdit::default();
    edit.focused = true;
    edit
}

#[cfg(test)]
mod tests;
