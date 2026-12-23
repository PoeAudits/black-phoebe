use rune::{Align, El, Tx, col, el, row, text, text_input};

use super::parts;
use super::state::{Ask, Back, Form, Kind, State};
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Filter, Heading, HeadingId, HouseId, Line};
use crate::look::{self, ACCENT, CREAM, INK, INK_2, INK_3, PAPER, SAND, Srgb, WHITE};
use crate::store::Store;

const SUGGESTIONS: usize = 6;

pub(super) fn view(state: &State, store: &Store, house: HouseId, form: Form) -> El {
    let name = store
        .ledger()
        .house(house)
        .map_or(String::new(), |h| h.name.clone());
    let (back, title) = match form {
        Form::Add { .. } => ("Back to the book", "Add an expense"),
        Form::Edit {
            from: Back::Book { .. },
            ..
        } => ("Back to the book", "Edit this line"),
        Form::Edit {
            from: Back::Lines { .. },
            ..
        } => ("Back to every line", "Edit this line"),
    };
    let header = parts::header(
        parts::back("back", back, |s: &mut State| s.leave()),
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
        stored_line(state).map_or_else(el, |_| delete_button()),
    );
    let stored = stored_line(state);
    let ask = match form {
        Form::Add { ask } | Form::Edit { ask, .. } => ask,
    };
    let question = match (ask, stored) {
        (Ask::Leave, _) => Some(leave_question(|s, _| s.discard_changes())),
        (Ask::Close, _) => Some(leave_question(|s, tx| {
            s.discard_changes();
            tx.close_window();
        })),
        (Ask::Delete, Some(line)) => Some(delete_question(line)),
        _ => None,
    };
    let left = col().w(620.0).child(sheet(state, store, house, form));
    let right = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(28.0)
        .children(stored.map(|_| house_picker(store, house)))
        .child(picker(state, store, house, form));
    let body = col().w_full().gap(20.0).children(question).child(
        row()
            .w_full()
            .gap(40.0)
            .items_start()
            .child(left)
            .child(right),
    );
    parts::screen(state, header, body)
}

fn question(key: &'static str, words: String, buttons: [El; 2]) -> El {
    col()
        .key(key)
        .role("alertdialog")
        .label(words.clone())
        .w_full()
        .padding(24.0)
        .gap(18.0)
        .radius(22.0)
        .fill(PAPER.color())
        .border(2.0, INK.alpha(0.7))
        .on_mount(move |_: &mut State, tx: &mut Tx| tx.scroll_center_in("page", key))
        .child(
            text(words)
                .key(format!("{key}-words"))
                .font(look::STRONG)
                .color(INK.color())
                .wrap(),
        )
        .child(row().gap(12.0).children(buttons))
}

fn answer(key: &str, words: &str, fill: Srgb, go: fn(&mut State, &mut Tx)) -> El {
    let ink = if fill == PAPER { INK } else { CREAM };
    row()
        .key(key)
        .role("button")
        .label(words)
        .focusable(true)
        .h(52.0)
        .px(26.0)
        .radius(26.0)
        .center()
        .fill(fill.color())
        .border(1.5, INK.alpha(0.2))
        .press_scale(0.97)
        .on_press_tx(go)
        .child(text(words).font(look::BUTTON).color(ink.color()))
}

fn leave_question(discard: fn(&mut State, &mut Tx)) -> El {
    question(
        "leave-question",
        "You changed this line. Leave without saving the changes?".to_owned(),
        [
            answer("leave-stay", "Keep editing", INK, |s, _| s.keep_editing()),
            answer("leave-discard", "Discard changes", PAPER, discard),
        ],
    )
}

fn stored_line(state: &State) -> Option<&Line> {
    state.editing().map(|(_, line)| line)
}

fn delete_question(line: &Line) -> El {
    question(
        "delete-question",
        words::delete_question(line),
        [
            answer("delete-confirm", "Delete", look::ALARM, |s, _| {
                s.delete_line()
            }),
            answer("delete-keep", "Keep it", PAPER, |s, _| s.keep_editing()),
        ],
    )
}

