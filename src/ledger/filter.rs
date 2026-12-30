use std::collections::{BTreeMap, BTreeSet};

use super::{HeadingId, HouseId, TagId};

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct Filter {
    pub house: Option<HouseId>,
    pub heading: Option<HeadingId>,
    pub payee: Option<String>,
    pub words: String,
    pub tagged: Tagged,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub enum Tagged {
    #[default]
    Any,
    Untagged,
    Chosen {
        join: Join,
        tags: BTreeMap<TagId, Wanted>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Join {
    Either,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Wanted {
    With,
    Without,
}

impl Filter {
    pub fn house(id: HouseId) -> Filter {
        Filter {
            house: Some(id),
            ..Filter::default()
        }
    }

    pub fn under(house: HouseId, heading: Option<HeadingId>) -> Filter {
        Filter {
            heading,
            ..Filter::house(house)
        }
    }

    pub fn payee(name: &str) -> Filter {
        Filter {
            payee: Some(name.to_owned()),
            ..Filter::default()
        }
    }
}

impl Tagged {
    pub fn chosen(join: Join, tags: BTreeMap<TagId, Wanted>) -> Tagged {
        match tags.is_empty() {
            true => Tagged::Any,
            false => Tagged::Chosen { join, tags },
        }
    }

    pub(super) fn allows(&self, on_line: &BTreeSet<TagId>) -> bool {
        let (join, tags) = match self {
            Tagged::Any => return true,
            Tagged::Untagged => return on_line.is_empty(),
            Tagged::Chosen { join, tags } => (join, tags),
        };
        let has = |wanted: Wanted| {
            tags.iter()
                .filter(move |(_, each)| **each == wanted)
                .map(|(id, _)| on_line.contains(id))
        };
        !has(Wanted::Without).any(|on| on)
            && match join {
                Join::Either => {
                    has(Wanted::With).next().is_none() || has(Wanted::With).any(|on| on)
                }
                Join::Both => has(Wanted::With).all(|on| on),
            }
    }
}

pub(super) fn folded(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            '\u{2018}' | '\u{2019}' => '\'',
            '\u{201c}' | '\u{201d}' => '"',
            c => c,
        })
        .flat_map(char::to_lowercase)
        .collect()
}
