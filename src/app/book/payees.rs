use rune::{Cx, El, LineCap, Shape, canvas_with, col, el, row, text};

use super::super::page::{BookPage, Payees};
use super::super::state::State;
use super::super::words::{self, shown_name};
use super::{Part, parts};
use crate::art::{self, Icon};
use crate::ledger::{Filter, Ledger, Money, Paid, Recipients, Share, blank};
use crate::look::{self, INK, INK_2, INK_3, OUTLINE, PAPER, Srgb};

mod chart;
mod every;
mod single;

const SHOWN: usize = 7;
const TONES: [f32; SHOWN + 1] = [1.0, 0.76, 0.6, 0.47, 0.36, 0.27, 0.2, 0.13];

struct Group<'a> {
    paid: &'a Paid,
    share: Share,
    fill: Srgb,
    ink: Srgb,
}

pub(super) fn view(cx: &Cx<State>, ledger: &Ledger, page: &BookPage, open: Option<&Part>) -> El {
    let filter = Filter::under(page.house, open.map(|part| part.id));
    let who = ledger.recipients(&filter, SHOWN);
    let groups = groups(ledger, &who, open);
    let all = who.rest.is_some() && page.payees == Payees::All;
    let title = text(open.map_or("The whole house", |part| &part.heading.name))
        .key("payees-title")
        .font(look::NAME)
        .color(INK.color());
    let title = match open {
        None => title,
        Some(part) => row()
            .gap(12.0)
            .center_y()
            .child(parts::colour_mark(part.heading.colour))
            .child(title.max_lines(1)),
    };
    let button = who.rest.map(|_| match all {
        true => switch("payees-back", "Back to the chart", Payees::Chart),
        false => switch(
            "see-all-payees",
            &format!("See all {}", groups.len()),
            Payees::All,
        ),
    });
    let header = row()
        .w_full()
        .flex_wrap()
        .gaps(12.0, 16.0)
        .items_end()
        .child(
            col()
                .grow(1.0)
                .gap(6.0)
                .child(parts::eyebrow("Who got paid"))
                .child(title),
        )
        .child(
            row()
                .gap(16.0)
                .center_y()
                .child(
                    text(counted(groups.len(), who.lines))
                        .key("payees-count")
                        .font(look::SMALL)
                        .color(INK_3.color()),
                )
                .children(button),
        );
    let body = match &groups[..] {
        [] => text("No money paid yet.")
            .font(look::BODY)
            .color(INK_2.color()),
        [only] => single::view(cx, &ledger.payments(&filter), open, only),
        _ if all => every::view(&groups),
        _ => chart::view(cx, &who, &groups, open),
    };
    col()
        .key("who-got-paid")
        .w_full()
        .pt(16.0)
        .pb(14.0)
        .px(24.0)
        .gap(12.0)
        .radius(22.0)
        .fill(PAPER.color())
        .border(2.0, OUTLINE.color())
        .shadow(5.0, 0.0, OUTLINE.color())
        .child(header)
        .child(body)
}

fn groups<'a>(ledger: &Ledger, who: &'a Recipients, open: Option<&Part>) -> Vec<Group<'a>> {
    who.people
        .iter()
        .enumerate()
        .map(|(at, paid)| {
            let ink = match open {
                Some(part) => look::heading(part.heading.colour),
                None => ledger
                    .heading(paid.heading)
                    .map_or(INK_3, |heading| look::heading(heading.colour)),
            };
            let fill = match open {
                Some(_) => ink.tint(TONES[at.min(SHOWN)]),
                None => ink,
            };
            Group {
                paid,
                share: who.split.share(paid.net()),
                fill,
                ink,
            }
        })
        .collect()
}

fn counted(people: usize, lines: usize) -> String {
    format!("{} · {}", words::payees(people), words::lines(lines))
}

fn editable(row: El, name: &str) -> El {
    if blank(name) {
        return row;
    }
    let owned = name.to_owned();
    row.role("button")
        .focusable(true)
        .hover_fill(INK.alpha(0.04))
        .on_press(move |s: &mut State| s.start_payee(&owned))
}

fn edit_label(name: &str) -> String {
    match blank(name) {
        true => shown_name(name),
        false => format!("{name}. Edit the name"),
    }
}

fn pencil(name: &str) -> El {
    el().size(18.0, 18.0)
        .children((!blank(name)).then(|| art::icon(Icon::Edit, INK_3.color()).size(18.0, 18.0)))
}

fn switch(key: &str, words: &str, to: Payees) -> El {
    parts::outline_button(key, words, None, move |s: &mut State| {
        s.turn_book(|page| page.payees = to);
    })
}

fn room(cx: &Cx<State>, strip: &str) -> f32 {
    cx.layout(strip).map_or(700.0, |r| r[2]) - 2.0 * STRIP_EDGE
}

const STRIP_EDGE: f32 = 2.0;

fn strip(key: &'static str, height: f32, blocks: Vec<El>) -> El {
    row()
        .key(key)
        .w_full()
        .h(height)
        .padding(STRIP_EDGE)
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(PAPER.color())
        .border(STRIP_EDGE, OUTLINE.color())
        .children(blocks)
}

fn hatch(base: Srgb, light: bool) -> El {
    let stripe = match light {
        true => base.tint(0.5).color(),
        false => INK.alpha(0.28),
    };
    canvas_with(move |[w, h], _| {
        let mut shape = Shape::new().rect([0.0, 0.0, w, h], PAPER.color());
        let mut k = 0.0;
        while k < w + h {
            let y0 = k.min(h);
            let x1 = k.min(w);
            shape = shape.line([k - y0, y0], [x1, k - x1], 3.5, LineCap::Butt, stripe);
            k += 9.0;
        }
        shape
    })
}

fn swatch(number: Option<usize>, fill: El, ink: Srgb, size: f32) -> El {
    el().size(size, size)
        .radius(size * 0.28)
        .clip_rounded(size * 0.28)
        .border(2.0, OUTLINE.color())
        .center()
        .child(fill.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
        .children(number.map(|n| {
            text(n.to_string())
                .font(look::DETAIL_STRONG)
                .color(ink.color())
        }))
}

fn amount(money: Money) -> El {
    text(money.to_string())
        .key("amount")
        .font(look::ROW)
        .color(match money.is_credit() {
            true => look::CREDIT.color(),
            false => INK.color(),
        })
        .max_lines(1)
}

fn detail(words: impl Into<String>) -> El {
    text(words.into())
        .font(look::DETAIL)
        .color(INK_3.color())
        .max_lines(1)
}
