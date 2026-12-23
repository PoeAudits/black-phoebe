use rune::{El, LineCap, ScrollSpec, Shape, Span, canvas_with, col, el, rich, row, text};

use super::super::state::{Payees, State};
use super::super::words;
use super::{INK_LINE, Share, parts, ring_disc, widths};
use crate::ledger::{Amount, Filter, HouseId, Money};
use crate::look::{self, INK, INK_2, INK_3, PAPER, Srgb};
use crate::store::Store;

const SHOWN: usize = 7;
const TONES: [f32; SHOWN] = [1.0, 0.76, 0.6, 0.47, 0.36, 0.27, 0.2];
const ROW: f32 = 48.0;

struct Group {
    name: String,
    money: Money,
    lines: usize,
    fill: Srgb,
    ink: Srgb,
}

pub(super) fn view(
    state: &State,
    store: &Store,
    house: HouseId,
    shares: &[Share],
    open: Option<&Share>,
    room: f32,
) -> El {
    let groups = groups(store, house, shares, open);
    let lines: usize = groups.iter().map(|g| g.lines).sum();
    let many = groups.len() > SHOWN + 1;
    let all = many && state.payees == Payees::All;
    let title = match open {
        Some(share) => row()
            .gap(12.0)
            .center_y()
            .child(
                el().size(18.0, 18.0)
                    .radius(5.0)
                    .fill(look::heading(share.heading.colour).color())
                    .border(2.0, INK_LINE.color()),
            )
            .child(
                text(share.heading.name.clone())
                    .key("payees-title")
                    .font(look::NAME)
                    .color(INK.color())
                    .max_lines(1),
            ),
        None => text("The whole house")
            .key("payees-title")
            .font(look::NAME)
            .color(INK.color()),
    };
    let button = many.then(|| match all {
        true => pill("payees-back", "Back to the chart", Payees::Chart),
        false => pill(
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
                    text(format!(
                        "{} · {}",
                        words::payees(groups.len()),
                        words::lines(lines)
                    ))
                    .key("payees-count")
                    .font(look::SMALL)
                    .color(INK_3.color()),
                )
                .children(button),
        );
    let body = match (groups.len(), all) {
        (0, _) => text("No money paid yet. Miles are kept apart.")
            .font(look::BODY)
            .color(INK_2.color()),
        (1, _) => single(store, house, open, &groups[0], room),
        (_, true) => every(&groups),
        (_, false) => chart(&groups, open, room),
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
        .border(2.0, INK_LINE.color())
        .shadow(5.0, 0.0, INK_LINE.color())
        .child(header)
        .child(body)
}

fn groups(store: &Store, house: HouseId, shares: &[Share], open: Option<&Share>) -> Vec<Group> {
    let paid = store.ledger().paid(&Filter::house(house));
    let mut groups: Vec<Group> = Vec::new();
    match open {
        Some(share) => {
            let full = look::heading(share.heading.colour);
            groups.extend(
                paid.into_iter()
                    .filter(|p| p.heading == share.id)
                    .map(|p| Group {
                        name: p.name,
                        money: p.money,
                        lines: p.lines,
                        fill: full,
                        ink: full,
                    }),
            );
        }
        None => {
            let mut biggest: Vec<Money> = Vec::new();
            let mut people: Vec<String> = Vec::new();
            for p in paid {
                let colour = shares
                    .iter()
                    .find(|s| s.id == p.heading)
                    .map_or(INK_3, |s| look::heading(s.heading.colour));
                match people.iter().position(|who| *who == p.person) {
                    Some(at) => {
                        let group = &mut groups[at];
                        group.money = group.money + p.money;
                        group.lines += p.lines;
                        if p.money.cents() > biggest[at].cents() {
                            biggest[at] = p.money;
                            group.fill = colour;
                            group.ink = colour;
                        }
                    }
                    None => {
                        biggest.push(p.money);
                        people.push(p.person);
                        groups.push(Group {
                            name: p.name,
                            money: p.money,
                            lines: p.lines,
                            fill: colour,
                            ink: colour,
                        });
                    }
                }
            }
        }
    }
    groups.sort_by(|a, b| {
        b.money
            .cents()
            .cmp(&a.money.cents())
            .then_with(|| a.name.cmp(&b.name))
    });
    if open.is_some() {
        for (group, tone) in groups.iter_mut().zip(TONES) {
            group.fill = group.fill.tint(tone);
        }
        for group in groups.iter_mut().skip(SHOWN) {
            group.fill = group.fill.tint(TONES[SHOWN - 1]);
        }
    }
    groups
}

fn shown_name(name: &str) -> String {
    match name.is_empty() {
        true => "No name".to_owned(),
        false => name.to_owned(),
    }
}

const CREDIT: Srgb = Srgb::hex(0x2f7c4a);

fn on(fill: Srgb, base: Srgb) -> Srgb {
    let light = |c: rune::Color| 0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b;
    match light(fill.color()) < 0.36 {
        true => look::WHITE,
        false => base.shade(0.55),
    }
}

fn pill(key: &str, words: &str, go: Payees) -> El {
    row()
        .key(key)
        .role("button")
        .label(words)
        .focusable(true)
        .h(44.0)
        .px(20.0)
        .center_y()
        .radius(22.0)
        .fill(PAPER.color())
        .border(2.0, INK_LINE.color())
        .hover_fill(look::SAND.color())
        .press_scale(0.98)
        .on_press(move |s: &mut State| s.show_payees(go))
        .child(
            text(words)
                .font(look::style(17.0, 650.0))
                .color(INK.color())
                .max_lines(1),
        )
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

fn chart(groups: &[Group], open: Option<&Share>, room: f32) -> El {
    let many = groups.len() > SHOWN + 1;
    let top = match many {
        true => &groups[..SHOWN],
        false => groups,
    };
    let rest = &groups[top.len()..];
    let rest_money: Money = rest.iter().map(|g| g.money).sum();
    let base = open.map_or(INK_3, |s| look::heading(s.heading.colour));
    let paid = &top[..top.iter().take_while(|g| g.money.cents() > 0).count()];
    let rest_paid = many && rest_money.cents() > 0;
    let mut drawn: Vec<Money> = paid.iter().map(|g| g.money).collect();
    if rest_paid {
        drawn.push(rest_money);
    }
    let cents: Vec<i64> = drawn.iter().map(|m| m.cents()).collect();
    let whole: Money = drawn.into_iter().sum();
    let positive = whole.cents();
    let sizes = widths(&cents, room - 4.0, 10.0);
    let mut blocks: Vec<El> = paid
        .iter()
        .zip(&sizes)
        .enumerate()
        .map(|(at, (group, width))| {
            let ink = on(group.fill, group.ink);
            let mut face = row()
                .w_full()
                .h(34.0)
                .gap(10.0)
                .center()
                .fill(group.fill.color());
            if *width >= 30.0 {
                face = face.child(
                    text((at + 1).to_string())
                        .font(look::style(17.0, 720.0))
                        .color(ink.color()),
                );
            }
            if *width >= 120.0 {
                face = face.child(
                    text(words::percent(group.money.cents(), positive))
                        .font(look::style(15.0, 650.0))
                        .color(ink.color()),
                );
            }
            col()
                .key(words::key("payee-block", at + 1))
                .w(*width)
                .border_sides(
                    [0.0, 0.0, 0.0, if at == 0 { 0.0 } else { 2.0 }],
                    INK_LINE.color(),
                )
                .child(face)
                .child(
                    el().w_full()
                        .h(10.0)
                        .fill(group.fill.mix(0.78, INK).color())
                        .border_sides([2.0, 0.0, 0.0, 0.0], INK_LINE.color()),
                )
        })
        .collect();
    if rest_paid {
        blocks.push(
            col()
                .key("payee-block/rest")
                .grow(1.0)
                .h_full()
                .border_sides([0.0, 0.0, 0.0, 2.0], INK_LINE.color())
                .child(hatch(base, open.is_some()).w_full().h(34.0))
                .child(
                    el().w_full()
                        .h(10.0)
                        .fill(INK.alpha(0.22))
                        .border_sides([2.0, 0.0, 0.0, 0.0], INK_LINE.color()),
                ),
        );
    }
    let drawn = !blocks.is_empty();
    let strip = row()
        .key("payee-strip")
        .w_full()
        .h(48.0)
        .padding(2.0)
        .radius(12.0)
        .clip_rounded(12.0)
        .fill(PAPER.color())
        .border(2.0, INK_LINE.color())
        .children(blocks);
    let scale = row()
        .w_full()
        .mt(-10.0)
        .child(
            text("$0")
                .font(look::style(15.0, 500.0))
                .color(INK_3.color()),
        )
        .child(el().grow(1.0))
        .child(
            text(words::short(whole))
                .font(look::style(15.0, 500.0))
                .color(INK_3.color()),
        );
    let mut legend: Vec<El> = top
        .iter()
        .enumerate()
        .map(|(at, group)| legend_row(at + 1, (at < paid.len()).then_some(at + 1), group))
        .collect();
    if many {
        let rest_lines: usize = rest.iter().map(|g| g.lines).sum();
        legend.push(everyone_else(
            base,
            open.is_some(),
            rest.len(),
            rest_lines,
            rest_money,
        ));
    }
    col()
        .w_full()
        .gap(12.0)
        .children(drawn.then_some(strip))
        .children(drawn.then_some(scale))
        .child(
            el().key("payee-legend")
                .w_full()
                .auto_fill_columns(290.0)
                .gaps(0.0, 32.0)
                .children(legend),
        )
}

fn amount(money: Money) -> El {
    text(money.to_string())
        .key("amount")
        .font(look::style(18.0, 650.0))
        .color(match money.is_credit() {
            true => CREDIT.color(),
            false => INK.color(),
        })
        .max_lines(1)
}

fn swatch(number: Option<usize>, fill: El, ink: Srgb, size: f32) -> El {
    el().size(size, size)
        .radius(size * 0.28)
        .clip_rounded(size * 0.28)
        .border(2.0, INK_LINE.color())
        .center()
        .child(fill.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0)))
        .children(number.map(|n| {
            text(n.to_string())
                .font(look::style(15.0, 720.0))
                .color(ink.color())
        }))
}

fn legend_row(at: usize, number: Option<usize>, group: &Group) -> El {
    let name = shown_name(&group.name);
    let swatch = match number {
        Some(n) => swatch(
            Some(n),
            el().fill(group.fill.color()),
            on(group.fill, group.ink),
            32.0,
        ),
        None => swatch(None, el().fill(PAPER.color()), INK, 32.0),
    };
    row()
        .key(words::key("payee", at))
        .label(format!("{name}, {}", group.money))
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
                .child(
                    text(name)
                        .key("name")
                        .font(look::style(18.0, 620.0))
                        .color(INK.color())
                        .truncate(),
                )
                .child(
                    text(words::lines(group.lines))
                        .font(look::style(15.0, 450.0))
                        .color(INK_3.color()),
                ),
        )
        .child(amount(group.money))
}

