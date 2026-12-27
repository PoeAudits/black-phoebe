use std::collections::BTreeMap;

use rune::{Cx, El, ScrollSpec, Tx, col, el, row, text};

use super::entry::{self, Entry, Press, Width};
use super::find::Hand;
use super::parts::{self, SIDE, ring_disc};
use super::state::{Back, State};
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Filter, Heading, HeadingId, HouseId, Ledger, Line, LineId, Subtotal};
use crate::look::{self, CREAM, INK, OUTLINE, PAPER};
use crate::store::Store;

mod bar;

const EDGE: f32 = 2.0;
const ROUND: f32 = 16.0;
const INSET: f32 = 10.0;
const NARROWEST: f32 = 1180.0;

pub(super) fn view(state: &State, cx: &Cx<State>, store: &Store, house: HouseId) -> El {
    let header = parts::header(
        parts::back("back", "Back to the book", move |s: &mut State| {
            s.show_book(house, None);
        }),
        parts::house_title(store, house),
        parts::dark_button(
            "add-line",
            "Add an expense",
            Icon::Plus,
            move |s: &mut State| s.start_line(house),
        ),
    );
    let ledger = store.ledger();
    let all = ledger.totals(&Filter::house(house));
    if all.lines() == 0 {
        return parts::frame(state, header, empty());
    }
    let filter = state.find.filter(house);
    let shown = ledger.totals(&filter);
    let mut under: BTreeMap<HeadingId, Vec<(LineId, &Line)>> = BTreeMap::new();
    for (id, line) in ledger.lines(&filter) {
        under.entry(line.heading).or_default().push((id, line));
    }
    let room = cx.layout("every-line").map_or(NARROWEST, |r| r[2]) - 2.0 * SIDE;
    parts::frame(
        state,
        header,
        col()
            .child(bar::view(state, ledger, house, &all, &shown, room))
            .child(
                col()
                    .key("every-line")
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .scroll_anchor()
                    .on_scroll_offset({
                        let scrolled = state.find.scrolled();
                        move |at| {
                            scrolled.set(at.offset[1]);
                        }
                    })
                    .on_mount(settle)
                    .child(
                        col()
                            .key("rows")
                            .w_full()
                            .px(SIDE)
                            .pb(26.0)
                            .children(ledger.headings().filter_map(|(id, heading)| {
                                Some(section(
                                    state,
                                    ledger,
                                    (id, heading),
                                    shown.heading(id),
                                    under.get(&id)?,
                                    room,
                                ))
                            }))
                            .children((shown.lines() == 0).then(nothing)),
                    ),
            ),
    )
}

fn settle(state: &mut State, tx: &mut Tx) {
    let row = state.reveal.map(|id| words::key("line", id));
    let Some(place) = state.find.take_place() else {
        if let Some(row) = row {
            tx.scroll_center_in("every-line", row);
        }
        return;
    };
    tx.scroll_to_instant("every-line", 0.0, place);
    if let Some(row) = row {
        tx.scroll_into_view_in("every-line", row);
    }
}

fn section(
    state: &State,
    ledger: &Ledger,
    (id, heading): (HeadingId, &Heading),
    sub: Subtotal,
    lines: &[(LineId, &Line)],
    room: f32,
) -> El {
    col()
        .key(words::key("section", id))
        .w_full()
        .pb(30.0)
        .child(
            col()
                .w_full()
                .sticky_top(0.0)
                .fill(CREAM.color())
                .child(band(id, heading, sub)),
        )
        .children(
            lines
                .iter()
                .enumerate()
                .map(|(at, line)| line_row(state, ledger, *line, at + 1 == lines.len(), room)),
        )
}

