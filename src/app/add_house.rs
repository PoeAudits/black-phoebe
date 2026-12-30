use rune::{El, col, el, row, text};

use super::page::{Ask, HouseForm};
use super::parts;
use super::state::State;
use super::words;
use crate::art::{self, Frame};
use crate::ledger::blank;
use crate::look::{self, INK, INK_3, PAPER};
use crate::store::Store;

pub(super) fn view(state: &State, store: &Store, form: &HouseForm) -> El {
    let draft = &form.draft;
    let header = parts::form_header("All houses", "Add a house", el());
    let question = match form.ask {
        Ask::Nothing | Ask::Delete => None,
        Ask::Leave(exit) => Some(parts::leave_question("house", exit)),
    };
    let unnamed = blank(&draft.name.text);
    let sheet = parts::sheet(620.0)
        .child(parts::labelled(
            parts::label("Name"),
            parts::field(
                "house-name",
                &draft.name,
                "The street address works well",
                |s: &mut State| s.house_text(|draft| &mut draft.name),
            ),
        ))
        .child(parts::labelled(
            row()
                .gap(10.0)
                .items_end()
                .child(parts::label("Town"))
                .child(text("optional").font(look::SMALL).color(INK_3.color())),
            parts::field(
                "house-town",
                &draft.town,
                "Town or city",
                |s: &mut State| s.house_text(|draft| &mut draft.town),
            ),
        ))
        .child(parts::save_row(
            row()
                .grow(1.0)
                .children((unnamed && form.tried).then(|| parts::problem(words::NAME_THE_HOUSE))),
            parts::save_button("save-house", "Save house", !unnamed, |s: &mut State| {
                s.save_house()
            }),
        ));
    let preview = col()
        .key("preview")
        .w(420.0)
        .radius(28.0)
        .clip_rounded(28.0)
        .fill(PAPER.color())
        .border(1.0, look::line())
        .child(
            art::house(parts::next_house_look(store), Frame::Wide)
                .w_full()
                .h(220.0),
        )
        .child(
            col()
                .w_full()
                .px(28.0)
                .pt(22.0)
                .pb(28.0)
                .gap(4.0)
                .child(
                    text(if unnamed {
                        "Your next house".to_owned()
                    } else {
                        draft.name.text.trim().to_owned()
                    })
                    .font(look::NAME)
                    .color(if unnamed { INK_3.color() } else { INK.color() })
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
    parts::screen(
        state,
        header,
        col().w_full().gap(20.0).children(question).child(body),
    )
}
