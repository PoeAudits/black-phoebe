use rune::{El, ScrollSpec, col, el, row, text};

use super::super::state::State;
use super::super::words;
use super::{INK_LINE, Share, disc};
use crate::ledger::{HeadingId, HouseId};
use crate::look::{self, INK, INK_2, PAPER};

const CARD: f32 = 82.0;
const COLUMN: f32 = 170.0;
const ACROSS: f32 = 14.0;
const DOWN: f32 = 12.0;
const ABOVE: f32 = 3.0;
const BELOW: f32 = 4.0;
const PEEK: f32 = CARD / 2.0;

pub(super) struct Room {
    height: f32,
    width: f32,
}

pub(super) fn room(page: Option<[f32; 4]>, cards: Option<[f32; 4]>) -> Option<Room> {
    let (page, cards) = (page?, cards?);
    Some(Room {
        height: page[1] + page[3] - cards[1],
        width: cards[2],
    })
}

fn tallest(count: usize, room: &Room) -> Option<f32> {
    let columns = (1..=count)
        .take_while(|n| span(*n, COLUMN, ACROSS) <= room.width)
        .last()
        .unwrap_or(1);
    let rows = count.div_ceil(columns);
    if ABOVE + span(rows, CARD, DOWN) + BELOW <= room.height {
        return None;
    }
    let fit = (1..rows)
        .take_while(|n| ABOVE + span(*n, CARD, DOWN) + DOWN + PEEK <= room.height)
        .last()
        .unwrap_or(1);
    Some(ABOVE + span(fit, CARD, DOWN) + DOWN + PEEK)
}

fn span(count: usize, size: f32, gap: f32) -> f32 {
    let count = f32::from(u16::try_from(count).unwrap_or(u16::MAX));
    count * size + (count - 1.0).max(0.0) * gap
}

pub(super) fn view(
    house: HouseId,
    shares: &[Share],
    basis: i64,
    open: Option<HeadingId>,
    room: Option<Room>,
) -> El {
    let cards = shares.iter().map(|share| {
        let full = look::heading(share.heading.colour);
        let chosen = Some(share.id) == open;
        let id = share.id;
        let card = row()
            .key(words::key("heading-card", id))
            .role("button")
            .label(share.heading.name.clone())
            .focusable(true)
            .hover_group_shared(words::key("heading", id))
            .w_full()
            .h(CARD)
            .pl(12.0)
            .pr(10.0)
            .gap(10.0)
            .center_y()
            .radius(18.0)
            .border(2.0, INK_LINE.color())
            .press_scale(0.985)
            .on_press(move |s: &mut State| s.pick_heading(house, id))
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radius(18.0)
                    .fill(INK.alpha(0.04))
                    .group_opacity(0.0, 1.0),
            )
            .child(
                col()
                    .items_center()
                    .gap(3.0)
                    .child(disc(share.heading, 40.0, chosen))
                    .child(
                        text(words::percent(share.sub.money.cents().max(0), basis))
                            .key("share")
                            .font(look::style(13.0, 700.0))
                            .color(full.shade(0.35).color()),
                    ),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(1.0)
                    .child(
                        text(share.heading.name.clone())
                            .font(look::style(15.0, 500.0))
                            .color(INK_2.color())
                            .wrap()
                            .max_lines(2),
                    )
                    .child(
                        text(words::whole(share.sub.money))
                            .key("total")
                            .font(
                                look::style(
                                    match share.sub.money.is_credit() {
                                        true => 16.0,
                                        false => 20.0,
                                    },
                                    720.0,
                                )
                                .tracking(-0.4),
                            )
                            .color(INK.color())
                            .max_lines(1),
                    ),
            );
        match chosen {
            true => card
                .fill(full.tint(0.2).color())
                .shadow(6.0, 0.0, full.color())
                .offset(0.0, -3.0),
            false => card.fill(PAPER.color()).shadow(4.0, 0.0, INK_LINE.color()),
        }
    });
    let grid = el()
        .w_full()
        .pt(ABOVE)
        .pb(BELOW)
        .auto_fill_columns(COLUMN)
        .gaps(ACROSS, DOWN)
        .children(cards);
    let area = col()
        .key("heading-cards")
        .w_full()
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(PEEK)
        .child(grid);
    match room.and_then(|room| tallest(shares.len(), &room)) {
        Some(height) => area.max_h(height),
        None => area,
    }
}
