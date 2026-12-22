use rune::{El, col, el, row, text};

use super::state::State;
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Amount, Heading, Line, LineId};
use crate::look::{self, INK, INK_2, INK_3, PAPER};

pub(super) const HEIGHT: f32 = 50.0;
const DOT: f32 = 12.0;

pub(super) enum Width {
    Panel,
    Page,
}

pub(super) struct Entry<'a> {
    pub(super) id: LineId,
    pub(super) line: &'a Line,
    pub(super) heading: Option<&'a Heading>,
    pub(super) with_disc: bool,
    pub(super) unfolded: bool,
    pub(super) width: Width,
}

pub(super) fn view(entry: Entry) -> El {
    let Entry {
        id,
        line,
        heading,
        with_disc,
        unfolded,
        width,
    } = entry;
    let (payee_w, date_w, amount_w, gap) = match width {
        Width::Panel => (160.0, 88.0, 140.0, 14.0),
        Width::Page => (280.0, 130.0, 200.0, 24.0),
    };
    let (rest, open, hover) = match width {
        Width::Panel => (INK.alpha(0.0), INK.alpha(0.05), INK.alpha(0.04)),
        Width::Page => (
            PAPER.color(),
            INK.tint(0.05).color(),
            INK.tint(0.04).color(),
        ),
    };
    let name = match line.payee.is_empty() {
        true => "No name".to_owned(),
        false => line.payee.trim().to_owned(),
    };
    let who = text(name.clone())
        .key("payee")
        .font(look::STRONG)
        .color(match line.payee.is_empty() {
            true => INK_3.color(),
            false => INK.color(),
        })
        .w(payee_w)
        .truncate();
    let short_note = match unfolded {
        true => None,
        false => (!line.note.is_empty()).then(|| {
            text(line.note.clone())
                .key("note")
                .font(look::NOTE)
                .color(INK_2.color())
                .truncate()
        }),
    };
    let disc = heading.filter(|_| with_disc).map(|h| {
        el().key("dot")
            .size(DOT, DOT)
            .radius(3.0)
            .fill(look::heading(h.colour).color())
    });
    let indent = match disc {
        Some(_) => DOT + gap,
        None => 0.0,
    };
    let top = row()
        .w_full()
        .h(HEIGHT)
        .gap(gap)
        .center_y()
        .children(disc)
        .child(who)
        .child(row().grow(1.0).min_w(0.0).children(short_note))
        .child(row().w(date_w).justify_end().children(line.date.map(|d| {
            text(d.to_string())
                .key("date")
                .font(look::SMALL)
                .color(INK_3.color())
        })))
        .child(
            row()
                .min_w(amount_w)
                .justify_end()
                .child(amount(line, heading)),
        );
    let full_note = (unfolded && !line.note.is_empty()).then(|| {
        text(line.note.clone())
            .key("note")
            .font(look::NOTE)
            .color(INK_2.color())
            .wrap()
            .w_full()
            .pl(indent)
            .pb(14.0)
    });
    col()
        .key(words::key("line", id))
        .role("button")
        .label(name)
        .focusable(true)
        .w_full()
        .px(16.0)
        .radius(14.0)
        .fill(match unfolded {
            true => open,
            false => rest,
        })
        .hover_fill(hover)
        .on_press(move |s: &mut State| s.unfold(id))
        .child(top)
        .children(full_note)
}

pub(super) fn rule() -> El {
    el().mx(16.0).h(1.0).fill(look::line())
}

fn amount(line: &Line, heading: Option<&Heading>) -> El {
    match line.amount {
        Amount::Miles(miles) => row()
            .key("amount")
            .gap(8.0)
            .center_y()
            .child(art::icon(Icon::Car, INK_3.color()).size(22.0, 22.0))
            .child(
                text(miles.to_string())
                    .font(look::STRONG)
                    .color(INK_3.color()),
            ),
        Amount::Money(money) if money.is_credit() => text(money.to_string())
            .key("amount")
            .font(look::LINE_AMOUNT)
            .color(heading.map_or(INK_2, |h| look::tones(h.colour).ink).color())
            .max_lines(1),
        Amount::Money(money) => text(money.to_string())
            .key("amount")
            .font(look::LINE_AMOUNT)
            .color(INK.color())
            .max_lines(1),
    }
}
