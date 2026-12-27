use rune::{El, ScrollSpec, Span, col, el, rich, row, text};

use super::entry::{self, Entry, Width};
use super::parts::{self, SIDE, ring_disc};
use super::state::{Back, State};
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Date, Filter, Heading, HeadingId, HouseId, Line, LineId, Money, Subtotal};
use crate::look::{self, INK, INK_2, OUTLINE, PAPER};
use crate::store::Store;

const EDGE: f32 = 2.0;
const ROUND: f32 = 16.0;
const INSET: f32 = 10.0;

pub(super) fn view(state: &State, store: &Store, house: HouseId) -> El {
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
    let totals = ledger.totals(&Filter::house(house));
    if totals.lines() == 0 {
        return parts::frame(state, header, empty());
    }
    let mut rows = vec![title(totals.lines(), totals.basis())];
    for (id, heading) in ledger.headings() {
        let sub = totals.heading(id);
        if sub.lines == 0 {
            continue;
        }
        rows.push(band(id, heading, sub));
        let filter = Filter {
            heading: Some(id),
            ..Filter::house(house)
        };
        let mut lines = ledger.lines(&filter).peekable();
        while let Some((line_id, line)) = lines.next() {
            rows.push(line_row(
                state,
                line_id,
                line,
                ledger.day(line_id),
                heading,
                lines.peek().is_none(),
            ));
        }
        rows.push(el().key(words::key("gap", id)).w_full().h(30.0));
    }
    let list = col().key("every-line").scroll(ScrollSpec::default()).child(
        col()
            .key("rows")
            .w_full()
            .px(SIDE)
            .pt(4.0)
            .pb(56.0)
            .children(rows),
    );
    parts::frame(state, header, list)
}

fn title(lines: usize, basis: Money) -> El {
    let count = format!("{} · Total Basis ", words::lines(lines));
    let start = count.len();
    let about = format!("{count}{basis}");
    let end = about.len();
    row()
        .key("every-line-title")
        .w_full()
        .pb(24.0)
        .gap(20.0)
        .items_end()
        .child(text("Every line").font(look::HEADING).color(INK.color()))
        .child(
            rich(
                about,
                vec![Span::new(start, end).weight(700.0).color(INK.color())],
            )
            .key("every-line-about")
            .font(look::BODY)
            .color(INK_2.color())
            .pb(4.0),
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
                    text(words::lines(sub.lines))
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
    id: LineId,
    line: &Line,
    day: Option<Date>,
    heading: &Heading,
    last: bool,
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
                id,
                line,
                day,
                heading: Some(heading),
                with_disc: false,
                marked: state.reveal == Some(id),
                from: Back::Lines { house: line.house },
                width: Width::Page,
            })
            .px(22.0)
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
