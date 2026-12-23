use std::ffi::OsString;
use std::path::PathBuf;

use rune::TextEdit;

use super::fixture::{self, Fill, Scratch};
use super::words::{self, DateTextError, MilesTextError, Trouble};
use crate::ledger::{
    Action, Amount, Applied, Colour, Date, Drawing, Heading, HeadingId, House, HouseId, Line,
    LineId, Money, MoneyError,
};
use crate::location;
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

pub(super) enum Opened {
    Ready(Book),
    Failed(Trouble),
}

pub(super) struct Book {
    pub(super) store: Store,
    _scratch: Option<Scratch>,
}

impl Book {
    pub(super) fn new(store: Store, scratch: Option<Scratch>) -> Book {
        Book {
            store,
            _scratch: scratch,
        }
    }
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
    Leave,
    Close,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Kind {
    #[default]
    Expense,
    Credit,
    Miles,
}

#[derive(Default)]
pub(super) struct LineDraft {
    pub(super) amount: TextEdit,
    pub(super) kind: Kind,
    pub(super) payee: TextEdit,
    pub(super) date: TextEdit,
    pub(super) note: TextEdit,
    pub(super) heading: Option<HeadingId>,
    pub(super) tried: bool,
}

pub(super) struct HeadingDraft {
    pub(super) name: TextEdit,
    pub(super) colour: Colour,
    pub(super) drawing: Drawing,
    pub(super) tried: bool,
}

impl Default for HeadingDraft {
    fn default() -> HeadingDraft {
        HeadingDraft {
            name: TextEdit::default(),
            colour: Colour::Blue,
            drawing: Drawing::Keys,
            tried: false,
        }
    }
}

#[derive(Default)]
pub(super) struct HouseDraft {
    pub(super) name: TextEdit,
    pub(super) town: TextEdit,
    pub(super) tried: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(super) enum LineDraftError {
    #[error("{}", words::money_problem(.0))]
    Amount(MoneyError),
    #[error("Type an amount above zero.")]
    Zero,
    #[error("{0}")]
    Miles(MilesTextError),
    #[error("{0}")]
    Date(DateTextError),
    #[error("Pick a heading.")]
    NoHeading,
}

impl LineDraft {
    fn from_line(line: &Line) -> LineDraft {
        let (kind, amount) = match line.amount {
            Amount::Money(money) if money.is_credit() => (Kind::Credit, words::typed_money(money)),
            Amount::Money(money) => (Kind::Expense, words::typed_money(money)),
            Amount::Miles(miles) => (Kind::Miles, words::typed_miles(miles)),
        };
        LineDraft {
            amount: TextEdit::new(amount),
            kind,
            payee: TextEdit::new(line.payee.clone()),
            date: TextEdit::new(line.date.map(|d| d.to_string()).unwrap_or_default()),
            note: TextEdit::new(line.note.clone()),
            heading: Some(line.heading),
            tried: false,
        }
    }

    fn money(&self) -> Result<Money, LineDraftError> {
        let typed = Money::parse(&self.amount.text).map_err(LineDraftError::Amount)?;
        if typed.cents() == 0 {
            return Err(LineDraftError::Zero);
        }
        match self.shown_kind() {
            Kind::Credit if typed.is_credit() => Ok(typed),
            Kind::Credit => Money::from_cents(-typed.cents()).map_err(LineDraftError::Amount),
            Kind::Expense | Kind::Miles => Ok(typed),
        }
    }

    fn typed(&self) -> bool {
        [&self.amount, &self.payee, &self.date, &self.note]
            .iter()
            .any(|field| !field.text.trim().is_empty())
            || self.heading.is_some()
    }

    pub(super) fn shown_kind(&self) -> Kind {
        let typed_credit = Money::parse(&self.amount.text).is_ok_and(Money::is_credit);
        match self.kind {
            Kind::Expense | Kind::Credit if typed_credit => Kind::Credit,
            Kind::Expense => Kind::Expense,
            Kind::Credit => Kind::Credit,
            Kind::Miles => Kind::Miles,
        }
    }

