use std::collections::BTreeMap;
use std::mem;

use rune::TextEdit;

use super::draft::{HeadingDraft, HouseDraft, LineDraft, TagDraft};
use super::find::Find;
use super::opening::{Clock, Opened, Opener, calendar};
use super::page::{
    Ask, Back, BookPage, Exit, Form, HeadingTarget, LineForm, LineTarget, LinesPage, Page,
    TagTarget,
};
use super::words;
use crate::ledger::{Action, Applied, Date, Filter, HeadingId, HouseId, Line, LineId, TagId};
use crate::store::Store;

pub struct State {
    pub(super) book: Opened,
    opener: Opener,
    pub(super) page: Page,
    pub(super) find: Find,
    pub(super) notice: Option<String>,
    pub(super) done: Option<String>,
    pub(super) clock: Clock,
    last_added: BTreeMap<HouseId, HeadingId>,
    unheard: TextEdit,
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
            find: Find::default(),
            notice: None,
            done: None,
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

    fn store_mut(&mut self) -> Option<&mut Store> {
        match &mut self.book {
            Opened::Ready(book) => Some(&mut book.store),
            Opened::Failed(_) => None,
        }
    }

    pub(super) fn line_form(&mut self) -> Option<&mut LineForm> {
        match &mut self.page {
            Page::Line(form) => Some(form),
            _ => None,
        }
    }

    pub(super) fn edit_line(&mut self, edit: impl FnOnce(&mut LineDraft)) {
        if let Some(form) = self.line_form() {
            edit(&mut form.draft);
        }
    }

    pub(super) fn edit_heading(&mut self, edit: impl FnOnce(&mut HeadingDraft)) {
        if let Page::Heading(form) = &mut self.page {
            edit(&mut form.draft);
        }
    }

    pub(super) fn edit_tag(&mut self, edit: impl FnOnce(&mut TagDraft)) {
        if let Page::Tag(form) = &mut self.page {
            edit(&mut form.draft);
        }
    }

    pub(super) fn line_text(&mut self, pick: fn(&mut LineDraft) -> &mut TextEdit) -> &mut TextEdit {
        match &mut self.page {
            Page::Line(form) => pick(&mut form.draft),
            _ => &mut self.unheard,
        }
    }

    pub(super) fn heading_name(&mut self) -> &mut TextEdit {
        match &mut self.page {
            Page::Heading(form) => &mut form.draft.name,
            _ => &mut self.unheard,
        }
    }

    pub(super) fn tag_name(&mut self) -> &mut TextEdit {
        match &mut self.page {
            Page::Tag(form) => &mut form.draft.name,
            _ => &mut self.unheard,
        }
    }

    pub(super) fn house_text(
        &mut self,
        pick: fn(&mut HouseDraft) -> &mut TextEdit,
    ) -> &mut TextEdit {
        match &mut self.page {
            Page::AddHouse(form) => pick(&mut form.draft),
            _ => &mut self.unheard,
        }
    }

    pub(super) fn turn_book(&mut self, turn: impl FnOnce(&mut BookPage)) {
        if let Page::Book(page) = &mut self.page {
            turn(page);
        }
    }

