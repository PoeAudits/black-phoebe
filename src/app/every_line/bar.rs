use std::collections::BTreeSet;

use rune::{Align, El, Span, Tx, col, el, rich, row, text, text_input};

use super::super::chips::{self, GAP, MORE, Open, button, chip, wrapped};
use super::super::find::Hand;
use super::super::parts::{self, SIDE};
use super::super::state::State;
use super::super::words;
use super::{show_all, to_top};
use crate::art::{self, Icon};
use crate::ledger::{Filter, HouseId, Join, Ledger, Tag, TagId, Tagged, Totals, Wanted};
use crate::look::{self, CREAM, INK, INK_2, INK_3, PAPER, WHITE};

const TALL: f32 = 56.0;
const NO_TAGS: f32 = 118.0;

pub(super) fn view(
    state: &State,
    ledger: &Ledger,
    house: HouseId,
    all: &Totals,
    shown: &Totals,
    room: f32,
) -> El {
    let find = &state.find;
    let tags: Vec<(TagId, &Tag)> = ledger.tags().collect();
    let below = match &find.hand {
        Hand::PickingUp => vec![picking_up(&tags, house)],
        Hand::Highlighting { tag, .. } if let Some(tag) = ledger.tag(*tag) => {
            vec![highlighting(tag)]
        }
        Hand::Free | Hand::Highlighting { .. } if tags.is_empty() => Vec::new(),
        Hand::Free | Hand::Highlighting { .. } => [Some(tag_row(state, &tags, room))]
            .into_iter()
            .chain([choices(state, ledger)])
            .flatten()
            .collect(),
    };
    col()
        .key("find")
        .w_full()
        .px(SIDE)
        .pt(8.0)
        .pb(14.0)
        .gap(14.0)
        .child(
            row()
                .w_full()
                .gap(20.0)
                .center_y()
                .child(text("Every line").font(look::HEADING).color(INK.color()))
                .child(search(state))
                .children((find.hand == Hand::Free).then(|| start(tags.is_empty(), house))),
        )
        .children(below)
        .child(about(state, ledger, house, all, shown))
}

fn search(state: &State) -> El {
    let edit = &state.find.search;
    row()
        .grow(1.0)
        .min_w(0.0)
        .h(TALL)
        .pl(18.0)
        .pr(8.0)
        .gap(12.0)
        .radius(16.0)
        .fill(WHITE.color())
        .border(1.5, INK.alpha(0.14))
        .center_y()
        .child(art::icon(Icon::Search, INK_3.color()).size(24.0, 24.0))
        .child(
            text_input(edit, look::BODY)
                .single_line()
                .key("find-words")
                .label("Find lines")
                .grow(1.0)
                .min_w(0.0)
                .align_y(Align::Center)
                .color(INK.color())
                .placeholder("Find a payee, note, amount or date", INK_3.color())
                .on_edit(|s: &mut State| &mut s.find.search)
                .on_input_change(|s: &mut State, tx: &mut Tx| {
                    s.find.searched();
                    to_top(tx);
                }),
        )
        .children((!edit.text.is_empty()).then(|| {
            el().key("clear-words")
                .label("Clear the search")
                .focusable(true)
                .size(40.0, 40.0)
                .radius(20.0)
                .center()
                .hover_fill(INK.alpha(0.06))
                .on_press_tx(|s: &mut State, tx: &mut Tx| {
                    s.find.clear_words();
                    to_top(tx);
                })
                .child(art::icon(Icon::Close, INK_2.color()).size(20.0, 20.0))
        }))
}

fn start(no_tags: bool, house: HouseId) -> El {
    row()
        .key("highlight")
        .label("Highlight lines")
        .focusable(true)
        .h(TALL)
        .px(22.0)
        .gap(10.0)
        .radius(TALL / 2.0)
        .center_y()
        .fill(PAPER.color())
        .border(1.5, INK.alpha(0.3))
        .hover_border(INK.color())
        .press_scale(0.98)
        .on_press(move |s: &mut State| match no_tags {
            true => s.start_tag_to_highlight(house),
            false => s.find.pick_up(),
        })
        .child(art::icon(Icon::Highlighter, INK.color()).size(24.0, 24.0))
        .child(
            text("Highlight lines")
                .font(look::BUTTON)
                .color(INK.color())
                .max_lines(1),
        )
}

fn tag_row(state: &State, tags: &[(TagId, &Tag)], room: f32) -> El {
    let find = &state.find;
    let chosen = |id: TagId| find.chosen().and_then(|(_, tags)| tags.get(&id).copied());
    let fits = match chips::fitting(tags, NO_TAGS, room) {
        all if all == tags.len() => all,
        _ => chips::fitting(tags, NO_TAGS + GAP + MORE, room),
    };
    let (shown, open) = chips::opened(tags, fits, find.every_tag, |id| chosen(id).is_some());
    let more_or_fewer = match open {
        Open::Needed => None,
        Open::Asked | Open::Shut if fits == tags.len() => None,
        Open::Asked => Some(button("find-fewer-tags", "Fewer", None, |s| {
            s.find.every_tag = false;
        })),
        Open::Shut => Some(button("find-more-tags", "More", None, |s| {
            s.find.every_tag = true;
        })),
    };
    wrapped("find-tags", "Show lines by tag")
        .children(shown.iter().map(|(id, tag)| {
            let id = *id;
            chip(words::key("find-tag", id), tag, chosen(id), move |s, tx| {
                s.find.press_tag(id);
                to_top(tx);
            })
        }))
        .child(chips::no_tags(find.tagged == Tagged::Untagged, |s, tx| {
            s.find.press_untagged();
            to_top(tx);
        }))
        .children(more_or_fewer)
}

