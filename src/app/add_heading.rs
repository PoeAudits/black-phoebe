use rune::{El, col, el, row, text};

use super::parts;
use super::state::{Form, State};
use crate::art::{self, Icon};
use crate::ledger::{Colour, Drawing, HouseId};
use crate::look::{self, INK, INK_2, INK_3, PAPER};

pub(super) fn view(state: &State, house: HouseId, form: Form) -> El {
    let draft = &state.heading;
    let header = parts::header(
        parts::back("back", "Back", move |s: &mut State| {
            s.back_to_line(house, form)
        }),
        text("New heading").font(look::HEADING).color(INK.color()),
        el(),
    );
    let tones = look::tones(draft.colour);
    let swatches = Colour::ALL.iter().map(|&colour| {
        let picked = colour == draft.colour;
        let shade = look::heading(colour);
        el().key(format!("colour/{colour:?}").to_lowercase())
            .role("button")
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
            .role("button")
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
        .padding(36.0)
        .gap(30.0)
        .radius(28.0)
        .fill(PAPER.color())
        .border(1.0, look::line())
        .child(
            col()
                .gap(14.0)
                .child(parts::label("Name"))
                .child(parts::field(
                    "heading-name",
                    &draft.name,
                    "Like Repairs, Materials or Taxes",
                    |s: &mut State| &mut s.heading.name,
                )),
        )
        .child(
            col().gap(14.0).child(parts::label("Colour")).child(
                el().w(386.0)
                    .equal_columns(5)
                    .gaps(14.0, 14.0)
                    .children(swatches),
            ),
        )
        .child(
            col().gap(14.0).child(parts::label("Drawing")).child(
                el().w_full()
                    .equal_columns(4)
                    .gaps(12.0, 12.0)
                    .children(tiles),
            ),
        )
        .child(
            row()
                .w_full()
                .gap(20.0)
                .center_y()
                .child(row().grow(1.0).children(
                    (blank && draft.tried).then(|| parts::problem("Give the heading a name.")),
                ))
                .child(parts::save_button(
                    "save-heading",
                    "Save heading",
                    !blank,
                    move |s: &mut State| s.save_heading(house, form),
                )),
        );
    let shown = if blank {
        "New heading".to_owned()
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
        );
    let body = row()
        .w_full()
        .gap(48.0)
        .items_start()
        .justify_center()
        .child(sheet)
        .child(preview);
    parts::screen(state, header, body)
}
