use rune::{El, ScrollSpec, col, el, row, text};

use super::entry::{self, Entry, Width};
use super::parts::{self, SIDE};
use super::state::State;
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Filter, Heading, HeadingId, HouseId, Line, LineId};
use crate::look::{self, INK, INK_2, PAPER};
use crate::store::Store;

const EDGE: f32 = 1.5;

enum Row {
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
            .pt(12.0)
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
    let mut sections: Vec<Section> = ledger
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
    sections.sort_by_key(|(id, _, _)| std::cmp::Reverse(totals.heading(*id).money.cents()));
    let mut out = Vec::new();
    for (id, heading, lines) in sections {
        out.push(Row::Band {
            id,
            heading: heading.clone(),
            total: words::whole(totals.heading(id).money),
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
        Row::Gap(id) => el().key(words::key("gap", id)).w_full().h(28.0),
    }
}

fn band(id: HeadingId, heading: &Heading, total: &str, count: usize) -> El {
    let tones = look::tones(heading.colour);
    row()
        .key(words::key("band", id))
        .w_full()
        .h(80.0)
        .pr(24.0)
        .gap(16.0)
        .center_y()
        .corners([20.0, 20.0, 0.0, 0.0])
        .clip_rounded(20.0)
        .fill(tones.full.tint(0.2).color())
        .border_sides([EDGE, EDGE, 0.0, EDGE], tones.soft.color())
        .child(el().w(8.0).h_full().fill(tones.full.color()))
        .child(
            el().size(52.0, 52.0)
                .radius(26.0)
                .fill(PAPER.color())
                .center()
                .child(art::heading(heading.drawing, heading.colour).size(38.0, 38.0)),
        )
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
                        .color(INK.color())
                        .truncate(),
                )
                .child(
                    text(words::lines(count))
                        .key("count")
                        .font(look::SMALL)
                        .color(INK_2.color())
                        .max_lines(1),
                ),
        )
        .child(
            text(total.to_owned())
                .key("total")
                .font(look::NAME)
                .color(INK.color())
                .max_lines(1),
        )
}

fn line_row(state: &State, id: LineId, line: &Line, heading: &Heading, last: bool) -> El {
    let bottom = match last {
        true => 20.0,
        false => 0.0,
    };
    entry::view(Entry {
        id,
        line,
        heading: Some(heading),
        with_disc: false,
        unfolded: state.unfolded == Some(id),
        width: Width::Page,
    })
    .px(24.0)
    .radius(0.0)
    .corners([0.0, 0.0, bottom, bottom])
    .clip_rounded(bottom)
    .border_sides(
        [0.0, EDGE, if last { EDGE } else { 0.0 }, EDGE],
        look::tones(heading.colour).soft.color(),
    )
    .children((!last).then(|| el().h(1.0).w_full().fill(look::line())))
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
