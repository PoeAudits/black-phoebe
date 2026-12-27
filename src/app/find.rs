use std::collections::{BTreeMap, BTreeSet};

use rune::{Live, TextEdit};

use crate::ledger::{Filter, HouseId, Join, LineId, TagId, Tagged, Wanted};

pub(super) struct Find {
    house: Option<HouseId>,
    pub(super) search: TextEdit,
    pub(super) tagged: Tagged,
    pub(super) hand: Hand,
    pub(super) every_tag: bool,
    scrolled: Live<f32>,
    place: Option<f32>,
}

impl Default for Find {
    fn default() -> Self {
        Find {
            house: None,
            search: TextEdit::default(),
            tagged: Tagged::default(),
            hand: Hand::Free,
            every_tag: false,
            scrolled: Live::new(0.0),
            place: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Hand {
    Free,
    PickingUp,
    Highlighting { tag: TagId, kept: BTreeSet<LineId> },
}

impl Find {
    pub(super) fn enter(&mut self, house: HouseId) {
        if self.house != Some(house) {
            *self = Find {
                house: Some(house),
                ..Find::default()
            };
        }
    }

    pub(super) fn filter(&self, house: HouseId) -> Filter {
        Filter {
            words: self.search.text.clone(),
            tagged: self.tagged.clone(),
            kept: self.kept().cloned().unwrap_or_default(),
            ..Filter::house(house)
        }
    }

    pub(super) fn kept(&self) -> Option<&BTreeSet<LineId>> {
        match &self.hand {
            Hand::Highlighting { kept, .. } => Some(kept),
            Hand::Free | Hand::PickingUp => None,
        }
    }

    pub(super) fn narrows(&self) -> bool {
        !self.search.text.trim().is_empty() || self.tagged != Tagged::default()
    }

    pub(super) fn chosen(&self) -> Option<(Join, &BTreeMap<TagId, Wanted>)> {
        match &self.tagged {
            Tagged::Chosen { join, tags } if !tags.is_empty() => Some((*join, tags)),
            Tagged::Chosen { .. } | Tagged::Untagged => None,
        }
    }

    pub(super) fn clear(&mut self) {
        self.clear_words();
        self.tagged = Tagged::default();
    }

    pub(super) fn clear_words(&mut self) {
        self.search = TextEdit::default();
        self.searched();
    }

    pub(super) fn press_tag(&mut self, tag: TagId) {
        let (join, mut tags) = match self.chosen() {
            Some((join, tags)) => (join, tags.clone()),
            None => (Join::Either, BTreeMap::new()),
        };
        if tags.remove(&tag).is_none() {
            tags.insert(tag, Wanted::With);
        }
        self.tagged = match tags.is_empty() {
            true => Tagged::default(),
            false => Tagged::Chosen { join, tags },
        };
    }

    pub(super) fn press_untagged(&mut self) {
        self.tagged = match self.tagged {
            Tagged::Untagged => Tagged::default(),
            Tagged::Chosen { .. } => Tagged::Untagged,
        };
    }

    pub(super) fn want(&mut self, tag: TagId, wanted: Wanted) {
        if let Tagged::Chosen { tags, .. } = &mut self.tagged {
            tags.insert(tag, wanted);
        }
    }

    pub(super) fn join(&mut self, by: Join) {
        if let Tagged::Chosen { join, .. } = &mut self.tagged {
            *join = by;
        }
    }

    pub(super) fn forget(&mut self, tag: TagId) {
        if self
            .chosen()
            .is_some_and(|(_, tags)| tags.contains_key(&tag))
        {
            self.press_tag(tag);
        }
    }

    pub(super) fn pick_up(&mut self) {
        self.hand = Hand::PickingUp;
    }

    pub(super) fn highlight(&mut self, tag: TagId) {
        self.hand = Hand::Highlighting {
            tag,
            kept: BTreeSet::new(),
        };
    }

    pub(super) fn put_down(&mut self) {
        self.hand = Hand::Free;
    }

    pub(super) fn searched(&mut self) {
        if let Hand::Highlighting { kept, .. } = &mut self.hand {
            kept.clear();
        }
    }

    pub(super) fn keep(&mut self, line: LineId) {
        if let Hand::Highlighting { kept, .. } = &mut self.hand {
            kept.insert(line);
        }
    }

    pub(super) fn scrolled(&self) -> Live<f32> {
        self.scrolled.clone()
    }

    pub(super) fn hold_place(&mut self) {
        self.place = Some(self.scrolled.get());
    }

    pub(super) fn take_place(&mut self) -> Option<f32> {
        self.place.take()
    }
}
