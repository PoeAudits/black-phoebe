use rune::{El, ScrollSpec, col, el, row, text};

use super::super::parts::{self, Face};
use super::super::words;
use super::{Part, heading_button, wash};
use crate::ledger::{HeadingId, HouseId};
use crate::look::{self, INK, INK_2, OUTLINE, PAPER};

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
    headings: &[Part],
    open: Option<HeadingId>,
    room: Option<Room>,
) -> El {
    let cards = headings.iter().map(|part| {
        let full = look::heading(part.heading.colour);
        let chosen = Some(part.id) == open;
        let card = heading_button(
            row(),
            "heading-card",
            house,
            part.id,
            part.heading.name.clone(),
        )
        .w_full()
        .h(CARD)
        .pl(12.0)
        .pr(10.0)
        .gap(10.0)
        .center_y()
        .radius(18.0)
        .border(2.0, OUTLINE.color())
        .press_scale(0.985)
        .child(wash(0.04).radius(18.0))
        .child(
            col()
                .items_center()
                .gap(3.0)
                .child(parts::disc(
                    (part.heading.colour, part.heading.drawing),
                    40.0,
                    if chosen { Face::Paper } else { Face::Tint },
                ))
                .child(
                    text(match part.sub.is_all_mileage() {
                        true => "apart".to_owned(),
                        false => words::percent(part.share),
                    })
                    .key("share")
                    .font(look::TINY)
                    .color(full.shade(0.35).color()),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(part.heading.name.clone())
                        .font(look::DETAIL)
                        .color(INK_2.color())
                        .wrap()
                        .max_lines(2),
                )
                .child(
                    text(words::whole_sum(part.sub))
                        .key("total")
                        .font(match part.sub.money.is_credit() {
                            true => look::CARD_CREDIT,
                            false => look::CARD_AMOUNT,
                        })
                        .color(INK.color())
                        .max_lines(1),
                ),
        );
        match chosen {
            true => card
                .fill(full.tint(0.2).color())
                .shadow(6.0, 0.0, full.color())
                .offset(0.0, -3.0),
            false => card.fill(PAPER.color()).shadow(4.0, 0.0, OUTLINE.color()),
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
    match room.and_then(|room| tallest(headings.len(), &room)) {
        Some(height) => area.max_h(height),
        None => area,
    }
}
