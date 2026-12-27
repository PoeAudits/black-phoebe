use std::collections::BTreeMap;

use super::draft::{HeadingDraft, HouseDraft, LineDraft, TagDraft};
use super::find::{Find, Hand};
use super::opening::{Clock, Opened, Opener, calendar};
use super::words;
use crate::ledger::{
    Action, Applied, Colour, Date, HeadingId, House, HouseId, Line, LineId, TagId,
};
use crate::store::Store;

pub struct State {
    pub(super) book: Opened,
    opener: Opener,
    pub(super) page: Page,
    pub(super) line: LineDraft,
    last_added: BTreeMap<HouseId, HeadingId>,
    pub(super) heading: HeadingDraft,
    pub(super) tag: TagDraft,
    pub(super) house: HouseDraft,
    pub(super) notice: Option<String>,
    pub(super) done: Option<String>,
    pub(super) clock: Clock,
    pub(super) sheet: usize,
    pub(super) reveal: Option<LineId>,
    pub(super) payees: Payees,
    pub(super) find: Find,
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
    Heading {
        house: HouseId,
        form: HeadingForm,
    },
    Tags {
        house: HouseId,
        line: Form,
    },
    Tag {
        house: HouseId,
        form: TagForm,
    },
    Lines {
        house: HouseId,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HeadingForm {
    Add {
        line: Form,
    },
    Edit {
        heading: HeadingId,
        ask: Option<Exit>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TagForm {
    Add { line: Form },
    AddToHighlight,
    Edit { line: Form, tag: TagId, ask: Ask },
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
            last_added: BTreeMap::new(),
            heading: HeadingDraft::default(),
            tag: TagDraft::new(Colour::Yellow),
            house: HouseDraft::default(),
            notice: None,
            done: None,
            clock: calendar,
            sheet: 0,
            reveal: None,
            payees: Payees::Chart,
            find: Find::default(),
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
        self.find = Find::default();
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
        self.find.put_down();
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
        self.find.enter(house);
        self.page = Page::Lines { house };
    }

    pub(super) fn highlight_line(&mut self, id: LineId) {
        let Hand::Highlighting { tag, .. } = self.find.hand else {
            return;
        };
        let Some(mut line) = self.store().and_then(|s| s.ledger().line(id)).cloned() else {
            self.notice = Some(words::missing_line());
            return;
        };
        if !line.tags.remove(&tag) {
            line.tags.insert(tag);
        }
        self.find.keep(id);
        self.apply(Action::EditLine(id, line));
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
        if let Back::Lines { .. } = from {
            self.find.hold_place();
        }
        self.line = LineDraft::from_line(&line);
        self.line.focus_amount();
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

    fn unsaved_line(&self, house: HouseId, form: Form) -> bool {
        match form {
            Form::Add { .. } => self.line.typed(),
            Form::Edit { line, .. } => self
                .store()
                .and_then(|s| s.ledger().line(line))
                .is_some_and(|stored| self.line.line(house).as_ref() != Ok(stored)),
        }
    }

    fn unsaved(&self) -> bool {
        match self.page {
            Page::Line { house, form } => self.unsaved_line(house, form),
            Page::Heading {
                form: HeadingForm::Edit { heading, .. },
                ..
            } => self
                .store()
                .and_then(|s| s.ledger().heading(heading))
                .is_some_and(|stored| self.heading.heading().as_ref() != Some(stored)),
            Page::Tag {
                form: TagForm::Edit { tag, .. },
                ..
            } => self
                .store()
                .and_then(|s| s.ledger().tag(tag))
                .is_some_and(|stored| self.tag.tag() != *stored),
            Page::Heading {
                form: HeadingForm::Add { .. },
                ..
            }
            | Page::Tag {
                form: TagForm::Add { .. } | TagForm::AddToHighlight,
                ..
            }
            | Page::Tags { .. }
            | Page::Houses
            | Page::AddHouse
            | Page::Book { .. }
            | Page::Lines { .. } => false,
        }
    }

    fn line_behind(&self) -> Option<(HouseId, Form)> {
        match self.page {
            Page::Heading {
                house,
                form: HeadingForm::Add { line },
            }
            | Page::Tags { house, line }
            | Page::Tag {
                house,
                form: TagForm::Add { line } | TagForm::Edit { line, .. },
            } => Some((house, line)),
            Page::Tag {
                form: TagForm::AddToHighlight,
                ..
            }
            | Page::Heading {
                form: HeadingForm::Edit { .. },
                ..
            }
            | Page::Line { .. }
            | Page::Houses
            | Page::AddHouse
            | Page::Book { .. }
            | Page::Lines { .. } => None,
        }
    }

    fn ask(&mut self, asked: Ask) {
        if let Page::Line {
            form: Form::Add { ask } | Form::Edit { ask, .. },
            ..
        }
        | Page::Tag {
            form: TagForm::Edit { ask, .. },
            ..
        } = &mut self.page
        {
            *ask = asked;
        }
    }

    fn ask_to_leave(&mut self, exit: Option<Exit>) {
        if let Page::Heading {
            form: HeadingForm::Edit { ask, .. },
            ..
        } = &mut self.page
        {
            *ask = exit;
        }
        self.ask(exit.map_or(Ask::Nothing, Ask::Leave));
    }

    pub(super) fn ask_before_closing(&mut self) -> bool {
        if !self.unsaved() {
            let Some((house, form)) = self
                .line_behind()
                .filter(|&(house, form)| self.unsaved_line(house, form))
            else {
                return false;
            };
            self.page = Page::Line { house, form };
        }
        self.ask_to_leave(Some(Exit::Window));
        true
    }

    pub(super) fn pick_house(&mut self, picked: HouseId) {
        if let Page::Line { house, .. } = &mut self.page {
            *house = picked;
        }
    }

    pub(super) fn leave(&mut self) {
        if self.unsaved() {
            self.ask_to_leave(Some(Exit::Page));
            return;
        }
        self.discard_changes();
    }

    pub(super) fn discard_changes(&mut self) {
        match self.page {
            Page::Line { house, form } => {
                self.line = LineDraft::default();
                match form {
                    Form::Add { .. } => self.show_book(house, None),
                    Form::Edit { line, from, .. } => self.return_to(from, Some(line)),
                }
            }
            Page::Heading { house, form } => {
                self.heading = HeadingDraft::default();
                match form {
                    HeadingForm::Add { line } => self.back_to_line(house, line),
                    HeadingForm::Edit { heading, .. } => self.show_book(house, Some(heading)),
                }
            }
            Page::Tags { house, line } => self.back_to_line(house, line),
            Page::Tag { house, form } => match form {
                TagForm::Add { line } => self.back_to_line(house, line),
                TagForm::AddToHighlight => self.show_lines(house),
                TagForm::Edit { line, .. } => self.show_tags(house, line),
            },
            Page::Houses | Page::AddHouse | Page::Book { .. } | Page::Lines { .. } => {}
        }
    }

    pub(super) fn keep_editing(&mut self) {
        self.ask_to_leave(None);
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
        let open = match self.page {
            Page::Book { open, .. } => open,
            Page::Houses
            | Page::AddHouse
            | Page::Line { .. }
            | Page::Heading { .. }
            | Page::Tags { .. }
            | Page::Tag { .. }
            | Page::Lines { .. } => None,
        };
        self.line = LineDraft::offering(open.or_else(|| self.last_added.get(&house).copied()));
        self.line.focus_amount();
        self.page = Page::Line {
            house,
            form: Form::Add { ask: Ask::Nothing },
        };
    }

    fn back_to_line(&mut self, house: HouseId, form: Form) {
        self.notice = None;
        self.done = None;
        self.page = Page::Line { house, form };
    }

    pub(super) fn save_line(&mut self) {
        let Page::Line { house, form } = self.page else {
            return;
        };
        self.line.tried = true;
        self.done = None;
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
                    self.last_added.insert(house, heading);
                    let open = Some(heading);
                    self.return_to(Back::Book { house, open }, Some(id));
                }
            }
            Form::Edit { line: id, from, .. } => {
                if self.apply(Action::EditLine(id, line.clone())).is_none() {
                    return;
                }
                self.line = LineDraft::default();
                match from {
                    Back::Book { open, .. } => {
                        self.return_to(
                            Back::Book {
                                house,
                                open: open.map(|_| heading),
                            },
                            Some(id),
                        );
                    }
                    Back::Lines { house: listed } if listed == house => {
                        self.return_to(from, Some(id));
                    }
                    Back::Lines { .. } => {
                        self.return_to(from, None);
                        self.done = self
                            .store()
                            .and_then(|s| s.ledger().house(house))
                            .map(|to| words::moved(&line, &to.name));
                    }
                }
            }
        }
    }

    pub(super) fn start_heading(&mut self, house: HouseId, line: Form) {
        self.notice = None;
        self.heading = HeadingDraft::default();
        if let Some(store) = self.store() {
            (self.heading.colour, self.heading.drawing) = store.ledger().unused_look();
        }
        self.heading.name.focused = true;
        self.page = Page::Heading {
            house,
            form: HeadingForm::Add { line },
        };
    }

    pub(super) fn start_heading_edit(&mut self, house: HouseId, id: HeadingId) {
        self.done = None;
        let Some(heading) = self.store().and_then(|s| s.ledger().heading(id)) else {
            self.notice = Some(words::missing_heading());
            return;
        };
        self.heading = HeadingDraft::from_heading(heading);
        self.notice = None;
        self.page = Page::Heading {
            house,
            form: HeadingForm::Edit {
                heading: id,
                ask: None,
            },
        };
    }

    pub(super) fn save_heading(&mut self) {
        let Page::Heading { house, form } = self.page else {
            return;
        };
        self.heading.tried = true;
        let Some(heading) = self.heading.heading() else {
            return;
        };
        match form {
            HeadingForm::Add { line } => {
                if let Some(Applied::HeadingAdded(id)) = self.apply(Action::AddHeading(heading)) {
                    self.heading = HeadingDraft::default();
                    self.line.heading = Some(id);
                    self.page = Page::Line { house, form: line };
                }
            }
            HeadingForm::Edit { heading: id, .. } => {
                if self.apply(Action::EditHeading(id, heading)).is_some() {
                    self.heading = HeadingDraft::default();
                    self.show_book(house, Some(id));
                }
            }
        }
    }

    pub(super) fn show_tags(&mut self, house: HouseId, line: Form) {
        self.notice = None;
        self.done = None;
        self.page = Page::Tags { house, line };
    }

    pub(super) fn start_tag(&mut self, house: HouseId, line: Form) {
        self.show_new_tag(house, TagForm::Add { line });
    }

    pub(super) fn start_tag_to_highlight(&mut self, house: HouseId) {
        self.find.hold_place();
        self.show_new_tag(house, TagForm::AddToHighlight);
    }

    fn show_new_tag(&mut self, house: HouseId, form: TagForm) {
        self.notice = None;
        self.done = None;
        self.tag = TagDraft::new(
            self.store()
                .map_or(Colour::Yellow, |store| store.ledger().unused_tag_colour()),
        );
        self.tag.name.focused = true;
        self.page = Page::Tag { house, form };
    }

    pub(super) fn start_tag_edit(&mut self, house: HouseId, line: Form, id: TagId) {
        self.done = None;
        let Some(tag) = self.store().and_then(|s| s.ledger().tag(id)) else {
            self.notice = Some(words::missing_tag());
            return;
        };
        self.tag = TagDraft::from_tag(tag);
        self.notice = None;
        self.page = Page::Tag {
            house,
            form: TagForm::Edit {
                line,
                tag: id,
                ask: Ask::Nothing,
            },
        };
    }

    pub(super) fn save_tag(&mut self) {
        let Page::Tag { house, form } = self.page else {
            return;
        };
        self.tag.tried = true;
        let tag = self.tag.tag();
        if tag.name.is_empty() {
            return;
        }
        match form {
            TagForm::Add { line } => {
                if let Some(Applied::TagAdded(id)) = self.apply(Action::AddTag(tag)) {
                    self.line.tags.insert(id);
                    self.back_to_line(house, line);
                }
            }
            TagForm::AddToHighlight => {
                if let Some(Applied::TagAdded(id)) = self.apply(Action::AddTag(tag)) {
                    self.show_lines(house);
                    self.find.highlight(id);
                }
            }
            TagForm::Edit { line, tag: id, .. } => {
                if self.apply(Action::EditTag(id, tag)).is_some() {
                    self.show_tags(house, line);
                }
            }
        }
    }

    pub(super) fn delete_tag(&mut self) {
        let Page::Tag {
            house,
            form: TagForm::Edit { line, tag: id, .. },
        } = self.page
        else {
            return;
        };
        let Some(name) = self
            .store()
            .and_then(|s| s.ledger().tag(id))
            .map(|tag| tag.name.clone())
        else {
            self.notice = Some(words::missing_tag());
            return;
        };
        if self.apply(Action::DeleteTag(id)).is_none() {
            return;
        }
        self.line.tags.remove(&id);
        self.find.forget(id);
        match self
            .store()
            .is_some_and(|s| s.ledger().tags().next().is_some())
        {
            true => self.show_tags(house, line),
            false => self.back_to_line(house, line),
        }
        self.done = Some(words::deleted_tag(&name));
    }
}
