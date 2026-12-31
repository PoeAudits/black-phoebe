use std::collections::BTreeMap;
use std::mem;

use rune::TextEdit;

use super::find::Find;
use super::form::{Ask, Draft, Exit, Form};
use super::opening::{Clock, Opened, Opener, calendar};
use super::page::{Back, BookPage, LinesPage, Page};
use super::words;
use crate::ledger::{Action, Applied, Date, Filter, HeadingId, HouseId, Line, LineId};
use crate::store::{Store, Worry};

pub struct State {
    pub(super) book: Opened,
    opener: Opener,
    pub(super) page: Page,
    covered: Vec<Page>,
    pub(super) find: Find,
    message: Option<Message>,
    pub(super) clock: Clock,
    pub(super) last_added: BTreeMap<HouseId, HeadingId>,
    pub(super) unheard: TextEdit,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Message {
    Problem(String),
    Done(String),
}

pub(super) enum Warning<'a> {
    Problem(&'a str),
    Worry(&'a Worry),
}

impl State {
    pub(super) fn new(opener: Opener) -> State {
        State::opened(opener(), opener)
    }

    pub(super) fn opened(book: Opened, opener: Opener) -> State {
        State {
            book,
            opener,
            page: Page::Houses,
            covered: Vec::new(),
            find: Find::default(),
            message: None,
            clock: calendar,
            last_added: BTreeMap::new(),
            unheard: TextEdit::default(),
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

    pub(super) fn store_mut(&mut self) -> Option<&mut Store> {
        match &mut self.book {
            Opened::Ready(book) => Some(&mut book.store),
            Opened::Failed(_) => None,
        }
    }

    pub(super) fn stored_line(&self, id: LineId) -> Option<Line> {
        self.store()?.ledger().line(id).cloned()
    }

    pub(super) fn has_lines(&self, house: HouseId, heading: HeadingId) -> bool {
        let under = Filter::under(house, Some(heading));
        self.store().is_some_and(|s| s.ledger().any(&under))
    }

    pub(super) fn apply(&mut self, action: Action) -> Option<Applied> {
        match self.store_mut()?.apply(action) {
            Ok(applied) => {
                self.message
                    .take_if(|message| matches!(message, Message::Problem(_)));
                Some(applied)
            }
            Err(error) => {
                self.refuse(words::apply_problem(&error));
                None
            }
        }
    }

    pub(super) fn refuse(&mut self, why: String) {
        self.say(Message::Problem(why));
    }

    pub(super) fn say(&mut self, message: Message) {
        self.message = Some(message);
        if let Some(form) = self.page.form() {
            form.hush();
        }
    }

    pub(super) fn message(&self) -> Option<&Message> {
        self.message.as_ref()
    }

    pub(super) fn dismiss_message(&mut self) {
        self.message = None;
    }

    pub(super) fn warning(&self) -> Option<Warning<'_>> {
        match &self.message {
            Some(Message::Problem(why)) => Some(Warning::Problem(why)),
            Some(Message::Done(_)) | None => self.store()?.worry().map(Warning::Worry),
        }
    }

    pub(super) fn dismiss_warning(&mut self) {
        match self.warning() {
            Some(Warning::Problem(_)) => self.dismiss_message(),
            Some(Warning::Worry(_)) => {
                if let Some(store) = self.store_mut() {
                    store.dismiss_worry();
                }
            }
            None => {}
        }
    }

    pub(super) fn edit<D: Draft>(&mut self, edit: impl FnOnce(&mut D)) {
        if let Some(form) = D::form(&mut self.page) {
            edit(&mut form.draft);
        }
    }

    pub(super) fn text<D: Draft>(&mut self, pick: fn(&mut D) -> &mut TextEdit) -> &mut TextEdit {
        match D::form(&mut self.page) {
            Some(form) => pick(&mut form.draft),
            None => &mut self.unheard,
        }
    }

    pub(super) fn attempt<D: Draft>(&mut self) -> Option<(D::Made, D::Target)> {
        self.message = None;
        D::form(&mut self.page)?.attempt()
    }

    pub(super) fn target<D: Draft>(&mut self) -> Option<D::Target> {
        D::form(&mut self.page).map(|form| form.target)
    }

    pub(super) fn edit_covered<D: Draft>(&mut self, edit: impl Fn(&mut Form<D>)) {
        self.covered.iter_mut().filter_map(D::form).for_each(edit);
    }

    pub(super) fn turn_book(&mut self, turn: impl FnOnce(&mut BookPage)) {
        if let Page::Book(page) = &mut self.page {
            turn(page);
        }
    }

    fn go_to(&mut self, page: Page) {
        self.covered.clear();
        self.message = None;
        self.page = page;
    }

    pub(super) fn cover(&mut self, page: Page) {
        if mem::discriminant(&self.page) == mem::discriminant(&page) {
            return;
        }
        if matches!(self.page, Page::Lines(_)) {
            self.find.hold_place();
        }
        self.message = None;
        self.covered.push(mem::replace(&mut self.page, page));
    }

    pub(super) fn close_page(&mut self) {
        match (self.covered.pop(), &self.page) {
            (Some(page), _) => {
                self.message = None;
                self.page = page;
            }
            (None, Page::Lines(page)) => self.show_book(page.house, None),
            (None, _) => self.show_houses(),
        }
    }

    pub(super) fn retry(&mut self) {
        self.book = (self.opener)();
        self.show_houses();
    }

    pub(super) fn show_houses(&mut self) {
        self.find = Find::default();
        self.go_to(Page::Houses);
    }

    pub(super) fn open_house(&mut self, house: HouseId) {
        match self.store_mut().is_some_and(|s| s.open_house(house)) {
            true => self.show_book(house, None),
            false => self.refuse(words::missing_house()),
        }
    }

    pub(super) fn show_book(&mut self, house: HouseId, open: Option<HeadingId>) {
        self.return_to(Back::Book { house, open }, None);
    }

    pub(super) fn show_lines(&mut self, house: HouseId) {
        self.return_to(Back::Lines { house }, None);
    }

    pub(super) fn return_to(&mut self, back: Back, reveal: Option<LineId>) {
        match back {
            Back::Book { house, open } => {
                self.find.put_down();
                let open = open.filter(|heading| self.has_lines(house, *heading));
                self.go_to(Page::book(house, open, reveal));
            }
            Back::Lines { house } => {
                self.find.enter(house);
                self.go_to(Page::Lines(LinesPage { house, reveal }));
            }
        }
    }

    pub(super) fn pick_heading(&mut self, house: HouseId, heading: HeadingId) {
        let picked = matches!(&self.page, Page::Book(page) if page.open == Some(heading));
        self.show_book(house, (!picked).then_some(heading));
    }

    pub(super) fn highlight_line(&mut self, id: LineId) {
        let Some(tag) = self.find.highlighter() else {
            return;
        };
        let Some(mut line) = self.stored_line(id) else {
            self.refuse(words::missing_line());
            return;
        };
        if !line.tags.remove(&tag) {
            line.tags.insert(tag);
        }
        if self.apply(Action::EditLine(id, line)).is_some() {
            self.find.keep(id);
        }
    }

    pub(super) fn leave(&mut self) {
        match self.page.changed() {
            true => self.ask(Ask::Leave(Exit::Page)),
            false => self.close_page(),
        }
    }

    pub(super) fn ask_before_closing(&mut self) -> bool {
        if !self.page.changed() && !self.covered.iter_mut().any(Page::changed) {
            return false;
        }
        while !self.page.changed() {
            self.close_page();
        }
        self.ask(Ask::Leave(Exit::Window));
        true
    }

    fn ask(&mut self, ask: Ask) {
        if let Some(form) = self.page.form() {
            form.ask(ask);
        }
    }

    pub(super) fn keep_editing(&mut self) {
        self.ask(Ask::Nothing);
    }

    pub(super) fn ask_delete(&mut self) {
        self.ask(Ask::Delete);
    }
}
