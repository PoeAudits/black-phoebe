use std::fmt;
use std::iter::Sum;
use std::ops::Add;

use super::{Amount, Miles, Money};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mileage {
    pub money: Money,
    pub miles: Miles,
    pub lines: usize,
}

impl Mileage {
    pub fn of(amount: Amount) -> Mileage {
        let none = Mileage::default();
        match amount {
            Amount::Money(_) => none,
            Amount::Mileage(money) => Mileage {
                money,
                lines: 1,
                ..none
            },
            Amount::Miles(miles) => Mileage {
                miles,
                lines: 1,
                ..none
            },
        }
    }

    pub fn is_none(self) -> bool {
        self.lines == 0
    }

    pub fn shown(self, money: impl Fn(Money) -> String) -> String {
        match (self.money.is_expense(), self.miles.tenths() > 0) {
            (true, true) => format!("{} + {}", money(self.money), self.miles),
            (false, true) => self.miles.to_string(),
            (_, false) => money(self.money),
        }
    }
}

impl Add for Mileage {
    type Output = Mileage;

    fn add(self, other: Mileage) -> Mileage {
        Mileage {
            money: self.money + other.money,
            miles: self.miles + other.miles,
            lines: self.lines + other.lines,
        }
    }
}

impl Sum for Mileage {
    fn sum<I: Iterator<Item = Mileage>>(iter: I) -> Mileage {
        iter.fold(Mileage::default(), Add::add)
    }
}

impl fmt::Display for Mileage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.shown(|money| money.to_string()))
    }
}
