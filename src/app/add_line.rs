use rune::{Align, El, ScrollSpec, col, el, row, text, text_input};

use super::draft::{Kind, LineDraft};
use super::page::{Ask, Back, LineForm, LineTarget};
use super::parts;
use super::state::State;
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Date, Filter, HouseId, person};
use crate::look::{self, ACCENT, CREAM, INK, INK_2, INK_3, PAPER, SAND, WHITE};
use crate::store::Store;

mod tags;

const SUGGESTIONS: usize = 6;
const WIDTH: f32 = 620.0;
const INSET: f32 = 32.0;
const EDGE: f32 = 24.0;
const CARD: f32 = 176.0;

pub(super) fn view(state: &State, store: &Store, form: &LineForm) -> El {
    let house = form.draft.house;
    let name = store
        .ledger()
        .house(house)
        .map_or(String::new(), |h| h.name.clone());
    let (back, title, stored) = match form.target {
        LineTarget::New => ("Back to the book", "Add an expense", None),
        LineTarget::Stored { id, from } => (
            match from {
                Back::Book { .. } => "Back to the book",
                Back::Lines { .. } => "Back to every line",
            },
            "Edit this line",
            store.ledger().line(id),
        ),
    };
    let header = parts::header(
        parts::back(back),
        row()
            .gap(18.0)
            .center_y()
            .child(parts::thumb(store, house, 56.0))
            .child(
                col()
                    .gap(4.0)
                    .child(
                        text(name.to_uppercase())
                            .font(look::EYEBROW)
                            .color(ACCENT.color())
                            .max_lines(1),
                    )
                    .child(text(title).font(look::HEADING).color(INK.color())),
            ),
        stored.map_or_else(el, |_| {
            parts::delete_button("delete-line", "Delete this line")
        }),
    );
    let question = match (form.ask, stored) {
        (Ask::Leave(exit), _) => Some(parts::leave_question("line", exit)),
        (Ask::Delete, Some(line)) => Some(parts::delete_question(
            words::delete_question(line),
            |s, _| s.delete_line(),
        )),
        (Ask::Delete, None) | (Ask::Nothing, _) => None,
    };
    let right = col()
        .key("headings")
        .grow(1.0)
        .min_w(0.0)
        .h_full()
        .scroll(ScrollSpec::default())
        .child(
            col()
                .w_full()
                .pl(40.0)
                .pr(parts::SIDE)
                .pb(parts::BOTTOM)
                .gap(28.0)
                .children(stored.map(|_| house_picker(store, house)))
                .child(picker(store, form)),
        );
    parts::frame(
        state,
        header,
        col()
            .gap(20.0)
            .children(question.map(|question| col().w_full().px(parts::SIDE).child(question)))
            .child(
                row()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .child(
                        col()
                            .h_full()
                            .pl(parts::SIDE)
                            .pb(parts::BOTTOM)
                            .child(sheet(state, store, form)),
                    )
                    .child(right),
            ),
    )
}

fn house_picker(store: &Store, chosen: HouseId) -> El {
    let houses = store.ledger().houses().map(|(id, house)| {
        let picked = id == chosen;
        let (fill, ink) = match picked {
            true => (INK.color(), CREAM.color()),
            false => (PAPER.color(), INK.color()),
        };
        row()
            .key(words::key("house-pick", id))
            .role("radio")
            .label(house.name.clone())
            .checked(picked)
            .focusable(true)
            .h(56.0)
            .pl(8.0)
            .pr(20.0)
            .gap(12.0)
            .radius(28.0)
            .center_y()
            .fill(fill)
            .border(1.0, look::line())
            .press_scale(0.97)
            .on_press(move |s: &mut State| s.edit_line(|line| line.house = id))
            .child(parts::thumb(store, id, 40.0))
            .child(
                text(house.name.clone())
                    .font(look::BUTTON)
                    .color(ink)
                    .max_lines(1),
            )
            .children(picked.then(|| art::icon(Icon::Check, ink).size(20.0, 20.0)))
    });
    parts::labelled(
        parts::label("House"),
        row()
            .role("radiogroup")
            .label("House")
            .w_full()
            .flex_wrap()
            .gaps(10.0, 10.0)
            .children(houses),
    )
    .key("house-picker")
}