fn band(id: HeadingId, heading: &Heading, sub: Subtotal) -> El {
    let tones = look::tones(heading.colour);
    let ink = tones.on_full.color();
    let face = row()
        .w_full()
        .h(60.0)
        .pl(12.0)
        .pr(24.0)
        .gap(16.0)
        .center_y()
        .child(ring_disc(heading, 46.0))
        .child(
            row()
                .grow(1.0)
                .min_w(0.0)
                .gap(14.0)
                .center_y()
                .child(
                    text(heading.name.clone())
                        .key("name")
                        .font(look::NAME)
                        .color(ink)
                        .truncate(),
                )
                .child(
                    text(words::with_miles(words::lines(sub.lines), sub.miles))
                        .key("count")
                        .font(look::SMALL)
                        .color(ink)
                        .max_lines(1),
                ),
        )
        .child(
            text(sub.money.to_string())
                .key("total")
                .font(look::NAME)
                .color(ink)
                .max_lines(1),
        );
    col()
        .key(words::key("band", id))
        .w_full()
        .radius(ROUND)
        .clip_rounded(ROUND)
        .fill(tones.full.color())
        .border(EDGE, OUTLINE.color())
        .child(face)
        .child(el().w_full().h(10.0).fill(tones.full.shade(0.28).color()))
}

fn line_row(
    state: &State,
    ledger: &Ledger,
    (id, line): (LineId, &Line),
    last: bool,
    room: f32,
) -> El {
    let (bottom, under) = match last {
        true => (ROUND, EDGE),
        false => (0.0, 0.0),
    };
    let inner = (bottom - EDGE).max(0.0);
    let row = col()
        .w_full()
        .child(
            entry::view(Entry {
                ledger,
                id,
                line,
                with_disc: false,
                marked: state.reveal == Some(id),
                press: match state.find.hand {
                    Hand::Highlighting { tag, .. } => Press::Highlight(tag),
                    Hand::Free | Hand::PickingUp => Press::Open(Back::Lines { house: line.house }),
                },
                width: Width::Page,
                room: room - 2.0 * (INSET + EDGE),
            })
            .radius(0.0),
        )
        .children((!last).then(entry::rule));
    col().w_full().px(INSET).child(
        col()
            .w_full()
            .px(EDGE)
            .pb(under)
            .corners([0.0, 0.0, bottom, bottom])
            .fill(OUTLINE.color())
            .child(
                col()
                    .w_full()
                    .corners([0.0, 0.0, inner, inner])
                    .clip_corners([0.0, 0.0, inner, inner])
                    .fill(PAPER.color())
                    .child(row),
            ),
    )
}

fn show_all() -> El {
    row()
        .key("show-all")
        .label("Show every line")
        .focusable(true)
        .h(52.0)
        .px(26.0)
        .radius(26.0)
        .center()
        .fill(PAPER.color())
        .border(1.5, INK.alpha(0.3))
        .hover_border(INK.color())
        .press_scale(0.97)
        .on_press_tx(|s: &mut State, tx: &mut Tx| {
            s.find.clear();
            tx.scroll_to_instant("every-line", 0.0, 0.0);
        })
        .child(
            text("Show every line")
                .font(look::BUTTON)
                .color(INK.color())
                .max_lines(1),
        )
}

fn nothing() -> El {
    col()
        .key("nothing-found")
        .w_full()
        .py(44.0)
        .radius(32.0)
        .fill(PAPER.color())
        .border(2.0, INK.alpha(0.12))
        .border_dash(10.0, 8.0)
        .items_center()
        .gap(22.0)
        .child(
            text("No lines found")
                .font(look::HEADING)
                .color(INK.color()),
        )
        .child(show_all())
}

fn empty() -> El {
    col().key("empty-lines").w_full().px(SIDE).child(
        col()
            .w_full()
            .py(56.0)
            .radius(32.0)
            .fill(PAPER.color())
            .border(2.0, INK.alpha(0.12))
            .border_dash(10.0, 8.0)
            .items_center()
            .gap(14.0)
            .child(art::receipt().size(150.0, 150.0))
            .child(text("No lines yet").font(look::HEADING).color(INK.color())),
    )
}
