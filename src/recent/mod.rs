use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::ledger::{Applied, House, HouseId, Ledger};

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Recent(Vec<HouseId>);

impl Recent {
    pub fn note(&mut self, applied: Applied) -> bool {
        let id = match applied {
            Applied::HouseAdded(id) | Applied::HouseOpened(id) => id,
            Applied::HeadingAdded(_)
            | Applied::HeadingEdited(_)
            | Applied::TagAdded(_)
            | Applied::TagEdited(_)
            | Applied::TagDeleted(_)
            | Applied::LineAdded(_)
            | Applied::LineEdited(_)
            | Applied::LineDeleted(_) => {
                return false;
            }
        };
        if self.0.first() == Some(&id) {
            return false;
        }
        self.0.retain(|house| *house != id);
        self.0.insert(0, id);
        true
    }

    pub fn houses<'a>(&self, ledger: &'a Ledger) -> Vec<(HouseId, &'a House)> {
        let opened = self
            .0
            .iter()
            .filter_map(|id| ledger.house(*id).map(|house| (*id, house)));
        let mut seen = BTreeSet::new();
        opened
            .chain(ledger.houses().rev())
            .filter(|(id, _)| seen.insert(*id))
            .collect()
    }
}
