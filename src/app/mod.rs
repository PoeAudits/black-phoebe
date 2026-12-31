use rune::{App, AppSpec, CloseResponse, Cx, El, Tx};

mod add_heading;
mod add_house;
mod add_line;
mod book;
mod chips;
mod entry;
mod every_line;
mod find;
mod form;
mod his_pages;
mod houses;
mod opening;
mod page;
mod parts;
mod payee;
#[cfg(any(test, debug_assertions))]
mod practice;
mod sort_out;
mod state;
mod tags;
mod words;

pub use state::State;

use opening::Opened;
use page::Page;

type Scene = (&'static str, fn(&mut State));

#[cfg(any(test, debug_assertions))]
const SCENES: &[Scene] = practice::scenes::ALL;
#[cfg(not(any(test, debug_assertions)))]
const SCENES: &[Scene] = &[];

fn init() -> State {
    if rune::tooling::headless_run().is_none() {
        return State::new(opening::at_home(std::env::var_os));
    }
    #[cfg(any(test, debug_assertions))]
    if rune::tooling::Args::parse().scene.is_some() {
        return practice::practice(practice::fixture::Fill::Empty).0;
    }
    State::new(opening::for_agent(std::env::var_os))
}

fn view(state: &State, cx: &mut Cx<State>) -> El {
    let book = match &state.book {
        Opened::Failed(trouble) => return parts::trouble(trouble),
        Opened::Ready(book) => book,
    };
    let store = &book.store;
    match &state.page {
        Page::Houses => houses::view(state, store),
        Page::AddHouse(form) => add_house::view(state, store, form),
        Page::Book(page) => book::view(state, cx, store, page),
        Page::Lines(page) => every_line::view(state, cx, store, page),
        Page::Line(form) => add_line::view(state, store, form),
        Page::Heading(form) => add_heading::view(state, store, form),
        Page::Payee(form) => payee::view(state, store, form),
        Page::Sort(page) => sort_out::view(state, store, page),
        Page::Tags => tags::list(state, store),
        Page::Tag(form) => tags::form(state, store, form),
    }
}

pub fn spec() -> AppSpec<State> {
    AppSpec {
        scenes: SCENES,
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
