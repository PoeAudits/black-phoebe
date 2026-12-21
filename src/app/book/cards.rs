use rune::{El, col, el, row, text};

use super::super::state::State;
use super::super::words;
use super::{Share, disc};
use crate::ledger::{HeadingId, HouseId};
use crate::look::{self, INK, INK_2, INK_3, PAPER};

pub(super) fn view(house: HouseId, shares: &[Share], basis: i64, open: Option<HeadingId>) -> El {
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
            .key(words::key("heading-card", id))
            .role("button")
            .label(share.heading.name.clone())
            .focusable(true)
            .hover_group_shared(words::key("heading", id))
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
            .press_scale(0.985)
            .on_press(move |s: &mut State| s.pick_heading(house, id))
            .child(
                el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                    .radius(24.0)
                    .border(2.5, tones.soft.color())
                    .group_opacity(0.0, 1.0),
            )
            .child(
                row()
                    .gap(16.0)
                    .center_y()
                    .child(disc(share.heading, 60.0, chosen))
                    .child(
                        col()
                            .gap(2.0)
                            .grow(1.0)
                            .min_w(0.0)
                            .child(
                                text(share.heading.name.clone())
                                    .font(look::STRONG)
                                    .color(INK_2.color())
                                    .max_lines(1),
                            )
                            .child(
                                text(words::whole(share.money))
                                    .key("total")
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
    el().key("heading-cards")
        .w(640.0)
        .shrink()
        .equal_columns(2)
        .gaps(18.0, 18.0)
        .children(cards)
}
