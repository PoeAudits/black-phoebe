use rune::{El, col, el, row, text};

use super::page::{Ask, TagForm, TagTarget};
use super::parts;
use super::state::State;
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Colour, Tag};
use crate::look::{self, INK, INK_2, INK_3, PAPER};
use crate::store::Store;

const WIDE: f32 = 720.0;

pub(super) fn list(state: &State, store: &Store) -> El {
    let ledger = store.ledger();
    parts::screen(
        state,
        parts::form_header("Back", "Edit tags", el()),
        col()
            .w_full()
            .items_center()
            .child(
                col()
                    .w(WIDE)
                    .gap(12.0)
                    .children(ledger.tags().map(|(id, tag)| {
                        row()
                            .key(words::key("edit-tag", id))
                            .label(format!("Edit {}", tag.name))
                            .focusable(true)
                            .w_full()
                            .h(72.0)
                            .px(28.0)
                            .gap(20.0)
                            .radius(20.0)
                            .center_y()
                            .fill(PAPER.color())
                            .border(1.0, look::line())
                            .hover_border(INK.alpha(0.4))
                            .on_press(move |s: &mut State| s.start_tag_edit(id))
                            .child(row().grow(1.0).min_w(0.0).child(parts::tag_mark(tag, 22.0)))
                            .child(
                                text(words::tagged(ledger.lines_tagged(id)))
                                    .key("count")
                                    .font(look::SMALL)
                                    .color(INK_2.color())
                                    .max_lines(1),
                            )
                            .child(art::icon(Icon::Edit, INK_2.color()).size(20.0, 20.0))
                    })),
            ),
    )
}

pub(super) fn form(state: &State, store: &Store, form: &TagForm) -> El {
    let ledger = store.ledger();
    let (title, save, delete, stored, lines) = match form.target {
        TagTarget::New { .. } | TagTarget::ToHighlight { .. } => {
            ("New tag", "Save tag", el(), None, 0)
        }
        TagTarget::Stored { id, .. } => {
            let lines = ledger.lines_tagged(id);
            (
                "Edit this tag",
                "Save changes",
                parts::delete_button("delete-tag", "Delete this tag"),
                ledger.tag(id),
                lines,
            )
        }
    };
    let question = match (form.ask, stored) {
        (Ask::Leave(exit), _) => Some(parts::leave_question("tag", exit)),
        (Ask::Delete, Some(tag)) => Some(parts::delete_question(
            words::delete_tag_question(&tag.name, lines),
            |s, _| s.delete_tag(),
        )),
        (Ask::Delete, None) | (Ask::Nothing, _) => None,
    };
    let draft = &form.draft;
    let named = draft.tag();
    let unnamed = named.is_none();
    let shown = named.unwrap_or_else(|| Tag {
        name: words::shown_name(""),
        colour: draft.colour,
    });
    let sheet = parts::sheet(WIDE)
        .child(parts::labelled(
            parts::label("Name"),
            parts::field("tag-name", &draft.name, "Name", State::tag_name),
        ))
        .child(parts::labelled(
            parts::label("Colour"),
            el().w_full()
                .equal_columns(5)
                .gaps(12.0, 12.0)
                .children(Colour::ALL.map(|colour| swatch(colour, colour == draft.colour))),
        ))
        .child(parts::labelled(
            parts::label("How it will look"),
            row()
                .key("preview")
                .w_full()
                .h(40.0)
                .gap(16.0)
                .center_y()
                .child(
                    row()
                        .min_w(0.0)
                        .shrink()
                        .child(parts::tag_mark(&shown, 22.0)),
                )
                .children(stored.map(|_| {
                    text(words::tagged(lines))
                        .key("count")
                        .font(look::SMALL)
                        .color(INK_3.color())
                        .max_lines(1)
                })),
        ))
        .child(parts::save_row(
            row()
                .grow(1.0)
                .children((unnamed && form.tried).then(|| parts::problem(words::NAME_THE_TAG))),
            parts::save_button("save-tag", save, !unnamed, |s: &mut State| s.save_tag()),
        ));
    parts::screen(
        state,
        parts::form_header("Back", title, delete),
        col()
            .w_full()
            .gap(20.0)
            .items_center()
            .children(question)
            .child(sheet),
    )
}

fn swatch(colour: Colour, picked: bool) -> El {
    el().key(words::choice_key("tag-colour", words::colour(colour)))
        .label(words::colour(colour))
        .checked(picked)
        .focusable(true)
        .w_full()
        .h(60.0)
        .radius(12.0)
        .center()
        .fill(look::tag(colour).color())
        .border(
            if picked { 2.5 } else { 1.0 },
            if picked { INK.color() } else { look::line() },
        )
        .hover_border(INK.alpha(0.6))
        .on_press(move |s: &mut State| s.edit_tag(|draft| draft.colour = colour))
        .children(picked.then(|| art::icon(Icon::Check, INK.color()).size(26.0, 26.0)))
}
