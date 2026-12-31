use rune::{Cx, El, Span, col, el, rich, row, text};

use super::super::super::state::State;
use super::super::super::words::{self, shown_name};
use super::super::{Part, parts, widths};
use super::{Group, detail, edit_label, editable, room, strip};
use crate::art::{self, Icon};
use crate::ledger::{Line, Money, blank};
use crate::look::{self, INK, INK_2, OUTLINE, PAPER};

pub(super) fn view(
    cx: &Cx<State>,
    payments: &[(Money, &Line)],
    open: Option<&Part>,
    group: &Group,
) -> El {
    col()
        .w_full()
        .gap(22.0)
        .child(slab(open, group))
        .child(sentence(open, group))
        .children((payments.len() > 1).then(|| blocks(cx, payments, group)))
}

fn slab(open: Option<&Part>, group: &Group) -> El {
    let scope = open.map_or("the house", |part| &part.heading.name);
    let (full, ink, share, share_ink) = match group.paid.paid.is_expense() {
        true => {
            let ink = look::on(group.ink, group.ink);
            (group.ink, ink, format!("100% of {scope}"), ink)
        }
        false => (PAPER, INK, group.paid.net().to_string(), look::CREDIT),
    };
    let name = &group.paid.name;
    let pencil = (!blank(name)).then(|| art::icon(Icon::Edit, ink.color()).size(18.0, 18.0));
    let face = row()
        .key("only-payee")
        .label(edit_label(name))
        .w_full()
        .h(56.0)
        .pl(10.0)
        .pr(20.0)
        .gap(14.0)
        .center_y()
        .fill(full.color())
        .children(open.map(|part| parts::ring_disc(part.heading, 44.0)))
        .child(
            text(shown_name(&group.paid.name))
                .key("name")
                .font(look::PANEL)
                .color(ink.color())
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            text(share)
                .font(look::SMALL_STRONG)
                .color(share_ink.color()),
        )
        .children(pencil);
    col()
        .key("single-payee")
        .w_full()
        .radius(16.0)
        .clip_rounded(16.0)
        .border(2.5, OUTLINE.color())
        .padding(2.5)
        .fill(OUTLINE.color())
        .child(editable(face, name))
        .child(
            el().w_full()
                .h(12.0)
                .fill(full.shade(0.28).color())
                .border_sides([2.0, 0.0, 0.0, 0.0], OUTLINE.color()),
        )
}

fn sentence(open: Option<&Part>, group: &Group) -> El {
    let under = match open {
        Some(part) => format!("under {}", part.heading.name),
        None => "in this house".to_owned(),
    };
    let (paid, credit) = (group.paid.paid, group.paid.credit);
    let (lead, total, tail) = match (paid.is_expense(), credit.is_credit()) {
        (true, false) => (
            format!("All the money {under} went to "),
            paid,
            " in all.".to_owned(),
        ),
        (true, true) => (
            format!("All the money {under} went to "),
            paid,
            format!(" paid, and {credit} came back."),
        ),
        (false, false) => (
            format!("The only lines {under} are for "),
            paid,
            " in all.".to_owned(),
        ),
        (false, true) => (
            format!("Nothing was paid {under}. Money came back from "),
            credit,
            " in all.".to_owned(),
        ),
    };
    let mut said = lead;
    let mut bold = Vec::new();
    for (words, strong) in [
        (shown_name(&group.paid.name), true),
        (format!(": {}, ", words::lines(group.paid.lines)), false),
        (total.to_string(), true),
        (tail, false),
    ] {
        let from = said.len();
        said.push_str(&words);
        if strong {
            bold.push(Span::new(from, said.len()).weight(700.0).color(INK.color()));
        }
    }
    rich(said, bold)
        .key("single-sentence")
        .font(look::BODY)
        .color(INK_2.color())
        .w_full()
}

fn blocks(cx: &Cx<State>, payments: &[(Money, &Line)], group: &Group) -> El {
    let amounts: Vec<Money> = payments.iter().map(|(money, _)| *money).collect();
    let blocks = widths(&amounts, room(cx, "payee-lines"), 3.0)
        .into_iter()
        .enumerate()
        .map(|(at, width)| {
            let shade = if at % 2 == 0 { 0.78 } else { 0.5 };
            let edge = if at == 0 { 0.0 } else { 1.5 };
            el().w(width)
                .h_full()
                .fill(group.ink.tint(shade).color())
                .border_sides([0.0, 0.0, 0.0, edge], OUTLINE.color())
        })
        .collect();
    let guide = match group.paid.credit.is_credit() {
        true => "Each block is one paid line, oldest first. Credits are left out",
        false => "Each block is one line, oldest first",
    };
    let end = |payment: Option<&(Money, &Line)>| {
        detail(
            payment.map_or(String::new(), |(_, line)| match line.note.is_empty() {
                true => shown_name(&line.payee),
                false => line.note.clone(),
            }),
        )
        .min_w(0.0)
        .shrink()
        .truncate()
    };
    col()
        .w_full()
        .gap(8.0)
        .child(parts::eyebrow(guide).w_full().wrap())
        .child(strip("payee-lines", 34.0, blocks))
        .child(
            row()
                .w_full()
                .gap(24.0)
                .justify_between()
                .child(end(payments.first()))
                .child(end(payments.last())),
        )
}
