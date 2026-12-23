use rune::{El, col, el, row, text};

use super::super::state::State;
use super::super::words;
use super::{INK_LINE, Share, ring_disc, widths};
use crate::ledger::{HeadingId, HouseId};
use crate::look::{self, INK, INK_2, Srgb};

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
    share: &'a Share<'a>,
    left: f32,
    width: f32,
    percent: String,
}

pub(super) fn view(
    house: HouseId,
    shares: &[Share],
    basis: i64,
    open: Option<HeadingId>,
    room: f32,
    head: El,
) -> El {
    let parts: Vec<&Share> = shares.iter().filter(|s| s.sub.money.cents() > 0).collect();
    let whole: i64 = parts.iter().map(|s| s.sub.money.cents()).sum();
    if whole <= 0 {
        return head;
    }
    let of = basis.max(whole);
    let inner = room - 2.0 * EDGE;
    let cents: Vec<i64> = parts.iter().map(|s| s.sub.money.cents()).collect();
    let mut left = 0.0;
    let pieces: Vec<Piece> = parts
        .iter()
        .zip(widths(&cents, inner, LEAST))
        .map(|(share, width)| {
            let piece = Piece {
                share,
                left,
                width,
                percent: words::percent(share.sub.money.cents(), of),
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
        let lifted = match open == Some(piece.share.id) {
            true => LIFT,
            false => 0.0,
        };
        let rise = ABOVE + (narrow.len() - row_at) as f32 * CALLOUT - CALLOUT / 2.0 - lifted;
        el().pin(
            None,
            None,
            Some(room - EDGE - piece.left - piece.width / 2.0 - 1.0),
            Some(slab_h + lifted),
        )
        .w(2.0)
        .h(rise)
        .fill(INK_LINE.color())
    });
    let callouts = col().items_end().pb(ABOVE).children(
        narrow
            .iter()
            .map(|piece| callout(house, piece, room - EDGE - piece.left - piece.width / 2.0)),
    );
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
        .fill(INK_LINE.color())
        .border(EDGE, INK_LINE.color())
        .children(
            pieces
                .iter()
                .enumerate()
                .map(|(at, piece)| segment(house, piece, open, at == 0, at == last)),
        );
    col().w_full().child(top).child(slab).children(leaders)
}

fn callout(house: HouseId, piece: &Piece, from_right: f32) -> El {
    let share = piece.share;
    let id = share.id;
    let full = look::heading(share.heading.colour);
    row()
        .key(words::key("bar-label", id))
        .role("button")
        .label(format!("{} {}", share.heading.name, piece.percent))
        .focusable(true)
        .hover_group_shared(words::key("heading", id))
        .h(CALLOUT)
        .gap(8.0)
        .center_y()
        .pr(from_right + 10.0)
        .on_press(move |s: &mut State| s.pick_heading(house, id))
        .child(
            el().size(14.0, 14.0)
                .radius(4.0)
                .fill(full.color())
                .border(2.0, INK_LINE.color()),
        )
        .child(
            text(share.heading.name.clone())
                .font(look::style(15.0, 520.0))
                .color(INK_2.color())
                .max_lines(1),
        )
        .child(
            text(piece.percent.clone())
                .font(look::style(15.0, 720.0))
                .color(INK.color()),
        )
}

fn segment(house: HouseId, piece: &Piece, open: Option<HeadingId>, first: bool, last: bool) -> El {
    let share = piece.share;
    let id = share.id;
    let full = look::heading(share.heading.colour);
    let tones = look::tones(share.heading.colour);
    let picked = open == Some(id);
    let dim = open.is_some() && !picked;
    let (face, lip, ink): (Srgb, Srgb, Srgb) = match dim {
        true => (full.tint(0.42), full.tint(0.62), full.shade(0.45)),
        false => (full, full.shade(0.28), tones.on_full),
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
            label = label.child(ring_disc(share.heading, 40.0));
        }
        if piece.width >= NAMED {
            label = label.child(
                text(share.heading.name.clone())
                    .font(look::STRONG)
                    .color(ink.color())
                    .min_w(0.0)
                    .shrink()
                    .truncate(),
            );
        }
        label = label.child(
            text(piece.percent.clone())
                .font(look::style(21.0, 720.0))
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
        .fill(INK_LINE.color())
        .child(label.fill(face.color()))
        .child(el().w_full().h(lip_h - 2.0).fill(lip.color()));
    let block = col()
        .key(words::key("bar-segment", id))
        .role("button")
        .label(format!("{} {}", share.heading.name, piece.percent))
        .focusable(true)
        .hover_group_shared(words::key("heading", id))
        .w(piece.width)
        .fill(INK_LINE.color())
        .on_press(move |s: &mut State| s.pick_heading(house, id))
        .child(inside)
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .fill(INK.alpha(0.08))
                .group_opacity(0.0, 1.0),
        );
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
