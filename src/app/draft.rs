use std::collections::BTreeSet;

use rune::TextEdit;

use super::words;
#[cfg(test)]
use crate::ledger::{Action, Applied, House, Ledger};
use crate::ledger::{
    Amount, Colour, Date, Drawing, Heading, HeadingId, HouseId, Line, Miles, MilesError, Money,
    MoneyError, Tag, TagId, TypedDateError,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Kind {
    #[default]
    Expense,
    Credit,
    Miles,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum AmountPick {
    #[default]
    Away,
    Whole,
    Pressed,
    Caret,
}

#[derive(Default)]
pub(super) struct LineDraft {
    pub(super) amount: TextEdit,
    amount_pick: AmountPick,
    pub(super) kind: Kind,
    pub(super) payee: TextEdit,
    pub(super) date: TextEdit,
    pub(super) note: TextEdit,
    pub(super) heading: Option<HeadingId>,
    offered: Option<HeadingId>,
    pub(super) tags: BTreeSet<TagId>,
    pub(super) every_tag: bool,
    pub(super) tried: bool,
}

pub(super) struct HeadingDraft {
    pub(super) name: TextEdit,
    pub(super) colour: Colour,
    pub(super) drawing: Drawing,
    pub(super) tried: bool,
}

impl Default for HeadingDraft {
    fn default() -> HeadingDraft {
        HeadingDraft {
            name: TextEdit::default(),
            colour: Colour::Blue,
            drawing: Drawing::Keys,
            tried: false,
        }
    }
}

impl HeadingDraft {
    pub(super) fn from_heading(heading: &Heading) -> HeadingDraft {
        HeadingDraft {
            name: TextEdit::new(heading.name.clone()),
            colour: heading.colour,
            drawing: heading.drawing,
            tried: false,
        }
    }

    pub(super) fn heading(&self) -> Option<Heading> {
        let name = self.name.text.trim();
        (!name.is_empty()).then(|| Heading {
            name: name.to_owned(),
            colour: self.colour,
            drawing: self.drawing,
        })
    }
}

pub(super) struct TagDraft {
    pub(super) name: TextEdit,
    pub(super) colour: Colour,
    pub(super) tried: bool,
}

impl TagDraft {
    pub(super) fn new(colour: Colour) -> TagDraft {
        TagDraft {
            name: TextEdit::default(),
            colour,
            tried: false,
        }
    }

    pub(super) fn from_tag(tag: &Tag) -> TagDraft {
        TagDraft {
            name: TextEdit::new(tag.name.clone()),
            ..TagDraft::new(tag.colour)
        }
    }

    pub(super) fn tag(&self) -> Tag {
        Tag {
            name: self.name.text.trim().to_owned(),
            colour: self.colour,
        }
    }
}

#[derive(Default)]
pub(super) struct HouseDraft {
    pub(super) name: TextEdit,
    pub(super) town: TextEdit,
    pub(super) tried: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(super) enum LineDraftError {
    #[error("{}", words::money_problem(.0))]
    Amount(MoneyError),
    #[error("Type an amount above zero.")]
    Zero,
    #[error("{}", words::miles_problem(.0))]
    Miles(MilesError),
    #[error("{}", words::date_problem(.0))]
    Date(TypedDateError),
    #[error("Pick a heading.")]
    NoHeading,
}

impl LineDraft {
    pub(super) fn offering(heading: Option<HeadingId>) -> LineDraft {
        LineDraft {
            heading,
            offered: heading,
            ..LineDraft::default()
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
            amount_pick: AmountPick::Away,
            kind,
            payee: TextEdit::new(line.payee.clone()),
            date: TextEdit::new(line.date.map(|d| d.to_string()).unwrap_or_default()),
            note: TextEdit::new(line.note.clone()),
            heading: Some(line.heading),
            offered: None,
            tags: line.tags.clone(),
            every_tag: false,
            tried: false,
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
            (false, _) => AmountPick::Away,
            (true, AmountPick::Pressed) => AmountPick::Pressed,
            (true, AmountPick::Away | AmountPick::Whole | AmountPick::Caret) => AmountPick::Whole,
        };
        if focused {
            self.pick_whole_amount();
        }
    }

    pub(super) fn amount_pressed(&mut self) {
        self.amount_pick = match self.amount_pick {
            AmountPick::Away | AmountPick::Whole => AmountPick::Pressed,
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

    fn money(&self) -> Result<Money, LineDraftError> {
        let typed = Money::parse(&self.amount.text).map_err(LineDraftError::Amount)?;
        if typed.cents() == 0 {
            return Err(LineDraftError::Zero);
        }
        match self.shown_kind() {
            Kind::Credit if typed.is_credit() => Ok(typed),
            Kind::Credit => Money::from_cents(-typed.cents()).map_err(LineDraftError::Amount),
            Kind::Expense | Kind::Miles => Ok(typed),
        }
    }

    pub(super) fn typed(&self) -> bool {
        [&self.amount, &self.payee, &self.date, &self.note]
            .iter()
            .any(|field| !field.text.trim().is_empty())
            || self.heading != self.offered
            || !self.tags.is_empty()
    }

    pub(super) fn shown_kind(&self) -> Kind {
        let typed_credit = Money::parse(&self.amount.text).is_ok_and(Money::is_credit);
        match self.kind {
            Kind::Expense | Kind::Credit if typed_credit => Kind::Credit,
            Kind::Expense => Kind::Expense,
            Kind::Credit => Kind::Credit,
            Kind::Miles => Kind::Miles,
        }
    }

    fn amount(&self) -> Result<Amount, LineDraftError> {
        match self.kind {
            Kind::Miles => Miles::parse(&self.amount.text)
                .map(Amount::Miles)
                .map_err(LineDraftError::Miles),
            Kind::Expense | Kind::Credit => self.money().map(Amount::Money),
        }
    }

    pub(super) fn line(&self, house: HouseId) -> Result<Line, LineDraftError> {
        let amount = self.amount()?;
        let date = Date::parse(&self.date.text).map_err(LineDraftError::Date)?;
        let heading = self.heading.ok_or(LineDraftError::NoHeading)?;
        Ok(Line {
            house,
            heading,
            amount,
            payee: self.payee.text.trim().to_owned(),
            date,
            note: self.note.text.trim().to_owned(),
            tags: self.tags.clone(),
        })
    }
}

#[cfg(test)]
mod tests;
