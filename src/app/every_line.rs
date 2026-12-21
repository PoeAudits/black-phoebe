use std::borrow::Cow;
use std::rc::Rc;

use rune::{El, GrowthSpec, ScrollSpec, col, el, row, text};

use super::parts::{self, SIDE};
use super::state::State;
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Amount, Filter, Heading, HeadingId, HouseId, Line, LineId};
use crate::look::{self, INK, INK_2, INK_3, PAPER};
use crate::store::Store;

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

impl Row {
    fn key(&self) -> String {
        match self {
            Row::Band { id, .. } => words::key("band", id),
            Row::Entry { id, .. } => words::key("line", id),
            Row::Gap(id) => words::key("gap", id),
        }
    }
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
    let rows = Rc::new(rows(store, house));
    if rows.is_empty() {
        return parts::list_screen(state, header, empty());
    }
    let keys = Rc::clone(&rows);
    let list = col().key("every-line").scroll(ScrollSpec::default()).child(
        col()
            .key("rows")
            .w_full()
            .px(SIDE)
            .pb(56.0)
            .growth(GrowthSpec::default())
            .virtual_rows(
                rows.len(),
                64.0,
                move |_: &State, i| Cow::Owned(keys.get(i).map_or_else(String::new, Row::key)),
                move |s: &State, i| rows.get(i).map_or_else(el, |r| shown(s, r)),
            ),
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
        } => entry(*id, line, heading, *last, state.unfolded == Some(*id)),
        Row::Gap(id) => el().key(words::key("gap", id)).w_full().h(36.0),
    }
}

fn band(id: HeadingId, heading: &Heading, total: &str, count: usize) -> El {
    let tones = look::tones(heading.colour);
    row()
        .key(words::key("band", id))
        .w_full()
        .px(24.0)
        .py(16.0)
        .gap(18.0)
        .center_y()
        .corners([24.0, 24.0, 0.0, 0.0])
        .gradient(tones.full.tint(0.12).color(), tones.full.color())
        .child(
            el().size(64.0, 64.0)
                .radius(32.0)
                .fill(PAPER.color())
                .center()
                .child(art::heading(heading.drawing, heading.colour).size(46.0, 46.0)),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(heading.name.clone())
                        .key("name")
                        .font(look::HEADING)
                        .color(tones.on_full.color())
                        .max_lines(1),
                )
                .child(
                    text(words::lines(count))
                        .font(look::SMALL)
                        .color(tones.on_full.color()),
                ),
        )
        .child(
            text(total.to_owned())
                .key("total")
                .font(look::HEADING)
                .color(tones.on_full.color()),
        )
}

fn entry(id: LineId, line: &Line, heading: &Heading, last: bool, unfolded: bool) -> El {
    let tones = look::tones(heading.colour);
    let name = match line.payee.is_empty() {
        true => "No name".to_owned(),
        false => line.payee.clone(),
    };
    let note = text(line.note.clone())
        .key("note")
        .font(look::NOTE)
        .color(INK_2.color())
        .wrap()
        .grow(1.0)
        .min_w(0.0);
    let (amount, ink) = match line.amount {
        Amount::Money(money) if money.is_credit() => (money.to_string(), tones.ink),
        Amount::Money(money) => (money.to_string(), INK),
        Amount::Miles(miles) => (miles.to_string(), INK_3),
    };
    let inner = row()
        .w_full()
        .px(24.0)
        .py(18.0)
        .gap(24.0)
        .items_start()
        .fill(match unfolded {
            true => tones.full.tint(0.1).color(),
            false => PAPER.color(),
        })
        .hover_fill(tones.full.tint(0.07).color())
        .child(
            text(name.clone())
                .key("payee")
                .font(look::STRONG)
                .color(match line.payee.is_empty() {
                    true => INK_3.color(),
                    false => INK.color(),
                })
                .max_lines(1)
                .w(280.0),
        )
        .child(match unfolded {
            true => note,
            false => note.max_lines(2),
        })
        .child(
            text(line.date.map_or(String::new(), |d| d.to_string()))
                .key("date")
                .font(look::BODY)
                .color(INK_2.color())
                .w(130.0),
        )
        .child(
            row().w(200.0).justify_end().child(
                text(amount)
                    .key("amount")
                    .font(look::LINE_AMOUNT)
                    .color(ink.color()),
            ),
        );
    let bottom = if last { 24.0 } else { 0.0 };
    col()
        .key(words::key("line", id))
        .role("button")
        .label(name)
        .focusable(true)
        .w_full()
        .corners([0.0, 0.0, bottom, bottom])
        .clip_rounded(bottom)
        .border_sides(
            [1.5, 0.0, 1.5, if last { 1.5 } else { 0.0 }],
            tones.soft.color(),
        )
        .on_press(move |s: &mut State| s.unfold(id))
        .child(inner)
        .children((!last).then(|| el().mx(24.0).h(1.0).fill(look::line())))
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
