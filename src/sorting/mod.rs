use serde::{Deserialize, Serialize};

use crate::ledger::{Colour, LineId, Money, person};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sorting {
    pub topics: Vec<Topic>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Topic {
    pub title: String,
    pub ask: String,
    pub items: Vec<Item>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    #[serde(default)]
    pub hint: String,
    #[serde(default)]
    pub about: String,
    pub lines: Vec<Written>,
    #[serde(default)]
    pub pictures: Vec<Picture>,
    pub choices: Vec<Choice>,
    #[serde(default)]
    pub people: Vec<String>,
    #[serde(default)]
    pub apart: bool,
    #[serde(default)]
    pub answer: Option<Answer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Written {
    pub house: String,
    pub page: u32,
    #[serde(default)]
    pub under: String,
    pub before: String,
    pub text: String,
    pub after: String,
    #[serde(default)]
    pub mark: Option<Colour>,
    #[serde(rename = "cents")]
    pub money: Money,
    pub heading: String,
    pub payee: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub picture: Option<Picture>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    pub house: String,
    pub page: u32,
    #[serde(default)]
    pub under: String,
    pub clip: Shot,
    pub whole: Shot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shot {
    pub file: String,
    pub size: [u32; 2],
    pub marks: Vec<[u32; 4]>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Choice {
    pub label: String,
    pub adds: Vec<Put>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Put {
    pub house: Option<String>,
    pub heading: Option<String>,
    pub payee: Option<String>,
    pub credit: bool,
    pub part: Part,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    #[default]
    All,
    FirstHalf,
    SecondHalf,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    pub reply: Reply,
    #[serde(default)]
    pub lines: Vec<LineId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    Choice(usize),
    Split(Vec<Payment>),
    Words(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Payment {
    pub payee: String,
    #[serde(rename = "cents")]
    pub money: Money,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place {
    pub topic: usize,
    pub item: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewLine {
    pub house: String,
    pub heading: String,
    pub payee: String,
    pub money: Money,
    pub note: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    Unanswered,
    Written,
    LeftOut,
    InBook,
    Gone,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Waiting {
    pub lines: usize,
    pub unanswered: usize,
    pub money: Money,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Renaming {
    Heading { from: String, to: String },
    Tag { from: String, to: Option<String> },
    Payee { from: String, to: String },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ReplyError {
    #[error("that question is not in the list")]
    NoSuchQuestion,
    #[error("that choice is not in the list")]
    NoSuchChoice,
    #[error("only a single line can be split")]
    NotOneLine,
    #[error("every payment in a split needs a name and an amount above zero")]
    UnfinishedSplit,
    #[error("the parts do not add up to {0}")]
    DoesNotAddUp(Money),
    #[error("nothing was written")]
    NoWords,
}

impl Written {
    fn is_for(&self, house: Option<&str>) -> bool {
        house.is_none_or(|house| self.house == house)
    }

    fn put(&self, put: &Put) -> NewLine {
        let whole = self.money.cents();
        let half = whole / 2;
        let cents = match put.part {
            Part::All => whole,
            Part::FirstHalf => whole - half,
            Part::SecondHalf => half,
        };
        let money = Money::from_cents(cents).unwrap_or(self.money);
        let own = |given: &Option<String>, own: &String| given.as_ref().unwrap_or(own).clone();
        NewLine {
            house: own(&put.house, &self.house),
            heading: own(&put.heading, &self.heading),
            payee: own(&put.payee, &self.payee),
            money: if put.credit { money.as_credit() } else { money },
            note: self.note.clone(),
            tags: self.tags.clone(),
        }
    }
}

impl Item {
    fn rename(&mut self, change: &Renaming) {
        let puts = self.choices.iter_mut().flat_map(|choice| &mut choice.adds);
        match change {
            Renaming::Heading { from, to } => {
                let lines = self.lines.iter_mut().map(|line| &mut line.heading);
                let puts = puts.filter_map(|put| put.heading.as_mut());
                replace(lines.chain(puts), from, to);
            }
            Renaming::Payee { from, to } => {
                let lines = self.lines.iter_mut().map(|line| &mut line.payee);
                let puts = puts.filter_map(|put| put.payee.as_mut());
                let split = match &mut self.answer {
                    Some(Answer {
                        reply: Reply::Split(payments),
                        ..
                    }) => payments.as_mut_slice(),
                    _ => &mut [],
                };
                let split = split.iter_mut().map(|payment| &mut payment.payee);
                replace(
                    lines.chain(puts).chain(split).chain(&mut self.people),
                    from,
                    to,
                );
            }
            Renaming::Tag { from, to: Some(to) } => {
                replace(
                    self.lines.iter_mut().flat_map(|line| &mut line.tags),
                    from,
                    to,
                );
            }
            Renaming::Tag { from, to: None } => {
                for line in &mut self.lines {
                    line.tags.retain(|tag| person(tag) != person(from));
                }
            }
        }
    }

    pub fn money(&self) -> Money {
        self.lines.iter().map(|line| line.money).sum()
    }

    pub fn can_split(&self) -> bool {
        self.lines.len() == 1 && self.money().is_expense() && !self.people.is_empty()
    }

    pub fn can_part(&self) -> bool {
        self.apart && self.lines.len() > 1 && self.answer.is_none()
    }

    pub fn standing(&self, in_book: impl Fn(LineId) -> bool) -> Standing {
        match &self.answer {
            None => Standing::Unanswered,
            Some(answer) if matches!(answer.reply, Reply::Words(_)) => Standing::Written,
            Some(answer) if answer.lines.is_empty() => Standing::LeftOut,
            Some(answer) if answer.lines.iter().any(|id| in_book(*id)) => Standing::InBook,
            Some(_) => Standing::Gone,
        }
    }

    pub fn new_lines(&self, reply: &Reply) -> Result<Vec<NewLine>, ReplyError> {
        match reply {
            Reply::Choice(at) => {
                let choice = self.choices.get(*at).ok_or(ReplyError::NoSuchChoice)?;
                Ok(self
                    .lines
                    .iter()
                    .flat_map(|line| choice.adds.iter().map(|put| line.put(put)))
                    .filter(|line| line.money != Money::default())
                    .collect())
            }
            Reply::Split(payments) => {
                let [line] = self.lines.as_slice() else {
                    return Err(ReplyError::NotOneLine);
                };
                if payments
                    .iter()
                    .any(|p| p.payee.trim().is_empty() || !p.money.is_expense())
                {
                    return Err(ReplyError::UnfinishedSplit);
                }
                if payments.iter().map(|p| p.money).sum::<Money>() != line.money {
                    return Err(ReplyError::DoesNotAddUp(line.money));
                }
                Ok(payments
                    .iter()
                    .map(|payment| NewLine {
                        payee: payment.payee.trim().to_owned(),
                        money: payment.money,
                        ..line.put(&Put::default())
                    })
                    .collect())
            }
            Reply::Words(words) => match words.trim().is_empty() {
                true => Err(ReplyError::NoWords),
                false => Ok(Vec::new()),
            },
        }
    }
}

fn replace<'a>(names: impl Iterator<Item = &'a mut String>, from: &str, to: &str) {
    let from = person(from);
    for name in names.filter(|name| person(name) == from) {
        to.clone_into(name);
    }
}

impl Topic {
    pub fn answered(&self) -> usize {
        self.items.iter().filter(|i| i.answer.is_some()).count()
    }
}

impl Sorting {
    pub fn item(&self, place: Place) -> Option<&Item> {
        self.topics.get(place.topic)?.items.get(place.item)
    }

    pub fn answered(&self, place: Place, answer: Option<Answer>) -> Option<Sorting> {
        let mut next = self.clone();
        let topic = next.topics.get_mut(place.topic)?;
        topic.items.get_mut(place.item)?.answer = answer;
        Some(next)
    }

    pub fn parted(&self, place: Place) -> Option<Sorting> {
        let mut next = self.clone();
        let items = &mut next.topics.get_mut(place.topic)?.items;
        let whole = items
            .get(place.item)
            .filter(|item| item.can_part())?
            .clone();
        let parts = whole.lines.iter().map(|line| Item {
            hint: String::new(),
            pictures: line.picture.iter().cloned().collect(),
            lines: vec![line.clone()],
            ..whole.clone()
        });
        items.splice(place.item..=place.item, parts);
        Some(next)
    }

    pub fn waiting(&self, house: Option<&str>, in_book: impl Fn(LineId) -> bool) -> Waiting {
        let mut waiting = Waiting::default();
        for item in self.topics.iter().flat_map(|topic| &topic.items) {
            let unanswered = match item.standing(&in_book) {
                Standing::Unanswered | Standing::Gone => true,
                Standing::Written => false,
                Standing::LeftOut | Standing::InBook => continue,
            };
            for line in item.lines.iter().filter(|line| line.is_for(house)) {
                waiting.lines += 1;
                waiting.unanswered += usize::from(unanswered);
                waiting.money = waiting.money + line.money;
            }
        }
        waiting
    }

    pub fn first_open(&self, house: Option<&str>) -> usize {
        let open = |topic: &Topic| {
            (topic.items.iter()).any(|item| {
                item.answer.is_none() && item.lines.iter().any(|line| line.is_for(house))
            })
        };
        self.topics.iter().position(open).unwrap_or(0)
    }

    pub fn renamed(&self, change: &Renaming) -> Sorting {
        let mut next = self.clone();
        for item in next.topics.iter_mut().flat_map(|topic| &mut topic.items) {
            item.rename(change);
        }
        next
    }
}

#[cfg(test)]
mod tests;
