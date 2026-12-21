use rune::{AppSpec, Cx, El};

mod add_heading;
mod add_house;
mod add_line;
mod book;
mod fixture;
mod houses;
mod parts;
mod scenes;
mod state;
mod words;

pub use state::State;

use fixture::Fill;
use state::{Opened, Page};

#[cfg(test)]
use crate::ledger::{Amount, Filter, HouseId, Line, Money};

fn init() -> State {
    if rune::tooling::headless_run().is_none() {
        return State::new(state::open());
    }
    scenes::practice(Fill::Few).0
}

fn view(state: &State, _: &mut Cx<State>) -> El {
    let book = match &state.book {
        Opened::Failed(trouble) => return parts::trouble(trouble),
        Opened::Ready(book) => book,
    };
    let store = &book.store;
    match state.page {
        Page::Houses => houses::view(state, store),
        Page::AddHouse => add_house::view(state, store),
        Page::Book { house, open } => book::view(state, store, house, open),
        Page::AddLine { house } => add_line::view(state, store, house),
        Page::AddHeading { house } => add_heading::view(state, house),
    }
}

pub fn spec() -> AppSpec<State> {
    AppSpec {
        scenes: scenes::ALL,
        fonts: crate::look::FONTS,
        families: (crate::look::FAMILY, crate::look::FAMILY),
        min_size: Some((1180.0, 760.0)),
        ..AppSpec::new("Black Phoebe", (1440.0, 900.0), init, view)
    }
}

pub fn run() {
    rune::run(spec());
}

#[cfg(test)]
mod tests;
