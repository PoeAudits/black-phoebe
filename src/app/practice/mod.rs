use super::opening::{Book, Opened};
use super::state::State;
use super::words::Trouble;
use crate::ledger::{Date, HouseId};

pub(super) mod fixture;
pub(super) mod scenes;

use fixture::Fill;

pub(super) fn practice(fill: Fill) -> (State, Option<HouseId>) {
    let (book, house) = open(fill);
    let mut state = State::opened(book, Box::new(move || open(fill).0));
    state.clock = || Date::new(2026, 12, 20).ok();
    (state, house)
}

fn open(fill: Fill) -> (Opened, Option<HouseId>) {
    match fixture::make(fill) {
        Ok(made) => (
            Opened::Ready(Book {
                store: made.store,
                _until_closed: Some(Box::new(made.scratch)),
            }),
            made.house,
        ),
        Err(error) => (
            Opened::Failed(Trouble {
                words: "The practice book could not be made.",
                hint: error.to_string(),
            }),
            None,
        ),
    }
}
