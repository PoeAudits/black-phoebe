use rune::{El, col, el, row, text};

use super::parts;
use super::state::{Ask, Form, State, TagForm};
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Colour, HouseId, Tag};
use crate::look::{self, INK, INK_2, INK_3, PAPER};
use crate::store::Store;

const WIDE: f32 = 720.0;

pub(super) fn list(state: &State, store: &Store, house: HouseId, line: Form) -> El {
    let ledger = store.ledger();
    parts::screen(
        state,
        parts::header(
            parts::back("back", "Back", |s: &mut State| s.leave()),
            text("Edit tags").font(look::HEADING).color(INK.color()),
            el(),
        ),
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
                            .on_press(move |s: &mut State| s.start_tag_edit(house, line, id))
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

pub(super) fn form(state: &State, store: &Store, form: TagForm) -> El {
    let ledger = store.ledger();
    let (title, save, delete, question, count) = match form {
        TagForm::Add { .. } | TagForm::AddToHighlight => ("New tag", "Save tag", el(), None, None),
        TagForm::Edit { tag, ask, .. } => {
            let lines = ledger.lines_tagged(tag);
            (
                "Edit this tag",
                "Save changes",
                parts::delete_button("delete-tag", "Delete this tag"),
                question(ask, ledger.tag(tag), lines),
                Some(words::tagged(lines)),
            )
        }
    };
    let draft = &state.tag;
    let tag = draft.tag();
    let blank = tag.name.is_empty();
    let sheet = col()
        .key("sheet")
        .w(WIDE)
        .padding(36.0)
        .gap(30.0)
        .radius(28.0)
        .fill(PAPER.color())
        .border(1.0, look::line())
        .child(parts::labelled(
            parts::label("Name"),
            parts::field("tag-name", &draft.name, "Name", |s: &mut State| {
                &mut s.tag.name
            }),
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
                .child(row().min_w(0.0).shrink().child(parts::tag_mark(
                    &match blank {
                        true => Tag {
                            name: "No name".to_owned(),
                            ..tag
                        },
                        false => tag,
                    },
                    22.0,
                )))
                .children(count.map(|words| {
                    text(words)
                        .key("count")
                        .font(look::SMALL)
                        .color(INK_3.color())
                        .max_lines(1)
                })),
        ))
        .child(parts::save_row(
            row()
                .grow(1.0)
                .children((blank && draft.tried).then(|| parts::problem("Give the tag a name."))),
            parts::save_button("save-tag", save, !blank, |s: &mut State| s.save_tag()),
        ));
    parts::screen(
        state,
        parts::header(
            parts::back("back", "Back", |s: &mut State| s.leave()),
            text(title).font(look::HEADING).color(INK.color()),
            delete,
        ),
        col()
            .w_full()
            .gap(20.0)
            .items_center()
            .children(question)
            .child(sheet),
    )
}

fn question(ask: Ask, tag: Option<&Tag>, lines: usize) -> Option<El> {
    match ask {
        Ask::Nothing => None,
        Ask::Leave(exit) => Some(parts::leave_question("tag", exit)),
        Ask::Delete => tag.map(|tag| {
            parts::delete_question(words::delete_tag_question(&tag.name, lines), |s, _| {
                s.delete_tag()
            })
        }),
    }
}

fn swatch(colour: Colour, picked: bool) -> El {
    el().key(format!("tag-colour/{colour:?}").to_lowercase())
        .label(format!("{colour:?}"))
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
        .on_press(move |s: &mut State| s.tag.colour = colour)
        .children(picked.then(|| art::icon(Icon::Check, INK.color()).size(26.0, 26.0)))
}
