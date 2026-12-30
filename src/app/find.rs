use std::collections::{BTreeMap, BTreeSet};

use rune::{Live, TextEdit};

use crate::ledger::{Filter, HouseId, Join, Ledger, Line, LineId, TagId, Tagged, Totals, Wanted};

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

pub(super) struct Found<'a> {
    pub(super) lines: Vec<(LineId, &'a Line)>,
    pub(super) totals: Totals,
    pub(super) kept_others: bool,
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

    pub(super) fn found<'a>(&self, ledger: &'a Ledger, house: HouseId) -> Found<'a> {
        let filter = Filter {
            words: self.search.text.clone(),
            tagged: self.tagged.clone(),
            ..Filter::house(house)
        };
        let mut lines: Vec<(LineId, &Line)> = ledger.lines(&filter).collect();
        let mut kept_others = false;
        if let Hand::Highlighting { kept, .. } = &self.hand {
            let still = lines.iter().filter(|(id, _)| kept.contains(id)).count();
            kept_others = still < kept.len();
            if kept_others {
                let matching: BTreeSet<LineId> = lines.iter().map(|(id, _)| *id).collect();
                lines = ledger
                    .lines(&Filter::house(house))
                    .filter(|(id, _)| matching.contains(id) || kept.contains(id))
                    .collect();
            }
        }
        Found {
            totals: Totals::of(lines.iter().map(|(_, line)| *line)),
            lines,
            kept_others,
        }
    }

    pub(super) fn highlighter(&self) -> Option<TagId> {
        match self.hand {
            Hand::Highlighting { tag, .. } => Some(tag),
            Hand::Free | Hand::PickingUp => None,
        }
    }

    pub(super) fn narrows(&self) -> bool {
        !self.search.text.trim().is_empty() || self.tagged != Tagged::Any
    }

    pub(super) fn chosen(&self) -> Option<(Join, &BTreeMap<TagId, Wanted>)> {
        match &self.tagged {
            Tagged::Chosen { join, tags } => Some((*join, tags)),
            Tagged::Any | Tagged::Untagged => None,
        }
    }

    pub(super) fn clear(&mut self) {
        self.clear_words();
        self.show_tagged(Tagged::Any);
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
        self.show_tagged(Tagged::chosen(join, tags));
    }

    pub(super) fn press_untagged(&mut self) {
        self.show_tagged(match self.tagged {
            Tagged::Untagged => Tagged::Any,
            Tagged::Any | Tagged::Chosen { .. } => Tagged::Untagged,
        });
    }

    pub(super) fn want(&mut self, tag: TagId, wanted: Wanted) {
        if let Tagged::Chosen { tags, .. } = &mut self.tagged {
            tags.insert(tag, wanted);
        }
        self.searched();
    }

    pub(super) fn join(&mut self, by: Join) {
        if let Tagged::Chosen { join, .. } = &mut self.tagged {
            *join = by;
        }
        self.searched();
    }

    fn show_tagged(&mut self, tagged: Tagged) {
        self.tagged = tagged;
        self.searched();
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
