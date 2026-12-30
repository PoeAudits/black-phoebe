use rune::{Cx, El, col, el, row, text};

use super::page::BookPage;
use super::parts::{self, ring_disc};
use super::state::State;
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{
    Filter, Heading, HeadingId, HouseId, Ledger, Mileage, Money, Share, Subtotal, Totals,
};
use crate::look::{self, INK, INK_2, INK_3, SAND};
use crate::store::Store;

mod bar;
mod cards;
mod panel;
mod payees;

const WIDE: f32 = 1312.0;

fn heading_button(base: El, kind: &str, house: HouseId, id: HeadingId, label: String) -> El {
    base.key(words::key(kind, id))
        .label(label)
        .focusable(true)
        .hover_group_shared(words::key("heading", id))
        .on_press(move |s: &mut State| s.pick_heading(house, id))
}

fn wash(alpha: f32) -> El {
    el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .fill(INK.alpha(alpha))
        .group_opacity(0.0, 1.0)
}

fn widths(parts: &[Money], room: f32, least: f32) -> Vec<f32> {
    let least = least.min(room / parts.len().max(1) as f32);
    let sizes: Vec<f32> = parts
        .iter()
        .map(|part| part.cents().max(0) as f32)
        .collect();
    let mut small = vec![false; parts.len()];
    loop {
        let fixed = small.iter().filter(|small| **small).count() as f32 * least;
        let rest: f32 = (sizes.iter().zip(&small))
            .filter(|(_, small)| !**small)
            .map(|(size, _)| size)
            .sum();
        let widths: Vec<f32> = (sizes.iter().zip(&small))
            .map(|(size, small)| match *small || rest <= 0.0 {
                true => least,
                false => size / rest * (room - fixed),
            })
            .collect();
        let now: Vec<bool> = (widths.iter().zip(&small))
            .map(|(width, small)| *small || *width < least)
            .collect();
        if now == small {
            return widths;
        }
        small = now;
    }
}

struct Part<'a> {
    id: HeadingId,
    heading: &'a Heading,
    sub: Subtotal,
    share: Share,
}

fn headings<'a>(ledger: &'a Ledger, totals: &Totals) -> Vec<Part<'a>> {
    let split = totals.split();
    let mut found: Vec<Part> = ledger
        .headings()
        .map(|(id, heading)| (id, heading, totals.heading(id)))
        .filter(|(_, _, sub)| sub.lines > 0)
        .map(|(id, heading, sub)| Part {
            id,
            heading,
            sub,
            share: split.share(sub.money),
        })
        .collect();
    found.sort_by_key(|part| std::cmp::Reverse(part.sub.money));
    found
}

pub(super) fn view(state: &State, cx: &Cx<State>, store: &Store, page: &BookPage) -> El {
    let house = page.house;
    let ledger = store.ledger();
    let totals = ledger.totals(&Filter::house(house));
    let headings = headings(ledger, &totals);
    let open = headings.iter().find(|part| Some(part.id) == page.open);
    let offered = page.open;
    let header = parts::header(
        parts::back("All houses"),
        parts::house_title(store, house),
        parts::dark_button(
            "add-line",
            "Add an expense",
            Icon::Plus,
            move |s: &mut State| s.start_line(house, offered),
        ),
    );
    let body = col().w_full().gap(20.0);
    let head = basis(
        totals.basis(),
        totals.mileage(),
        totals.lines(),
        headings.len(),
    );
    if headings.is_empty() {
        return parts::screen(
            state,
            header,
            body.gap(30.0).child(head).child(empty(house)),
        );
    }
    let left = col()
        .key("book-left")
        .w(740.0)
        .shrink()
        .min_w(0.0)
        .gap(12.0)
        .child(payees::view(cx, ledger, page, open))
        .child(cards::view(
            house,
            &headings,
            page.open,
            cards::room(cx.layout("page"), cx.layout("heading-cards")),
        ));
    let bar = bar::view(
        house,
        &headings,
        page.open,
        cx.layout("bar").map_or(WIDE, |r| r[2]),
        head,
    );
    let panel = panel::view(cx, store, page, open, totals.lines());
    parts::screen(
        state,
        header,
        body.child(bar).child(
            row()
                .w_full()
                .gap(24.0)
                .items_start()
                .child(left)
                .child(panel),
        ),
    )
}

fn basis(money: Money, mileage: Mileage, lines: usize, headings: usize) -> El {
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
    let mut line = row()
        .key("basis-row")
        .flex_wrap()
        .gaps(6.0, 20.0)
        .center_y()
        .child(parts::eyebrow("Total Basis").pt(6.0))
        .child(figure);
    if !mileage.is_none() {
        line = line.child(
            row()
                .key("mileage")
                .h(42.0)
                .px(18.0)
                .gap(10.0)
                .radius(21.0)
                .center_y()
                .fill(SAND.color())
                .child(art::icon(Icon::Car, INK_2.color()).size(24.0, 24.0))
                .child(
                    text(mileage.to_string())
                        .font(look::STRONG)
                        .color(INK.color()),
                )
                .child(
                    text("mileage, kept apart")
                        .font(look::BODY)
                        .color(INK_3.color()),
                ),
        );
    }
    let count = (lines > 0).then(|| {
        text(format!(
            "{} under {}",
            words::lines(lines),
            words::count(headings, "heading", "headings")
        ))
        .key("basis-count")
        .font(look::BODY)
        .color(INK_3.color())
    });
    line.children(count)
}

fn empty(house: HouseId) -> El {
    parts::empty_card("empty-book")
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
            move |s: &mut State| s.start_line(house, None),
        ))
}

#[cfg(test)]
mod tests;
