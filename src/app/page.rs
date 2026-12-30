use super::draft::{Draft, HeadingDraft, HouseDraft, LineDraft, TagDraft};
use crate::ledger::{HeadingId, HouseId, LineId, TagId};

pub(super) enum Page {
    Houses,
    AddHouse(Box<HouseForm>),
    Book(BookPage),
    Lines(LinesPage),
    Line(Box<LineForm>),
    Heading(Box<HeadingForm>),
    Tags(Box<LineForm>),
    Tag(Box<TagForm>),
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

pub(super) type HouseForm = Form<HouseDraft, ()>;
pub(super) type LineForm = Form<LineDraft, LineTarget>;
pub(super) type HeadingForm = Form<HeadingDraft, HeadingTarget>;
pub(super) type TagForm = Form<TagDraft, TagTarget>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LineTarget {
    New,
    Stored { id: LineId, from: Back },
}

pub(super) enum HeadingTarget {
    New { line: Box<LineForm> },
    Stored { id: HeadingId, house: HouseId },
}

pub(super) enum TagTarget {
    New { line: Box<LineForm> },
    ToHighlight { house: HouseId },
    Stored { id: TagId, line: Box<LineForm> },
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

pub(super) struct Form<D: Draft, T> {
    pub(super) draft: D,
    pub(super) target: T,
    pub(super) ask: Ask,
    pub(super) tried: bool,
    start: D::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ask {
    Nothing,
    Delete,
    Leave(Exit),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Exit {
    Page,
    Window,
}

pub(super) trait Editing {
    fn changed(&self) -> bool;
    fn ask(&mut self, ask: Ask);
}

impl<D: Draft, T> Form<D, T> {
    pub(super) fn new(draft: D, target: T) -> Box<Form<D, T>> {
        Box::new(Form {
            start: draft.value(),
            draft,
            target,
            ask: Ask::Nothing,
            tried: false,
        })
    }
}

impl<D: Draft, T> Editing for Form<D, T> {
    fn changed(&self) -> bool {
        self.draft.value() != self.start
    }

    fn ask(&mut self, ask: Ask) {
        self.ask = ask;
    }
}

impl LineForm {
    pub(super) fn forget_tag(&mut self, tag: TagId) {
        self.draft.tags.remove(&tag);
        self.start.tags.remove(&tag);
    }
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
            Page::Tag(form) => Some(form.as_mut()),
            Page::Houses | Page::Book(_) | Page::Lines(_) | Page::Tags(_) => None,
        }
    }

    pub(super) fn covers_line(&self) -> bool {
        match self {
            Page::Tags(_) => true,
            Page::Heading(form) => matches!(form.target, HeadingTarget::New { .. }),
            Page::Tag(form) => match form.target {
                TagTarget::New { .. } | TagTarget::Stored { .. } => true,
                TagTarget::ToHighlight { .. } => false,
            },
            Page::Houses | Page::AddHouse(_) | Page::Book(_) | Page::Lines(_) | Page::Line(_) => {
                false
            }
        }
    }
}
