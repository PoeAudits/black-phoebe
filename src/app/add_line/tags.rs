use rune::{El, col, el, row};

use super::super::chips::{chip, wrapped};
use super::super::parts::{self, sand_button};
use super::super::state::State;
use super::super::words;
use super::LineDraft;
use crate::art::Icon;
use crate::ledger::{Tag, TagId, Wanted};
use crate::store::Store;

pub(super) fn view(store: &Store, draft: &LineDraft) -> El {
    let tags: Vec<(TagId, &Tag)> = store.ledger().tags().collect();
    let chosen = &draft.tags;
    let edit = (!tags.is_empty())
        .then(|| sand_button("edit-tags", "Edit tags", Some(Icon::Edit), State::show_tags));
    let chips = (!tags.is_empty()).then(|| {
        wrapped("tags", "Tags").children(tags.iter().map(|(id, tag)| {
            let id = *id;
            chip(
                words::key("tag", id),
                tag,
                chosen.contains(&id).then_some(Wanted::With),
                move |s, _| s.edit(|line: &mut LineDraft| line.toggle_tag(id)),
            )
        }))
    });
    col()
        .w_full()
        .gap(10.0)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .center_y()
                .child(parts::label("Tags"))
                .child(el().grow(1.0))
                .child(sand_button(
                    "new-tag",
                    "New tag",
                    Some(Icon::Plus),
                    State::start_tag,
                ))
                .children(edit),
        )
        .children(chips)
}