fn sheet(state: &State, store: &Store, form: &LineForm) -> El {
    let draft = &form.draft;
    let miles = draft.kind() == Kind::Miles;
    let amount = col()
        .gap(10.0)
        .child(parts::label("Amount"))
        .child(
            row()
                .w_full()
                .h(88.0)
                .gap(10.0)
                .center_y()
                .border_sides([0.0, 0.0, 2.5, 0.0], INK.alpha(0.18))
                .children((!miles).then(|| text("$").font(look::ENTRY).color(INK_3.color())))
                .child(
                    text_input(&draft.amount, look::ENTRY)
                        .single_line()
                        .key("amount")
                        .label("Amount")
                        .grow(1.0)
                        .align_y(Align::Center)
                        .color(INK.color())
                        .placeholder("0.00", INK.alpha(0.22))
                        .reveal_caret_on_focus(true)
                        .on_edit(|s: &mut State| s.line_text(|line| &mut line.amount))
                        .on_submit(|s: &mut State, _| s.save_line())
                        .on_focus_change(|s: &mut State, focused, _| {
                            s.edit_line(|line| line.amount_focused(focused));
                        })
                        .on_any_press(|s: &mut State, _, at, _| {
                            if (0.0..at.w).contains(&at.x) && (0.0..at.h).contains(&at.y) {
                                s.edit_line(LineDraft::amount_pressed);
                            }
                        })
                        .on_input_selection(|s: &mut State, _| {
                            s.edit_line(LineDraft::amount_caret_moved);
                        })
                        .on_input_change(|s: &mut State, _| s.edit_line(LineDraft::amount_typed))
                        .on_input_key(|s: &mut State, _, _| {
                            s.edit_line(LineDraft::amount_typed);
                            false
                        }),
                )
                .children(miles.then(|| text("miles").font(look::HEADING).color(INK_3.color()))),
        )
        .children((!miles).then(|| kind_choice(draft.kind())));
    let payee = col()
        .gap(10.0)
        .child(parts::label("Who or what"))
        .child(parts::boxed(
            parts::entry(
                "payee",
                &draft.payee,
                "A person, a store, a company",
                |s: &mut State| s.line_text(|line| &mut line.payee),
            )
            .reveal_caret_on_focus(true)
            .on_submit(|s: &mut State, _| s.save_line()),
        ))
        .children(chips(store, &draft.payee.text));
    let date = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(10.0)
        .child(
            row()
                .w_full()
                .h(46.0)
                .gap(10.0)
                .center_y()
                .child(parts::label("Date"))
                .child(text("if known").font(look::SMALL).color(INK_3.color()))
                .child(el().grow(1.0))
                .children(state.today().map(|today| {
                    let chosen = Date::parse(&draft.date.text) == Ok(Some(today));
                    parts::choice_button("today", "Today", None, chosen, |s: &mut State| {
                        if let Some(today) = s.today() {
                            s.edit_line(|line| line.date.replace_text(today.to_string()));
                        }
                    })
                })),
        )
        .child(parts::boxed(
            parts::entry(
                "date",
                &draft.date,
                "Month / Day / Year",
                |s: &mut State| s.line_text(|line| &mut line.date),
            )
            .reveal_caret_on_focus(true)
            .on_submit(|s: &mut State, _| s.save_line()),
        ));
    let note = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(10.0)
        .child(
            row()
                .h(46.0)
                .gap(10.0)
                .center_y()
                .child(parts::label("Note"))
                .child(text("optional").font(look::SMALL).color(INK_3.color())),
        )
        .child(
            col()
                .w_full()
                .px(20.0)
                .py(16.0)
                .radius(16.0)
                .fill(WHITE.color())
                .border(1.5, INK.alpha(0.14))
                .child(rune::auto_grow(
                    text_input(&draft.note, look::BODY)
                        .key("note")
                        .label("What it was for")
                        .w_full()
                        .color(INK.color())
                        .placeholder("What it was for", INK_3.color())
                        .reveal_caret_on_focus(true)
                        .on_edit(|s: &mut State| s.line_text(|line| &mut line.note))
                        .on_submit(|s: &mut State, _| {
                            s.edit_line(|line| line.note.insert("\n"));
                        }),
                    1,
                    12,
                )),
        );
    let when_and_why = match form.target {
        LineTarget::New => row()
            .w_full()
            .gap(16.0)
            .items_start()
            .child(date)
            .child(note),
        LineTarget::Stored { .. } => col()
            .w_full()
            .gap(16.0)
            .child(date.w_full())
            .child(note.w_full()),
    };
    let result = draft.line();
    let heading = draft.heading.and_then(|id| store.ledger().heading(id));
    let status = row().gap(12.0).center_y().grow(1.0).min_w(0.0);
    let status = match (&result, heading) {
        (Err(error), _) if form.tried => status.child(parts::problem(&error.to_string())),
        (_, Some(h)) => status
            .child(parts::colour_mark(h.colour))
            .child(
                text(match draft.kind() {
                    Kind::Credit => "Takes off",
                    Kind::Expense | Kind::Miles => "Adds to",
                })
                .key("status-verb")
                .font(look::BODY)
                .color(INK_2.color()),
            )
            .child(
                text(h.name.clone())
                    .font(look::STRONG)
                    .color(INK.color())
                    .max_lines(1),
            ),
        (_, None) => status.child(
            text("Pick a heading to save")
                .font(look::BODY)
                .color(INK_3.color()),
        ),
    };
    parts::scrolling_sheet(
        WIDTH,
        EDGE,
        col()
            .px(INSET)
            .pt(INSET)
            .pb(EDGE)
            .gap(EDGE)
            .child(amount)
            .child(payee)
            .child(when_and_why)
            .child(tags::row_of(store, &form.draft)),
        col()
            .px(INSET)
            .pb(INSET)
            .gap(EDGE)
            .child(
                el().w_full()
                    .h(0.0)
                    .border(1.5, INK.alpha(0.16))
                    .border_dash(8.0, 7.0),
            )
            .child(parts::save_row(
                status,
                parts::save_button(
                    "save",
                    match form.target {
                        LineTarget::New => "Save",
                        LineTarget::Stored { .. } => "Save changes",
                    },
                    result.is_ok(),
                    |s: &mut State| s.save_line(),
                ),
            )),
    )
}