fn delete_button() -> El {
    row()
        .key("delete-line")
        .role("button")
        .label("Delete this line")
        .focusable(true)
        .h(52.0)
        .px(24.0)
        .gap(10.0)
        .radius(26.0)
        .center_y()
        .border(1.5, look::ALARM.alpha(0.45))
        .hover_fill(look::ALARM.alpha(0.06))
        .press_scale(0.97)
        .on_press(|s: &mut State| s.ask_delete())
        .child(art::icon(Icon::Trash, look::ALARM.color()).size(22.0, 22.0))
        .child(
            text("Delete this line")
                .font(look::BUTTON)
                .color(look::ALARM.color()),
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
            .on_press(move |s: &mut State| s.pick_house(id))
            .child(parts::thumb(store, id, 40.0))
            .child(
                text(house.name.clone())
                    .font(look::BUTTON)
                    .color(ink)
                    .max_lines(1),
            )
            .children(picked.then(|| art::icon(Icon::Check, ink).size(20.0, 20.0)))
    });
    col()
        .key("house-picker")
        .gap(14.0)
        .child(parts::label("House"))
        .child(
            row()
                .role("radiogroup")
                .label("House")
                .w_full()
                .flex_wrap()
                .gaps(10.0, 10.0)
                .children(houses),
        )
}

