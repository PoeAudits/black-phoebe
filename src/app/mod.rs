use rune::{AppSpec, Cx, El};

mod add_heading;
mod add_house;
mod add_line;
mod book;
mod entry;
mod every_line;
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
use crate::ledger::{
    Amount, Colour, Date, Drawing, Filter, HeadingId, HouseId, Ledger, Line, LineId, Money,
};
#[cfg(test)]
use crate::store::Store;
#[cfg(test)]
use fixture::LONG_NOTE;
#[cfg(test)]
use state::open_in;
#[cfg(test)]
use state::{Ask, Back, Form};

fn init() -> State {
    if rune::tooling::headless_run().is_none() {
        return State::new(state::open());
    }
    if rune::tooling::Args::parse().scene.is_some() {
        return scenes::practice(Fill::Empty).0;
    }
    State::new(state::open_for_agent())
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let book = match &state.book {
        Opened::Failed(trouble) => return parts::trouble(trouble),
        Opened::Ready(book) => book,
    };
    let store = &book.store;
    match state.page {
        Page::Houses => houses::view(state, store),
        Page::AddHouse => add_house::view(state, store),
        Page::Book { house, open } => book::view(state, cx, store, house, open),
        Page::Line { house, form } => add_line::view(state, store, house, form),
        Page::AddHeading { house, form } => add_heading::view(state, house, form),
        Page::Lines { house } => every_line::view(state, store, house),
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