fn kind_choice(kind: Kind) -> El {
    let credit = kind == Kind::Credit;
    row()
        .key("kind")
        .role("radiogroup")
        .label("Expense or credit")
        .self_start()
        .padding(5.0)
        .gap(4.0)
        .radius(32.0)
        .fill(SAND.color())
        .border(1.5, INK.alpha(0.1))
        .child(kind_option("expense", "Expense", !credit, Kind::Expense))
        .child(kind_option(
            "credit",
            "Credit / refund",
            credit,
            Kind::Credit,
        ))
}

fn kind_option(key: &str, words: &str, chosen: bool, kind: Kind) -> El {
    let (fill, ink) = match chosen {
        true => (INK.color(), CREAM.color()),
        false => (INK.alpha(0.0), INK_2.color()),
    };
    row()
        .key(key)
        .role("radio")
        .label(words)
        .checked(chosen)
        .focusable(true)
        .h(56.0)
        .pl(16.0)
        .pr(26.0)
        .gap(10.0)
        .radius(28.0)
        .center_y()
        .fill(fill)
        .hover_fill(match chosen {
            true => INK.color(),
            false => WHITE.alpha(0.7),
        })
        .press_scale(0.97)
        .on_press(move |s: &mut State| s.edit_line(|line| line.choose(kind)))
        .child(
            el().size(30.0, 30.0)
                .radius(15.0)
                .border(2.0, ink)
                .center()
                .children(chosen.then(|| art::icon(Icon::Check, ink).size(18.0, 18.0))),
        )
        .child(text(words).font(look::BUTTON).color(ink))
}

fn chips(store: &Store, typed: &str) -> Option<El> {
    let wanted = person(typed);
    let names: Vec<&str> = store
        .ledger()
        .payees()
        .into_iter()
        .filter(|name| person(name).contains(&wanted))
        .take(SUGGESTIONS)
        .collect();
    if names.is_empty() {
        return None;
    }
    Some(
        row()
            .key("suggestions")
            .w_full()
            .flex_wrap()
            .gaps(10.0, 10.0)
            .children(names.into_iter().enumerate().map(|(i, name)| {
                let owned = name.to_owned();
                parts::choice_button(
                    &format!("payee/{i}"),
                    name,
                    None,
                    person(name) == wanted,
                    move |s: &mut State| s.edit_line(|line| line.payee.replace_text(&owned)),
                )
            })),
    )
}

fn picker(store: &Store, form: &LineForm) -> El {
    let ledger = store.ledger();
    let totals = ledger.totals(&Filter::house(form.draft.house));
    let title = parts::label("Heading");
    if ledger.headings().next().is_none() {
        return col()
            .grow(1.0)
            .min_w(0.0)
            .gap(14.0)
            .child(title)
            .child(
                text("Headings sort the money, like Repairs or Materials. Make the first one.")
                    .font(look::BODY)
                    .color(INK_2.color())
                    .wrap(),
            )
            .child(new_heading("Make a heading").fill(PAPER.color()));
    }
    let cards = ledger.headings().map(|(id, heading)| {
        let tones = look::tones(heading.colour);
        let picked = form.draft.heading == Some(id);
        let so_far = totals.heading(id).money;
        parts::heading_tile(
            heading.name.clone(),
            (heading.colour, heading.drawing),
            80.0,
            picked,
        )
        .key(words::key("pick", id))
        .label(heading.name.clone())
        .checked(picked)
        .focusable(true)
        .h(CARD)
        .hover_border(tones.soft.color())
        .on_press(move |s: &mut State| s.edit_line(|line| line.heading = Some(id)))
        .child(
            text(format!("{} so far", words::whole(so_far)))
                .font(look::SMALL)
                .color(INK_3.color()),
        )
        .children(picked.then(|| {
            parts::icon_disc(Icon::Check, 34.0, tones.full, tones.on_full).absolute(14.0, 14.0)
        }))
    });
    col().grow(1.0).min_w(0.0).gap(14.0).child(title).child(
        el().w_full()
            .equal_columns(2)
            .gaps(16.0, 16.0)
            .children(cards)
            .child(new_heading("New heading")),
    )
}

fn new_heading(label: &str) -> El {
    parts::add_card("new-heading", label, |s: &mut State| s.start_heading())
        .h(CARD)
        .radius(24.0)
}
