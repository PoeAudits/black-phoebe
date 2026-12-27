use std::collections::BTreeSet;

use rune::{El, ScrollSpec, col, el, row, text};

use super::parts;
use super::state::{HeadingForm, State};
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Colour, Drawing, Filter, HeadingId, HouseId};
use crate::look::{self, INK, INK_2, INK_3, PAPER, SAND};
use crate::store::Store;

const INSET: f32 = 36.0;
const GAP: f32 = 30.0;

pub(super) fn view(state: &State, store: &Store, house: HouseId, form: HeadingForm) -> El {
    let draft = &state.heading;
    let (back, title, save, nameless) = match form {
        HeadingForm::Add { .. } => ("Back", "New heading", "Save heading", "New heading"),
        HeadingForm::Edit { .. } => (
            "Back to the book",
            "Edit this heading",
            "Save changes",
            "No name",
        ),
    };
    let (question, shared) = match form {
        HeadingForm::Add { .. } => (None, None),
        HeadingForm::Edit { heading, ask } => (
            ask.map(|exit| parts::leave_question("heading", exit)),
            shared_note(store, house, heading),
        ),
    };
    let header = parts::header(
        parts::back("back", back, |s: &mut State| s.leave()),
        text(title).font(look::HEADING).color(INK.color()),
        el(),
    );
    let tones = look::tones(draft.colour);
    let swatches = Colour::ALL.iter().map(|&colour| {
        let picked = colour == draft.colour;
        let shade = look::heading(colour);
        el().key(format!("colour/{colour:?}").to_lowercase())
            .label(format!("{colour:?}"))
            .checked(picked)
            .focusable(true)
            .size(66.0, 66.0)
            .radius(33.0)
            .border(
                3.0,
                if picked {
                    shade.color()
                } else {
                    PAPER.alpha(0.0)
                },
            )
            .center()
            .on_press(move |s: &mut State| s.heading.colour = colour)
            .child(
                el().size(52.0, 52.0)
                    .radius(26.0)
                    .fill(shade.color())
                    .center()
                    .children(picked.then(|| {
                        art::icon(Icon::Check, look::tones(colour).on_full.color()).size(24.0, 24.0)
                    })),
            )
    });
    let tiles = Drawing::ALL.iter().map(|&drawing| {
        let picked = drawing == draft.drawing;
        el().key(format!("drawing/{drawing:?}").to_lowercase())
            .label(format!("{drawing:?}"))
            .checked(picked)
            .focusable(true)
            .w_full()
            .h(112.0)
            .radius(22.0)
            .center()
            .fill(if picked {
                tones.full.tint(0.16).color()
            } else {
                PAPER.color()
            })
            .border(
                if picked { 3.0 } else { 1.0 },
                if picked {
                    tones.full.color()
                } else {
                    look::line()
                },
            )
            .hover_border(tones.soft.color())
            .on_press(move |s: &mut State| s.heading.drawing = drawing)
            .child(art::heading(drawing, draft.colour).size(76.0, 76.0))
    });
    let blank = draft.name.text.trim().is_empty();
    let sheet = col()
        .key("sheet")
        .w(720.0)
        .shrink()
        .min_h(0.0)
        .radius(28.0)
        .fill(PAPER.color())
        .border(1.0, look::line())
        .child(
            col()
                .key("fields")
                .w_full()
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(GAP)
                .scroll_margin(2.0 * GAP)
                .child(
                    col()
                        .w_full()
                        .px(INSET)
                        .pt(INSET)
                        .gap(GAP)
                        .child(parts::labelled(
                            parts::label("Name"),
                            parts::field(
                                "heading-name",
                                &draft.name,
                                "Like Repairs, Materials or Taxes",
                                |s: &mut State| &mut s.heading.name,
                            ),
                        ))
                        .child(parts::labelled(
                            parts::label("Colour"),
                            el().w(386.0)
                                .equal_columns(5)
                                .gaps(14.0, 14.0)
                                .children(swatches),
                        ))
                        .child(parts::labelled(
                            parts::label("Drawing"),
                            el().w_full()
                                .equal_columns(4)
                                .gaps(12.0, 12.0)
                                .children(tiles),
                        )),
                ),
        )
        .child(
            col()
                .w_full()
                .px(INSET)
                .pt(GAP)
                .pb(INSET)
                .child(parts::save_row(
                    row().grow(1.0).children(
                        (blank && draft.tried).then(|| parts::problem("Give the heading a name.")),
                    ),
                    parts::save_button("save-heading", save, !blank, |s: &mut State| {
                        s.save_heading()
                    }),
                )),
        );
    let shown = if blank {
        nameless.to_owned()
    } else {
        draft.name.text.trim().to_owned()
    };
    let preview = col()
        .key("preview")
        .w(360.0)
        .gap(14.0)
        .child(
            text("How it will look")
                .font(look::SMALL)
                .color(INK_3.color()),
        )
        .child(
            col()
                .w_full()
                .h(220.0)
                .radius(24.0)
                .gap(12.0)
                .center()
                .fill(tones.full.tint(0.14).color())
                .border(3.0, tones.full.color())
                .child(
                    el().size(100.0, 100.0)
                        .radius(50.0)
                        .fill(PAPER.color())
                        .center()
                        .child(art::heading(draft.drawing, draft.colour).size(72.0, 72.0)),
                )
                .child(
                    text(shown)
                        .font(look::style(24.0, 680.0))
                        .color(if blank { INK_3.color() } else { INK.color() })
                        .max_lines(1),
                ),
        )
        .child(
            text("Its colour and drawing mark it everywhere in the book.")
                .font(look::SMALL)
                .color(INK_2.color())
                .wrap(),
        )
        .children(shared);
    parts::frame(
        state,
        header,
        col()
            .px(parts::SIDE)
            .pb(parts::BOTTOM)
            .gap(20.0)
            .children(question)
            .child(
                row()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .gap(48.0)
                    .items_start()
                    .justify_center()
                    .child(col().h_full().child(sheet))
                    .child(preview),
            ),
    )
}

fn shared_note(store: &Store, house: HouseId, heading: HeadingId) -> Option<El> {
    let others = store
        .ledger()
        .lines(&Filter {
            heading: Some(heading),
            ..Filter::default()
        })
        .map(|(_, line)| line.house)
        .filter(|&other| other != house)
        .collect::<BTreeSet<_>>()
        .len();
    (others > 0).then(|| {
        col()
            .key("shared-heading")
            .w_full()
            .padding(20.0)
            .radius(18.0)
            .fill(SAND.color())
            .child(
                text(words::also_in_other_houses(others))
                    .key("shared-heading-words")
                    .font(look::STRONG)
                    .color(INK.color())
                    .wrap(),
            )
    })
}