fn everyone_else(base: Srgb, light: bool, count: usize, lines: usize, money: Money) -> El {
    row()
        .key("payee/rest")
        .w_full()
        .h(ROW)
        .gap(14.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], look::line())
        .child(swatch(None, hatch(base, light), INK, 32.0))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .items_start()
                .child(
                    text("Everyone else")
                        .key("everyone-else")
                        .role("button")
                        .label("Everyone else")
                        .focusable(true)
                        .font(look::style(18.0, 650.0))
                        .color(INK.color())
                        .border_sides([0.0, 0.0, 2.0, 0.0], INK_LINE.color())
                        .hover_fill(look::SAND.color())
                        .on_press(|s: &mut State| s.show_payees(Payees::All)),
                )
                .child(
                    text(format!(
                        "{} · {}",
                        words::payees(count),
                        words::lines(lines)
                    ))
                    .font(look::style(15.0, 450.0))
                    .color(INK_3.color()),
                ),
        )
        .child(amount(money))
}

fn right(width: f32, inside: El) -> El {
    row().w(width).justify_end().child(inside)
}

fn every(groups: &[Group]) -> El {
    let positive: i64 = groups.iter().map(|g| g.money.cents().max(0)).sum();
    let small = look::style(15.0, 450.0);
    let rows = groups.iter().enumerate().map(|(at, group)| {
        let name = shown_name(&group.name);
        row()
            .key(words::key("all-payee", at + 1))
            .label(format!("{name}, {}", group.money))
            .w_full()
            .h(46.0)
            .gap(14.0)
            .center_y()
            .border_sides([0.0, 0.0, 1.0, 0.0], look::line())
            .child(right(
                30.0,
                text((at + 1).to_string()).font(small).color(INK_3.color()),
            ))
            .child(swatch(None, el().fill(group.fill.color()), INK, 18.0))
            .child(
                text(name)
                    .key("name")
                    .font(look::style(18.0, 600.0))
                    .color(INK.color())
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(right(
                90.0,
                text(words::lines(group.lines))
                    .font(small)
                    .color(INK_3.color()),
            ))
            .child(right(
                56.0,
                text(match group.money.cents() > 0 {
                    true => words::percent(group.money.cents(), positive),
                    false => String::new(),
                })
                .font(small)
                .color(INK_3.color()),
            ))
            .child(row().min_w(140.0).justify_end().child(amount(group.money)))
    });
    col()
        .key("all-payees")
        .w_full()
        .max_h(ROW * 4.0 + 50.0 + 16.0 + 30.0)
        .scroll(ScrollSpec::default())
        .child(col().w_full().pr(12.0).children(rows))
}

fn single(store: &Store, house: HouseId, open: Option<&Share>, group: &Group, room: f32) -> El {
    let ledger = store.ledger();
    let (scope, under) = match open {
        Some(share) => (
            share.heading.name.clone(),
            format!("under {}", share.heading.name),
        ),
        None => ("the house".to_owned(), "in this house".to_owned()),
    };
    let name = shown_name(&group.name);
    let heading = open.map(|s| s.heading);
    let spent: Vec<(Money, String)> = ledger
        .lines(&Filter::house(house))
        .filter(|(_, l)| open.is_none_or(|s| l.heading == s.id))
        .filter_map(|(_, l)| match l.amount {
            Amount::Money(m) => Some((
                m,
                match l.note.is_empty() {
                    true => shown_name(&l.payee),
                    false => l.note.clone(),
                },
            )),
            Amount::Miles(_) => None,
        })
        .collect();
    let paid: Money = spent
        .iter()
        .map(|(m, _)| *m)
        .filter(|m| m.cents() > 0)
        .sum();
    let credit: Money = spent
        .iter()
        .map(|(m, _)| *m)
        .filter(|m| m.is_credit())
        .sum();
    let paid_lines: Vec<&(Money, String)> = spent.iter().filter(|(m, _)| m.cents() > 0).collect();
    let (full, on_full, share, share_ink) = match paid.cents() > 0 {
        true => (
            group.ink,
            on(group.ink, group.ink),
            format!("100% of {scope}"),
            on(group.ink, group.ink),
        ),
        false => (PAPER, INK, group.money.to_string(), CREDIT),
    };
    let face = row()
        .w_full()
        .h(56.0)
        .pl(10.0)
        .pr(20.0)
        .gap(14.0)
        .center_y()
        .fill(full.color())
        .children(heading.map(|h| ring_disc(h, 44.0)))
        .child(
            text(name.clone())
                .key("name")
                .font(look::style(23.0, 750.0))
                .color(on_full.color())
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            text(share)
                .font(look::style(17.0, 680.0))
                .color(share_ink.color()),
        );
    let slab = col()
        .key("single-payee")
        .w_full()
        .radius(16.0)
        .clip_rounded(16.0)
        .border(2.5, INK_LINE.color())
        .padding(2.5)
        .fill(INK_LINE.color())
        .child(face)
        .child(
            el().w_full()
                .h(12.0)
                .fill(full.shade(0.28).color())
                .border_sides([2.0, 0.0, 0.0, 0.0], INK_LINE.color()),
        );
    let (lead, total, tail) = match (paid.cents() > 0, credit.is_credit()) {
        (true, false) => (
            format!("All the money {under} went to "),
            paid.to_string(),
            " in all.".to_owned(),
        ),
        (true, true) => (
            format!("All the money {under} went to "),
            paid.to_string(),
            format!(" paid, and {credit} came back."),
        ),
        (false, _) => (
            format!("Nothing was paid {under}. Money came back from "),
            credit.to_string(),
            " in all.".to_owned(),
        ),
    };
    let middle = format!(": {}, ", words::lines(group.lines));
    let sentence = format!("{lead}{name}{middle}{total}{tail}");
    let name_at = lead.len();
    let total_at = name_at + name.len() + middle.len();
    let said = rich(
        sentence,
        vec![
            Span::new(name_at, name_at + name.len())
                .weight(700.0)
                .color(INK.color()),
            Span::new(total_at, total_at + total.len())
                .weight(700.0)
                .color(INK.color()),
        ],
    )
    .key("single-sentence")
    .font(look::style(21.0, 450.0))
    .color(INK_2.color())
    .w_full();
    let blocks = (paid_lines.len() > 1).then(|| {
        let cents: Vec<i64> = paid_lines.iter().map(|(m, _)| m.cents()).collect();
        let sizes = widths(&cents, room - 4.0, 3.0);
        let first = paid_lines
            .first()
            .map(|(_, n)| n.clone())
            .unwrap_or_default();
        let last = paid_lines
            .last()
            .map(|(_, n)| n.clone())
            .unwrap_or_default();
        let guide = match credit.is_credit() {
            true => "Each block is one paid line, in the order he wrote them. Credits are left out",
            false => "Each block is one line, in the order he wrote them",
        };
        col()
            .w_full()
            .gap(8.0)
            .child(parts::eyebrow(guide).w_full().wrap())
            .child(
                row()
                    .key("payee-lines")
                    .w_full()
                    .h(34.0)
                    .padding(2.0)
                    .radius(10.0)
                    .clip_rounded(10.0)
                    .fill(PAPER.color())
                    .border(2.0, INK_LINE.color())
                    .children(sizes.iter().enumerate().map(|(at, width)| {
                        el().w(*width)
                            .h_full()
                            .fill(full.tint(if at % 2 == 0 { 0.78 } else { 0.5 }).color())
                            .border_sides(
                                [0.0, 0.0, 0.0, if at == 0 { 0.0 } else { 1.5 }],
                                INK_LINE.color(),
                            )
                    })),
            )
            .child(
                row()
                    .w_full()
                    .gap(24.0)
                    .child(
                        text(first)
                            .font(look::style(15.0, 450.0))
                            .color(INK_3.color())
                            .min_w(0.0)
                            .shrink()
                            .truncate(),
                    )
                    .child(el().grow(1.0))
                    .child(
                        text(last)
                            .font(look::style(15.0, 450.0))
                            .color(INK_3.color())
                            .min_w(0.0)
                            .shrink()
                            .truncate(),
                    ),
            )
    });
    col()
        .w_full()
        .gap(22.0)
        .child(slab)
        .child(said)
        .children(blocks)
}
