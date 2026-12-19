use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

mod date;
mod heading;
mod money;

pub use date::{Date, DateError, When};
pub use heading::Heading;
pub use money::{Money, MoneyError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HouseId(u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LineId(u64);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub heading: Heading,
    pub amount: Money,
    pub payee: String,
    pub when: When,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct House {
    pub name: String,
    pub town: String,
    opened: u64,
    pub lines: BTreeMap<LineId, Line>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Unchecked")]
pub struct Ledger {
    next_id: u64,
    houses: BTreeMap<HouseId, House>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    AddHouse { name: String, town: String },
    OpenHouse(HouseId),
    AddLine { house: HouseId, line: Line },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    HouseAdded(HouseId),
    HouseOpened(HouseId),
    LineAdded(LineId),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ActionError {
    #[error("a house needs a name")]
    BlankHouseName,
    #[error("{0} is not in the book")]
    UnknownHouse(HouseId),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LedgerError {
    #[error("{0} has no name")]
    BlankHouseName(HouseId),
    #[error("id {id} is not below the next id {next}")]
    IdNotBelowNext { id: u64, next: u64 },
    #[error("{0} appears more than once")]
    DuplicateLineId(LineId),
    #[error("two houses were opened at the same moment {0}")]
    DuplicateOpened(u64),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Filter {
    pub house: Option<HouseId>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Totals {
    by_heading: [Money; Heading::ALL.len()],
}

impl Ledger {
    pub fn apply(&mut self, action: Action) -> Result<Applied, ActionError> {
        match action {
            Action::AddHouse { name, town } => {
                let name = name.trim();
                if name.is_empty() {
                    return Err(ActionError::BlankHouseName);
                }
                let id = HouseId(self.take_id());
                let house = House {
                    name: name.to_owned(),
                    town: town.trim().to_owned(),
                    opened: self.next_opened(),
                    lines: BTreeMap::new(),
                };
                self.houses.insert(id, house);
                Ok(Applied::HouseAdded(id))
            }
            Action::OpenHouse(id) => {
                let opened = self.next_opened();
                let house = self
                    .houses
                    .get_mut(&id)
                    .ok_or(ActionError::UnknownHouse(id))?;
                house.opened = opened;
                Ok(Applied::HouseOpened(id))
            }
            Action::AddLine { house, line } => {
                let id = LineId(self.next_id);
                self.houses
                    .get_mut(&house)
                    .ok_or(ActionError::UnknownHouse(house))?
                    .lines
                    .insert(id, line);
                self.next_id += 1;
                Ok(Applied::LineAdded(id))
            }
        }
    }

    pub fn houses_by_recency(&self) -> Vec<(HouseId, &House)> {
        let mut houses: Vec<(HouseId, &House)> =
            self.houses.iter().map(|(id, house)| (*id, house)).collect();
        houses.sort_by_key(|(_, house)| Reverse(house.opened));
        houses
    }

    pub fn house(&self, id: HouseId) -> Option<&House> {
        self.houses.get(&id)
    }

    pub fn lines<'a>(
        &'a self,
        filter: &'a Filter,
    ) -> impl Iterator<Item = (HouseId, LineId, &'a Line)> + 'a {
        self.houses
            .iter()
            .filter(|(id, _)| filter.house.is_none_or(|wanted| wanted == **id))
            .flat_map(|(house, h)| h.lines.iter().map(|(id, line)| (*house, *id, line)))
    }

    pub fn totals(&self, filter: &Filter) -> Totals {
        let mut totals = Totals::default();
        for (_, _, line) in self.lines(filter) {
            let slot = &mut totals.by_heading[line.heading.index()];
            *slot = *slot + line.amount;
        }
        totals
    }

    fn take_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    fn next_opened(&self) -> u64 {
        self.houses
            .values()
            .map(|house| house.opened)
            .max()
            .map_or(1, |latest| latest + 1)
    }
}

impl Default for Ledger {
    fn default() -> Ledger {
        Ledger {
            next_id: 1,
            houses: BTreeMap::new(),
        }
    }
}

impl Filter {
    pub fn house(id: HouseId) -> Filter {
        Filter { house: Some(id) }
    }
}

impl Totals {
    pub fn heading(&self, heading: Heading) -> Money {
        self.by_heading[heading.index()]
    }

    pub fn basis(&self) -> Money {
        self.by_heading.iter().copied().sum()
    }
}

#[derive(Deserialize)]
struct Unchecked {
    next_id: u64,
    houses: BTreeMap<HouseId, House>,
}

impl TryFrom<Unchecked> for Ledger {
    type Error = LedgerError;

    fn try_from(raw: Unchecked) -> Result<Ledger, LedgerError> {
        let next = raw.next_id;
        let below_next = |id: u64| {
            if id >= next {
                return Err(LedgerError::IdNotBelowNext { id, next });
            }
            Ok(())
        };
        let mut lines = BTreeSet::new();
        let mut opened = BTreeSet::new();
        for (id, house) in &raw.houses {
            below_next(id.0)?;
            if house.name.trim().is_empty() {
                return Err(LedgerError::BlankHouseName(*id));
            }
            if !opened.insert(house.opened) {
                return Err(LedgerError::DuplicateOpened(house.opened));
            }
            for line in house.lines.keys() {
                below_next(line.0)?;
                if !lines.insert(*line) {
                    return Err(LedgerError::DuplicateLineId(*line));
                }
            }
        }
        Ok(Ledger {
            next_id: raw.next_id,
            houses: raw.houses,
        })
    }
}

impl fmt::Display for HouseId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "house {}", self.0)
    }
}

impl fmt::Display for LineId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}", self.0)
    }
}

#[cfg(test)]
mod tests;
