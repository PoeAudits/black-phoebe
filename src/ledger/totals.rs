use std::collections::BTreeMap;

use super::{Amount, HeadingId, Line, Mileage, Money, Split};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Subtotal {
    pub money: Money,
    pub mileage: Mileage,
    pub lines: usize,
}

impl Subtotal {
    pub fn is_all_mileage(self) -> bool {
        self.lines > 0 && self.mileage.lines == self.lines
    }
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
        slot.mileage = slot.mileage + Mileage::of(amount);
        if let Amount::Money(money) = amount {
            slot.money = slot.money + money;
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

    pub fn mileage(&self) -> Mileage {
        self.by_heading.values().map(|sub| sub.mileage).sum()
    }

    pub fn whole(&self) -> Subtotal {
        Subtotal {
            money: self.basis(),
            mileage: self.mileage(),
            lines: self.lines(),
        }
    }

    pub fn lines(&self) -> usize {
        self.by_heading.values().map(|sub| sub.lines).sum()
    }
}
