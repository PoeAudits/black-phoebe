use rune::{El, Tx, el, row, text};

use super::state::State;
use crate::art::{self, Icon};
use crate::ledger::{Tag, Wanted};
use crate::look::{self, INK, PAPER};

const GAP: f32 = 10.0;
const WIDEST: f32 = 300.0;
const SLIP: f32 = 20.0;
const PAD: f32 = 14.0;
const BETWEEN: f32 = 8.0;

pub(super) fn wrapped(key: &str, label: &str) -> El {
    row()
        .key(key)
        .role("group")
        .label(label)
        .w_full()
        .flex_wrap()
        .gaps(GAP, GAP)
        .center_y()
}

pub(super) fn chip(
    key: String,
    tag: &Tag,
    chosen: Option<Wanted>,
    go: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    let colour = look::tag(tag.colour);
    plain(key, &tag.name, chosen.is_some(), go)
        .fill(match chosen {
            Some(Wanted::With) => colour.color(),
            Some(Wanted::Without) | None => PAPER.color(),
        })
        .child(match chosen {
            Some(Wanted::With) => art::icon(Icon::Check, INK.color()).size(SLIP, SLIP),
            Some(Wanted::Without) => art::icon(Icon::Close, INK.color()).size(SLIP, SLIP),
            None => el().size(SLIP, SLIP).radius(5.0).fill(colour.color()),
        })
        .child(
            text(tag.name.clone())
                .font(look::BODY)
                .color(INK.color())
                .max_w(WIDEST)
                .truncate(),
        )
}

pub(super) fn no_tags(chosen: bool, go: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    plain("find-untagged".to_owned(), "No tags", chosen, go)
        .fill(if chosen { look::SAND } else { PAPER }.color())
        .child(match chosen {
            true => art::icon(Icon::Check, INK.color()).size(SLIP, SLIP),
            false => el()
                .size(SLIP, SLIP)
                .radius(5.0)
                .border(1.5, INK.alpha(0.4))
                .border_dash(3.0, 3.0),
        })
        .child(text("No tags").font(look::BODY).color(INK.color()))
}

fn plain(key: String, label: &str, chosen: bool, go: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    row()
        .key(key)
        .role("checkbox")
        .label(label)
        .checked(chosen)
        .focusable(true)
        .h(46.0)
        .px(PAD)
        .gap(BETWEEN)
        .radius(10.0)
        .center_y()
        .border(
            1.5,
            match chosen {
                true => INK.color(),
                false => INK.alpha(0.18),
            },
        )
        .hover_border(INK.alpha(0.6))
        .on_press_tx(go)
}
