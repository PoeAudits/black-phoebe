use rune::{El, col, el, row, text};

use super::super::state::State;
use super::super::words;
use super::{INK_LINE, Share, disc};
use crate::ledger::{HeadingId, HouseId};
use crate::look::{self, INK, INK_2, PAPER};

pub(super) fn view(house: HouseId, shares: &[Share], basis: i64, open: Option<HeadingId>) -> El {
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
            .h(104.0)
            .pl(16.0)
            .pr(14.0)
            .gap(14.0)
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
            .child(disc(share.heading, 54.0, chosen))
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(2.0)
                    .child(
                        text(share.heading.name.clone())
                            .font(look::SMALL)
                            .color(INK_2.color())
                            .pr(30.0)
                            .wrap()
                            .max_lines(2),
                    )
                    .child(
                        text(words::whole(share.money))
                            .key("total")
                            .font(
                                look::style(
                                    match share.money.is_credit() {
                                        true => 18.0,
                                        false => 23.0,
                                    },
                                    720.0,
                                )
                                .tracking(-0.4),
                            )
                            .color(INK.color())
                            .max_lines(1),
                    ),
            )
            .child(
                text(words::percent(share.money.cents().max(0), basis))
                    .key("share")
                    .font(look::style(15.0, 700.0))
                    .color(full.shade(0.35).color())
                    .pin(None, Some(10.0), Some(14.0), None),
            );
        match chosen {
            true => card
                .fill(full.tint(0.2).color())
                .shadow(6.0, 0.0, full.color())
                .offset(0.0, -3.0),
            false => card.fill(PAPER.color()).shadow(4.0, 0.0, INK_LINE.color()),
        }
    });
    el().key("heading-cards")
        .w_full()
        .auto_fill_columns(200.0)
        .gaps(18.0, 14.0)
        .children(cards)
}
