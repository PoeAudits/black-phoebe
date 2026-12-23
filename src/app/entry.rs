use rune::{El, TextStyle, Tx, el, row, text};

use super::state::{Back, State};
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Amount, Heading, Line, LineId};
use crate::look::{self, INK, INK_2, INK_3, PAPER};

const DOT: f32 = 12.0;

#[derive(Clone, Copy)]
pub(super) enum Width {
    Panel,
    Page,
}

impl Width {
    pub(super) const fn height(self) -> f32 {
        match self {
            Width::Panel => 40.0,
            Width::Page => 50.0,
        }
    }
}

struct Fonts {
    payee: TextStyle,
    note: TextStyle,
    date: TextStyle,
    amount: TextStyle,
}

pub(super) struct Entry<'a> {
    pub(super) id: LineId,
    pub(super) line: &'a Line,
    pub(super) heading: Option<&'a Heading>,
    pub(super) with_disc: bool,
    pub(super) marked: bool,
    pub(super) from: Back,
    pub(super) width: Width,
}

pub(super) fn view(entry: Entry) -> El {
    let Entry {
        id,
        line,
        heading,
        with_disc,
        marked,
        from,
        width,
    } = entry;
    let (payee_w, date_w, amount_w, gap) = match width {
        Width::Panel => (128.0, 80.0, 96.0, 12.0),
        Width::Page => (280.0, 130.0, 200.0, 24.0),
    };
    let fonts = match width {
        Width::Panel => Fonts {
            payee: look::style(17.0, 600.0),
            note: look::style(16.0, 450.0),
            date: look::style(15.0, 450.0),
            amount: look::style(18.0, 650.0),
        },
        Width::Page => Fonts {
            payee: look::STRONG,
            note: look::NOTE,
            date: look::SMALL,
            amount: look::LINE_AMOUNT,
        },
    };
    let (rest, mark, hover) = match width {
        Width::Panel => (INK.alpha(0.0), INK.alpha(0.07), INK.alpha(0.04)),
        Width::Page => (
            PAPER.color(),
            INK.tint(0.07).color(),
            INK.tint(0.04).color(),
        ),
    };
    let name = match line.payee.is_empty() {
        true => "No name".to_owned(),
        false => line.payee.trim().to_owned(),
    };
    let who = text(name.clone())
        .key("payee")
        .font(fonts.payee)
        .color(match line.payee.is_empty() {
            true => INK_3.color(),
            false => INK.color(),
        })
        .w(payee_w)
        .truncate();
    let note = (!line.note.is_empty()).then(|| {
        text(line.note.clone())
            .key("note")
            .font(fonts.note)
            .color(INK_2.color())
            .truncate()
    });
    let disc = heading.filter(|_| with_disc).map(|h| {
        el().key("dot")
            .size(DOT, DOT)
            .radius(3.0)
            .fill(look::heading(h.colour).color())
    });
    let key = words::key("line", id);
    let scope = match width {
        Width::Panel => "page",
        Width::Page => "every-line",
    };
    let shown = row().key(key.clone());
    let shown = match marked {
        true => shown
            .on_mount(move |_: &mut State, tx: &mut Tx| tx.scroll_center_in(scope, key.clone())),
        false => shown,
    };
    shown
        .role("button")
        .label(format!("{name}, {}", words::amount(line.amount)))
        .focusable(true)
        .w_full()
        .h(width.height())
        .px(14.0)
        .gap(gap)
        .center_y()
        .radius(12.0)
        .fill(if marked { mark } else { rest })
        .hover_fill(hover)
        .on_press(move |s: &mut State| s.start_edit(id, from))
        .children(disc)
        .child(who)
        .child(row().grow(1.0).min_w(0.0).children(note))
        .child(row().w(date_w).justify_end().children(line.date.map(|d| {
            text(d.to_string())
                .key("date")
                .font(fonts.date)
                .color(INK_3.color())
        })))
        .child(
            row()
                .min_w(amount_w)
                .justify_end()
                .child(amount(line, heading, fonts.amount)),
        )
}

pub(super) fn rule() -> El {
    el().mx(14.0).h(1.0).fill(look::line())
}

fn amount(line: &Line, heading: Option<&Heading>, font: TextStyle) -> El {
    match line.amount {
        Amount::Miles(miles) => row()
            .key("amount")
            .gap(8.0)
            .center_y()
            .child(art::icon(Icon::Car, INK_3.color()).size(20.0, 20.0))
            .child(text(miles.to_string()).font(font).color(INK_3.color())),
        Amount::Money(money) if money.is_credit() => text(money.to_string())
            .key("amount")
            .font(font)
            .color(heading.map_or(INK_2, |h| look::tones(h.colour).ink).color())
            .max_lines(1),
        Amount::Money(money) => text(money.to_string())
            .key("amount")
            .font(font)
            .color(INK.color())
            .max_lines(1),
    }
}
