use rune::{El, el, row, text};

use super::super::chips::{self, GAP, MORE, Open, chip, wrapped};
use super::super::draft::LineDraft;
use super::super::parts::{self, sand_button};
use super::super::state::State;
use super::super::words;
use super::{INSET, WIDTH};
use crate::art::Icon;
use crate::ledger::{Tag, TagId, Wanted};
use crate::look::{self, INK_3};
use crate::store::Store;

const LABEL: f32 = 52.0;

pub(super) fn row_of(store: &Store, draft: &LineDraft) -> El {
    let tags: Vec<(TagId, &Tag)> = store.ledger().tags().collect();
    let title = row()
        .h(46.0)
        .min_w(LABEL)
        .center_y()
        .child(parts::label("Tags"));
    let new = sand_button("new-tag", "New tag", Some(Icon::Plus), |s: &mut State| {
        s.start_tag();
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
    let chosen = &draft.tags;
    let (shown, open) = chips::opened(
        &tags,
        chips::fitting(&tags, LABEL + GAP + MORE, WIDTH - 2.0 * INSET),
        draft.every_tag,
        |id| chosen.contains(&id),
    );
    let rest = match open {
        Open::Asked | Open::Needed => vec![
            new,
            sand_button("edit-tags", "Edit tags", Some(Icon::Edit), |s| {
                s.show_tags();
            }),
        ],
        Open::Shut => vec![sand_button("more-tags", "More", None, |s| {
            s.edit_line(|line| line.every_tag = true);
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
                move |s, _| s.edit_line(|line| line.toggle_tag(id)),
            )
        }))
        .children(rest)
}
