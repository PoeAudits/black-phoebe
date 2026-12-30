use std::collections::BTreeSet;

use rune::{El, col, el, row, text};

use super::page::{Ask, HeadingForm, HeadingTarget};
use super::parts;
use super::state::State;
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Colour, Drawing, Filter, HeadingId, HouseId, blank};
use crate::look::{self, INK, INK_2, INK_3, PAPER, SAND};
use crate::store::Store;

const INSET: f32 = 36.0;
const GAP: f32 = 30.0;

pub(super) fn view(state: &State, store: &Store, form: &HeadingForm) -> El {
    let draft = &form.draft;
    let (back, title, save, nameless, shared) = match form.target {
        HeadingTarget::New { .. } => ("Back", "New heading", "Save heading", "New heading", None),
        HeadingTarget::Stored { id, house } => (
            "Back to the book",
            "Edit this heading",
            "Save changes",
            "No name",
            shared_note(store, house, id),
        ),
    };
    let question = match form.ask {
        Ask::Nothing | Ask::Delete => None,
        Ask::Leave(exit) => Some(parts::leave_question("heading", exit)),
    };
    let header = parts::form_header(back, title, el());
    let tones = look::tones(draft.colour);
    let swatches = Colour::ALL.iter().map(|&colour| {
        let picked = colour == draft.colour;
        let shade = look::heading(colour);
        el().key(words::choice_key("colour", words::colour(colour)))
            .label(words::colour(colour))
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
            .on_press(move |s: &mut State| s.edit_heading(|draft| draft.colour = colour))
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
        parts::tile(el(), draft.colour, picked)
            .key(words::choice_key("drawing", words::drawing(drawing)))
            .label(words::drawing(drawing))
            .checked(picked)
            .focusable(true)
            .w_full()
            .h(112.0)
            .radius(22.0)
            .center()
            .hover_border(tones.soft.color())
            .on_press(move |s: &mut State| s.edit_heading(|draft| draft.drawing = drawing))
            .child(art::heading(drawing, draft.colour).size(76.0, 76.0))
    });
    let unnamed = blank(&draft.name.text);
    let sheet = parts::scrolling_sheet(
        720.0,
        GAP,
        col()
            .px(INSET)
            .pt(INSET)
            .gap(GAP)
            .child(parts::labelled(
                parts::label("Name"),
                parts::field(
                    "heading-name",
                    &draft.name,
                    "Like Repairs, Materials or Taxes",
                    State::heading_name,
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
        col().px(INSET).pt(GAP).pb(INSET).child(parts::save_row(
            row()
                .grow(1.0)
                .children((unnamed && form.tried).then(|| parts::problem(words::NAME_THE_HEADING))),
            parts::save_button("save-heading", save, !unnamed, |s: &mut State| {
                s.save_heading()
            }),
        )),
    );
    let shown = if unnamed {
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
        .child(parts::heading_tile(shown, (draft.colour, draft.drawing), 100.0, true).h(220.0))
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