fn sheet(state: &State, store: &Store, house: HouseId, form: Form) -> El {
    let draft = &state.line;
    let miles = draft.kind == Kind::Miles;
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
                        .on_edit(|s: &mut State| &mut s.line.amount),
                )
                .children(miles.then(|| text("miles").font(look::HEADING).color(INK_3.color()))),
        )
        .children((!miles).then(|| kind_choice(draft.shown_kind())));
    let payee = col()
        .gap(10.0)
        .child(parts::label("Who or what"))
        .child(parts::field(
            "payee",
            &draft.payee,
            "A person, a store, a company",
            |s: &mut State| &mut s.line.payee,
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
                    let chosen = draft.date.text.trim() == today.to_string();
                    chip("today", "Today", chosen, |s: &mut State| {
                        if let Some(today) = s.today() {
                            s.line.date.replace_text(today.to_string());
                        }
                    })
                })),
        )
        .child(parts::field(
            "date",
            &draft.date,
            "Month / Day / Year",
            |s: &mut State| &mut s.line.date,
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
                        .on_edit(|s: &mut State| &mut s.line.note),
                    1,
                    match form {
                        Form::Add { .. } => 5,
                        Form::Edit { .. } => 12,
                    },
                )),
        );
    let when_and_why = match form {
        Form::Add { .. } => row()
            .w_full()
            .gap(16.0)
            .items_start()
            .child(date)
            .child(note),
        Form::Edit { .. } => col()
            .w_full()
            .gap(16.0)
            .child(date.w_full())
            .child(note.w_full()),
    };
    let result = draft.line(house);
    let heading = draft
        .heading
        .and_then(|id| store.ledger().heading(id).map(|h| (id, h)));
    let mut status = row().gap(12.0).center_y().grow(1.0).min_w(0.0);
    status = match (&result, heading) {
        (Err(error), _) if draft.tried => status.child(parts::problem(&error.to_string())),
        (_, Some((_, h))) => status
            .child(
                el().size(18.0, 18.0)
                    .radius(5.0)
                    .fill(look::heading(h.colour).color()),
            )
            .child(
                text(match draft.shown_kind() {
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
    col()
        .key("sheet")
        .w(620.0)
        .padding(32.0)
        .gap(24.0)
        .radius(28.0)
        .fill(PAPER.color())
        .border(1.0, look::line())
        .child(amount)
        .child(payee)
        .child(when_and_why)
        .child(
            el().w_full()
                .h(0.0)
                .border(1.5, INK.alpha(0.16))
                .border_dash(8.0, 7.0),
        )
        .child(
            row()
                .w_full()
                .gap(20.0)
                .center_y()
                .child(status)
                .child(parts::save_button(
                    "save",
                    match form {
                        Form::Add { .. } => "Save",
                        Form::Edit { .. } => "Save changes",
                    },
                    result.is_ok(),
                    |s: &mut State| s.save_line(),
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
        .on_press(move |s: &mut State| s.line.kind = kind)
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
    let wanted = typed.trim().to_lowercase();
    let names: Vec<&str> = store
        .ledger()
        .payees()
        .into_iter()
        .filter(|name| name.to_lowercase().contains(&wanted))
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
                let chosen = name.to_lowercase() == wanted;
                let owned = name.to_owned();
                chip(&format!("payee/{i}"), name, chosen, move |s: &mut State| {
                    s.line.payee.replace_text(&owned)
                })
            })),
    )
}

fn chip(key: &str, words: &str, chosen: bool, go: impl Fn(&mut State) + 'static) -> El {
    let (fill, ink) = if chosen {
        (INK.color(), look::CREAM.color())
    } else {
        (SAND.color(), INK.color())
    };
    let mut chip = row()
        .key(key)
        .role("button")
        .label(words)
        .focusable(true)
        .h(46.0)
        .px(20.0)
        .gap(8.0)
        .radius(23.0)
        .center_y()
        .fill(fill)
        .on_press(go);
    if chosen {
        chip = chip.child(art::icon(Icon::Check, ink).size(20.0, 20.0));
    } else {
        chip = chip.hover_fill(look::Srgb::hex(0xe6dacb).color());
    }
    chip.child(
        text(words.to_owned())
            .font(look::BODY)
            .color(ink)
            .max_lines(1),
    )
}

fn picker(state: &State, store: &Store, house: HouseId, form: Form) -> El {
    let totals = store.ledger().totals(&Filter::house(house));
    let headings: Vec<(HeadingId, &Heading)> = store.ledger().headings().collect();
    let chosen = state.line.heading;
    let new_card = new_heading_card(house, form, headings.is_empty());
    let title = row().gap(10.0).items_end().child(parts::label("Heading"));
    if headings.is_empty() {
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
            .child(new_card);
    }
    let cards = headings.into_iter().map(|(id, heading)| {
        let tones = look::tones(heading.colour);
        let picked = chosen == Some(id);
        let so_far = totals.heading(id).money;
        let mut card = col()
            .key(words::key("pick", id))
            .role("button")
            .label(heading.name.clone())
            .checked(picked)
            .focusable(true)
            .w_full()
            .h(176.0)
            .radius(24.0)
            .gap(10.0)
            .center()
            .fill(if picked {
                tones.full.tint(0.14).color()
            } else {
                PAPER.color()
            })
            .border(
                if picked { 3.0 } else { 1.0 },
                if picked {
                    tones.full.color()
                } else {
                    look::line()
                },
            )
            .hover_border(tones.soft.color())
            .on_press(move |s: &mut State| s.line.heading = Some(id))
            .child(
                el().size(80.0, 80.0)
                    .radius(40.0)
                    .fill(if picked {
                        PAPER.color()
                    } else {
                        tones.tint.color()
                    })
                    .center()
                    .child(art::heading(heading.drawing, heading.colour).size(58.0, 58.0)),
            )
            .child(
                text(heading.name.clone())
                    .font(look::style(22.0, 680.0))
                    .color(INK.color())
                    .max_lines(1),
            )
            .child(
                text(format!("{} so far", words::whole(so_far)))
                    .font(look::SMALL)
                    .color(INK_3.color()),
            );
        if picked {
            card = card.child(
                el().size(34.0, 34.0)
                    .radius(17.0)
                    .fill(tones.full.color())
                    .center()
                    .absolute(14.0, 14.0)
                    .child(art::icon(Icon::Check, tones.on_full.color()).size(20.0, 20.0)),
            );
        }
        card
    });
    col().grow(1.0).min_w(0.0).gap(14.0).child(title).child(
        el().w_full()
            .equal_columns(2)
            .gaps(16.0, 16.0)
            .children(cards)
            .child(new_card),
    )
}

fn new_heading_card(house: HouseId, form: Form, first: bool) -> El {
    col()
        .key("new-heading")
        .role("button")
        .label("New heading")
        .focusable(true)
        .w_full()
        .h(176.0)
        .radius(24.0)
        .gap(12.0)
        .center()
        .fill(if first {
            PAPER.color()
        } else {
            PAPER.alpha(0.0)
        })
        .border(2.5, INK.alpha(0.18))
        .border_dash(10.0, 8.0)
        .hover_fill(PAPER.alpha(0.8))
        .on_press(move |s: &mut State| s.start_heading(house, form))
        .child(
            el().size(64.0, 64.0)
                .radius(32.0)
                .fill(INK.color())
                .center()
                .child(art::icon(Icon::Plus, look::CREAM.color()).size(28.0, 28.0)),
        )
        .child(
            text(if first {
                "Make a heading"
            } else {
                "New heading"
            })
            .font(look::style(22.0, 650.0))
            .color(INK_2.color()),
        )
}
