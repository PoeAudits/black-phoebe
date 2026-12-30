use rune::{Cx, El, Tx, col, el, row, text};

use super::super::entry::{self, Entry, Press, Width};
use super::super::page::{Back, BookPage};
use super::super::state::State;
use super::super::words;
use super::{Part, parts, ring_disc};
use crate::art::{self, Icon};
use crate::ledger::{Filter, HouseId, Line, LineId};
use crate::look::{self, INK, INK_2, INK_3, OUTLINE, PAPER, SAND};
use crate::store::Store;

const FEWEST: usize = 3;
const STRIDE: f32 = entry::PANEL_ROW + 1.0;
const FOOTER: f32 = 56.0;
const PAD: f32 = 6.0;
const NARROWEST: f32 = 460.0;
const EDGE: f32 = 2.0;
const SIDE: f32 = 10.0;
const BELOW: f32 = 2.0 * PAD + FOOTER + 2.0 + 2.0;

fn per_sheet(cx: &Cx<State>) -> usize {
    let (Some(page), Some(left), Some(lines)) = (
        cx.layout("page"),
        cx.layout("book-left"),
        cx.layout("lines"),
    ) else {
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
    cx: &Cx<State>,
    store: &Store,
    page: &BookPage,
    open: Option<&Part>,
    all_lines: usize,
) -> El {
    let house = page.house;
    let per_sheet = per_sheet(cx);
    let room = cx
        .layout("lines")
        .map_or(NARROWEST - 2.0 * EDGE, |lines| lines[2])
        - 2.0 * SIDE;
    let ledger = store.ledger();
    let filter = Filter::under(house, open.map(|part| part.id));
    let mut lines: Vec<(LineId, &Line)> = ledger.lines(&filter).collect();
    lines.reverse();
    let sheets = lines.len().div_ceil(per_sheet).max(1);
    let revealed = page
        .reveal
        .and_then(|id| lines.iter().position(|(at, _)| *at == id))
        .map(|at| at / per_sheet);
    let sheet = revealed.unwrap_or(page.sheet).min(sheets - 1);
    let from = Back::Book {
        house,
        open: open.map(|part| part.id),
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
                marked: page.reveal == Some(*id),
                press: Press::Open(from),
                width: Width::Panel {
                    with_disc: open.is_none(),
                },
                room,
            });
            let row = match page.reveal == Some(*id) {
                true => row.on_mount({
                    let key = entry::key(*id);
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
        Some(part) => look::heading(part.heading.colour).tint(0.2).color(),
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
        .fill(OUTLINE.color())
        .shadow(5.0, 0.0, OUTLINE.color())
        .child(inside)
}

fn top(store: &Store, house: HouseId, open: Option<&Part>) -> El {
    let (badge, title, about, total) = match open {
        Some(part) => {
            let lines = words::lines(part.sub.lines);
            (
                ring_disc(part.heading, 46.0),
                part.heading.name.clone(),
                match part.sub.miles.tenths() {
                    0 => format!("{lines} · newest first"),
                    _ => words::with_miles(lines, part.sub.miles),
                },
                Some(part.sub.money.to_string()),
            )
        }
        None => (
            el().size(46.0, 46.0)
                .radius(23.0)
                .border(2.0, OUTLINE.color())
                .center()
                .child(parts::thumb(store, house, 42.0)),
            "Latest lines".to_owned(),
            "Whole house · newest first".to_owned(),
            None,
        ),
    };
    let (whole, _) = rune::text::measure(&title, &[], look::PANEL, None);
    let head = row()
        .w_full()
        .flex_wrap()
        .gaps(0.0, 12.0)
        .justify_between()
        .center_y()
        .child(
            text(title)
                .key("panel-title")
                .font(look::PANEL)
                .color(INK.color())
                .w(whole.ceil())
                .shrink()
                .truncate(),
        )
        .children(total.map(|total| {
            text(total)
                .key("panel-total")
                .font(look::PANEL)
                .color(INK.color())
        }));
    row()
        .key("panel-top")
        .w_full()
        .px(20.0)
        .py(12.0)
        .gap(14.0)
        .center_y()
        .border_sides([0.0, 0.0, 2.0, 0.0], OUTLINE.color())
        .child(badge)
        .child(
            col().grow(1.0).min_w(0.0).gap(1.0).child(head).child(
                text(about)
                    .key("panel-about")
                    .font(look::DETAIL)
                    .color(INK_2.color())
                    .truncate(),
            ),
        )
        .children(open.map(|part| {
            let id = part.id;
            parts::outline_button("edit-heading", "Edit", Some(Icon::Edit), move |s| {
                s.start_heading_edit(house, id);
            })
            .label("Edit this heading")
        }))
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
                .font(look::DETAIL)
                .color(INK_3.color()),
        )
        .child(art::icon(Icon::Go, INK.color()).size(20.0, 20.0));
    row()
        .w_full()
        .h(FOOTER)
        .center_y()
        .border_sides([2.0, 0.0, 0.0, 0.0], OUTLINE.color())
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
                .font(look::DETAIL_STRONG)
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
        true => (INK.color(), SAND.color(), look::SAND_HOVER.color()),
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
                s.turn_book(|page| {
                    page.reveal = None;
                    page.sheet = to;
                });
            }
        })
        .child(art::icon(icon, ink).size(20.0, 20.0))
}
