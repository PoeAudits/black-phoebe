use rune::{El, col, el, row, text};

use super::parts;
use super::state::State;
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Amount, Filter, Heading, HeadingId, HouseId, Line, LineId, Miles, Money};
use crate::look::{self, INK, INK_2, INK_3, PAPER, SAND, Tones};
use crate::store::Store;

struct Share<'a> {
    id: HeadingId,
    heading: &'a Heading,
    money: Money,
    miles: Miles,
    count: usize,
}

fn shares(store: &Store, house: HouseId) -> Vec<Share<'_>> {
    let ledger = store.ledger();
    let filter = Filter::house(house);
    let totals = ledger.totals(&filter);
    let mut found: Vec<Share> = ledger
        .headings()
        .filter_map(|(id, heading)| {
            let count = ledger
                .lines(&filter)
                .filter(|(_, l)| l.heading == id)
                .count();
            if count == 0 {
                return None;
            }
            let sub = totals.heading(id);
            Some(Share {
                id,
                heading,
                money: sub.money,
                miles: sub.miles,
                count,
            })
        })
        .collect();
    found.sort_by_key(|s| std::cmp::Reverse(s.money.cents()));
    found
}

pub(super) fn view(state: &State, store: &Store, house: HouseId, open: Option<HeadingId>) -> El {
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
    let shares = shares(store, house);
    let open = open
        .filter(|id| shares.iter().any(|s| s.id == *id))
        .or(shares.first().map(|s| s.id));
    let mut body = col()
        .w_full()
        .gap(30.0)
        .child(basis(totals.basis(), totals.miles()));
    if shares.is_empty() {
        body = body.child(empty(house));
        return parts::screen(state, header, body);
    }
    let basis_cents = totals.basis().cents();
    body = body.children(bar(house, &shares, basis_cents, open)).child(
        row()
            .w_full()
            .gap(28.0)
            .items_start()
            .child(cards(house, &shares, basis_cents, open))
            .children(
                shares
                    .iter()
                    .find(|s| Some(s.id) == open)
                    .map(|s| panel(store, house, s, basis_cents)),
            ),
    );
    parts::screen(state, header, body)
}