fn choices(state: &State, ledger: &Ledger) -> Option<El> {
    let (join, chosen) = state.find.chosen()?;
    Some(
        wrapped("find-choices", "How the tags count")
            .child(text("Lines").font(look::BODY).color(INK_2.color()))
            .children(chosen.iter().filter_map(|(id, wanted)| {
                let id = *id;
                Some(
                    row()
                        .min_w(0.0)
                        .gap(8.0)
                        .pr(10.0)
                        .center_y()
                        .child(switch(
                            *wanted,
                            [
                                (words::key("find-with", id), "with", Wanted::With),
                                (words::key("find-without", id), "without", Wanted::Without),
                            ],
                            move |s, wanted| s.find.want(id, wanted),
                        ))
                        .child(parts::tag_mark(ledger.tag(id)?, 18.0).max_w(300.0)),
                )
            }))
            .children(
                (chosen
                    .values()
                    .filter(|side| **side == Wanted::With)
                    .count()
                    > 1)
                .then(|| {
                    switch(
                        join,
                        [
                            ("find-either".to_owned(), "with any", Join::Either),
                            ("find-both".to_owned(), "with all", Join::Both),
                        ],
                        |s, join| s.find.join(join),
                    )
                }),
            ),
    )
}

fn switch<T: Copy + PartialEq + 'static>(
    now: T,
    sides: [(String, &'static str, T); 2],
    go: impl Fn(&mut State, T) + Copy + 'static,
) -> El {
    row()
        .h(44.0)
        .padding(4.0)
        .radius(12.0)
        .fill(INK.alpha(0.08))
        .children(sides.map(|(key, words, side)| {
            let on = side == now;
            row()
                .key(key)
                .role("radio")
                .label(words)
                .checked(on)
                .focusable(true)
                .h(36.0)
                .px(12.0)
                .radius(9.0)
                .center()
                .fill(match on {
                    true => INK.color(),
                    false => INK.alpha(0.0),
                })
                .on_press_tx(move |s: &mut State, tx: &mut Tx| {
                    go(s, side);
                    to_top(tx);
                })
                .child(
                    text(words)
                        .font(look::SMALL)
                        .color(match on {
                            true => CREAM.color(),
                            false => INK_2.color(),
                        })
                        .max_lines(1),
                )
        }))
}

fn picking_up(tags: &[(TagId, &Tag)], house: HouseId) -> El {
    wrapped("pick-highlighter", "Highlight with which tag")
        .child(
            text("Highlight with")
                .font(look::STRONG)
                .color(INK.color())
                .pr(6.0),
        )
        .children(tags.iter().map(|(id, tag)| {
            let id = *id;
            chip(words::key("highlight-with", id), tag, None, move |s, _| {
                s.find.highlight(id);
            })
        }))
        .child(button(
            "highlight-new-tag",
            "New tag",
            Some(Icon::Plus),
            move |s| s.start_tag_to_highlight(house),
        ))
        .child(button("highlight-cancel", "Cancel", None, |s| {
            s.find.put_down();
        }))
}

fn highlighting(tag: &Tag) -> El {
    row()
        .key("highlighting")
        .role("status")
        .w_full()
        .pl(20.0)
        .pr(10.0)
        .py(10.0)
        .gap(14.0)
        .radius(18.0)
        .center_y()
        .fill(look::tag(tag.colour).color())
        .border(2.0, INK.color())
        .child(art::icon(Icon::Highlighter, INK.color()).size(28.0, 28.0))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .child(
                    text(format!("Highlighting: {}", tag.name))
                        .key("highlighting-tag")
                        .font(look::STRONG)
                        .color(INK.color())
                        .truncate(),
                )
                .child(
                    text("Press a line to mark it. Press it again to take the mark off.")
                        .font(look::SMALL)
                        .color(INK.color())
                        .truncate(),
                ),
        )
        .child(
            row()
                .key("highlight-done")
                .label("Done")
                .focusable(true)
                .h(48.0)
                .px(26.0)
                .gap(10.0)
                .radius(24.0)
                .center_y()
                .fill(INK.color())
                .hover_fill(look::DARK_HOVER.color())
                .press_scale(0.98)
                .on_press(|s: &mut State| s.find.put_down())
                .child(art::icon(Icon::Check, CREAM.color()).size(22.0, 22.0))
                .child(text("Done").font(look::BUTTON).color(CREAM.color())),
        )
}

fn about(state: &State, ledger: &Ledger, house: HouseId, all: &Totals, shown: &Totals) -> El {
    let find = &state.find;
    let narrows = find.narrows();
    let (label, detail) = match narrows {
        false => ("Total Basis ".to_owned(), words::lines(all.lines())),
        true => (
            words::total_of(shown.lines()),
            words::showing(
                shown.lines(),
                all.lines(),
                &words::by_tags(ledger, &find.tagged),
                &find.search.text,
                find.kept().is_some_and(|kept| !kept.is_empty())
                    && ledger
                        .totals(&Filter {
                            kept: BTreeSet::new(),
                            ..find.filter(house)
                        })
                        .lines()
                        < shown.lines(),
            ),
        ),
    };
    let total = format!("{label}{}", shown.basis());
    let end = total.len();
    row()
        .w_full()
        .min_h(TALL)
        .gap(20.0)
        .center_y()
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    rich(
                        total,
                        vec![Span::new(label.len(), end).weight(700.0).color(INK.color())],
                    )
                    .key("shown-total")
                    .font(look::NAME)
                    .color(INK_2.color())
                    .max_lines(1),
                )
                .child(
                    text(words::with_miles(detail, shown.miles()))
                        .key("shown-lines")
                        .font(look::SMALL)
                        .color(INK_2.color())
                        .wrap(),
                ),
        )
        .children((narrows && shown.lines() > 0).then(show_all))
}
