use rune::{Color, El, TextStyle, col, el, row, text};

use super::page::Back;
use super::parts;
use super::state::State;
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Amount, Heading, Ledger, Line, LineId, Tag, TagId};
use crate::look::{self, INK, INK_2, INK_3, PAPER};

const DOT: f32 = 12.0;
const TAGGED: f32 = 58.0;
const CAR: f32 = 20.0;
const CAR_GAP: f32 = 8.0;
pub(super) const PANEL_ROW: f32 = 41.0;

#[derive(Clone, Copy)]
pub(super) enum Width {
    Panel { with_disc: bool },
    Page,
}

impl Width {
    const fn height(self) -> f32 {
        match self {
            Width::Panel { .. } => PANEL_ROW,
            Width::Page => 50.0,
        }
    }

    fn look(self) -> Look {
        match self {
            Width::Panel { .. } => Look {
                side: 14.0,
                payee_w: 160.0,
                date_w: 80.0,
                amount_w: 96.0,
                gap: 12.0,
                payee: look::SMALL_STRONG,
                note: look::SMALL_NOTE,
                date: look::DETAIL,
                amount: look::ROW,
                tag: 13.0,
                widest_tag: 150.0,
                rest: INK.alpha(0.0),
                mark: INK.alpha(0.07),
                hover: INK.alpha(0.04),
            },
            Width::Page => Look {
                side: 22.0,
                payee_w: 280.0,
                date_w: 130.0,
                amount_w: 200.0,
                gap: 24.0,
                payee: look::STRONG,
                note: look::NOTE,
                date: look::SMALL,
                amount: look::LINE_AMOUNT,
                tag: 15.0,
                widest_tag: 200.0,
                rest: PAPER.color(),
                mark: INK.tint(0.07).color(),
                hover: INK.tint(0.04).color(),
            },
        }
    }
}

struct Look {
    side: f32,
    payee_w: f32,
    date_w: f32,
    amount_w: f32,
    gap: f32,
    payee: TextStyle,
    note: TextStyle,
    date: TextStyle,
    amount: TextStyle,
    tag: f32,
    widest_tag: f32,
    rest: Color,
    mark: Color,
    hover: Color,
}

pub(super) struct Entry<'a> {
    pub(super) ledger: &'a Ledger,
    pub(super) id: LineId,
    pub(super) line: &'a Line,
    pub(super) marked: bool,
    pub(super) press: Press,
    pub(super) width: Width,
    pub(super) room: f32,
}

#[derive(Clone, Copy)]
pub(super) enum Press {
    Open(Back),
    Highlight(TagId),
}

pub(super) fn key(id: LineId) -> String {
    words::key("line", id)
}

