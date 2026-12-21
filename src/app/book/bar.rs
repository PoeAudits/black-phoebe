use rune::{El, col, el, row, text};

use super::super::state::State;
use super::super::words;
use super::{Share, disc};
use crate::ledger::{HeadingId, HouseId};
use crate::look::{self, INK, PAPER};

const NAMED: f32 = 0.14;
const DRAWN: f32 = 0.06;

pub(super) fn view(
    house: HouseId,
    shares: &[Share],
    basis: i64,
    open: Option<HeadingId>,
) -> Option<El> {
    let parts: Vec<&Share> = shares.iter().filter(|s| s.money.cents() > 0).collect();
    let whole: i64 = parts.iter().map(|s| s.money.cents()).sum();
    if whole <= 0 {
        return None;
    }
    let of = basis.max(whole);
    let portion = |share: &Share| share.money.cents() as f32 / whole as f32;
    let segments = parts
        .iter()
        .map(|share| segment(house, share, portion(share), of, open));
    Some(
        col()
            .key("bar")
            .w_full()
            .padding(12.0)
            .radius(34.0)
            .fill(PAPER.color())
            .border(1.5, look::line())
            .shadow(6.0, 22.0, INK.alpha(0.07))
            .child(
                row()
                    .key("bar-track")
                    .w_full()
                    .h(96.0)
                    .gap(6.0)
                    .children(segments),
            ),
    )
}

fn segment(house: HouseId, share: &Share, portion: f32, of: i64, open: Option<HeadingId>) -> El {
    let tones = look::tones(share.heading.colour);
    let id = share.id;
    let lit = open.is_none_or(|o| o == id);
    let (top, bottom, ink) = match lit {
        true => (tones.full.tint(0.18), tones.full, tones.on_full),
        false => (tones.soft.tint(0.2), tones.soft, tones.ink),
    };
    let mut inner = row().h_full().px(14.0).gap(12.0).center_y();
    if portion >= DRAWN {
        inner = inner.child(disc(share.heading, 60.0, true));
    }
    if portion >= NAMED {
        inner = inner.child(
            col()
                .min_w(0.0)
                .gap(0.0)
                .child(
                    text(words::percent(share.money.cents(), of))
                        .font(look::AMOUNT)
                        .color(ink.color()),
                )
                .child(
                    text(share.heading.name.clone())
                        .font(look::BODY)
                        .color(ink.color())
                        .max_lines(1),
                ),
        );
    }
    row()
        .key(words::key("bar-segment", id))
        .role("button")
        .label(share.heading.name.clone())
        .focusable(true)
        .hover_group_shared(words::key("heading", id))
        .grow(portion)
        .min_w(18.0)
        .h_full()
        .radius(22.0)
        .clip_rounded(22.0)
        .gradient(top.color(), bottom.color())
        .border(1.5, bottom.shade(0.12).color())
        .press_scale(0.98)
        .on_press(move |s: &mut State| s.pick_heading(house, id))
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radius(22.0)
                .border(3.5, INK.alpha(0.55))
                .group_opacity(0.0, 1.0),
        )
        .child(inner)
}
