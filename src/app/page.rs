use super::add_heading::HeadingDraft;
use super::add_house::HouseDraft;
use super::add_line::LineDraft;
use super::form::{Editing, Form};
use super::payee::PayeeDraft;
use super::sort_out::SortPage;
use super::tags::TagDraft;
use crate::ledger::{HeadingId, HouseId, LineId};

pub(super) enum Page {
    Houses,
    AddHouse(Box<Form<HouseDraft>>),
    Book(BookPage),
    Lines(LinesPage),
    Line(Box<Form<LineDraft>>),
    Heading(Box<Form<HeadingDraft>>),
    Payee(Box<Form<PayeeDraft>>),
    Sort(Box<SortPage>),
    Tags,
    Tag(Box<Form<TagDraft>>),
}

pub(super) struct BookPage {
    pub(super) house: HouseId,
    pub(super) open: Option<HeadingId>,
    pub(super) sheet: usize,
    pub(super) reveal: Option<LineId>,
    pub(super) payees: Payees,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Payees {
    Chart,
    All,
}

pub(super) struct LinesPage {
    pub(super) house: HouseId,
    pub(super) reveal: Option<LineId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Back {
    Book {
        house: HouseId,
        open: Option<HeadingId>,
    },
    Lines {
        house: HouseId,
    },
}

impl Page {
    pub(super) fn book(house: HouseId, open: Option<HeadingId>, reveal: Option<LineId>) -> Page {
        Page::Book(BookPage {
            house,
            open,
            sheet: 0,
            reveal,
            payees: Payees::Chart,
        })
    }

    pub(super) fn form(&mut self) -> Option<&mut dyn Editing> {
        match self {
            Page::AddHouse(form) => Some(form.as_mut()),
            Page::Line(form) => Some(form.as_mut()),
            Page::Heading(form) => Some(form.as_mut()),
            Page::Payee(form) => Some(form.as_mut()),
            Page::Tag(form) => Some(form.as_mut()),
            Page::Sort(page) => Some(page.as_mut()),
            Page::Houses | Page::Book(_) | Page::Lines(_) | Page::Tags => None,
        }
    }

    pub(super) fn changed(&mut self) -> bool {
        self.form().is_some_and(|form| form.changed())
    }
}
