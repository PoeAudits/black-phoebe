use rune::{El, col, el, row, text};

use super::parts::{self, SIDE};
use super::state::State;
use super::words;
use crate::art::{self, Frame, HouseLook, Icon};
use crate::ledger::{Filter, HouseId};
use crate::look::{self, ACCENT, INK, INK_2, INK_3, PAPER, Srgb};
use crate::store::Store;

pub(super) fn view(state: &State, store: &Store) -> El {
    let houses = store.houses_by_recency();
    let greeting = col()
        .gap(10.0)
        .children(state.today().and_then(words::day_name).map(parts::eyebrow))
        .child(
            text(if houses.is_empty() {
                "Welcome to your house book"
            } else {
                "Which house are we working on?"
            })
            .font(look::TITLE)
            .color(INK.color()),
        );
    let header = row()
        .w_full()
        .px(SIDE)
        .pt(44.0)
        .pb(28.0)
        .center_y()
        .justify_between()
        .child(greeting)
        .children(houses.first().map(|(id, house)| {
            let id = *id;
            continue_pill(id, &house.name)
        }));
    let body = if houses.is_empty() {
        empty()
    } else {
        let look_of = |id: HouseId| {
            store
                .ledger()
                .houses()
                .position(|(other, _)| other == id)
                .map_or(HouseLook::Craftsman, HouseLook::nth)
        };
        let cards = houses.iter().map(|(id, house)| {
            let basis = store.ledger().totals(&Filter::house(*id)).basis();
            card(*id, look_of(*id), &house.name, &house.town, basis)
        });
        el().w_full()
            .equal_columns(3)
            .gaps(28.0, 28.0)
            .children(cards)
            .child(add_card())
    };
    parts::screen(state, header, body)
}

fn continue_pill(id: HouseId, name: &str) -> El {
    row()
        .key("continue")
        .role("button")
        .label(format!("Continue with {name}"))
        .focusable(true)
        .h(68.0)
        .pl(26.0)
        .pr(12.0)
        .radius(34.0)
        .gap(18.0)
        .center_y()
        .fill(INK.color())
        .hover_fill(Srgb::hex(0x3a322d).color())
        .press_scale(0.98)
        .on_press(move |s: &mut State| s.open_house(id))
        .child(
            col()
                .gap(2.0)
                .child(
                    text("Last time")
                        .font(look::SMALL)
                        .color(Srgb::hex(0xc9bdb1).color()),
                )
                .child(
                    text(name.to_owned())
                        .font(look::STRONG)
                        .color(look::CREAM.color())
                        .max_lines(1),
                ),
        )
        .child(
            el().size(46.0, 46.0)
                .radius(23.0)
                .fill(PAPER.color())
                .center()
                .child(art::icon(Icon::Go, INK.color()).size(24.0, 24.0)),
        )
}

fn card(id: HouseId, look: HouseLook, name: &str, town: &str, basis: crate::ledger::Money) -> El {
    col()
        .key(super::words::key("house", id))
        .role("button")
        .label(format!("Open {name}"))
        .focusable(true)
        .w_full()
        .radius(28.0)
        .clip_rounded(28.0)
        .fill(PAPER.color())
        .border(1.0, look::line())
        .hover_border(ACCENT.alpha(0.5))
        .press_scale(0.99)
        .on_press(move |s: &mut State| s.open_house(id))
        .child(art::house(look, Frame::Wide).w_full().h(210.0))
        .child(
            col()
                .w_full()
                .px(28.0)
                .pt(22.0)
                .pb(26.0)
                .gap(4.0)
                .child(
                    text(name.to_owned())
                        .font(look::NAME)
                        .color(INK.color())
                        .max_lines(1),
                )
                .child(
                    text(if town.is_empty() {
                        " ".to_owned()
                    } else {
                        town.to_owned()
                    })
                    .font(look::BODY)
                    .color(INK_3.color())
                    .max_lines(1),
                )
                .child(
                    row()
                        .w_full()
                        .pt(18.0)
                        .center_y()
                        .justify_between()
                        .child(
                            col().gap(4.0).child(parts::eyebrow("Total Basis")).child(
                                text(words::whole(basis))
                                    .font(look::AMOUNT)
                                    .color(INK.color()),
                            ),
                        )
                        .child(
                            row()
                                .h(48.0)
                                .px(20.0)
                                .gap(8.0)
                                .radius(24.0)
                                .center_y()
                                .fill(Srgb::hex(0xf0dfd0).color())
                                .child(text("Open").font(look::BUTTON).color(ACCENT.color()))
                                .child(art::icon(Icon::Go, ACCENT.color()).size(22.0, 22.0)),
                        ),
                ),
        )
}

fn add_card() -> El {
    col()
        .key("add-house")
        .role("button")
        .label("Add a house")
        .focusable(true)
        .w_full()
        .min_h(380.0)
        .radius(28.0)
        .border(2.5, INK.alpha(0.18))
        .border_dash(10.0, 8.0)
        .hover_fill(PAPER.alpha(0.7))
        .center()
        .gap(18.0)
        .on_press(|s: &mut State| s.start_house())
        .child(
            el().size(72.0, 72.0)
                .radius(36.0)
                .fill(INK.color())
                .center()
                .child(art::icon(Icon::Plus, look::CREAM.color()).size(32.0, 32.0)),
        )
        .child(text("Add a house").font(look::NAME).color(INK_2.color()))
}

fn empty() -> El {
    col().w_full().items_center().pt(12.0).child(
        col()
            .key("empty-houses")
            .w(720.0)
            .radius(32.0)
            .clip_rounded(32.0)
            .fill(PAPER.color())
            .border(1.0, look::line())
            .child(
                art::house(HouseLook::Craftsman, Frame::Wide)
                    .w_full()
                    .h(300.0),
            )
            .child(
                col()
                    .w_full()
                    .px(48.0)
                    .pt(34.0)
                    .pb(44.0)
                    .gap(12.0)
                    .items_center()
                    .child(text("No houses yet").font(look::HEADING).color(INK.color()))
                    .child(
                        text("Add the first house, and its book starts here.")
                            .font(look::BODY)
                            .color(INK_2.color()),
                    )
                    .child(el().h(14.0))
                    .child(parts::dark_button(
                        "add-first-house",
                        "Add a house",
                        Icon::Plus,
                        |s: &mut State| s.start_house(),
                    )),
            ),
    )
}
