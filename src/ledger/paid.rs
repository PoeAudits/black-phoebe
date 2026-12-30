use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::filter::folded;
use super::{Amount, HeadingId, Line, Money};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paid {
    pub person: String,
    pub name: String,
    pub paid: Money,
    pub credit: Money,
    pub lines: usize,
    pub heading: HeadingId,
}

impl Paid {
    pub fn money(&self) -> Money {
        self.paid + self.credit
    }
}

#[derive(Default)]
struct Person<'a> {
    name: &'a str,
    paid: Money,
    credit: Money,
    lines: usize,
    by_heading: BTreeMap<HeadingId, Money>,
}

pub(super) fn by_person<'a>(lines: impl Iterator<Item = &'a Line>) -> Vec<Paid> {
    let mut people: BTreeMap<String, Person> = BTreeMap::new();
    for line in lines {
        let Amount::Money(money) = line.amount else {
            continue;
        };
        let sum = people.entry(person(&line.payee)).or_default();
        sum.name = line.payee.trim();
        match money.is_credit() {
            true => sum.credit = sum.credit + money,
            false => sum.paid = sum.paid + money,
        }
        sum.lines += 1;
        let under = sum.by_heading.entry(line.heading).or_default();
        *under = *under + money;
    }
    let mut rows: Vec<Paid> = people
        .into_iter()
        .filter_map(|(person, sum)| {
            let (heading, _) = sum
                .by_heading
                .into_iter()
                .min_by_key(|(_, money)| Reverse(*money))?;
            Some(Paid {
                person,
                name: sum.name.to_owned(),
                paid: sum.paid,
                credit: sum.credit,
                lines: sum.lines,
                heading,
            })
        })
        .collect();
    rows.sort_by(|a, b| {
        (b.money())
            .cmp(&a.money())
            .then_with(|| a.name.cmp(&b.name))
    });
    rows
}

pub fn person(name: &str) -> String {
    name.split_whitespace()
        .map(folded)
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Others {
    pub people: usize,
    pub lines: usize,
    pub paid: Money,
    pub credit: Money,
}

impl Others {
    pub fn of<'a>(rows: impl IntoIterator<Item = &'a Paid>) -> Others {
        rows.into_iter().fold(Others::default(), |sum, row| {
            let (paid, credit) = match row.money().is_credit() {
                true => (sum.paid, sum.credit + row.money()),
                false => (sum.paid + row.money(), sum.credit),
            };
            Others {
                people: sum.people + 1,
                lines: sum.lines + row.lines,
                paid,
                credit,
            }
        })
    }
}
