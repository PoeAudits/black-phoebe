use std::ffi::OsString;
use std::path::PathBuf;

use super::fixture::{self, Fill, Scratch};
use super::words::{self, Trouble};
use crate::ledger::{Date, HouseId};
use crate::location;
use crate::store::Store;

pub(super) enum Opened {
    Ready(Book),
    Failed(Trouble),
}

pub(super) struct Book {
    pub(super) store: Store,
    _scratch: Option<Scratch>,
}

pub(super) type Lookup = fn(&'static str) -> Option<OsString>;

pub(super) enum Opener {
    Home(Lookup),
    Agent(Lookup),
    Folder(PathBuf),
    Practice(Fill),
}

impl Opener {
    pub(super) fn open(&self) -> Opened {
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
                Ok(store) => Opened::Ready(Book {
                    store,
                    _scratch: None,
                }),
                Err(error) => Opened::Failed(words::open_problem(&error)),
            },
            Opener::Practice(fill) => practice(*fill).0,
        }
    }
}

pub(super) fn practice(fill: Fill) -> (Opened, Vec<HouseId>) {
    match fixture::make(fill) {
        Ok(made) => (
            Opened::Ready(Book {
                store: made.store,
                _scratch: Some(made.scratch),
            }),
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

pub(super) fn calendar() -> Option<Date> {
    Date::today().ok()
}
