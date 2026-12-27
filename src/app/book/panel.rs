use rune::{El, Tx, col, el, row, text};

use super::super::entry::{self, Entry, Press, Width};
use super::super::state::{Back, State};
use super::super::words;
use super::{INK_LINE, Share, parts, ring_disc};
use crate::art::{self, Icon};
use crate::ledger::{Filter, HeadingId, HouseId, Line, LineId};
use crate::look::{self, INK, INK_2, INK_3, PAPER, SAND, Srgb};
use crate::store::Store;

const FEWEST: usize = 3;
const STRIDE: f32 = Width::Panel.height() + 1.0;
const FOOTER: f32 = 56.0;
const PAD: f32 = 6.0;
const NARROWEST: f32 = 460.0;
const EDGE: f32 = 2.0;
const SIDE: f32 = 10.0;
const BELOW: f32 = 2.0 * PAD + FOOTER + 2.0 + 2.0;

pub(super) fn per_sheet(
    page: Option<[f32; 4]>,
    left: Option<[f32; 4]>,
    lines: Option<[f32; 4]>,
) -> usize {
    let (Some(page), Some(left), Some(lines)) = (page, left, lines) else {
        return FEWEST;
    };
    let bottom = (page[1] + page[3] - parts::BOTTOM).max(left[1] + left[3]);
    let room = bottom - lines[1] - BELOW + 1.0;
    (FEWEST..)
        .take_while(|n| f32::from(u16::try_from(*n).unwrap_or(u16::MAX)) * STRIDE <= room)
        .last()
        .unwrap_or(FEWEST)
}

pub(super) fn view(
    state: &State,
    store: &Store,
    house: HouseId,
    open: Option<&Share>,
    all_lines: usize,
    per_sheet: usize,
    lines_wide: Option<f32>,
) -> El {
    let ledger = store.ledger();
    let filter = Filter {
        heading: open.map(|s| s.id),
        ..Filter::house(house)
    };
    let mut lines: Vec<(LineId, &Line)> = ledger.lines(&filter).collect();
    lines.reverse();
    let sheets = lines.len().div_ceil(per_sheet).max(1);
    let revealed = state
        .reveal
        .and_then(|id| lines.iter().position(|(at, _)| *at == id))
        .map(|at| at / per_sheet);
    let sheet = revealed.unwrap_or(state.sheet).min(sheets - 1);
    let from = Back::Book {
        house,
        open: open.map(|s| s.id),
    };
    let shown = lines
        .iter()
        .skip(sheet * per_sheet)
        .take(per_sheet)
        .enumerate()
        .flat_map(|(i, (id, line))| {
            let row = entry::view(Entry {
                ledger,
                id: *id,
                line,
                with_disc: open.is_none(),
                marked: state.reveal == Some(*id),
                press: Press::Open(from),
                width: Width::Panel,
                room: lines_wide.unwrap_or(NARROWEST - 2.0 * EDGE) - 2.0 * SIDE,
            });
            let row = match state.reveal == Some(*id) {
                true => row.on_mount({
                    let key = words::key("line", *id);
                    move |_: &mut State, tx: &mut Tx| tx.scroll_center_in("page", key.clone())
                }),
                false => row,
            };
            [(i > 0).then(entry::rule), Some(row)]
        })
        .flatten();
    let floor = match sheets > 1 {
        true => per_sheet as f32 * STRIDE - 1.0,
        false => 0.0,
    };
    let band = match open {
        Some(share) => look::heading(share.heading.colour).tint(0.2).color(),
        None => INK.alpha(0.04),
    };
    let inside = col()
        .w_full()
        .radius(20.0)
        .clip_rounded(20.0)
        .fill(PAPER.color())
        .child(top(store, house, open).fill(band))
        .child(
            col()
                .key("lines")
                .w_full()
                .px(SIDE)
                .py(PAD)
                .child(col().w_full().min_h(floor).children(shown)),
        )
        .child(footer(house, all_lines, sheet, sheets));
    col()
        .key("panel")
        .grow(1.0)
        .min_w(NARROWEST)
        .radius(22.0)
        .padding(EDGE)
        .fill(INK_LINE.color())
        .shadow(5.0, 0.0, INK_LINE.color())
        .child(inside)
}

