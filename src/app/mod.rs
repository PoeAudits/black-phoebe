use rune::{App, AppSpec, CloseResponse, Cx, El, Tx};

mod add_heading;
mod add_house;
mod add_line;
mod book;
mod chips;
mod draft;
mod entry;
mod every_line;
mod find;
mod fixture;
mod houses;
mod opening;
mod parts;
mod scenes;
mod state;
mod tags;
mod words;

pub use state::State;

use fixture::Fill;
use opening::{Opened, Opener};
use state::Page;

#[cfg(test)]
use crate::ledger::{
    Amount, Colour, Date, Drawing, Filter, Heading, HeadingId, HouseId, Ledger, Line, LineId,
    Miles, Money, TagId,
};
#[cfg(test)]
use crate::look;
#[cfg(test)]
use crate::store::Store;
#[cfg(test)]
use fixture::LONG_NOTE;
#[cfg(test)]
use state::{Ask, Back, Form, HeadingForm, TagForm};

fn init() -> State {
    if rune::tooling::headless_run().is_none() {
        return State::new(Opener::Home(std::env::var_os));
    }
    if rune::tooling::Args::parse().scene.is_some() {
        return scenes::practice(Fill::Empty).0;
    }
    State::new(Opener::Agent(std::env::var_os))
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
        Page::Heading { house, form } => add_heading::view(state, store, house, form),
        Page::Tags { house, line } => tags::list(state, store, house, line),
        Page::Tag { form, .. } => tags::form(state, store, form),
        Page::Lines { house } => every_line::view(state, cx, store, house),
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

fn close_request(state: &mut State, _: &mut Tx) -> CloseResponse {
    match state.ask_before_closing() {
        true => CloseResponse::Defer,
        false => CloseResponse::Close,
    }
}

fn app() -> App<State> {
    App::new(spec()).on_close_request(close_request)
}

pub fn run() {
    app().run();
}

#[cfg(test)]
mod tests;
