use rune::{El, col, el, row, text};

use super::parts;
use super::state::State;
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Filter, Heading, HeadingId, HouseId, Miles, Money};
use crate::look::{self, INK, INK_2, INK_3, PAPER, SAND};
use crate::store::Store;

mod bar;
mod cards;
mod entry;
mod panel;

struct Share<'a> {
    id: HeadingId,
    heading: &'a Heading,
    money: Money,
    miles: Miles,
    count: usize,
}

fn shares(store: &Store, house: HouseId) -> Vec<Share<'_>> {
    let ledger = store.ledger();
    let filter = Filter::house(house);
    let totals = ledger.totals(&filter);
    let mut found: Vec<Share> = ledger
        .headings()
        .filter_map(|(id, heading)| {
            let count = ledger
                .lines(&filter)
                .filter(|(_, l)| l.heading == id)
                .count();
            if count == 0 {
                return None;
            }
            let sub = totals.heading(id);
            Some(Share {
                id,
                heading,
                money: sub.money,
                miles: sub.miles,
                count,
            })
        })
        .collect();
    found.sort_by_key(|s| std::cmp::Reverse(s.money.cents()));
    found
}

pub(super) fn view(state: &State, store: &Store, house: HouseId, open: Option<HeadingId>) -> El {
    let header = parts::header(
        parts::back("back", "All houses", |s: &mut State| s.show_houses()),
        parts::house_title(store, house),
        parts::dark_button(
            "add-line",
            "Add an expense",
            Icon::Plus,
            move |s: &mut State| s.start_line(house),
        ),
    );
    let totals = store.ledger().totals(&Filter::house(house));
    let shares = shares(store, house);
    let open = shares.iter().find(|s| Some(s.id) == open);
    let body = col().w_full().gap(30.0);
    if shares.is_empty() {
        let body = body
            .child(basis(totals.basis(), totals.miles(), None))
            .child(empty(house));
        return parts::screen(state, header, body);
    }
    let basis_cents = totals.basis().cents();
    let body = body
        .child(basis(totals.basis(), totals.miles(), Some(house)))
        .children(bar::view(house, &shares, basis_cents, open.map(|s| s.id)))
        .child(
            row()
                .w_full()
                .gap(28.0)
                .items_start()
                .child(cards::view(house, &shares, basis_cents, open.map(|s| s.id)))
                .child(panel::view(state, store, house, open, basis_cents)),
        );
    parts::screen(state, header, body)
}

fn basis(money: Money, miles: Miles, every_line: Option<HouseId>) -> El {
    let (dollars, cents) = words::split_cents(money);
    let figure = row()
        .key("basis")
        .items_end()
        .child(text(dollars).font(look::BIG).color(INK.color()))
        .child(
            text(cents)
                .font(look::BIG_CENTS)
                .color(INK_3.color())
                .pb(8.0),
        );
    let mut line = row().gap(24.0).center_y().child(figure);
    if miles.tenths() > 0 {
        line = line.child(
            row()
                .key("miles")
                .h(48.0)
                .px(20.0)
                .gap(10.0)
                .radius(24.0)
                .center_y()
                .fill(SAND.color())
                .child(art::icon(Icon::Car, INK_2.color()).size(24.0, 24.0))
                .child(
                    text(miles.to_string())
                        .font(look::STRONG)
                        .color(INK.color()),
                )
                .child(text("kept apart").font(look::BODY).color(INK_3.color())),
        );
    }
    row()
        .w_full()
        .items_end()
        .child(
            col()
                .grow(1.0)
                .gap(6.0)
                .child(parts::eyebrow("Total Basis"))
                .child(line),
        )
        .children(every_line.map(|house| {
            parts::light_button("every-line", "See every line", Icon::Go, move |s| {
                s.show_lines(house);
            })
        }))
}

fn disc(heading: &Heading, size: f32, on_tint: bool) -> El {
    let tones = look::tones(heading.colour);
    el().size(size, size)
        .radius(size / 2.0)
        .fill(if on_tint {
            PAPER.color()
        } else {
            tones.tint.color()
        })
        .center()
        .child(art::heading(heading.drawing, heading.colour).size(size * 0.72, size * 0.72))
}

fn empty(house: HouseId) -> El {
    col()
        .key("empty-book")
        .w_full()
        .py(56.0)
        .radius(32.0)
        .fill(PAPER.color())
        .border(2.0, INK.alpha(0.12))
        .border_dash(10.0, 8.0)
        .items_center()
        .gap(14.0)
        .child(art::receipt().size(150.0, 150.0))
        .child(
            text("Nothing in this book yet")
                .font(look::HEADING)
                .color(INK.color()),
        )
        .child(
            text("Add the first expense, and you will see where the money goes.")
                .font(look::BODY)
                .color(INK_2.color()),
        )
        .child(el().h(12.0))
        .child(parts::dark_button(
            "add-first-line",
            "Add the first expense",
            Icon::Plus,
            move |s: &mut State| s.start_line(house),
        ))
}
