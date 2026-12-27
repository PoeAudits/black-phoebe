use rune::{El, el, row, text};

use super::super::chips::{self, GAP, button, chip};
use super::super::parts;
use super::super::state::{Form, State};
use super::super::words;
use crate::art::Icon;
use crate::ledger::{HouseId, Tag, TagId, Wanted};
use crate::look::{self, INK_3};
use crate::store::Store;

const ROOM: f32 = 556.0;
const LABEL: f32 = 52.0;
const MORE: f32 = 84.0;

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
    let fits = chips::fitting(&tags, LABEL + GAP + MORE, ROOM);
    let open = state.line.every_tag || tags[fits..].iter().any(|(id, _)| chosen.contains(id));
    let shown = if open { tags.len() } else { fits };
    let rest = match open {
        true => vec![
            new,
            button("edit-tags", "Edit tags", Some(Icon::Edit), move |s| {
                s.show_tags(house, form)
            }),
        ],
        false => vec![button("more-tags", "More", None, |s| {
            s.line.every_tag = true
        })],
    };
    row()
        .key("tags")
        .role("group")
        .label("Tags")
        .w_full()
        .flex_wrap()
        .gaps(GAP, GAP)
        .center_y()
        .child(title)
        .children(tags[..shown].iter().map(|(id, tag)| {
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
