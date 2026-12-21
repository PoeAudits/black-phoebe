use rune::{El, col, el, row, text};

use super::parts;
use super::state::State;
use crate::art::{self, Frame, HouseLook};
use crate::look::{self, INK, INK_3, PAPER};
use crate::store::Store;

pub(super) fn view(state: &State, store: &Store) -> El {
    let draft = &state.house;
    let header = parts::header(
        parts::back("back", "All houses", |s: &mut State| s.show_houses()),
        text("Add a house").font(look::HEADING).color(INK.color()),
        el(),
    );
    let blank = draft.name.text.trim().is_empty();
    let look = HouseLook::nth(store.ledger().houses().count());
    let sheet = col()
        .key("sheet")
        .w(620.0)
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
                    "house-name",
                    &draft.name,
                    "The street address works well",
                    |s: &mut State| &mut s.house.name,
                )),
        )
        .child(
            col()
                .gap(14.0)
                .child(
                    row()
                        .gap(10.0)
                        .items_end()
                        .child(parts::label("Town"))
                        .child(text("optional").font(look::SMALL).color(INK_3.color())),
                )
                .child(parts::field(
                    "house-town",
                    &draft.town,
                    "Town or city",
                    |s: &mut State| &mut s.house.town,
                )),
        )
        .child(
            row()
                .w_full()
                .gap(20.0)
                .center_y()
                .child(row().grow(1.0).children(
                    (blank && draft.tried).then(|| parts::problem("Give the house a name.")),
                ))
                .child(parts::save_button(
                    "save-house",
                    "Save house",
                    !blank,
                    |s: &mut State| s.save_house(),
                )),
        );
    let preview = col()
        .key("preview")
        .w(420.0)
        .radius(28.0)
        .clip_rounded(28.0)
        .fill(PAPER.color())
        .border(1.0, look::line())
        .child(art::house(look, Frame::Wide).w_full().h(220.0))
        .child(
            col()
                .w_full()
                .px(28.0)
                .pt(22.0)
                .pb(28.0)
                .gap(4.0)
                .child(
                    text(if blank {
                        "Your next house".to_owned()
                    } else {
                        draft.name.text.trim().to_owned()
                    })
                    .font(look::NAME)
                    .color(if blank { INK_3.color() } else { INK.color() })
                    .max_lines(1),
                )
                .child(
                    text(draft.town.text.trim().to_owned())
                        .font(look::BODY)
                        .color(INK_3.color())
                        .max_lines(1),
                ),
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
