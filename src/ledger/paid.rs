use std::cmp::Reverse;
use std::collections::BTreeMap;

use super::filter::folded;
use super::{Amount, HeadingId, Line, Money, Split};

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
    pub fn net(&self) -> Money {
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
    rows.sort_by(|a, b| (b.net()).cmp(&a.net()).then_with(|| a.name.cmp(&b.name)));
    rows
}

pub fn person(name: &str) -> String {
    name.split_whitespace()
        .map(folded)
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipients {
    pub people: Vec<Paid>,
    pub lines: usize,
    pub shown: usize,
    pub drawn: usize,
    pub rest: Option<Rest>,
    pub split: Split,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rest {
    pub people: usize,
    pub lines: usize,
    pub net_paid: Money,
    pub net_credit: Money,
}

impl Recipients {
    pub(super) fn of(people: Vec<Paid>, room: usize) -> Recipients {
        let shown = match people.len() > room + 1 {
            true => room,
            false => people.len(),
        };
        let (top, rest) = people.split_at(shown);
        let split = Split::of(people.iter().map(Paid::net));
        Recipients {
            lines: people.iter().map(|row| row.lines).sum(),
            shown,
            drawn: (top.iter())
                .take_while(|row| !split.share(row.net()).is_none())
                .count(),
            rest: (!rest.is_empty()).then(|| Rest::of(rest)),
            split,
            people,
        }
    }
}

impl Rest {
    fn of(rows: &[Paid]) -> Rest {
        Rest {
            people: rows.len(),
            lines: rows.iter().map(|row| row.lines).sum(),
            net_paid: Split::of(rows.iter().map(Paid::net)).whole(),
            net_credit: (rows.iter().map(Paid::net))
                .filter(|net| net.is_credit())
                .sum(),
        }
    }
}
