use super::draft::{HeadingDraft, HouseDraft, LineDraft};
use super::opening::{Clock, Opened, Opener, calendar};
use super::words;
use crate::ledger::{Action, Applied, Date, Heading, HeadingId, House, HouseId, Line, LineId};
use crate::store::Store;

pub struct State {
    pub(super) book: Opened,
    opener: Opener,
    pub(super) page: Page,
    pub(super) line: LineDraft,
    pub(super) heading: HeadingDraft,
    pub(super) house: HouseDraft,
    pub(super) notice: Option<String>,
    pub(super) done: Option<String>,
    pub(super) clock: Clock,
    pub(super) sheet: usize,
    pub(super) reveal: Option<LineId>,
    pub(super) payees: Payees,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Payees {
    Chart,
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Page {
    Houses,
    AddHouse,
    Book {
        house: HouseId,
        open: Option<HeadingId>,
    },
    Line {
        house: HouseId,
        form: Form,
    },
    AddHeading {
        house: HouseId,
        form: Form,
    },
    Lines {
        house: HouseId,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    Add { ask: Ask },
    Edit { line: LineId, from: Back, ask: Ask },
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

impl State {
    pub(super) fn new(opener: Opener) -> State {
        State::opened(opener.open(), opener)
    }

    pub(super) fn opened(book: Opened, opener: Opener) -> State {
        State {
            book,
            opener,
            page: Page::Houses,
            line: LineDraft::default(),
            heading: HeadingDraft::default(),
            house: HouseDraft::default(),
            notice: None,
            done: None,
            clock: calendar,
            sheet: 0,
            reveal: None,
            payees: Payees::Chart,
        }
    }

    pub(super) fn today(&self) -> Option<Date> {
        (self.clock)()
    }

    pub(super) fn store(&self) -> Option<&Store> {
        match &self.book {
            Opened::Ready(book) => Some(&book.store),
            Opened::Failed(_) => None,
        }
    }

    fn apply(&mut self, action: Action) -> Option<Applied> {
        let Opened::Ready(book) = &mut self.book else {
            return None;
        };
        match book.store.apply(action) {
            Ok(applied) => {
                self.notice = None;
                Some(applied)
            }
            Err(error) => {
                self.notice = Some(words::apply_problem(&error));
                None
            }
        }
    }

    pub(super) fn retry(&mut self) {
        self.book = self.opener.open();
        self.page = Page::Houses;
    }

    pub(super) fn show_houses(&mut self) {
        self.notice = None;
        self.page = Page::Houses;
    }

    pub(super) fn open_house(&mut self, house: HouseId) {
        if self.apply(Action::OpenHouse(house)).is_some() {
            self.show_book(house, None);
        }
    }

    pub(super) fn show_book(&mut self, house: HouseId, open: Option<HeadingId>) {
        self.notice = None;
        self.done = None;
        self.sheet = 0;
        self.reveal = None;
        self.payees = Payees::Chart;
        self.page = Page::Book { house, open };
    }

    pub(super) fn show_payees(&mut self, payees: Payees) {
        self.payees = payees;
    }

    pub(super) fn pick_heading(&mut self, house: HouseId, heading: HeadingId) {
        let picked = matches!(self.page, Page::Book { open: Some(open), .. } if open == heading);
        self.show_book(house, (!picked).then_some(heading));
    }

    pub(super) fn show_lines(&mut self, house: HouseId) {
        self.notice = None;
        self.done = None;
        self.reveal = None;
        self.page = Page::Lines { house };
    }

    pub(super) fn turn_sheet(&mut self, to: usize) {
        self.reveal = None;
        self.sheet = to;
    }

    fn return_to(&mut self, from: Back, reveal: Option<LineId>) {
        match from {
            Back::Book { house, open } => self.show_book(house, open),
            Back::Lines { house } => self.show_lines(house),
        }
        self.reveal = reveal;
    }

    pub(super) fn start_edit(&mut self, id: LineId, from: Back) {
        self.done = None;
        let Some(line) = self.store().and_then(|s| s.ledger().line(id)).cloned() else {
            self.notice = Some(words::missing_line());
            return;
        };
        self.notice = None;
        self.line = LineDraft::from_line(&line);
        self.page = Page::Line {
            house: line.house,
            form: Form::Edit {
                line: id,
                from,
                ask: Ask::Nothing,
            },
        };
    }

    pub(super) fn editing(&self) -> Option<(LineId, &Line)> {
        let Page::Line {
            form: Form::Edit { line, .. },
            ..
        } = self.page
        else {
            return None;
        };
        self.store()?
            .ledger()
            .line(line)
            .map(|stored| (line, stored))
    }

    fn unsaved(&self, house: HouseId, form: Form) -> bool {
        match form {
            Form::Add { .. } => self.line.typed(),
            Form::Edit { line, .. } => self
                .store()
                .and_then(|s| s.ledger().line(line))
                .is_some_and(|stored| self.line.line(house).as_ref() != Ok(stored)),
        }
    }

    fn ask(&mut self, asked: Ask) {
        if let Page::Line {
            form: Form::Add { ask } | Form::Edit { ask, .. },
            ..
        } = &mut self.page
        {
            *ask = asked;
        }
    }

    pub(super) fn ask_before_closing(&mut self) -> bool {
        let (Page::Line { house, form } | Page::AddHeading { house, form }) = self.page else {
            return false;
        };
        if !self.unsaved(house, form) {
            return false;
        }
        self.page = Page::Line { house, form };
        self.ask(Ask::Leave(Exit::Window));
        true
    }

    pub(super) fn pick_house(&mut self, picked: HouseId) {
        if let Page::Line { house, .. } = &mut self.page {
            *house = picked;
        }
    }

    pub(super) fn leave(&mut self) {
        match self.page {
            Page::Line { house, form } if self.unsaved(house, form) => {
                self.ask(Ask::Leave(Exit::Page))
            }
            Page::Line { house, form } => self.discard(house, form),
            Page::Houses
            | Page::AddHouse
            | Page::Book { .. }
            | Page::AddHeading { .. }
            | Page::Lines { .. } => {}
        }
    }

    pub(super) fn discard_changes(&mut self) {
        if let Page::Line { house, form } = self.page {
            self.discard(house, form);
        }
    }

    fn discard(&mut self, house: HouseId, form: Form) {
        self.line = LineDraft::default();
        match form {
            Form::Add { .. } => self.show_book(house, None),
            Form::Edit { line, from, .. } => self.return_to(from, Some(line)),
        }
    }

    pub(super) fn keep_editing(&mut self) {
        self.ask(Ask::Nothing);
    }

    pub(super) fn ask_delete(&mut self) {
        self.ask(Ask::Delete);
    }

    pub(super) fn delete_line(&mut self) {
        let Page::Line {
            form: Form::Edit { from, .. },
            ..
        } = self.page
        else {
            return;
        };
        let Some((id, stored)) = self.editing().map(|(id, line)| (id, line.clone())) else {
            self.notice = Some(words::missing_line());
            return;
        };
        if self.apply(Action::DeleteLine(id)).is_some() {
            self.line = LineDraft::default();
            self.return_to(from, None);
            self.done = Some(words::deleted(&stored));
        }
    }

    pub(super) fn start_house(&mut self) {
        self.notice = None;
        self.house = HouseDraft::default();
        self.house.name.focused = true;
        self.page = Page::AddHouse;
    }

    pub(super) fn save_house(&mut self) {
        self.house.tried = true;
        if self.house.name.text.trim().is_empty() {
            return;
        }
        let house = House {
            name: self.house.name.text.clone(),
            town: self.house.town.text.clone(),
        };
        if let Some(Applied::HouseAdded(id)) = self.apply(Action::AddHouse(house)) {
            self.house = HouseDraft::default();
            self.open_house(id);
        }
    }

    pub(super) fn start_line(&mut self, house: HouseId) {
        self.notice = None;
        self.done = None;
        self.line = LineDraft::default();
        self.line.amount.focused = true;
        self.page = Page::Line {
            house,
            form: Form::Add { ask: Ask::Nothing },
        };
    }

    pub(super) fn back_to_line(&mut self, house: HouseId, form: Form) {
        self.notice = None;
        self.page = Page::Line { house, form };
    }

    pub(super) fn save_line(&mut self) {
        let Page::Line { house, form } = self.page else {
            return;
        };
        self.line.tried = true;
        let Ok(line) = self.line.line(house) else {
            return;
        };
        let heading = line.heading;
        match form {
            Form::Add { .. } => {
                let Some(added) = self.today() else {
                    self.notice = Some(words::no_today());
                    return;
                };
                if let Some(Applied::LineAdded(id)) = self.apply(Action::AddLine { line, added }) {
                    self.line = LineDraft::default();
                    let open = Some(heading);
                    self.return_to(Back::Book { house, open }, Some(id));
                }
            }
            Form::Edit { line: id, from, .. } => {
                if self.apply(Action::EditLine(id, line)).is_some() {
                    self.line = LineDraft::default();
                    let back = match from {
                        Back::Book { open, .. } => Back::Book {
                            house,
                            open: open.map(|_| heading),
                        },
                        Back::Lines { .. } => Back::Lines { house },
                    };
                    self.return_to(back, Some(id));
                }
            }
        }
    }

    pub(super) fn start_heading(&mut self, house: HouseId, form: Form) {
        self.notice = None;
        self.heading = HeadingDraft::default();
        if let Some(store) = self.store() {
            (self.heading.colour, self.heading.drawing) = store.ledger().unused_look();
        }
        self.heading.name.focused = true;
        self.page = Page::AddHeading { house, form };
    }

    pub(super) fn save_heading(&mut self, house: HouseId, form: Form) {
        self.heading.tried = true;
        if self.heading.name.text.trim().is_empty() {
            return;
        }
        let heading = Heading {
            name: self.heading.name.text.clone(),
            colour: self.heading.colour,
            drawing: self.heading.drawing,
        };
        if let Some(Applied::HeadingAdded(id)) = self.apply(Action::AddHeading(heading)) {
            self.heading = HeadingDraft::default();
            self.line.heading = Some(id);
            self.page = Page::Line { house, form };
        }
    }
}