    fn apply(&mut self, action: Action) -> Option<Applied> {
        match self.store_mut()?.apply(action) {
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

    pub(super) fn dismiss_notice(&mut self) {
        if self.notice.take().is_none()
            && let Some(store) = self.store_mut()
        {
            store.dismiss_worry();
        }
    }

    fn go_to(&mut self, page: Page) {
        self.notice = None;
        self.done = None;
        self.page = page;
    }

    fn take_page(&mut self) -> Page {
        mem::replace(&mut self.page, Page::Houses)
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
            false => self.notice = Some(words::missing_house()),
        }
    }

    pub(super) fn show_book(&mut self, house: HouseId, open: Option<HeadingId>) {
        self.return_to(Back::Book { house, open }, None);
    }

    pub(super) fn show_lines(&mut self, house: HouseId) {
        self.return_to(Back::Lines { house }, None);
    }

    fn return_to(&mut self, back: Back, reveal: Option<LineId>) {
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

    fn has_lines(&self, house: HouseId, heading: HeadingId) -> bool {
        let under = Filter {
            heading: Some(heading),
            ..Filter::house(house)
        };
        self.store()
            .is_some_and(|s| s.ledger().lines(&under).next().is_some())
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
            self.notice = Some(words::missing_line());
            return;
        };
        if !line.tags.remove(&tag) {
            line.tags.insert(tag);
        }
        if self.apply(Action::EditLine(id, line)).is_some() {
            self.find.keep(id);
        }
    }

    fn stored_line(&self, id: LineId) -> Option<Line> {
        self.store()?.ledger().line(id).cloned()
    }

    fn uncover_line(&mut self) {
        match self.take_page().uncovered() {
            Ok(line) => self.go_to(Page::Line(line)),
            Err(page) => self.page = page,
        }
    }

    pub(super) fn leave(&mut self) {
        match self.page.form() {
            Some(form) if form.changed() => form.ask(Ask::Leave(Exit::Page)),
            _ => self.discard_changes(),
        }
    }

    pub(super) fn ask_before_closing(&mut self) -> bool {
        if self.page.form().is_none_or(|form| !form.changed()) {
            self.uncover_line();
        }
        match self.page.form() {
            Some(form) if form.changed() => {
                form.ask(Ask::Leave(Exit::Window));
                true
            }
            _ => false,
        }
    }

    pub(super) fn discard_changes(&mut self) {
        match self.take_page() {
            Page::Houses | Page::AddHouse(_) | Page::Book(_) => self.show_houses(),
            Page::Lines(page) => self.show_book(page.house, None),
            Page::Line(form) => match form.target {
                LineTarget::New => self.show_book(form.draft.house, None),
                LineTarget::Stored { id, from } => self.return_to(from, Some(id)),
            },
            Page::Heading(form) => match form.target {
                HeadingTarget::New { line } => self.go_to(Page::Line(line)),
                HeadingTarget::Stored { id, house } => self.show_book(house, Some(id)),
            },
            Page::Tags(line) => self.go_to(Page::Line(line)),
            Page::Tag(form) => match form.target {
                TagTarget::New { line } => self.go_to(Page::Line(line)),
                TagTarget::ToHighlight { house } => self.show_lines(house),
                TagTarget::Stored { line, .. } => self.go_to(Page::Tags(line)),
            },
        }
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

    pub(super) fn start_house(&mut self) {
        self.go_to(Page::AddHouse(Form::new(HouseDraft::new(), ())));
    }

    pub(super) fn save_house(&mut self) {
        let Page::AddHouse(form) = &mut self.page else {
            return;
        };
        form.tried = true;
        let Some(house) = form.draft.house() else {
            return;
        };
        if let Some(Applied::HouseAdded(id)) = self.apply(Action::AddHouse(house)) {
            self.show_book(id, None);
        }
    }

    pub(super) fn start_line(&mut self, house: HouseId, heading: Option<HeadingId>) {
        let offered = heading.or_else(|| {
            let last = self.last_added.get(&house).copied();
            last.filter(|&last| self.has_lines(house, last))
        });
        self.show_line(Form::new(LineDraft::new(house, offered), LineTarget::New));
    }

    pub(super) fn start_edit(&mut self, id: LineId, from: Back) {
        let Some(line) = self.stored_line(id) else {
            self.done = None;
            self.notice = Some(words::missing_line());
            return;
        };
        if let Back::Lines { .. } = from {
            self.find.hold_place();
        }
        self.show_line(Form::new(
            LineDraft::from_line(&line),
            LineTarget::Stored { id, from },
        ));
    }

    fn show_line(&mut self, mut form: Box<LineForm>) {
        form.draft.focus_amount();
        self.go_to(Page::Line(form));
    }

    pub(super) fn save_line(&mut self) {
        self.done = None;
        let Some(form) = self.line_form() else {
            return;
        };
        form.tried = true;
        let target = form.target;
        let Ok(line) = form.draft.line() else {
            return;
        };
        match target {
            LineTarget::New => self.add_line(line),
            LineTarget::Stored { id, from } => self.change_line(id, line, from),
        }
    }

    fn add_line(&mut self, line: Line) {
        let Some(added) = self.today() else {
            self.notice = Some(words::no_today());
            return;
        };
        let (house, heading) = (line.house, line.heading);
        if let Some(Applied::LineAdded(id)) = self.apply(Action::AddLine { line, added }) {
            self.last_added.insert(house, heading);
            let open = Some(heading);
            self.return_to(Back::Book { house, open }, Some(id));
        }
    }

    fn change_line(&mut self, id: LineId, line: Line, from: Back) {
        if self.apply(Action::EditLine(id, line.clone())).is_none() {
            return;
        }
        let house = line.house;
        match from {
            Back::Book { open, .. } => {
                let open = open.map(|_| line.heading);
                self.return_to(Back::Book { house, open }, Some(id));
            }
            Back::Lines { house: listed } if listed == house => self.return_to(from, Some(id)),
            Back::Lines { .. } => {
                self.return_to(from, None);
                self.done = self
                    .store()
                    .and_then(|s| s.ledger().house(house))
                    .map(|to| words::moved(&line, &to.name));
            }
        }
    }

    pub(super) fn delete_line(&mut self) {
        let Some(&mut Form {
            target: LineTarget::Stored { id, from },
            ..
        }) = self.line_form()
        else {
            return;
        };
        let stored = self.stored_line(id);
        if self.apply(Action::DeleteLine(id)).is_some() {
            self.return_to(from, None);
            self.done = stored.map(|line| words::deleted(&line));
        }
    }

    pub(super) fn start_heading(&mut self) {
        let look = match self.store() {
            Some(store) => store.ledger().unused_look(),
            None => return,
        };
        match self.take_page() {
            Page::Line(line) => self.go_to(Page::Heading(Form::new(
                HeadingDraft::new(look),
                HeadingTarget::New { line },
            ))),
            page => self.page = page,
        }
    }

    pub(super) fn start_heading_edit(&mut self, house: HouseId, id: HeadingId) {
        let Some(heading) = self.store().and_then(|s| s.ledger().heading(id)) else {
            self.done = None;
            self.notice = Some(words::missing_heading());
            return;
        };
        let draft = HeadingDraft::from_heading(heading);
        self.go_to(Page::Heading(Form::new(
            draft,
            HeadingTarget::Stored { id, house },
        )));
    }

    pub(super) fn save_heading(&mut self) {
        let Page::Heading(form) = &mut self.page else {
            return;
        };
        form.tried = true;
        let Some(heading) = form.draft.heading() else {
            return;
        };
        let action = match form.target {
            HeadingTarget::New { .. } => Action::AddHeading(heading),
            HeadingTarget::Stored { id, .. } => Action::EditHeading(id, heading),
        };
        match self.apply(action) {
            Some(Applied::HeadingAdded(id)) => {
                self.uncover_line();
                self.edit_line(|line| line.heading = Some(id));
            }
            Some(_) => self.discard_changes(),
            None => {}
        }
    }

    pub(super) fn show_tags(&mut self) {
        match self.take_page() {
            Page::Line(line) => self.go_to(Page::Tags(line)),
            page => self.page = page,
        }
    }

    pub(super) fn start_tag(&mut self) {
        match self.take_page() {
            Page::Line(line) => self.show_new_tag(TagTarget::New { line }),
            page => self.page = page,
        }
    }

    pub(super) fn start_tag_to_highlight(&mut self, house: HouseId) {
        self.find.hold_place();
        self.show_new_tag(TagTarget::ToHighlight { house });
    }

    fn show_new_tag(&mut self, target: TagTarget) {
        if let Some(colour) = self.store().map(|s| s.ledger().unused_tag_colour()) {
            self.go_to(Page::Tag(Form::new(TagDraft::new(colour), target)));
        }
    }

    pub(super) fn start_tag_edit(&mut self, id: TagId) {
        let Some(tag) = self.store().and_then(|s| s.ledger().tag(id)) else {
            self.done = None;
            self.notice = Some(words::missing_tag());
            return;
        };
        let draft = TagDraft::from_tag(tag);
        match self.take_page() {
            Page::Tags(line) => {
                self.go_to(Page::Tag(Form::new(draft, TagTarget::Stored { id, line })));
            }
            page => self.page = page,
        }
    }

    pub(super) fn save_tag(&mut self) {
        let Page::Tag(form) = &mut self.page else {
            return;
        };
        form.tried = true;
        let Some(tag) = form.draft.tag() else {
            return;
        };
        let action = match form.target {
            TagTarget::New { .. } | TagTarget::ToHighlight { .. } => Action::AddTag(tag),
            TagTarget::Stored { id, .. } => Action::EditTag(id, tag),
        };
        match self.apply(action) {
            Some(Applied::TagAdded(id)) => {
                self.discard_changes();
                match self.page {
                    Page::Lines(_) => self.find.highlight(id),
                    _ => self.edit_line(|line| line.toggle_tag(id)),
                }
            }
            Some(_) => self.discard_changes(),
            None => {}
        }
    }

    pub(super) fn delete_tag(&mut self) {
        let Page::Tag(form) = &self.page else {
            return;
        };
        let TagTarget::Stored { id, .. } = form.target else {
            return;
        };
        let name = self
            .store()
            .and_then(|s| s.ledger().tag(id))
            .map(|tag| tag.name.clone());
        if self.apply(Action::DeleteTag(id)).is_none() {
            return;
        }
        self.find.forget(id);
        self.discard_changes();
        if let Page::Tags(line) = &mut self.page {
            line.forget_tag(id);
        }
        if self
            .store()
            .is_none_or(|s| s.ledger().tags().next().is_none())
        {
            self.uncover_line();
        }
        self.done = name.map(|name| words::deleted_tag(&name));
    }
}
