use rune::{El, TextEdit, col, el, row, text};

use super::form::{Draft, Form, focused, named};
use super::page::Page;
use super::parts;
use super::state::State;
use super::words;
use crate::art::{self, Frame};
use crate::ledger::{Action, Applied, House};
use crate::look::{self, INK, INK_3, PAPER};
use crate::store::Store;

pub(super) struct HouseDraft {
    pub(super) name: TextEdit,
    pub(super) town: TextEdit,
}

impl Draft for HouseDraft {
    type Value = House;
    type Made = House;
    type Problem = &'static str;
    type Target = ();

    fn value(&self) -> House {
        House {
            name: self.name.text.clone(),
            town: self.town.text.clone(),
        }
        .tidied()
    }

    fn made(&self) -> Result<House, &'static str> {
        named(self.value(), |house| &house.name, words::NAME_THE_HOUSE)
    }

    fn form(page: &mut Page) -> Option<&mut Form<HouseDraft>> {
        match page {
            Page::AddHouse(form) => Some(form),
            _ => None,
        }
    }
}

impl State {
    pub(super) fn start_house(&mut self) {
        let draft = HouseDraft {
            name: focused(),
            town: TextEdit::default(),
        };
        self.cover(Page::AddHouse(Form::new(draft, ())));
    }

    pub(super) fn save_house(&mut self) {
        let Some((house, ())) = self.attempt::<HouseDraft>() else {
            return;
        };
        if let Some(Applied::HouseAdded(id)) = self.apply(Action::AddHouse(house)) {
            self.show_book(id, None);
        }
    }
}

pub(super) fn view(state: &State, store: &Store, form: &Form<HouseDraft>) -> El {
    let draft = &form.draft;
    let header = parts::form_header("All houses", "Add a house", el());
    let question = parts::asked(form.ask, "house", None);
    let house = draft.made().ok();
    let sheet = parts::sheet(620.0)
        .child(parts::labelled(
            parts::label("Name"),
            parts::field(
                "house-name",
                &draft.name,
                "The street address works well",
                |draft: &mut HouseDraft| &mut draft.name,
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
                |draft: &mut HouseDraft| &mut draft.town,
            ),
        ))
        .child(parts::name_footer(
            form,
            "save-house",
            "Save house",
            State::save_house,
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
                    text(house.map_or_else(|| "Your next house".to_owned(), |house| house.name))
                        .font(look::NAME)
                        .color(if form.ready() {
                            INK.color()
                        } else {
                            INK_3.color()
                        })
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
