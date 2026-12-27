use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

mod amount;
mod date;
mod decimal;
mod filter;
mod heading;
mod money;
mod tag;
mod totals;

pub use amount::{Amount, Miles, MilesError};
pub use date::{Date, DateError, TypedDateError};
pub use filter::{Filter, Join, Tagged, Wanted};
pub use heading::{Colour, Drawing, Heading};
pub use money::{Money, MoneyError};
pub use tag::Tag;
pub use totals::{Subtotal, Totals};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HouseId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HeadingId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct TagId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LineId(u64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct House {
    pub name: String,
    pub town: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub house: HouseId,
    pub heading: HeadingId,
    pub amount: Amount,
    pub payee: String,
    pub date: Option<Date>,
    pub note: String,
    pub tags: BTreeSet<TagId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Kept {
    #[serde(flatten)]
    line: Line,
    added: Date,
}

impl Kept {
    fn day(&self) -> Date {
        self.line.date.unwrap_or(self.added)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ledger {
    next_id: u64,
    headings: BTreeMap<HeadingId, Heading>,
    tags: BTreeMap<TagId, Tag>,
    houses: BTreeMap<HouseId, House>,
    lines: BTreeMap<LineId, Kept>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    AddHouse(House),
    OpenHouse(HouseId),
    AddHeading(Heading),
    EditHeading(HeadingId, Heading),
    AddTag(Tag),
    EditTag(TagId, Tag),
    DeleteTag(TagId),
    AddLine { line: Line, added: Date },
    EditLine(LineId, Line),
    DeleteLine(LineId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    HouseAdded(HouseId),
    HouseOpened(HouseId),
    HeadingAdded(HeadingId),
    HeadingEdited(HeadingId),
    TagAdded(TagId),
    TagEdited(TagId),
    TagDeleted(TagId),
    LineAdded(LineId),
    LineEdited(LineId),
    LineDeleted(LineId),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("{0} is not in the book")]
    NoSuchHouse(HouseId),
    #[error("{0} is not in the book")]
    NoSuchHeading(HeadingId),
    #[error("{0} is not in the book")]
    NoSuchTag(TagId),
    #[error("{0} is not in the book")]
    NoSuchLine(LineId),
    #[error(transparent)]
    Breaks(#[from] CheckError),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CheckError {
    #[error("{0} needs a name")]
    BlankHouseName(HouseId),
    #[error("{0} needs a name")]
    BlankHeadingName(HeadingId),
    #[error("{0} needs a name")]
    BlankTagName(TagId),
    #[error("{first} and {second} have the same name")]
    TagsShareName { first: TagId, second: TagId },
    #[error("{line} is for {house}, which is not in the book")]
    LineWithoutHouse { line: LineId, house: HouseId },
    #[error("{line} is under {heading}, which is not in the book")]
    LineWithoutHeading { line: LineId, heading: HeadingId },
    #[error("{line} is tagged with {tag}, which is not in the book")]
    LineWithUnknownTag { line: LineId, tag: TagId },
    #[error("id {id} is not below the next id {next}")]
    IdNotBelowNext { id: u64, next: u64 },
    #[error("id {0} is used more than once")]
    IdUsedTwice(u64),
}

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

struct Person<'a> {
    name: &'a str,
    paid: Money,
    credit: Money,
    lines: usize,
    by_heading: BTreeMap<HeadingId, Money>,
}

impl Ledger {
    pub fn apply(&mut self, action: Action) -> Result<Applied, ActionError> {
        let (next, applied) = self.applied(action)?;
        *self = next;
        Ok(applied)
    }

    pub fn applied(&self, action: Action) -> Result<(Ledger, Applied), ActionError> {
        let mut next = self.clone();
        let applied = next.change(action)?;
        next.check()?;
        Ok((next, applied))
    }

    pub fn check(&self) -> Result<(), CheckError> {
        let mut seen = BTreeSet::new();
        let ids = (self.houses.keys().map(|id| id.0))
            .chain(self.headings.keys().map(|id| id.0))
            .chain(self.tags.keys().map(|id| id.0))
            .chain(self.lines.keys().map(|id| id.0));
        for id in ids {
            if id >= self.next_id {
                return Err(CheckError::IdNotBelowNext {
                    id,
                    next: self.next_id,
                });
            }
            if !seen.insert(id) {
                return Err(CheckError::IdUsedTwice(id));
            }
        }
        if let Some(id) = self
            .houses
            .iter()
            .find_map(|(id, h)| blank(&h.name).then_some(*id))
        {
            return Err(CheckError::BlankHouseName(id));
        }
        if let Some(id) = (self.headings.iter()).find_map(|(id, h)| blank(&h.name).then_some(*id)) {
            return Err(CheckError::BlankHeadingName(id));
        }
        let mut named: BTreeMap<String, TagId> = BTreeMap::new();
        for (&second, tag) in &self.tags {
            if blank(&tag.name) {
                return Err(CheckError::BlankTagName(second));
            }
            if let Some(first) = named.insert(filter::folded(tag.name.trim()), second) {
                return Err(CheckError::TagsShareName { first, second });
            }
        }
        for (id, Kept { line, .. }) in &self.lines {
            if !self.houses.contains_key(&line.house) {
                return Err(CheckError::LineWithoutHouse {
                    line: *id,
                    house: line.house,
                });
            }
            if !self.headings.contains_key(&line.heading) {
                return Err(CheckError::LineWithoutHeading {
                    line: *id,
                    heading: line.heading,
                });
            }
            if let Some(&tag) = line.tags.iter().find(|tag| !self.tags.contains_key(tag)) {
                return Err(CheckError::LineWithUnknownTag { line: *id, tag });
            }
        }
        Ok(())
    }

    pub fn house(&self, id: HouseId) -> Option<&House> {
        self.houses.get(&id)
    }

    pub fn houses(&self) -> impl DoubleEndedIterator<Item = (HouseId, &House)> {
        self.houses.iter().map(|(id, house)| (*id, house))
    }

    pub fn heading(&self, id: HeadingId) -> Option<&Heading> {
        self.headings.get(&id)
    }

    pub fn headings(&self) -> impl Iterator<Item = (HeadingId, &Heading)> {
        self.headings.iter().map(|(id, heading)| (*id, heading))
    }

    pub fn unused_look(&self) -> (Colour, Drawing) {
        let colour = Colour::ALL
            .into_iter()
            .find(|c| self.headings.values().all(|h| h.colour != *c))
            .unwrap_or(Colour::Blue);
        let drawing = Drawing::ALL
            .into_iter()
            .find(|d| self.headings.values().all(|h| h.drawing != *d))
            .unwrap_or(Drawing::Keys);
        (colour, drawing)
    }

    pub fn tag(&self, id: TagId) -> Option<&Tag> {
        self.tags.get(&id)
    }

    pub fn tags(&self) -> impl Iterator<Item = (TagId, &Tag)> {
        self.tags.iter().map(|(id, tag)| (*id, tag))
    }

    pub fn unused_tag_colour(&self) -> Colour {
        Colour::ALL
            .into_iter()
            .find(|c| self.tags.values().all(|tag| tag.colour != *c))
            .unwrap_or(Colour::Yellow)
    }

    pub fn lines_tagged(&self, id: TagId) -> usize {
        self.lines
            .values()
            .filter(|kept| kept.line.tags.contains(&id))
            .count()
    }

    pub fn line(&self, id: LineId) -> Option<&Line> {
        self.lines.get(&id).map(|kept| &kept.line)
    }

    pub fn day(&self, id: LineId) -> Option<Date> {
        self.lines.get(&id).map(Kept::day)
    }

    pub fn lines<'a>(
        &'a self,
        filter: &Filter,
    ) -> impl Iterator<Item = (LineId, &'a Line)> + use<'a> {
        let mut found: Vec<(LineId, &Kept)> = self.entered(filter).collect();
        found.sort_by_key(|(id, kept)| (kept.day(), *id));
        found.into_iter().map(|(id, kept)| (id, &kept.line))
    }

    fn entered<'a>(
        &'a self,
        filter: &Filter,
    ) -> impl Iterator<Item = (LineId, &'a Kept)> + use<'a> {
        let house = filter.house;
        let heading = filter.heading;
        let payee = filter.payee.as_deref().map(person);
        let words = filter::folded(&filter.words);
        let tagged = filter.tagged.clone();
        let always = filter.kept.clone();
        self.lines
            .iter()
            .filter(move |(id, kept)| {
                let line = &kept.line;
                house.is_none_or(|house| house == line.house)
                    && heading.is_none_or(|heading| heading == line.heading)
                    && payee.as_ref().is_none_or(|who| *who == person(&line.payee))
                    && (always.contains(id)
                        || (tagged.allows(&line.tags) && self.says(kept, &words)))
            })
            .map(|(id, kept)| (*id, kept))
    }

    fn says(&self, kept: &Kept, words: &str) -> bool {
        if words.trim().is_empty() {
            return true;
        }
        let line = &kept.line;
        let (amount, day) = (line.amount.to_string(), kept.day().to_string());
        let ungrouped = amount.replace(',', "");
        let said = [&line.payee, &line.note, &amount, &ungrouped, &day]
            .into_iter()
            .map(String::as_str)
            .chain(self.headings.get(&line.heading).map(|h| h.name.as_str()))
            .chain(
                (line.tags.iter())
                    .filter_map(|id| self.tags.get(id))
                    .map(|tag| tag.name.as_str()),
            )
            .map(filter::folded)
            .collect::<Vec<_>>();
        words
            .split_whitespace()
            .map(|word| word.trim_matches(','))
            .all(|word| said.iter().any(|text| text.contains(word)))
    }

    pub fn totals(&self, filter: &Filter) -> Totals {
        let mut totals = Totals::default();
        for (_, Kept { line, .. }) in self.entered(filter) {
            totals.add(line.heading, line.amount);
        }
        totals
    }

    pub fn payees(&self) -> Vec<&str> {
        let mut seen = BTreeSet::new();
        self.lines
            .values()
            .rev()
            .map(|kept| kept.line.payee.trim())
            .filter(|payee| !payee.is_empty() && seen.insert(person(payee)))
            .collect()
    }

    pub fn paid(&self, filter: &Filter) -> Vec<Paid> {
        let mut people: BTreeMap<String, Person> = BTreeMap::new();
        for (_, Kept { line, .. }) in self.entered(filter) {
            let Amount::Money(money) = line.amount else {
                continue;
            };
            let sum = people.entry(person(&line.payee)).or_insert(Person {
                name: "",
                paid: Money::default(),
                credit: Money::default(),
                lines: 0,
                by_heading: BTreeMap::new(),
            });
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
            .filter_map(|(who, sum)| {
                let (heading, _) = (sum.by_heading.iter())
                    .min_by_key(|(_, money)| std::cmp::Reverse(money.cents()))?;
                Some(Paid {
                    person: who,
                    name: sum.name.to_owned(),
                    paid: sum.paid,
                    credit: sum.credit,
                    lines: sum.lines,
                    heading: *heading,
                })
            })
            .collect();
        rows.sort_by(|a, b| {
            (b.money().cents())
                .cmp(&a.money().cents())
                .then_with(|| a.name.cmp(&b.name))
        });
        rows
    }

    fn change(&mut self, action: Action) -> Result<Applied, ActionError> {
        match action {
            Action::AddHouse(house) => {
                let id = HouseId(self.take_id());
                let house = House {
                    name: house.name.trim().to_owned(),
                    town: house.town.trim().to_owned(),
                };
                self.houses.insert(id, house);
                Ok(Applied::HouseAdded(id))
            }
            Action::OpenHouse(id) => {
                if !self.houses.contains_key(&id) {
                    return Err(ActionError::NoSuchHouse(id));
                }
                Ok(Applied::HouseOpened(id))
            }
            Action::AddHeading(heading) => {
                let id = HeadingId(self.take_id());
                self.headings.insert(id, trimmed(heading));
                Ok(Applied::HeadingAdded(id))
            }
            Action::EditHeading(id, heading) => {
                let slot = self
                    .headings
                    .get_mut(&id)
                    .ok_or(ActionError::NoSuchHeading(id))?;
                *slot = trimmed(heading);
                Ok(Applied::HeadingEdited(id))
            }
            Action::AddTag(tag) => {
                let id = TagId(self.take_id());
                self.tags.insert(id, tag.trimmed());
                Ok(Applied::TagAdded(id))
            }
            Action::EditTag(id, tag) => {
                let slot = self.tags.get_mut(&id).ok_or(ActionError::NoSuchTag(id))?;
                *slot = tag.trimmed();
                Ok(Applied::TagEdited(id))
            }
            Action::DeleteTag(id) => {
                self.tags.remove(&id).ok_or(ActionError::NoSuchTag(id))?;
                for kept in self.lines.values_mut() {
                    kept.line.tags.remove(&id);
                }
                Ok(Applied::TagDeleted(id))
            }
            Action::AddLine { line, added } => {
                let id = LineId(self.take_id());
                self.lines.insert(id, Kept { line, added });
                Ok(Applied::LineAdded(id))
            }
            Action::EditLine(id, line) => {
                let kept = self.lines.get_mut(&id).ok_or(ActionError::NoSuchLine(id))?;
                kept.line = line;
                Ok(Applied::LineEdited(id))
            }
            Action::DeleteLine(id) => {
                self.lines.remove(&id).ok_or(ActionError::NoSuchLine(id))?;
                Ok(Applied::LineDeleted(id))
            }
        }
    }

    fn take_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }
}

impl Default for Ledger {
    fn default() -> Ledger {
        Ledger {
            next_id: 1,
            headings: BTreeMap::new(),
            tags: BTreeMap::new(),
            houses: BTreeMap::new(),
            lines: BTreeMap::new(),
        }
    }
}

fn blank(name: &str) -> bool {
    name.trim().is_empty()
}

fn trimmed(heading: Heading) -> Heading {
    Heading {
        name: heading.name.trim().to_owned(),
        ..heading
    }
}

pub fn person(name: &str) -> String {
    name.split_whitespace()
        .map(filter::folded)
        .collect::<Vec<_>>()
        .join(" ")
}

impl HouseId {
    pub fn number(self) -> u64 {
        self.0
    }
}

impl HeadingId {
    pub fn number(self) -> u64 {
        self.0
    }
}

impl TagId {
    pub fn number(self) -> u64 {
        self.0
    }
}

impl LineId {
    pub fn number(self) -> u64 {
        self.0
    }
}

impl fmt::Display for HouseId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "house {}", self.0)
    }
}

impl fmt::Display for HeadingId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "heading {}", self.0)
    }
}

impl fmt::Display for TagId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "tag {}", self.0)
    }
}

impl fmt::Display for LineId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}", self.0)
    }
}

#[cfg(test)]
mod tests;
