use rune::{El, ScrollSpec, Span, col, el, rich, row, text};

use super::entry::{self, Entry, Width};
use super::parts::{self, SIDE, ring_disc};
use super::state::{Back, State};
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Filter, Heading, HeadingId, HouseId, Line, LineId};
use crate::look::{self, INK, INK_2, OUTLINE, PAPER};
use crate::store::Store;

const EDGE: f32 = 2.0;
const ROUND: f32 = 16.0;
const INSET: f32 = 10.0;

enum Row {
    Title {
        lines: usize,
        basis: String,
    },
    Band {
        id: HeadingId,
        heading: Heading,
        total: String,
        count: usize,
    },
    Entry {
        id: LineId,
        line: Line,
        heading: Heading,
        last: bool,
    },
    Gap(HeadingId),
}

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
    let rows = rows(store, house);
    if rows.is_empty() {
        return parts::list_screen(state, header, empty());
    }
    let list = col().key("every-line").scroll(ScrollSpec::default()).child(
        col()
            .key("rows")
            .w_full()
            .px(SIDE)
            .pt(4.0)
            .pb(56.0)
            .children(rows.iter().map(|r| shown(state, r))),
    );
    parts::list_screen(state, header, list)
}

type Section<'a> = (HeadingId, &'a Heading, Vec<(LineId, &'a Line)>);

fn rows(store: &Store, house: HouseId) -> Vec<Row> {
    let ledger = store.ledger();
    let filter = Filter::house(house);
    let totals = ledger.totals(&filter);
    let sections: Vec<Section> = ledger
        .headings()
        .map(|(id, heading)| {
            let lines = ledger
                .lines(&filter)
                .filter(|(_, l)| l.heading == id)
                .collect();
            (id, heading, lines)
        })
        .filter(|(_, _, lines): &(_, _, Vec<_>)| !lines.is_empty())
        .collect();
    if sections.is_empty() {
        return Vec::new();
    }
    let mut out = vec![Row::Title {
        lines: sections.iter().map(|(_, _, lines)| lines.len()).sum(),
        basis: totals.basis().to_string(),
    }];
    for (id, heading, lines) in sections {
        out.push(Row::Band {
            id,
            heading: heading.clone(),
            total: totals.heading(id).money.to_string(),
            count: lines.len(),
        });
        let last = lines.len().saturating_sub(1);
        out.extend(
            lines
                .into_iter()
                .enumerate()
                .map(|(i, (line_id, line))| Row::Entry {
                    id: line_id,
                    line: line.clone(),
                    heading: heading.clone(),
                    last: i == last,
                }),
        );
        out.push(Row::Gap(id));
    }
    out
}

fn shown(state: &State, row_data: &Row) -> El {
    match row_data {
        Row::Title { lines, basis } => title(*lines, basis),
        Row::Band {
            id,
            heading,
            total,
            count,
        } => band(*id, heading, total, *count),
        Row::Entry {
            id,
            line,
            heading,
            last,
        } => line_row(state, *id, line, heading, *last),
        Row::Gap(id) => el().key(words::key("gap", id)).w_full().h(30.0),
    }
}

fn title(lines: usize, basis: &str) -> El {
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

fn band(id: HeadingId, heading: &Heading, total: &str, count: usize) -> El {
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
                    text(words::lines(count))
                        .key("count")
                        .font(look::SMALL)
                        .color(ink)
                        .max_lines(1),
                ),
        )
        .child(
            text(total.to_owned())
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

fn line_row(state: &State, id: LineId, line: &Line, heading: &Heading, last: bool) -> El {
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
