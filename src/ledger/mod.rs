use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

mod amount;
mod date;
mod decimal;
mod filter;
mod heading;
mod ids;
mod money;
mod paid;
mod split;
mod tag;
mod totals;

pub use amount::{Amount, Miles, MilesError, Rate, RateError, Trip};
pub use date::{Date, DateError, TypedDateError};
pub use filter::{Filter, Join, Tagged, Wanted};
pub use heading::{Colour, Drawing, Heading};
pub use ids::{HeadingId, HouseId, LineId, TagId};
pub use money::{Money, MoneyError};
pub use paid::{Paid, Recipients, Rest, person};
pub use split::{Share, Split};
pub use tag::Tag;
pub use totals::{Subtotal, Totals};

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

impl House {
    pub fn tidied(self) -> House {
        House {
            name: self.name.trim().to_owned(),
            town: self.town.trim().to_owned(),
        }
    }
}

impl Line {
    pub fn tidied(self) -> Line {
        Line {
            payee: self.payee.trim().to_owned(),
            note: self.note.trim().to_owned(),
            ..self
        }
    }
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
    AddHeading(Heading),
    EditHeading(HeadingId, Heading),
    AddTag(Tag),
    EditTag(TagId, Tag),
    DeleteTag(TagId),
    AddLine { line: Line, added: Date },
    EditLine(LineId, Line),
    DeleteLine(LineId),
    RenamePayee { from: String, to: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    HouseAdded(HouseId),
    HeadingAdded(HeadingId),
    HeadingEdited(HeadingId),
    TagAdded(TagId),
    TagEdited(TagId),
    TagDeleted(TagId),
    LineAdded(LineId),
    LineEdited(LineId),
    LineDeleted(LineId),
    PayeeRenamed { lines: usize },
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("{0} is not in the book")]
    NoSuchHeading(HeadingId),
    #[error("{0} is not in the book")]
    NoSuchTag(TagId),
    #[error("{0} is not in the book")]
    NoSuchLine(LineId),
    #[error("no line in the book names {0}")]
    NoSuchPayee(String),
    #[error("a payee needs a name")]
    BlankPayee,
    #[error("a line needs an amount that is not zero")]
    ZeroAmount,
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
        if let Some(id) = (self.houses.iter()).find_map(|(id, h)| blank(&h.name).then_some(*id)) {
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

    pub fn day_added(&self, id: LineId) -> Option<Date> {
        self.lines.get(&id).map(|kept| kept.added)
    }

    pub fn lines<'a>(
        &'a self,
        filter: &Filter,
    ) -> impl Iterator<Item = (LineId, &'a Line)> + use<'a> {
        let mut found: Vec<(LineId, &Kept)> = self.entered(filter).collect();
        found.sort_by_key(|(id, kept)| (kept.day(), *id));
        found.into_iter().map(|(id, kept)| (id, &kept.line))
    }

    pub fn any(&self, filter: &Filter) -> bool {
        self.entered(filter).next().is_some()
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
        self.lines
            .iter()
            .filter(move |(_, kept)| {
                let line = &kept.line;
                house.is_none_or(|house| house == line.house)
                    && heading.is_none_or(|heading| heading == line.heading)
                    && payee.as_ref().is_none_or(|who| *who == person(&line.payee))
                    && tagged.allows(&line.tags)
                    && self.says(kept, &words)
            })
            .map(|(id, kept)| (*id, kept))
    }

    fn says(&self, kept: &Kept, words: &str) -> bool {
        if words.trim().is_empty() {
            return true;
        }
        let line = &kept.line;
        let amount = line.amount.to_string();
        let day = line.date.map(|date| date.to_string()).unwrap_or_default();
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
        Totals::of(self.entered(filter).map(|(_, kept)| &kept.line))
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

    pub fn last_mileage(&self) -> Option<&Line> {
        (self.lines.values().rev())
            .map(|kept| &kept.line)
            .find(|line| line.amount.is_mileage())
    }

    pub fn last_rate(&self) -> Option<Rate> {
        (self.lines.values().rev()).find_map(|kept| match kept.line.amount {
            Amount::Miles(trip) if !trip.rate.is_none() => Some(trip.rate),
            Amount::Miles(_) | Amount::Money(_) | Amount::Mileage(_) => None,
        })
    }

    pub fn paid(&self, filter: &Filter) -> Vec<Paid> {
        paid::by_person(self.entered(filter).map(|(_, kept)| &kept.line))
    }

    pub fn recipients(&self, filter: &Filter, room: usize) -> Recipients {
        Recipients::of(self.paid(filter), room)
    }

    pub fn payments(&self, filter: &Filter) -> Vec<(Money, &Line)> {
        self.lines(filter)
            .map(|(_, line)| (line.amount.money(), line))
            .filter(|(money, _)| money.is_expense())
            .collect()
    }

    fn change(&mut self, action: Action) -> Result<Applied, ActionError> {
        match action {
            Action::AddHouse(house) => {
                let id = HouseId(self.take_id());
                self.houses.insert(id, house.tidied());
                Ok(Applied::HouseAdded(id))
            }
            Action::AddHeading(heading) => {
                let id = HeadingId(self.take_id());
                self.headings.insert(id, heading.tidied());
                Ok(Applied::HeadingAdded(id))
            }
            Action::EditHeading(id, heading) => {
                let slot = self
                    .headings
                    .get_mut(&id)
                    .ok_or(ActionError::NoSuchHeading(id))?;
                *slot = heading.tidied();
                Ok(Applied::HeadingEdited(id))
            }
            Action::AddTag(tag) => {
                let id = TagId(self.take_id());
                self.tags.insert(id, tag.tidied());
                Ok(Applied::TagAdded(id))
            }
            Action::EditTag(id, tag) => {
                let slot = self.tags.get_mut(&id).ok_or(ActionError::NoSuchTag(id))?;
                *slot = tag.tidied();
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
                let line = line.worth_keeping()?;
                self.lines.insert(id, Kept { line, added });
                Ok(Applied::LineAdded(id))
            }
            Action::EditLine(id, line) => {
                let kept = self.lines.get_mut(&id).ok_or(ActionError::NoSuchLine(id))?;
                kept.line = line.worth_keeping()?;
                Ok(Applied::LineEdited(id))
            }
            Action::DeleteLine(id) => {
                self.lines.remove(&id).ok_or(ActionError::NoSuchLine(id))?;
                Ok(Applied::LineDeleted(id))
            }
            Action::RenamePayee { from, to } => {
                let (who, to) = (person(&from), to.trim());
                if who.is_empty() || blank(to) {
                    return Err(ActionError::BlankPayee);
                }
                let mut lines = 0;
                for kept in self.lines.values_mut() {
                    if person(&kept.line.payee) == who {
                        kept.line.payee = to.to_owned();
                        lines += 1;
                    }
                }
                match lines {
                    0 => Err(ActionError::NoSuchPayee(from)),
                    lines => Ok(Applied::PayeeRenamed { lines }),
                }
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

impl Line {
    fn worth_keeping(self) -> Result<Line, ActionError> {
        match self.amount.is_nothing() {
            true => Err(ActionError::ZeroAmount),
            false => Ok(self.tidied()),
        }
    }
}

pub fn blank(name: &str) -> bool {
    name.trim().is_empty()
}

#[cfg(test)]
mod tests;
