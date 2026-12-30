use std::any::Any;
use std::ffi::OsString;
use std::path::PathBuf;

use super::words::{self, Trouble};
use crate::ledger::Date;
use crate::location;
use crate::store::Store;

pub(super) enum Opened {
    Ready(Book),
    Failed(Trouble),
}

pub(super) struct Book {
    pub(super) store: Store,
    pub(super) _until_closed: Option<Box<dyn Any>>,
}

pub(super) type Lookup = fn(&'static str) -> Option<OsString>;

pub(super) type Opener = Box<dyn Fn() -> Opened>;

pub(super) fn at_home(var: Lookup) -> Opener {
    Box::new(move || match location::data_dir(var) {
        Err(error) => Opened::Failed(words::location_problem(&error)),
        Ok(dir) => open(dir),
    })
}

pub(super) fn for_agent(var: Lookup) -> Opener {
    let only_xdg = move |name: &'static str| (name == "XDG_DATA_HOME").then(|| var(name)).flatten();
    Box::new(move || match location::data_dir(only_xdg) {
        Err(error) => Opened::Failed(words::agent_location_problem(&error)),
        Ok(dir) => open(dir),
    })
}

fn open(dir: PathBuf) -> Opened {
    match Store::open(dir) {
        Ok(store) => Opened::Ready(Book {
            store,
            _until_closed: None,
        }),
        Err(error) => Opened::Failed(words::open_problem(&error)),
    }
}

#[cfg(test)]
pub(super) fn in_folder(dir: PathBuf) -> Opener {
    Box::new(move || open(dir.clone()))
}

pub(super) type Clock = fn() -> Option<Date>;

pub(super) fn calendar() -> Option<Date> {
    Date::today().ok()
}
