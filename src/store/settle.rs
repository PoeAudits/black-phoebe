use std::fs;
use std::io;
use std::path::Path;

use super::{SaveError, Store, write};
use crate::ledger::{Action, ActionError, Amount, Applied, Date, Ledger, Line, LineId, person};
use crate::sorting::{Answer, NewLine, Place, Reply, ReplyError, Sorting};

pub const SORTING: &str = "to-sort-out.json";
pub const PICTURES: &str = "to-sort-out";

#[derive(Debug, thiserror::Error)]
pub enum SettleError {
    #[error(transparent)]
    Reply(#[from] ReplyError),
    #[error("no house in the book is named {0}")]
    NoSuchHouse(String),
    #[error("no heading in the book is named {0}")]
    NoSuchHeading(String),
    #[error(transparent)]
    Rejected(#[from] ActionError),
    #[error("the answer was not saved: {0}")]
    NotSaved(#[from] SaveError),
}

impl Store {
    pub fn sorting(&self) -> Option<&Sorting> {
        self.sorting.as_ref()
    }

    pub fn picture(&self, file: &str) -> io::Result<Vec<u8>> {
        let name = Path::new(file).file_name().unwrap_or_default();
        fs::read(self.dir.join(PICTURES).join(name))
    }

    pub fn settle(&mut self, place: Place, reply: Reply, added: Date) -> Result<(), SettleError> {
        let sorting = self.sorting.as_ref().ok_or(ReplyError::NoSuchQuestion)?;
        let item = sorting.item(place).ok_or(ReplyError::NoSuchQuestion)?;
        let new_lines = item.new_lines(&reply)?;
        let earlier = item.answer.iter().flat_map(|answer| &answer.lines);
        let mut ledger = without(&self.ledger, earlier)?;
        let mut lines = Vec::new();
        for new in new_lines {
            let line = placed(&ledger, new)?;
            let (next, applied) = ledger.applied(Action::AddLine { line, added })?;
            ledger = next;
            if let Applied::LineAdded(id) = applied {
                lines.push(id);
            }
        }
        let next = sorting.answered(place, Some(Answer { reply, lines }));
        self.keep_both(ledger, next.ok_or(ReplyError::NoSuchQuestion)?)
    }

    pub fn reopen(&mut self, place: Place) -> Result<(), SettleError> {
        let sorting = self.sorting.as_ref().ok_or(ReplyError::NoSuchQuestion)?;
        let item = sorting.item(place).ok_or(ReplyError::NoSuchQuestion)?;
        let earlier = item.answer.iter().flat_map(|answer| &answer.lines);
        let ledger = without(&self.ledger, earlier)?;
        let next = sorting.answered(place, None);
        self.keep_both(ledger, next.ok_or(ReplyError::NoSuchQuestion)?)
    }

    pub fn take_apart(&mut self, place: Place) -> Result<(), SettleError> {
        let sorting = self.sorting.as_ref().ok_or(ReplyError::NoSuchQuestion)?;
        let next = sorting.parted(place).ok_or(ReplyError::NoSuchQuestion)?;
        self.keep_both(self.ledger.clone(), next)
    }

    fn keep_both(&mut self, ledger: Ledger, sorting: Sorting) -> Result<(), SettleError> {
        let text = serde_json::to_string_pretty(&sorting).map_err(SaveError::Encode)?;
        let before = self.ledger.clone();
        let changed = ledger != before;
        if changed {
            self.save(ledger)?;
        }
        if let Err(error) = write(&self.dir, SORTING, &text) {
            if changed {
                self.save(before)?;
            }
            return Err(error.into());
        }
        self.sorting = Some(sorting);
        Ok(())
    }
}

fn without<'a>(
    ledger: &Ledger,
    lines: impl Iterator<Item = &'a LineId>,
) -> Result<Ledger, ActionError> {
    let mut ledger = ledger.clone();
    for id in lines {
        if ledger.line(*id).is_some() {
            ledger = ledger.applied(Action::DeleteLine(*id))?.0;
        }
    }
    Ok(ledger)
}

fn placed(ledger: &Ledger, new: NewLine) -> Result<Line, SettleError> {
    let same = |a: &str, b: &str| person(a) == person(b);
    let house = ledger.houses().find(|(_, h)| same(&h.name, &new.house));
    let heading = ledger.headings().find(|(_, h)| same(&h.name, &new.heading));
    Ok(Line {
        house: house.ok_or(SettleError::NoSuchHouse(new.house))?.0,
        heading: heading.ok_or(SettleError::NoSuchHeading(new.heading))?.0,
        amount: Amount::Money(new.money),
        payee: new.payee,
        date: None,
        note: new.note,
        tags: ledger
            .tags()
            .filter(|(_, tag)| new.tags.iter().any(|name| same(name, &tag.name)))
            .map(|(id, _)| id)
            .collect(),
    })
}

pub(super) fn read(dir: &Path) -> io::Result<Option<Sorting>> {
    match fs::read(dir.join(SORTING)) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