fn basis(money: Money, miles: Miles) -> El {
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
    let mut line = row().gap(24.0).center_y().child(figure);
    if miles.tenths() > 0 {
        line = line.child(
            row()
                .key("miles")
                .h(48.0)
                .px(20.0)
                .gap(10.0)
                .radius(24.0)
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
    col()
        .gap(6.0)
        .child(parts::eyebrow("Total Basis"))
        .child(line)
}

fn bar(house: HouseId, shares: &[Share], basis: i64, open: Option<HeadingId>) -> Option<El> {
    let parts: Vec<&Share> = shares.iter().filter(|s| s.money.cents() > 0).collect();
    let whole: i64 = parts.iter().map(|s| s.money.cents()).sum();
    if whole <= 0 {
        return None;
    }
    let last = parts.len().saturating_sub(1);
    let segments = parts.iter().enumerate().map(|(i, share)| {
        let tones = look::tones(share.heading.colour);
        let chosen = Some(share.id) == open;
        let left = if i == 0 { 14.0 } else { 3.0 };
        let right = if i == last { 14.0 } else { 3.0 };
        let id = share.id;
        let portion = share.money.cents() as f32 / whole as f32;
        let mut segment = row()
            .key(format!("bar-{id}"))
            .role("button")
            .label(share.heading.name.clone())
            .focusable(true)
            .grow(portion)
            .min_w(6.0)
            .h_full()
            .corners([left, right, right, left])
            .fill(if chosen {
                tones.full.color()
            } else {
                tones.soft.color()
            })
            .center_y()
            .px(14.0)
            .gap(8.0)
            .on_press(move |s: &mut State| s.show_book(house, Some(id)));
        if portion >= 0.1 {
            let ink = if chosen { tones.on_full } else { tones.ink };
            segment = segment
                .child(
                    text(words::percent(share.money.cents(), basis.max(whole)))
                        .font(look::STRONG)
                        .color(ink.color()),
                )
                .child(
                    text(share.heading.name.clone())
                        .font(look::BODY)
                        .color(ink.color())
                        .max_lines(1),
                );
        }
        segment
    });
    Some(
        row()
            .key("bar")
            .w_full()
            .h(60.0)
            .gap(3.0)
            .children(segments),
    )
}

fn disc(heading: &Heading, size: f32, on_tint: bool) -> El {
    let tones = look::tones(heading.colour);
    el().size(size, size)
        .radius(size / 2.0)
        .fill(if on_tint {
            PAPER.color()
        } else {
            tones.tint.color()
        })
        .center()
        .child(art::heading(heading.drawing, heading.colour).size(size * 0.72, size * 0.72))
}

fn cards(house: HouseId, shares: &[Share], basis: i64, open: Option<HeadingId>) -> El {
    let cards = shares.iter().map(|share| {
        let tones = look::tones(share.heading.colour);
        let chosen = Some(share.id) == open;
        let id = share.id;
        let share_of = share.money.cents().max(0);
        let fraction = if basis > 0 {
            (share_of as f32 / basis as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        col()
            .key(format!("heading-{id}"))
            .role("button")
            .label(share.heading.name.clone())
            .focusable(true)
            .w_full()
            .padding(22.0)
            .gap(16.0)
            .radius(24.0)
            .fill(if chosen {
                tones.full.tint(0.1).color()
            } else {
                PAPER.color()
            })
            .border(
                if chosen { 2.5 } else { 1.0 },
                if chosen {
                    tones.full.color()
                } else {
                    look::line()
                },
            )
            .hover_border(tones.soft.color())
            .on_press(move |s: &mut State| s.show_book(house, Some(id)))
            .child(
                row()
                    .gap(16.0)
                    .center_y()
                    .child(disc(share.heading, 60.0, chosen))
                    .child(
                        col()
                            .gap(2.0)
                            .grow(1.0)
                            .child(
                                text(share.heading.name.clone())
                                    .font(look::STRONG)
                                    .color(INK_2.color())
                                    .max_lines(1),
                            )
                            .child(
                                text(words::whole(share.money))
                                    .font(look::AMOUNT)
                                    .color(INK.color()),
                            ),
                    ),
            )
            .child(
                row()
                    .gap(12.0)
                    .center_y()
                    .child(
                        el().grow(1.0)
                            .h(8.0)
                            .radius(4.0)
                            .fill(INK.alpha(0.07))
                            .child(
                                el().w_frac(fraction)
                                    .h_full()
                                    .radius(4.0)
                                    .fill(tones.full.color()),
                            ),
                    )
                    .child(
                        text(words::percent(share_of, basis))
                            .font(look::SMALL)
                            .color(INK_3.color()),
                    ),
            )
    });
    el().w(640.0)
        .equal_columns(2)
        .gaps(18.0, 18.0)
        .children(cards)
}

fn panel(store: &Store, house: HouseId, share: &Share, basis: i64) -> El {
    let tones = look::tones(share.heading.colour);
    let mut lines: Vec<(LineId, &Line)> = store
        .ledger()
        .lines(&Filter::house(house))
        .filter(|(_, l)| l.heading == share.id)
        .collect();
    lines.reverse();
    let mut about = format!(
        "{} · {} of Total Basis",
        words::lines(share.count),
        words::percent(share.money.cents().max(0), basis)
    );
    if share.miles.tenths() > 0 {
        about = format!("{about} · {} kept apart", share.miles);
    }
    let inside = col()
        .w_full()
        .radius(25.5)
        .clip_rounded(25.5)
        .fill(PAPER.color())
        .child(
            row()
                .w_full()
                .px(28.0)
                .py(24.0)
                .gap(18.0)
                .center_y()
                .fill(tones.full.tint(0.16).color())
                .child(disc(share.heading, 72.0, true))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(4.0)
                        .child(
                            text(share.heading.name.clone())
                                .font(look::HEADING)
                                .color(INK.color())
                                .max_lines(1),
                        )
                        .child(text(about).font(look::SMALL).color(INK_2.color()).wrap()),
                )
                .child(
                    text(words::whole(share.money))
                        .font(look::HEADING)
                        .color(INK.color()),
                ),
        )
        .child(
            col().w_full().px(28.0).py(10.0).children(
                lines
                    .into_iter()
                    .enumerate()
                    .map(|(i, (id, line))| entry(id, line, i > 0, tones)),
            ),
        );
    col()
        .key("panel")
        .grow(1.0)
        .min_w(0.0)
        .radius(28.0)
        .padding(2.5)
        .fill(tones.full.color())
        .child(inside)
}

fn entry(id: LineId, line: &Line, rule: bool, tones: Tones) -> El {
    let (amount, miles) = match line.amount {
        Amount::Money(money) => (money.to_string(), false),
        Amount::Miles(miles) => (miles.to_string(), true),
    };
    let credit = matches!(line.amount, Amount::Money(m) if m.is_credit());
    let who = if line.payee.is_empty() {
        text("No name").font(look::STRONG).color(INK_3.color())
    } else {
        text(line.payee.clone())
            .font(look::STRONG)
            .color(INK.color())
            .max_lines(1)
    };
    let mut words_col = col().grow(1.0).min_w(0.0).gap(3.0).child(who);
    if !line.note.is_empty() {
        words_col = words_col.child(
            text(line.note.clone())
                .font(look::SMALL)
                .color(INK_2.color())
                .max_lines(2)
                .wrap(),
        );
    }
    let amount_el = if miles {
        row()
            .gap(8.0)
            .center_y()
            .child(art::icon(Icon::Car, INK_3.color()).size(22.0, 22.0))
            .child(text(amount).font(look::STRONG).color(INK_3.color()))
    } else {
        row().child(
            text(amount)
                .font(look::style(22.0, 650.0))
                .color(if credit {
                    tones.ink.color()
                } else {
                    INK.color()
                }),
        )
    };
    let mut row_el = row()
        .key(format!("line-{id}"))
        .w_full()
        .py(16.0)
        .gap(20.0)
        .center_y()
        .child(words_col)
        .child(
            text(line.date.map_or(String::new(), |d| d.to_string()))
                .font(look::SMALL)
                .color(INK_3.color())
                .w(110.0),
        )
        .child(row().w(190.0).justify_end().child(amount_el));
    if rule {
        row_el = row_el.border_sides([1.0, 0.0, 0.0, 0.0], look::line());
    }
    row_el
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
