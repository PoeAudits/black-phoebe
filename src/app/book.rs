use rune::{Cx, El, col, el, row, text};

use super::parts::{self, disc, ring_disc};
use super::state::State;
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Filter, Heading, HeadingId, HouseId, Ledger, Miles, Money, Subtotal, Totals};
use crate::look::{self, INK, INK_2, INK_3, PAPER, SAND, Srgb};
use crate::store::Store;

mod bar;
mod cards;
mod panel;
mod payees;

const INK_LINE: Srgb = look::OUTLINE;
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

fn widths(parts: &[i64], room: f32, least: f32) -> Vec<f32> {
    let count = parts.len().max(1) as f32;
    let least = least.min(room / count);
    let whole: i64 = parts.iter().map(|p| (*p).max(0)).sum();
    let share = |p: i64| match whole {
        0 => 1.0 / count,
        _ => p.max(0) as f32 / whole as f32,
    };
    let small: Vec<bool> = parts.iter().map(|p| share(*p) * room < least).collect();
    let fixed = small.iter().filter(|s| **s).count() as f32 * least;
    let rest: f32 = parts
        .iter()
        .zip(&small)
        .filter(|(_, s)| !**s)
        .map(|(p, _)| share(*p))
        .sum();
    parts
        .iter()
        .zip(&small)
        .map(|(p, s)| match *s || rest <= 0.0 {
            true => least,
            false => share(*p) / rest * (room - fixed),
        })
        .collect()
}

struct Share<'a> {
    id: HeadingId,
    heading: &'a Heading,
    sub: Subtotal,
}

fn shares<'a>(ledger: &'a Ledger, totals: &Totals) -> Vec<Share<'a>> {
    let mut found: Vec<Share> = ledger
        .headings()
        .map(|(id, heading)| Share {
            id,
            heading,
            sub: totals.heading(id),
        })
        .filter(|share| share.sub.lines > 0)
        .collect();
    found.sort_by_key(|s| std::cmp::Reverse(s.sub.money.cents()));
    found
}

pub(super) fn view(
    state: &State,
    cx: &Cx<State>,
    store: &Store,
    house: HouseId,
    open: Option<HeadingId>,
) -> El {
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
    let shares = shares(store.ledger(), &totals);
    let open = shares.iter().find(|s| Some(s.id) == open);
    let body = col().w_full().gap(30.0);
    let head = basis(totals.basis(), totals.miles(), totals.lines(), shares.len());
    if shares.is_empty() {
        let body = body.child(head).child(empty(house));
        return parts::screen(state, header, body);
    }
    let basis_cents = totals.basis().cents();
    let room = |key: &str, fallback: f32| cx.layout(key).map_or(fallback, |r| r[2]);
    let left = col()
        .key("book-left")
        .w(740.0)
        .shrink()
        .min_w(0.0)
        .gap(12.0)
        .child(payees::view(
            state,
            store,
            house,
            open,
            room("payee-strip", 700.0),
        ))
        .child(cards::view(
            house,
            &shares,
            basis_cents,
            open.map(|s| s.id),
            cards::room(cx.layout("page"), cx.layout("heading-cards")),
        ));
    let body = body
        .gap(20.0)
        .child(bar::view(
            house,
            &shares,
            basis_cents,
            open.map(|s| s.id),
            room("bar", WIDE),
            head,
        ))
        .child(
            row()
                .w_full()
                .gap(24.0)
                .items_start()
                .child(left)
                .child(panel::view(
                    state,
                    store,
                    house,
                    open,
                    totals.lines(),
                    panel::per_sheet(
                        cx.layout("page"),
                        cx.layout("book-left"),
                        cx.layout("lines"),
                    ),
                )),
        );
    parts::screen(state, header, body)
}

fn basis(money: Money, miles: Miles, lines: usize, headings: usize) -> El {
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
    if miles.tenths() > 0 {
        line = line.child(
            row()
                .key("miles")
                .h(42.0)
                .px(18.0)
                .gap(10.0)
                .radius(21.0)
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
    let count = (lines > 0).then(|| {
        let under = match headings {
            1 => "1 heading".to_owned(),
            n => format!("{n} headings"),
        };
        text(format!("{} under {under}", words::lines(lines)))
            .key("basis-count")
            .font(look::BODY)
            .color(INK_3.color())
    });
    line.children(count)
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