pub(super) fn view(entry: Entry) -> El {
    let Entry {
        ledger,
        id,
        line,
        marked,
        press,
        width,
        room,
    } = entry;
    let look = width.look();
    let heading = ledger.heading(line.heading);
    let tags: Vec<&Tag> = line.tags.iter().filter_map(|id| ledger.tag(*id)).collect();
    let who = text(words::shown_name(&line.payee))
        .key("payee")
        .font(look.payee)
        .color(match line.payee.trim().is_empty() {
            true => INK_3.color(),
            false => INK.color(),
        })
        .truncate();
    let who = match width {
        Width::Panel { .. } if line.note.is_empty() => who.grow(1.0).min_w(0.0),
        Width::Panel { .. } | Width::Page => who.w(look.payee_w),
    };
    let day = match (line.date, width) {
        (None, Width::Panel { .. }) => None,
        (date, _) => Some(date),
    };
    let note = (!line.note.is_empty()).then(|| {
        text(line.note.split_whitespace().collect::<Vec<_>>().join(" "))
            .key("note")
            .font(look.note)
            .color(INK_2.color())
            .truncate()
    });
    let disc = heading
        .filter(|_| matches!(width, Width::Panel { with_disc: true }))
        .map(|h| {
            el().key("dot")
                .size(DOT, DOT)
                .radius(3.0)
                .fill(look::heading(h.colour).color())
        });
    let tagged = !tags.is_empty();
    let marks = tagged.then(|| {
        let before = match width {
            Width::Panel { with_disc: true } => DOT + look.gap,
            Width::Panel { with_disc: false } => 0.0,
            Width::Page => look.payee_w + look.gap,
        };
        marks(
            &tags,
            &look,
            room - 2.0 * look.side
                - look.gap
                - day.map_or(0.0, |_| look.date_w + look.gap)
                - before
                - amount_width(line, &look),
        )
    });
    let about = match width {
        Width::Panel { .. } => vec![
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    row()
                        .w_full()
                        .gap(look.gap)
                        .center_y()
                        .child(who)
                        .children(note.map(|note| row().grow(1.0).min_w(0.0).child(note))),
                )
                .children(marks),
        ],
        Width::Page => vec![
            who,
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .children(note)
                .children(marks),
        ],
    };
    let shown = row().key(key(id));
    let shown = match press {
        Press::Open(from) => shown
            .h(match (width, tagged) {
                (Width::Page, true) => TAGGED,
                (Width::Page, false) | (Width::Panel { .. }, _) => width.height(),
            })
            .fill(if marked { look.mark } else { look.rest })
            .hover_fill(look.hover)
            .on_press(move |s: &mut State| s.start_edit(id, from)),
        Press::Highlight(tag) => {
            let on = line.tags.contains(&tag);
            let ink = ledger.tag(tag).map_or(INK, |tag| look::tag(tag.colour));
            shown
                .role("checkbox")
                .checked(on)
                .h(TAGGED)
                .fill(if on { ink.tint(0.6).color() } else { look.rest })
                .hover_fill(if on {
                    ink.tint(0.45).color()
                } else {
                    look.hover
                })
                .on_press(move |s: &mut State| s.highlight_line(id))
        }
    };
    shown
        .label(
            [words::shown_name(&line.payee), line.amount.to_string()]
                .into_iter()
                .chain(tags.iter().map(|tag| tag.name.clone()))
                .collect::<Vec<_>>()
                .join(", "),
        )
        .focusable(true)
        .w_full()
        .px(look.side)
        .gap(look.gap)
        .center_y()
        .radius(12.0)
        .children(disc)
        .children(about)
        .children(day.map(|date| {
            col().w(look.date_w).items_end().children(date.map(|date| {
                text(date.to_string())
                    .key("date")
                    .font(look.date)
                    .color(INK_3.color())
            }))
        }))
        .child(
            row()
                .min_w(look.amount_w)
                .justify_end()
                .child(amount(line, heading, look.amount)),
        )
}

fn marks(tags: &[&Tag], look: &Look, room: f32) -> El {
    let gap = look.tag * 0.4;
    let names: Vec<f32> = tags
        .iter()
        .map(|tag| parts::tag_mark_width(tag, look.tag).min(look.widest_tag))
        .collect();
    let font = look::tag_text(look.tag);
    let fits = (1..=tags.len())
        .rev()
        .find(|&count| {
            let rest = match tags.len() - count {
                0 => 0.0,
                hidden => gap + rune::text::measure(&format!("+{hidden}"), &[], font, None).0,
            };
            names[..count].iter().sum::<f32>() + gap * (count - 1) as f32 + rest <= room
        })
        .unwrap_or(1);
    row()
        .key("tags")
        .w_full()
        .min_w(0.0)
        .gap(gap)
        .children(
            tags[..fits]
                .iter()
                .map(|tag| parts::tag_mark(tag, look.tag).max_w(look.widest_tag)),
        )
        .children((fits < tags.len()).then(|| {
            text(format!("+{}", tags.len() - fits))
                .key("tags-hidden")
                .font(font)
                .color(INK_2.color())
                .max_lines(1)
        }))
}

fn amount_width(line: &Line, look: &Look) -> f32 {
    let (figure, _) = rune::text::measure(&line.amount.to_string(), &[], look.amount, None);
    let car = match line.amount.is_mileage() {
        true => CAR + CAR_GAP,
        false => 0.0,
    };
    (figure.ceil() + car).max(look.amount_w)
}

pub(super) fn rule() -> El {
    el().mx(14.0).h(1.0).fill(look::line())
}

fn amount(line: &Line, heading: Option<&Heading>, font: TextStyle) -> El {
    match line.amount {
        Amount::Mileage(_) | Amount::Miles(_) => row()
            .key("amount")
            .gap(CAR_GAP)
            .center_y()
            .child(art::icon(Icon::Car, INK_3.color()).size(CAR, CAR))
            .child(
                text(line.amount.to_string())
                    .font(font)
                    .color(INK.color())
                    .max_lines(1),
            ),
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
