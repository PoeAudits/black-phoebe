use rune::{El, col, el, row, text};

use super::super::parts;
use super::super::words;
use super::{Part, heading_button, ring_disc, wash, widths};
use crate::ledger::{HeadingId, HouseId, Money};
use crate::look::{self, INK, INK_2, OUTLINE, Srgb};

const FACE: f32 = 62.0;
const DEPTH: f32 = 12.0;
const LIFT: f32 = 10.0;
const EDGE: f32 = 2.5;
const ROUND: f32 = 18.0;
const LEAST: f32 = 16.0;
const NARROW: f32 = 64.0;
const DRAWN: f32 = 112.0;
const NAMED: f32 = 236.0;
const CALLOUT: f32 = 22.0;
const CALLOUTS: usize = 6;
const ABOVE: f32 = 12.0;

struct Piece<'a> {
    part: &'a Part<'a>,
    from_right: f32,
    width: f32,
    percent: String,
}

pub(super) fn view(
    house: HouseId,
    headings: &[Part],
    open: Option<HeadingId>,
    room: f32,
    head: El,
) -> El {
    let paying: Vec<&Part> = headings
        .iter()
        .filter(|part| !part.share.is_none())
        .collect();
    if paying.is_empty() {
        return head;
    }
    let inner = room - 2.0 * EDGE;
    let amounts: Vec<Money> = paying.iter().map(|part| part.sub.money).collect();
    let mut left = 0.0;
    let pieces: Vec<Piece> = paying
        .into_iter()
        .zip(widths(&amounts, inner, LEAST))
        .map(|(part, width)| {
            let piece = Piece {
                part,
                from_right: room - EDGE - left - width / 2.0,
                width,
                percent: words::percent(part.share),
            };
            left += width;
            piece
        })
        .collect();
    let last = pieces.len().saturating_sub(1);
    let mut narrow: Vec<&Piece> = pieces
        .iter()
        .filter(|p| p.width < NARROW)
        .take(CALLOUTS)
        .collect();
    narrow.reverse();
    let slab_h = FACE + DEPTH + 2.0 * EDGE;
    let leaders = narrow.iter().enumerate().map(|(row_at, piece)| {
        let lifted = match open == Some(piece.part.id) {
            true => LIFT,
            false => 0.0,
        };
        let rise = ABOVE + (narrow.len() - row_at) as f32 * CALLOUT - CALLOUT / 2.0 - lifted;
        el().pin(
            None,
            None,
            Some(piece.from_right - 1.0),
            Some(slab_h + lifted),
        )
        .w(2.0)
        .h(rise)
        .fill(OUTLINE.color())
    });
    let callouts = col()
        .items_end()
        .pb(ABOVE)
        .children(narrow.iter().map(|piece| callout(house, piece)));
    let top = row()
        .w_full()
        .items_end()
        .gap(24.0)
        .child(head.grow(1.0).min_w(0.0).pb(ABOVE))
        .children((!narrow.is_empty()).then_some(callouts));
    let slab = row()
        .key("bar")
        .w_full()
        .h(slab_h)
        .padding(EDGE)
        .items_start()
        .radius(ROUND)
        .fill(OUTLINE.color())
        .border(EDGE, OUTLINE.color())
        .children(
            pieces
                .iter()
                .enumerate()
                .map(|(at, piece)| segment(house, piece, open, at == 0, at == last)),
        );
    col().w_full().child(top).child(slab).children(leaders)
}

fn callout(house: HouseId, piece: &Piece) -> El {
    let part = piece.part;
    heading_button(
        row(),
        "bar-label",
        house,
        part.id,
        format!("{} {}", part.heading.name, piece.percent),
    )
    .h(CALLOUT)
    .gap(8.0)
    .center_y()
    .pr(piece.from_right + 10.0)
    .child(parts::colour_mark(part.heading.colour).size(14.0, 14.0))
    .child(
        text(part.heading.name.clone())
            .font(look::DETAIL)
            .color(INK_2.color())
            .max_lines(1),
    )
    .child(
        text(piece.percent.clone())
            .font(look::DETAIL_STRONG)
            .color(INK.color()),
    )
}

fn segment(house: HouseId, piece: &Piece, open: Option<HeadingId>, first: bool, last: bool) -> El {
    let part = piece.part;
    let id = part.id;
    let tones = look::tones(part.heading.colour);
    let full = tones.full;
    let picked = open == Some(id);
    let dim = open.is_some() && !picked;
    let (face, lip, ink): (Srgb, Srgb, Srgb) = match dim {
        true => (full.tint(0.42), full.tint(0.62), full.shade(0.45)),
        false => (full, tones.lip, tones.on_full),
    };
    let ends = |r: f32| {
        [
            if first { ROUND - EDGE } else { r },
            if last { ROUND - EDGE } else { r },
            if last { ROUND - EDGE } else { r },
            if first { ROUND - EDGE } else { r },
        ]
    };
    let mut label = row().h(FACE).w_full().px(8.0).gap(10.0).center();
    if piece.width >= NARROW {
        if piece.width >= DRAWN {
            label = label.child(ring_disc(part.heading, 40.0));
        }
        if piece.width >= NAMED {
            label = label.child(
                text(part.heading.name.clone())
                    .font(look::STRONG)
                    .color(ink.color())
                    .min_w(0.0)
                    .shrink()
                    .truncate(),
            );
        }
        label = label.child(
            text(piece.percent.clone())
                .font(look::SHARE)
                .color(ink.color()),
        );
    }
    let (lip_h, inner) = match picked {
        true => (DEPTH + LIFT - EDGE, ends(9.0 - EDGE)),
        false => (DEPTH, ends(0.0)),
    };
    let inside = col()
        .w_full()
        .gap(2.0)
        .corners(inner)
        .clip_corners(inner)
        .fill(OUTLINE.color())
        .child(label.fill(face.color()))
        .child(el().w_full().h(lip_h - 2.0).fill(lip.color()));
    let block = heading_button(
        col(),
        "bar-segment",
        house,
        id,
        format!("{} {}", part.heading.name, piece.percent),
    )
    .w(piece.width)
    .fill(OUTLINE.color())
    .child(inside)
    .child(wash(0.08));
    match picked {
        true => block
            .corners(ends(9.0))
            .clip_corners(ends(9.0))
            .padding(EDGE)
            .offset(0.0, -LIFT)
            .paint_order(1),
        false => block
            .corners(ends(0.0))
            .clip_corners(ends(0.0))
            .pl(if first { 0.0 } else { 2.0 }),
    }
}
