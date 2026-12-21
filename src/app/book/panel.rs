use rune::{El, col, el, row, text};

use super::super::entry::{self, Entry, Width};
use super::super::state::State;
use super::super::words;
use super::{Share, disc};
use crate::art::{self, Icon};
use crate::ledger::{Filter, HouseId, Line, LineId};
use crate::look::{self, INK, INK_2, INK_3, PAPER, SAND, Srgb};
use crate::store::Store;

pub(super) const FEWEST: usize = 12;
const STRIDE: f32 = entry::HEIGHT + 1.0;
const BELOW: f32 = 56.0 + 2.5 + 8.0;

pub(super) fn per_sheet(page: Option<[f32; 4]>, lines: Option<[f32; 4]>) -> usize {
    let room = match (page, lines) {
        (Some(page), Some(lines)) => page[1] + page[3] - lines[1] - 8.0 - BELOW,
        _ => 0.0,
    };
    (FEWEST..)
        .take_while(|n| *n as f32 * STRIDE <= room + 1.0)
        .last()
        .unwrap_or(FEWEST)
}

pub(super) fn view(
    state: &State,
    store: &Store,
    house: HouseId,
    open: Option<&Share>,
    basis: i64,
    per_sheet: usize,
) -> El {
    let ledger = store.ledger();
    let mut lines: Vec<(LineId, &Line)> = ledger
        .lines(&Filter::house(house))
        .filter(|(_, l)| open.is_none_or(|s| l.heading == s.id))
        .collect();
    lines.reverse();
    let sheets = lines.len().div_ceil(per_sheet).max(1);
    let sheet = state.sheet.min(sheets - 1);
    let shown = lines
        .iter()
        .skip(sheet * per_sheet)
        .take(per_sheet)
        .enumerate()
        .flat_map(|(i, (id, line))| {
            let row = entry::view(Entry {
                id: *id,
                line,
                heading: ledger.heading(line.heading),
                with_disc: open.is_none(),
                unfolded: state.unfolded == Some(*id),
                width: Width::Panel,
            });
            [(i > 0).then(entry::rule), Some(row)]
        })
        .flatten();
    let floor = match sheets > 1 {
        true => per_sheet as f32 * STRIDE - 1.0,
        false => 0.0,
    };
    let (edge, band) = match open {
        Some(share) => {
            let tones = look::tones(share.heading.colour);
            (tones.full, tones.full.tint(0.16))
        }
        None => (Srgb::hex(0xcbbcab), SAND),
    };
    let inside = col()
        .w_full()
        .radius(25.5)
        .clip_rounded(25.5)
        .fill(PAPER.color())
        .child(top(open, lines.len(), basis, ledger_total(store, house)).fill(band.color()))
        .children((sheets > 1).then(|| pager(sheet, sheets)))
        .child(
            col()
                .key("lines")
                .w_full()
                .px(12.0)
                .py(8.0)
                .child(col().w_full().min_h(floor).children(shown)),
        );
    col()
        .key("panel")
        .grow(1.0)
        .min_w(560.0)
        .radius(28.0)
        .padding(2.5)
        .fill(edge.color())
        .child(inside)
}

fn ledger_total(store: &Store, house: HouseId) -> String {
    words::whole(store.ledger().totals(&Filter::house(house)).basis())
}

fn top(open: Option<&Share>, count: usize, basis: i64, house_total: String) -> El {
    let (badge, title, about, total) = match open {
        Some(share) => {
            let mut about = format!(
                "{} · {} of Total Basis",
                words::lines(share.count),
                words::percent(share.money.cents().max(0), basis)
            );
            if share.miles.tenths() > 0 {
                about = format!("{about} · {} kept apart", share.miles);
            }
            (
                disc(share.heading, 72.0, true),
                share.heading.name.clone(),
                about,
                words::whole(share.money),
            )
        }
        None => (
            el().size(72.0, 72.0)
                .radius(36.0)
                .fill(PAPER.color())
                .center()
                .child(art::receipt().size(52.0, 52.0)),
            "Latest".to_owned(),
            format!("{} in this house, newest first", words::lines(count)),
            house_total,
        ),
    };
    row()
        .key("panel-top")
        .w_full()
        .px(28.0)
        .py(24.0)
        .gap(18.0)
        .center_y()
        .child(badge)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(4.0)
                .child(
                    text(title)
                        .key("panel-title")
                        .font(look::HEADING)
                        .color(INK.color())
                        .max_lines(1),
                )
                .child(text(about).font(look::SMALL).color(INK_2.color()).wrap()),
        )
        .child(
            text(total)
                .key("panel-total")
                .font(look::HEADING)
                .color(INK.color()),
        )
}

fn pager(sheet: usize, sheets: usize) -> El {
    row()
        .key("pager")
        .w_full()
        .px(20.0)
        .py(12.0)
        .gap(12.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], look::line())
        .child(turn(
            "lines-previous",
            "Previous",
            Icon::Back,
            sheet > 0,
            false,
            sheets,
        ))
        .child(
            row().grow(1.0).justify_center().child(
                text(words::page_of(sheet, sheets))
                    .key("lines-page")
                    .font(look::STRONG)
                    .color(INK_2.color()),
            ),
        )
        .child(turn(
            "lines-next",
            "Next",
            Icon::Go,
            sheet + 1 < sheets,
            true,
            sheets,
        ))
}

fn turn(key: &str, words: &str, icon: Icon, live: bool, forward: bool, sheets: usize) -> El {
    let ink = match live {
        true => INK.color(),
        false => INK_3.alpha(0.6),
    };
    let glyph = art::icon(icon, ink).size(22.0, 22.0);
    let label = text(words).font(look::BUTTON).color(ink);
    let inner = match forward {
        true => row().gap(10.0).center_y().child(label).child(glyph),
        false => row().gap(10.0).center_y().child(glyph).child(label),
    };
    row()
        .key(key)
        .role("button")
        .label(words)
        .focusable(live)
        .disabled(!live)
        .h(56.0)
        .px(22.0)
        .radius(28.0)
        .center_y()
        .fill(match live {
            true => SAND.color(),
            false => INK.alpha(0.03),
        })
        .hover_fill(match live {
            true => Srgb::hex(0xe4d8c9).color(),
            false => INK.alpha(0.03),
        })
        .press_scale(0.97)
        .on_press(move |s: &mut State| s.turn_sheet(forward, sheets))
        .child(inner)
}
