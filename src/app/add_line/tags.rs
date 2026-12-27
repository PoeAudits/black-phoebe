use rune::{El, el, row, text};

use super::super::chips::{self, GAP, MORE, Open, button, chip, wrapped};
use super::super::parts;
use super::super::state::{Form, State};
use super::super::words;
use super::{INSET, WIDTH};
use crate::art::Icon;
use crate::ledger::{HouseId, Tag, TagId, Wanted};
use crate::look::{self, INK_3};
use crate::store::Store;

const LABEL: f32 = 52.0;

pub(super) fn row_of(state: &State, store: &Store, house: HouseId, form: Form) -> El {
    let tags: Vec<(TagId, &Tag)> = store.ledger().tags().collect();
    let title = row()
        .h(46.0)
        .min_w(LABEL)
        .center_y()
        .child(parts::label("Tags"));
    let new = button("new-tag", "New tag", Some(Icon::Plus), move |s| {
        s.start_tag(house, form)
    });
    if tags.is_empty() {
        return row()
            .key("tags")
            .w_full()
            .gap(GAP)
            .center_y()
            .child(title)
            .child(text("optional").font(look::SMALL).color(INK_3.color()))
            .child(el().grow(1.0))
            .child(new);
    }
    let chosen = &state.line.tags;
    let (shown, open) = chips::opened(
        &tags,
        chips::fitting(&tags, LABEL + GAP + MORE, WIDTH - 2.0 * INSET),
        state.line.every_tag,
        |id| chosen.contains(&id),
    );
    let rest = match open {
        Open::Asked | Open::Needed => vec![
            new,
            button("edit-tags", "Edit tags", Some(Icon::Edit), move |s| {
                s.show_tags(house, form)
            }),
        ],
        Open::Shut => vec![button("more-tags", "More", None, |s| {
            s.line.every_tag = true
        })],
    };
    wrapped("tags", "Tags")
        .child(title)
        .children(shown.iter().map(|(id, tag)| {
            let id = *id;
            chip(
                words::key("tag", id),
                tag,
                chosen.contains(&id).then_some(Wanted::With),
                move |s, _| {
                    if !s.line.tags.remove(&id) {
                        s.line.tags.insert(id);
                    }
                },
            )
        }))
        .children(rest)
}
