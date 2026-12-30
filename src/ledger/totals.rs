use std::collections::BTreeMap;

use super::{Amount, HeadingId, Line, Miles, Money, Split};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Subtotal {
    pub money: Money,
    pub miles: Miles,
    pub lines: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Totals {
    by_heading: BTreeMap<HeadingId, Subtotal>,
}

impl Totals {
    pub fn of<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Totals {
        let mut totals = Totals::default();
        for line in lines {
            totals.add(line.heading, line.amount);
        }
        totals
    }

    fn add(&mut self, heading: HeadingId, amount: Amount) {
        let slot = self.by_heading.entry(heading).or_default();
        slot.lines += 1;
        match amount {
            Amount::Money(money) => slot.money = slot.money + money,
            Amount::Miles(miles) => slot.miles = slot.miles + miles,
        }
    }

    pub fn heading(&self, heading: HeadingId) -> Subtotal {
        self.by_heading.get(&heading).copied().unwrap_or_default()
    }

    pub fn basis(&self) -> Money {
        self.by_heading.values().map(|sub| sub.money).sum()
    }

    pub fn split(&self) -> Split {
        Split::of(self.by_heading.values().map(|sub| sub.money))
    }

    pub fn miles(&self) -> Miles {
        self.by_heading.values().map(|sub| sub.miles).sum()
    }

    pub fn lines(&self) -> usize {
        self.by_heading.values().map(|sub| sub.lines).sum()
    }
}