    fn amount(&self) -> Result<Amount, LineDraftError> {
        match self.kind {
            Kind::Miles => words::parse_miles(&self.amount.text)
                .map(Amount::Miles)
                .map_err(LineDraftError::Miles),
            Kind::Expense | Kind::Credit => self.money().map(Amount::Money),
        }
    }

    pub(super) fn line(&self, house: HouseId) -> Result<Line, LineDraftError> {
        let amount = self.amount()?;
        let date = words::parse_date(&self.date.text).map_err(LineDraftError::Date)?;
        let heading = self.heading.ok_or(LineDraftError::NoHeading)?;
        Ok(Line {
            house,
            heading,
            amount,
            payee: self.payee.text.trim().to_owned(),
            date,
            note: self.note.text.trim().to_owned(),
        })
    }
}

pub(super) type Lookup = fn(&'static str) -> Option<OsString>;

pub(super) enum Opener {
    Home(Lookup),
    Agent(Lookup),
    Folder(PathBuf),
    Practice(Fill),
}

impl Opener {
    fn open(&self) -> Opened {
        match self {
            Opener::Home(var) => match location::data_dir(var) {
                Err(error) => Opened::Failed(words::location_problem(&error)),
                Ok(dir) => Opener::Folder(dir).open(),
            },
            Opener::Agent(var) => {
                let only_xdg =
                    |name: &'static str| (name == "XDG_DATA_HOME").then(|| var(name)).flatten();
                match location::data_dir(only_xdg) {
                    Err(error) => Opened::Failed(words::agent_location_problem(&error)),
                    Ok(dir) => Opener::Folder(dir).open(),
                }
            }
            Opener::Folder(dir) => match Store::open(dir.clone()) {
                Ok(store) => Opened::Ready(Book::new(store, None)),
                Err(error) => Opened::Failed(words::open_problem(&error)),
            },
            Opener::Practice(fill) => practice(*fill).0,
        }
    }
}

pub(super) fn practice(fill: Fill) -> (Opened, Vec<HouseId>) {
    match fixture::make(fill) {
        Ok(made) => (
            Opened::Ready(Book::new(made.store, Some(made.scratch))),
            made.houses,
        ),
        Err(error) => (
            Opened::Failed(Trouble {
                words: "The practice book could not be made.",
                hint: error.to_string(),
            }),
            Vec::new(),
        ),
    }
}

pub(super) type Clock = fn() -> Option<Date>;

fn calendar() -> Option<Date> {
    let now = jiff::Zoned::now().date();
    Date::new(
        u16::try_from(now.year()).ok()?,
        u8::try_from(now.month()).ok()?,
        u8::try_from(now.day()).ok()?,
    )
    .ok()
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
        self.ask(Ask::Close);
        true
    }

    pub(super) fn pick_house(&mut self, picked: HouseId) {
        if let Page::Line { house, .. } = &mut self.page {
            *house = picked;
        }
    }

    pub(super) fn leave(&mut self) {
        match self.page {
            Page::Line { house, form } if self.unsaved(house, form) => self.ask(Ask::Leave),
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
            name: self.house.name.text.trim().to_owned(),
            town: self.house.town.text.trim().to_owned(),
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
                if self.apply(Action::AddLine(line)).is_some() {
                    self.line = LineDraft::default();
                    self.show_book(house, Some(heading));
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
            let used: Vec<Colour> = store.ledger().headings().map(|(_, h)| h.colour).collect();
            let drawn: Vec<Drawing> = store.ledger().headings().map(|(_, h)| h.drawing).collect();
            if let Some(colour) = Colour::ALL.iter().find(|c| !used.contains(c)) {
                self.heading.colour = *colour;
            }
            if let Some(drawing) = Drawing::ALL.iter().find(|d| !drawn.contains(d)) {
                self.heading.drawing = *drawing;
            }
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
            name: self.heading.name.text.trim().to_owned(),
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
