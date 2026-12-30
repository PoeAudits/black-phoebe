use rune::{Cx, El, col, el, row, text};

use super::super::super::page::Payees;
use super::super::super::state::State;
use super::super::super::words::{self, shown_name};
use super::super::{Part, widths};
use super::{Group, SHOWN, amount, counted, detail, hatch, room, strip, swatch};
use crate::ledger::{Money, Others, Split};
use crate::look::{self, INK, INK_3, OUTLINE, PAPER, SAND, Srgb};

const ROW: f32 = 48.0;
const FACE: f32 = 34.0;
const LIP: f32 = 10.0;
const NUMBERED: f32 = 30.0;
const SHARED: f32 = 120.0;

pub(super) fn view(cx: &Cx<State>, groups: &[Group], open: Option<&Part>) -> El {
    let many = groups.len() > SHOWN + 1;
    let (top, rest) = groups.split_at(if many { SHOWN } else { groups.len() });
    let others = Others::of(rest.iter().map(|group| &group.paid));
    let split = Split::of(groups.iter().map(|group| group.paid.money()));
    let base = open.map_or(INK_3, |part| look::heading(part.heading.colour));
    let paying = &top[..top
        .iter()
        .take_while(|group| group.paid.money().cents() > 0)
        .count()];
    let with_others = others.paid.cents() > 0;
    let drawn: Vec<Money> = paying
        .iter()
        .map(|group| group.paid.money())
        .chain(with_others.then_some(others.paid))
        .collect();
    let sizes = widths(&drawn, room(cx, "payee-strip"), 10.0);
    let mut blocks: Vec<El> = paying
        .iter()
        .zip(&sizes)
        .enumerate()
        .map(|(at, (group, &width))| {
            let ink = look::on(group.fill, group.ink).color();
            let number = (width >= NUMBERED).then(|| {
                text((at + 1).to_string())
                    .font(look::SMALL_STRONG)
                    .color(ink)
            });
            let share = (width >= SHARED).then(|| {
                text(words::percent(split.share(group.paid.money())))
                    .font(look::DETAIL_STRONG)
                    .color(ink)
            });
            let face = row()
                .gap(10.0)
                .center()
                .fill(group.fill.color())
                .children(number)
                .children(share);
            let lip = el().fill(group.fill.mix(0.78, INK).color());
            block(format!("payee-block/{}", at + 1), at == 0, face, lip).w(width)
        })
        .collect();
    if with_others {
        let lip = el().fill(INK.alpha(0.22));
        let face = hatch(base, open.is_some());
        blocks.push(block("payee-block/rest".to_owned(), blocks.is_empty(), face, lip).grow(1.0));
    }
    let bar = (!drawn.is_empty()).then(|| {
        col()
            .w_full()
            .gap(2.0)
            .child(strip("payee-strip", ROW, blocks))
            .child(
                row()
                    .w_full()
                    .justify_between()
                    .child(detail("$0"))
                    .child(detail(words::short(split.whole()))),
            )
    });
    let legend = top
        .iter()
        .enumerate()
        .map(|(at, group)| legend_row(at + 1, at < paying.len(), group))
        .chain(many.then(|| everyone_else(hatch(base, open.is_some()), others)));
    col().w_full().gap(12.0).children(bar).child(
        el().key("payee-legend")
            .w_full()
            .auto_fill_columns(290.0)
            .gaps(0.0, 32.0)
            .children(legend),
    )
}

fn block(key: String, first: bool, face: El, lip: El) -> El {
    let edge = if first { 0.0 } else { 2.0 };
    col()
        .key(key)
        .border_sides([0.0, 0.0, 0.0, edge], OUTLINE.color())
        .child(face.w_full().h(FACE))
        .child(
            lip.w_full()
                .h(LIP)
                .border_sides([2.0, 0.0, 0.0, 0.0], OUTLINE.color()),
        )
}

fn legend_line(key: String, swatch: El, name: El, about: String, amounts: El) -> El {
    row()
        .key(key)
        .w_full()
        .h(ROW)
        .gap(14.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], look::line())
        .child(swatch)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .items_start()
                .child(name.font(look::ROW).color(INK.color()))
                .child(detail(about)),
        )
        .child(amounts)
}

fn legend_row(at: usize, drawn: bool, group: &Group) -> El {
    let name = shown_name(&group.paid.name);
    let money = group.paid.money();
    let (number, fill, ink): (_, Srgb, _) = match drawn {
        true => (Some(at), group.fill, look::on(group.fill, group.ink)),
        false => (None, PAPER, INK),
    };
    legend_line(
        format!("payee/{at}"),
        swatch(number, el().fill(fill.color()), ink, 32.0),
        text(name.clone()).key("name").w_full().truncate(),
        words::lines(group.paid.lines),
        amount(money),
    )
    .label(format!("{name}, {money}"))
}

fn everyone_else(fill: El, others: Others) -> El {
    let amounts = match (others.paid.cents() > 0, others.credit.is_credit()) {
        (true, true) => col().items_end().child(amount(others.paid)).child(
            detail(others.credit.to_string())
                .key("rest-credit")
                .color(look::CREDIT.color()),
        ),
        (false, true) => amount(others.credit),
        (_, false) => amount(others.paid),
    };
    legend_line(
        "payee/rest".to_owned(),
        swatch(None, fill, INK, 32.0),
        text("Everyone else")
            .key("everyone-else")
            .role("button")
            .label("Everyone else")
            .focusable(true)
            .border_sides([0.0, 0.0, 2.0, 0.0], OUTLINE.color())
            .hover_fill(SAND.color())
            .on_press(|s: &mut State| s.turn_book(|page| page.payees = Payees::All)),
        counted(others.people, others.lines),
        amounts,
    )
}