fn top(store: &Store, house: HouseId, open: Option<&Share>) -> El {
    let (badge, title, about, total) = match open {
        Some(share) => {
            let detail = if share.sub.miles.tenths() > 0 {
                format!("{} kept apart", share.sub.miles)
            } else {
                "newest first".to_owned()
            };
            (
                ring_disc(share.heading, 46.0),
                share.heading.name.clone(),
                format!("{} · {detail}", words::lines(share.sub.lines)),
                Some(share.sub.money.to_string()),
            )
        }
        None => (
            el().size(46.0, 46.0)
                .radius(23.0)
                .border(2.0, INK_LINE.color())
                .center()
                .child(parts::thumb(store, house, 42.0)),
            "Latest lines".to_owned(),
            "Whole house · newest first".to_owned(),
            None,
        ),
    };
    let head = row()
        .w_full()
        .gap(12.0)
        .center_y()
        .child(
            text(title)
                .key("panel-title")
                .font(look::style(23.0, 650.0).tracking(-0.5))
                .color(INK.color())
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .children(total.map(|total| {
            text(total)
                .key("panel-total")
                .font(look::style(22.0, 720.0).tracking(-0.4))
                .color(INK.color())
        }));
    row()
        .key("panel-top")
        .w_full()
        .px(20.0)
        .py(12.0)
        .gap(14.0)
        .center_y()
        .border_sides([0.0, 0.0, 2.0, 0.0], INK_LINE.color())
        .child(badge)
        .child(
            col().grow(1.0).min_w(0.0).gap(1.0).child(head).child(
                text(about)
                    .key("panel-about")
                    .font(look::style(15.0, 450.0))
                    .color(INK_2.color())
                    .truncate(),
            ),
        )
        .children(open.map(|share| edit_button(house, share.id)))
}

fn edit_button(house: HouseId, heading: HeadingId) -> El {
    row()
        .key("edit-heading")
        .label("Edit this heading")
        .focusable(true)
        .h(48.0)
        .px(14.0)
        .gap(6.0)
        .radius(24.0)
        .center_y()
        .fill(PAPER.color())
        .border(1.5, INK.alpha(0.2))
        .hover_border(INK.alpha(0.5))
        .press_scale(0.97)
        .on_press(move |s: &mut State| s.start_heading_edit(house, heading))
        .child(art::icon(Icon::Edit, INK.color()).size(20.0, 20.0))
        .child(text("Edit").font(look::BUTTON).color(INK.color()))
}

fn footer(house: HouseId, count: usize, sheet: usize, sheets: usize) -> El {
    let every = row()
        .key("every-line")
        .label("See every line")
        .focusable(true)
        .grow(1.0)
        .h_full()
        .px(20.0)
        .gap(12.0)
        .center_y()
        .hover_fill(SAND.color())
        .on_press(move |s: &mut State| s.show_lines(house))
        .child(text("See every line").font(look::STRONG).color(INK.color()))
        .child(
            text(words::lines(count))
                .font(look::style(15.0, 450.0))
                .color(INK_3.color()),
        )
        .child(art::icon(Icon::Go, INK.color()).size(20.0, 20.0));
    row()
        .w_full()
        .h(FOOTER)
        .center_y()
        .border_sides([2.0, 0.0, 0.0, 0.0], INK_LINE.color())
        .child(every)
        .children((sheets > 1).then(|| pager(sheet, sheets)))
}

fn pager(sheet: usize, sheets: usize) -> El {
    row()
        .key("pager")
        .h_full()
        .pl(12.0)
        .pr(10.0)
        .gap(6.0)
        .center_y()
        .border_sides([0.0, 0.0, 0.0, 1.0], look::line())
        .child(turn(
            "lines-previous",
            "Previous page",
            Icon::Back,
            sheet.checked_sub(1),
        ))
        .child(
            text(words::page_of(sheet, sheets))
                .key("lines-page")
                .font(look::style(15.0, 600.0))
                .color(INK_2.color())
                .px(4.0),
        )
        .child(turn(
            "lines-next",
            "Next page",
            Icon::Go,
            Some(sheet + 1).filter(|next| *next < sheets),
        ))
}

fn turn(key: &str, words: &str, icon: Icon, to: Option<usize>) -> El {
    let live = to.is_some();
    let (ink, fill, hover_fill) = match live {
        true => (INK.color(), SAND.color(), Srgb::hex(0xe4d8c9).color()),
        false => (INK_3.alpha(0.6), INK.alpha(0.03), INK.alpha(0.03)),
    };
    el().key(key)
        .label(words)
        .focusable(live)
        .disabled(!live)
        .size(40.0, 40.0)
        .radius(20.0)
        .center()
        .fill(fill)
        .hover_fill(hover_fill)
        .press_scale(0.94)
        .on_press(move |s: &mut State| {
            if let Some(to) = to {
                s.turn_sheet(to);
            }
        })
        .child(art::icon(icon, ink).size(20.0, 20.0))
}
