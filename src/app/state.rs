use rune::TextEdit;

use super::fixture::Scratch;
use super::words::{self, DateTextError, Trouble};
use crate::ledger::{
    Action, Amount, Applied, Colour, Date, Drawing, Heading, HeadingId, House, HouseId, Line,
    LineId, Money, MoneyError,
};
use crate::location;
use crate::store::Store;

pub struct State {
    pub(super) book: Opened,
    pub(super) page: Page,
    pub(super) line: LineDraft,
    pub(super) heading: HeadingDraft,
    pub(super) house: HouseDraft,
    pub(super) notice: Option<String>,
    pub(super) today: Option<Date>,
    pub(super) sheet: usize,
    pub(super) unfolded: Option<LineId>,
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
    AddLine {
        house: HouseId,
    },
    AddHeading {
        house: HouseId,
    },
    Lines {
        house: HouseId,
    },
}

#[derive(Default)]
pub(super) struct LineDraft {
    pub(super) amount: TextEdit,
    pub(super) credit: bool,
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
    Date(DateTextError),
    #[error("Pick a heading.")]
    NoHeading,
}

impl LineDraft {
    pub(super) fn money(&self) -> Result<Money, LineDraftError> {
        let typed = Money::parse(&self.amount.text).map_err(LineDraftError::Amount)?;
        if typed.cents() == 0 {
            return Err(LineDraftError::Zero);
        }
        let cents = typed.cents().abs();
        let signed = if self.credit { -cents } else { cents };
        Money::from_cents(signed).map_err(LineDraftError::Amount)
    }

    pub(super) fn line(&self, house: HouseId) -> Result<Line, LineDraftError> {
        let money = self.money()?;
        let date = words::parse_date(&self.date.text).map_err(LineDraftError::Date)?;
        let heading = self.heading.ok_or(LineDraftError::NoHeading)?;
        Ok(Line {
            house,
            heading,
            amount: Amount::Money(money),
            payee: self.payee.text.trim().to_owned(),
            date,
            note: self.note.text.trim().to_owned(),
        })
    }
}

pub(super) fn open() -> Opened {
    match location::data_dir(std::env::var_os) {
        Err(error) => Opened::Failed(words::location_problem(&error)),
        Ok(dir) => open_in(dir),
    }
}

pub(super) fn open_for_agent() -> Opened {
    let only_xdg = |name: &'static str| {
        (name == "XDG_DATA_HOME")
            .then(|| std::env::var_os(name))
            .flatten()
    };
    match location::data_dir(only_xdg) {
        Err(error) => Opened::Failed(words::agent_location_problem(&error)),
        Ok(dir) => open_in(dir),
    }
}

pub(super) fn open_in(dir: std::path::PathBuf) -> Opened {
    match Store::open(dir) {
        Ok(store) => Opened::Ready(Book::new(store, None)),
        Err(error) => Opened::Failed(words::open_problem(&error)),
    }
}

pub(super) fn today() -> Option<Date> {
    let now = jiff::Zoned::now().date();
    Date::new(
        u16::try_from(now.year()).ok()?,
        u8::try_from(now.month()).ok()?,
        u8::try_from(now.day()).ok()?,
    )
    .ok()
}

impl State {
    pub(super) fn new(book: Opened) -> State {
        State {
            book,
            page: Page::Houses,
            line: LineDraft::default(),
            heading: HeadingDraft::default(),
            house: HouseDraft::default(),
            notice: None,
            today: today(),
            sheet: 0,
            unfolded: None,
            payees: Payees::Chart,
        }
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
        self.book = open();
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
        self.sheet = 0;
        self.unfolded = None;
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
        self.unfolded = None;
        self.page = Page::Lines { house };
    }

    pub(super) fn turn_sheet(&mut self, forward: bool, sheets: usize) {
        self.unfolded = None;
        let last = sheets.saturating_sub(1);
        self.sheet = match forward {
            true => (self.sheet + 1).min(last),
            false => self.sheet.saturating_sub(1).min(last),
        };
    }

    pub(super) fn unfold(&mut self, line: LineId) {
        self.unfolded = (self.unfolded != Some(line)).then_some(line);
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
        self.line = LineDraft::default();
        self.line.amount.focused = true;
        self.page = Page::AddLine { house };
    }

    pub(super) fn back_to_line(&mut self, house: HouseId) {
        self.notice = None;
        self.page = Page::AddLine { house };
    }

    pub(super) fn save_line(&mut self, house: HouseId) {
        self.line.tried = true;
        let Ok(line) = self.line.line(house) else {
            return;
        };
        let heading = line.heading;
        if self.apply(Action::AddLine(line)).is_some() {
            self.line = LineDraft::default();
            self.show_book(house, Some(heading));
        }
    }

    pub(super) fn start_heading(&mut self, house: HouseId) {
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
        self.page = Page::AddHeading { house };
    }

    pub(super) fn save_heading(&mut self, house: HouseId) {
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
            self.page = Page::AddLine { house };
        }
    }
}
