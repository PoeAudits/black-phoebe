use std::fs;
use std::io;
use std::path::Path;

use super::{SaveError, Store, write};
use crate::ledger::{Action, ActionError, Amount, Applied, Date, Ledger, Line, person};
use crate::sorting::{Answer, Item, NewLine, Place, Renaming, Reply, ReplyError, Sorting, Waiting};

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
    #[error("no tag in the book is named {0}")]
    NoSuchTag(String),
    #[error("the lines from the earlier answer were changed in the book")]
    ChangedSince,
    #[error(transparent)]
    Rejected(#[from] ActionError),
    #[error("the answer was not saved: {0}")]
    NotSaved(#[from] SaveError),
}

impl Store {
    pub fn sorting(&self) -> Option<&Sorting> {
        self.sorting.as_ref()
    }

    pub fn waiting(&self, house: Option<&str>) -> Option<Waiting> {
        let in_book = |id| self.ledger.line(id).is_some();
        Some(self.sorting.as_ref()?.waiting(house, in_book))
    }

    pub fn picture(&self, file: &str) -> io::Result<Vec<u8>> {
        let name = Path::new(file).file_name().unwrap_or_default();
        fs::read(self.dir.join(PICTURES).join(name))
    }

    pub fn settle(&mut self, place: Place, reply: Reply, added: Date) -> Result<(), SettleError> {
        let sorting = self.sorting.as_ref().ok_or(ReplyError::NoSuchQuestion)?;
        let item = sorting.item(place).ok_or(ReplyError::NoSuchQuestion)?;
        let new_lines = item.new_lines(&reply)?;
        let mut ledger = without_answer(&self.ledger, item)?;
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

    pub fn can_change(&self, place: Place) -> Result<(), SettleError> {
        let sorting = self.sorting.as_ref().ok_or(ReplyError::NoSuchQuestion)?;
        let item = sorting.item(place).ok_or(ReplyError::NoSuchQuestion)?;
        without_answer(&self.ledger, item).map(|_| ())
    }

    pub fn take_apart(&mut self, place: Place) -> Result<(), SettleError> {
        let sorting = self.sorting.as_ref().ok_or(ReplyError::NoSuchQuestion)?;
        let next = sorting.parted(place).ok_or(ReplyError::NoSuchQuestion)?;
        self.keep_both(self.ledger.clone(), next)
    }

    fn keep_both(&mut self, ledger: Ledger, sorting: Sorting) -> Result<(), SettleError> {
        Ok(self.save_both(ledger, sorting)?)
    }

    pub(super) fn save_both(&mut self, ledger: Ledger, sorting: Sorting) -> Result<(), SaveError> {
        let text =
            |sorting: &Sorting| serde_json::to_string_pretty(sorting).map_err(SaveError::Encode);
        write(&self.dir, SORTING, &text(&sorting)?)?;
        if ledger != self.ledger
            && let Err(error) = self.save(ledger)
        {
            if let Some(before) = &self.sorting {
                write(&self.dir, SORTING, &text(before)?)?;
            }
            return Err(error);
        }
        self.sorting = Some(sorting);
        Ok(())
    }

    pub(super) fn sorting_after(&self, action: &Action) -> Option<Sorting> {
        let sorting = self.sorting.as_ref()?;
        let change = match action {
            Action::EditHeading(id, heading) => Renaming::Heading {
                from: self.ledger.heading(*id)?.name.clone(),
                to: heading.name.clone(),
            },
            Action::EditTag(id, tag) => Renaming::Tag {
                from: self.ledger.tag(*id)?.name.clone(),
                to: Some(tag.name.clone()),
            },
            Action::DeleteTag(id) => Renaming::Tag {
                from: self.ledger.tag(*id)?.name.clone(),
                to: None,
            },
            Action::RenamePayee { from, to } => Renaming::Payee {
                from: from.clone(),
                to: to.trim().to_owned(),
            },
            Action::AddHouse(_)
            | Action::AddHeading(_)
            | Action::AddTag(_)
            | Action::AddLine { .. }
            | Action::EditLine(..)
            | Action::DeleteLine(_) => return None,
        };
        Some(sorting.renamed(&change)).filter(|next| next != sorting)
    }
}

fn without_answer(ledger: &Ledger, item: &Item) -> Result<Ledger, SettleError> {
    let mut next = ledger.clone();
    let Some(answer) = &item.answer else {
        return Ok(next);
    };
    let mut made = item.new_lines(&answer.reply)?.into_iter();
    for id in &answer.lines {
        let made = made.next();
        let Some(line) = ledger.line(*id) else {
            continue;
        };
        let untouched =
            made.is_some_and(|made| placed(ledger, made).is_ok_and(|made| made == *line));
        if !untouched {
            return Err(SettleError::ChangedSince);
        }
        next = next.applied(Action::DeleteLine(*id))?.0;
    }
    Ok(next)
}

fn placed(ledger: &Ledger, new: NewLine) -> Result<Line, SettleError> {
    let same = |a: &str, b: &str| person(a) == person(b);
    let house = ledger.houses().find(|(_, h)| same(&h.name, &new.house));
    let heading = ledger.headings().find(|(_, h)| same(&h.name, &new.heading));
    let tags = (new.tags.iter())
        .map(|name| {
            let tag = ledger.tags().find(|(_, tag)| same(name, &tag.name));
            Ok(tag.ok_or_else(|| SettleError::NoSuchTag(name.clone()))?.0)
        })
        .collect::<Result<_, SettleError>>()?;
    Ok(Line {
        house: house.ok_or(SettleError::NoSuchHouse(new.house))?.0,
        heading: heading.ok_or(SettleError::NoSuchHeading(new.heading))?.0,
        amount: Amount::Money(new.money),
        payee: new.payee,
        date: None,
        note: new.note,
        tags,
    })
}

pub(super) fn read(dir: &Path) -> io::Result<Option<Sorting>> {
    match fs::read(dir.join(SORTING)) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}
