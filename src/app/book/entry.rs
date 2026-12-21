use rune::{El, col, el, row, text};

use super::super::state::State;
use super::super::words;
use crate::art::{self, Icon};
use crate::ledger::{Amount, Heading, Line, LineId};
use crate::look::{self, INK, INK_2, INK_3};

pub(super) struct Entry<'a> {
    pub(super) id: LineId,
    pub(super) line: &'a Line,
    pub(super) heading: Option<&'a Heading>,
    pub(super) with_disc: bool,
    pub(super) unfolded: bool,
    pub(super) rule: bool,
}

pub(super) fn view(entry: Entry) -> El {
    let Entry {
        id,
        line,
        heading,
        with_disc,
        unfolded,
        rule,
    } = entry;
    let name = match line.payee.is_empty() {
        true => "No name".to_owned(),
        false => line.payee.clone(),
    };
    let who = text(name.clone())
        .key("payee")
        .font(look::STRONG)
        .color(match line.payee.is_empty() {
            true => INK_3.color(),
            false => INK.color(),
        })
        .max_lines(1);
    let mut about = col().grow(1.0).min_w(0.0).gap(4.0).child(who);
    if !line.note.is_empty() {
        let note = text(line.note.clone())
            .key("note")
            .font(look::NOTE)
            .color(INK_2.color())
            .wrap();
        about = about.child(match unfolded {
            true => note,
            false => note.max_lines(1),
        });
    }
    let figures = col()
        .items_end()
        .gap(4.0)
        .child(amount(line, heading))
        .child(
            text(line.date.map_or(String::new(), |d| d.to_string()))
                .key("date")
                .font(look::SMALL)
                .color(INK_3.color()),
        );
    let shown = row()
        .key(words::key("line", id))
        .role("button")
        .label(name)
        .focusable(true)
        .w_full()
        .px(16.0)
        .py(14.0)
        .gap(16.0)
        .radius(16.0)
        .items_start()
        .fill(match unfolded {
            true => INK.alpha(0.05),
            false => INK.alpha(0.0),
        })
        .hover_fill(INK.alpha(0.04))
        .on_press(move |s: &mut State| s.unfold(id))
        .children(
            heading
                .filter(|_| with_disc)
                .map(|h| super::disc(h, 44.0, false)),
        )
        .child(about)
        .child(figures);
    match rule {
        true => col()
            .w_full()
            .child(el().mx(16.0).h(1.0).fill(look::line()))
            .child(shown),
        false => shown,
    }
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
            .color(heading.map_or(INK_2, |h| look::tones(h.colour).ink).color()),
        Amount::Money(money) => text(money.to_string())
            .key("amount")
            .font(look::LINE_AMOUNT)
            .color(INK.color()),
    }
}
