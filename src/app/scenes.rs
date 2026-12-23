use std::path::PathBuf;

use super::draft::Kind;
use super::fixture::{self, Fill};
use super::opening::{self, Opened, Opener};
use super::state::{Ask, Back, Form, Page, Payees, State};
use super::words;
use crate::ledger::{Amount, Filter, HeadingId, HouseId, Line, LineId};
use crate::store::{OpenError, Store};

pub(super) type Scene = (&'static str, fn(&mut State));

pub(super) const ALL: &[Scene] = &[
    ("houses-empty", |s| {
        load(s, Fill::Empty);
    }),
    ("houses-few", |s| {
        load(s, Fill::Few);
    }),
    ("houses-many", |s| {
        load(s, Fill::Many);
    }),
    ("add-house", |s| {
        load(s, Fill::Empty);
        s.start_house();
    }),
    ("add-house-filled", |s| {
        load(s, Fill::Few);
        s.start_house();
        s.house.name.replace_text("88 Juniper Way");
        s.house.town.replace_text("Brookfield");
    }),
    ("book-empty", |s| {
        let houses = load(s, Fill::Bare);
        book(s, &houses, None);
    }),
    ("book-few", |s| {
        let houses = load(s, Fill::Few);
        book(s, &houses, None);
    }),
    ("book-many", |s| {
        let houses = load(s, Fill::Many);
        book(s, &houses, None);
    }),
    ("book-12-headings", |s| {
        let houses = load(s, Fill::Headings(12));
        book(s, &houses, None);
    }),
    ("book-20-headings", |s| {
        let houses = load(s, Fill::Headings(20));
        book(s, &houses, None);
    }),
    ("book-20-headings-open", |s| {
        let houses = load(s, Fill::Headings(20));
        let repairs = heading_named(s, "Repairs");
        book(s, &houses, repairs);
    }),
    ("book-many-materials", |s| {
        let houses = load(s, Fill::Many);
        let materials = heading_named(s, "Materials");
        book(s, &houses, materials);
    }),
    ("book-many-loan", |s| {
        let houses = load(s, Fill::Many);
        let loan = heading_named(s, "Loan");
        book(s, &houses, loan);
    }),
    ("book-many-all", |s| {
        let houses = load(s, Fill::Many);
        book(s, &houses, None);
        s.show_payees(Payees::All);
    }),
    ("book-one", |s| {
        let houses = load(s, Fill::One);
        book(s, &houses, None);
    }),
    ("book-one-loan", |s| {
        let houses = load(s, Fill::One);
        let loan = heading_named(s, "Loan");
        book(s, &houses, loan);
    }),
    ("book-credits", |s| {
        let houses = load(s, Fill::Credits);
        book(s, &houses, None);
    }),
    ("book-credits-repairs", |s| {
        let houses = load(s, Fill::Credits);
        let repairs = heading_named(s, "Repairs");
        book(s, &houses, repairs);
    }),
    ("book-credits-materials", |s| {
        let houses = load(s, Fill::Credits);
        let materials = heading_named(s, "Materials");
        book(s, &houses, materials);
    }),
    ("book-long", |s| {
        let houses = load(s, Fill::Long);
        book(s, &houses, None);
    }),
    ("book-long-deck", |s| {
        let houses = load(s, Fill::Long);
        let deck = heading_named(s, "Deck");
        book(s, &houses, deck);
    }),
    ("book-long-deck-all", |s| {
        let houses = load(s, Fill::Long);
        let deck = heading_named(s, "Deck");
        book(s, &houses, deck);
        s.show_payees(Payees::All);
    }),
    ("book-long-last-page", |s| {
        let houses = load(s, Fill::Long);
        let deck = heading_named(s, "Deck");
        book(s, &houses, deck);
        s.sheet = usize::MAX;
    }),
    ("lines-empty", |s| {
        let houses = load(s, Fill::Bare);
        lines(s, &houses);
    }),
    ("lines-few", |s| {
        let houses = load(s, Fill::Few);
        lines(s, &houses);
    }),
    ("lines-many", |s| {
        let houses = load(s, Fill::Many);
        lines(s, &houses);
    }),
    ("lines-long", |s| {
        let houses = load(s, Fill::Long);
        lines(s, &houses);
    }),
    ("lines-long-edited", |s| {
        let houses = load(s, Fill::Long);
        lines(s, &houses);
        s.reveal = find_line(s, |line| line.note == fixture::LONG_NOTE);
    }),
    ("book-many-edited", |s| {
        let houses = load(s, Fill::Many);
        book(s, &houses, None);
        s.reveal = find_line(s, |line| line.note == "Paint");
    }),
    ("edit-line", |s| {
        load(s, Fill::Many);
        edit(s, |line| line.note == "Paint");
    }),
    ("edit-credit", |s| {
        load(s, Fill::Many);
        edit(s, |line| line.note == "Returned nails");
    }),
    ("edit-miles", |s| {
        load(s, Fill::Many);
        edit(s, |line| matches!(line.amount, Amount::Miles(_)));
    }),
    ("edit-long-note", |s| {
        load(s, Fill::Long);
        edit(s, |line| line.note == fixture::LONG_NOTE);
    }),
    ("edit-delete", |s| {
        load(s, Fill::Many);
        edit(s, |line| line.note == "Paint");
        s.ask_delete();
    }),
    ("edit-leave", |s| {
        load(s, Fill::Many);
        edit(s, |line| line.note == "Paint");
        s.line.amount.replace_text("329.99");
        s.leave();
    }),
    ("edit-close", |s| {
        load(s, Fill::Many);
        edit(s, |line| line.note == "Paint");
        s.line.amount.replace_text("329.99");
        s.ask_before_closing();
    }),
    ("add-leave", |s| {
        let houses = load(s, Fill::Many);
        add(s, &houses);
        s.line.amount.replace_text("48.20");
        s.leave();
    }),
    ("book-deleted", |s| {
        load(s, Fill::Many);
        edit(s, |line| line.note == "Paint");
        s.delete_line();
    }),
    ("add-empty", |s| {
        let houses = load(s, Fill::Bare);
        add(s, &houses);
    }),
    ("add-few", |s| {
        let houses = load(s, Fill::Few);
        add(s, &houses);
    }),
    ("add-many", |s| {
        let houses = load(s, Fill::Many);
        add(s, &houses);
    }),
    ("add-filled", |s| {
        let houses = load(s, Fill::Many);
        add(s, &houses);
        fill_line(s);
    }),
    ("add-credit", |s| {
        let houses = load(s, Fill::Many);
        add(s, &houses);
        fill_line(s);
        s.line.kind = Kind::Credit;
        s.line.note.replace_text("Returned two doors");
    }),
    ("add-long-note", |s| {
        let houses = load(s, Fill::Few);
        add(s, &houses);
        fill_line(s);
        s.line.note.replace_text(fixture::LONG_NOTE);
    }),
    ("add-problem", |s| {
        let houses = load(s, Fill::Few);
        add(s, &houses);
        s.line.amount.replace_text("12.345");
        s.line.tried = true;
    }),
    ("heading-empty", |s| {
        let houses = load(s, Fill::Bare);
        if let Some(house) = houses.first() {
            s.start_heading(*house, Form::Add { ask: Ask::Nothing });
        }
    }),
    ("heading-many", |s| {
        let houses = load(s, Fill::Many);
        if let Some(house) = houses.first() {
            s.start_heading(*house, Form::Add { ask: Ask::Nothing });
            s.heading.name.replace_text("Insurance");
        }
    }),
    ("open-failed", |s| {
        s.book = Opened::Failed(words::open_problem(&OpenError::AlreadyOpen(PathBuf::from(
            "/home/someone/.local/share/black-phoebe",
        ))));
    }),
];

pub(super) fn practice(fill: Fill) -> (State, Vec<HouseId>) {
    let (book, houses) = opening::practice(fill);
    (State::opened(book, Opener::Practice(fill)), houses)
}

fn load(state: &mut State, fill: Fill) -> Vec<HouseId> {
    let (fresh, houses) = practice(fill);
    *state = fresh;
    houses
}

fn book(state: &mut State, houses: &[HouseId], open: Option<HeadingId>) {
    if let Some(house) = houses.first() {
        state.page = Page::Book {
            house: *house,
            open,
        };
    }
}

fn lines(state: &mut State, houses: &[HouseId]) {
    if let Some(house) = houses.first() {
        state.show_lines(*house);
    }
}

fn find_line(state: &State, wanted: fn(&Line) -> bool) -> Option<LineId> {
    state.store().and_then(|store| {
        store
            .ledger()
            .lines(&Filter::default())
            .find(|(_, line)| wanted(line))
            .map(|(id, _)| id)
    })
}

fn edit(state: &mut State, wanted: fn(&Line) -> bool) {
    let found =
        find_line(state, wanted).and_then(|id| Some((id, state.store()?.ledger().line(id)?.house)));
    if let Some((id, house)) = found {
        state.start_edit(id, Back::Book { house, open: None });
        state.line.amount.focused = false;
    }
}

fn add(state: &mut State, houses: &[HouseId]) {
    if let Some(house) = houses.first() {
        state.start_line(*house);
        state.line.amount.focused = false;
    }
}

fn heading_named(state: &State, name: &str) -> Option<HeadingId> {
    state
        .store()
        .and_then(|store: &Store| store.ledger().headings().find(|(_, h)| h.name == name))
        .map(|(id, _)| id)
}

fn fill_line(state: &mut State) {
    state.line.amount.replace_text("1,284.50");
    state.line.payee.replace_text("Hilltop");
    state.line.date.replace_text("5/12/2026");
    state.line.heading = heading_named(state, "Materials");
}
