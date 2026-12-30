use std::path::PathBuf;

use super::super::add_heading::HeadingDraft;
use super::super::add_house::HouseDraft;
use super::super::add_line::{Kind, LineDraft};
use super::super::opening::Opened;
use super::super::page::{Back, Page, Payees};
use super::super::state::State;
use super::super::tags::TagDraft;
use super::super::{Scene, words};
use super::fixture::{self, Fill};
use super::practice;
use crate::ledger::{Amount, Filter, HeadingId, HouseId, Line, LineId, TagId, Wanted};
use crate::store::OpenError;

pub(in crate::app) const ALL: &[Scene] = &[
    ("houses-empty", |s| {
        load(s, Fill::Empty);
    }),
    ("houses-few", |s| {
        load(s, Fill::Few);
    }),
    ("houses-many", |s| {
        load(s, Fill::Many);
    }),
    ("add-house", |s| {
        load(s, Fill::Empty);
        s.start_house();
    }),
    ("add-house-filled", |s| {
        load(s, Fill::Few);
        s.start_house();
        s.text(|draft: &mut HouseDraft| &mut draft.name)
            .replace_text("88 Juniper Way");
        s.text(|draft: &mut HouseDraft| &mut draft.town)
            .replace_text("Brookfield");
    }),
    ("book-empty", |s| {
        let house = load(s, Fill::Bare);
        book(s, house, None);
    }),
    ("book-few", |s| {
        let house = load(s, Fill::Few);
        book(s, house, None);
    }),
    ("book-many", |s| {
        let house = load(s, Fill::Many);
        book(s, house, None);
    }),
    ("book-12-headings", |s| {
        let house = load(s, Fill::Headings(12));
        book(s, house, None);
    }),
    ("book-20-headings", |s| {
        let house = load(s, Fill::Headings(20));
        book(s, house, None);
    }),
    ("book-20-headings-open", |s| {
        let house = load(s, Fill::Headings(20));
        let repairs = heading_named(s, "Repairs");
        book(s, house, repairs);
    }),
    ("book-many-materials", |s| {
        let house = load(s, Fill::Many);
        let materials = heading_named(s, "Materials");
        book(s, house, materials);
    }),
    ("book-many-loan", |s| {
        let house = load(s, Fill::Many);
        let loan = heading_named(s, "Loan");
        book(s, house, loan);
    }),
    ("book-many-all", |s| {
        let house = load(s, Fill::Many);
        book(s, house, None);
        s.turn_book(|page| page.payees = Payees::All);
    }),
    ("book-one", |s| {
        let house = load(s, Fill::One);
        book(s, house, None);
    }),
    ("book-one-loan", |s| {
        let house = load(s, Fill::One);
        let loan = heading_named(s, "Loan");
        book(s, house, loan);
    }),
    ("book-credits", |s| {
        let house = load(s, Fill::Credits);
        book(s, house, None);
    }),
    ("book-credits-repairs", |s| {
        let house = load(s, Fill::Credits);
        let repairs = heading_named(s, "Repairs");
        book(s, house, repairs);
    }),
    ("book-credits-materials", |s| {
        let house = load(s, Fill::Credits);
        let materials = heading_named(s, "Materials");
        book(s, house, materials);
    }),
    ("book-long", |s| {
        let house = load(s, Fill::Long);
        book(s, house, None);
    }),
    ("book-long-deck", |s| {
        let house = load(s, Fill::Long);
        let deck = heading_named(s, "Deck");
        book(s, house, deck);
    }),
    ("book-long-deck-all", |s| {
        let house = load(s, Fill::Long);
        let deck = heading_named(s, "Deck");
        book(s, house, deck);
        s.turn_book(|page| page.payees = Payees::All);
    }),
    ("book-long-last-page", |s| {
        let house = load(s, Fill::Long);
        let deck = heading_named(s, "Deck");
        book(s, house, deck);
        s.turn_book(|page| page.sheet = usize::MAX);
    }),
    ("lines-empty", |s| {
        let house = load(s, Fill::Bare);
        lines(s, house);
    }),
    ("lines-few", |s| {
        let house = load(s, Fill::Few);
        lines(s, house);
    }),
    ("lines-many", |s| {
        let house = load(s, Fill::Many);
        lines(s, house);
    }),
    ("lines-long", |s| {
        let house = load(s, Fill::Long);
        lines(s, house);
    }),
    ("lines-long-edited", |s| {
        let house = load(s, Fill::Long);
        lines(s, house);
        let line = find_line(s, |line| line.note == fixture::LONG_NOTE);
        if let Page::Lines(page) = &mut s.page {
            page.reveal = line;
        }
    }),
    ("book-many-edited", |s| {
        let house = load(s, Fill::Many);
        book(s, house, None);
        let line = find_line(s, |line| line.note == "Paint");
        s.turn_book(|page| page.reveal = line);
    }),
    ("edit-line", |s| {
        load(s, Fill::Many);
        edit(s, |line| line.note == "Paint");
    }),
    ("edit-credit", |s| {
        load(s, Fill::Many);
        edit(s, |line| line.note == "Returned nails");
    }),
    ("edit-miles", |s| {
        load(s, Fill::Many);
        edit(s, |line| matches!(line.amount, Amount::Miles(_)));
    }),
    ("edit-long-note", |s| {
        load(s, Fill::Long);
        edit(s, |line| line.note == fixture::LONG_NOTE);
    }),
    ("edit-delete", |s| {
        load(s, Fill::Many);
        edit(s, |line| line.note == "Paint");
        s.ask_delete();
    }),
    ("edit-leave", |s| {
        load(s, Fill::Many);
        edit(s, |line| line.note == "Paint");
        s.edit(|line: &mut LineDraft| line.amount.replace_text("329.99"));
        s.leave();
    }),
    ("edit-close", |s| {
        load(s, Fill::Many);
        edit(s, |line| line.note == "Paint");
        s.edit(|line: &mut LineDraft| line.amount.replace_text("329.99"));
        s.ask_before_closing();
    }),
    ("add-leave", |s| {
        let house = load(s, Fill::Many);
        add(s, house);
        s.edit(|line: &mut LineDraft| line.amount.replace_text("48.20"));
        s.leave();
    }),
    ("book-deleted", |s| {
        load(s, Fill::Many);
        edit(s, |line| line.note == "Paint");
        s.delete_line();
    }),
    ("add-empty", |s| {
        let house = load(s, Fill::Bare);
        add(s, house);
    }),
    ("add-few", |s| {
        let house = load(s, Fill::Few);
        add(s, house);
    }),
    ("add-many", |s| {
        let house = load(s, Fill::Many);
        add(s, house);
    }),
    ("add-filled", |s| {
        let house = load(s, Fill::Many);
        add(s, house);
        fill_line(s);
    }),
    ("add-credit", |s| {
        let house = load(s, Fill::Many);
        add(s, house);
        fill_line(s);
        s.edit(|line: &mut LineDraft| line.choose(Kind::Credit));
        s.edit(|line: &mut LineDraft| line.note.replace_text("Returned two doors"));
    }),
    ("add-long-note", |s| {
        let house = load(s, Fill::Few);
        add(s, house);
        fill_line(s);
        s.edit(|line: &mut LineDraft| line.note.replace_text(fixture::LONG_NOTE));
    }),
    ("add-problem", |s| {
        let house = load(s, Fill::Few);
        add(s, house);
        s.edit(|line: &mut LineDraft| line.amount.replace_text("12.345"));
        s.save_line();
    }),
    ("heading-empty", |s| {
        if let Some(house) = load(s, Fill::Bare) {
            s.start_line(house, None);
            s.start_heading();
        }
    }),
    ("heading-many", |s| {
        if let Some(house) = load(s, Fill::Many) {
            s.start_line(house, None);
            s.start_heading();
            s.text(|draft: &mut HeadingDraft| &mut draft.name)
                .replace_text("Insurance");
        }
    }),
    ("heading-edit", |s| edit_heading(s, "Materials")),
    ("heading-edit-blank", |s| {
        edit_heading(s, "Materials");
        s.text(|draft: &mut HeadingDraft| &mut draft.name)
            .replace_text("");
        s.save_heading();
    }),
    ("heading-edit-leave", |s| {
        edit_heading(s, "Materials");
        s.text(|draft: &mut HeadingDraft| &mut draft.name)
            .replace_text("Supplies");
        s.leave();
    }),
    ("tags-none", |s| {
        let house = load(s, Fill::Many);
        add(s, house);
        fill_line(s);
    }),
    ("tags-one", |s| {
        let house = load(s, Fill::Many);
        add(s, house);
        fill_line(s);
        make_tag(s, "Undecided");
    }),
    ("tags-few", |s| {
        let house = load(s, Fill::Tagged);
        add(s, house);
        fill_line(s);
    }),
    ("tags-open", |s| {
        let house = load(s, Fill::Tagged);
        add(s, house);
        fill_line(s);
        s.edit(|line: &mut LineDraft| line.every_tag = true);
    }),
    ("tags-edit-line", |s| {
        load(s, Fill::Tagged);
        edit(s, |line| line.note == "Shingles");
    }),
    ("tags-list", |s| {
        if let Some(house) = load(s, Fill::Tagged) {
            s.start_line(house, None);
            s.show_tags();
        }
    }),
    ("tag-new", |s| {
        if let Some(house) = load(s, Fill::Tagged) {
            s.start_line(house, None);
            s.start_tag();
        }
    }),
    ("tag-edit", |s| edit_tag(s, "Undecided")),
    ("tag-edit-long", |s| {
        edit_tag(s, "Might come back from the insurance after the storm");
    }),
    ("tag-same-name", |s| {
        edit_tag(s, "Tools");
        s.text(|draft: &mut TagDraft| &mut draft.name)
            .replace_text("undecided");
        s.save_tag();
    }),
    ("tag-delete", |s| {
        edit_tag(s, "Undecided");
        s.ask_delete();
    }),
    ("tag-deleted", |s| {
        edit_tag(s, "Undecided");
        s.delete_tag();
    }),
    ("tag-leave", |s| {
        edit_tag(s, "Undecided");
        s.text(|draft: &mut TagDraft| &mut draft.name)
            .replace_text("Not sure");
        s.leave();
    }),
    ("tagged-book", |s| {
        let house = load(s, Fill::Tagged);
        book(s, house, None);
    }),
    ("tagged-materials", |s| {
        let house = load(s, Fill::Tagged);
        let open = heading_named(s, "Materials");
        book(s, house, open);
    }),
    ("tagged-lines", |s| {
        let house = load(s, Fill::Tagged);
        lines(s, house);
    }),
    ("find-untouched", |s| find(s, "", &[])),
    ("find-search", |s| find(s, "joe's birch", &[])),
    ("find-tag", |s| {
        find(s, "", &[("Undecided", Wanted::With)]);
    }),
    ("find-combination", |s| {
        find(
            s,
            "deck",
            &[
                ("Undecided", Wanted::With),
                ("Kitchen study", Wanted::With),
                ("Tools", Wanted::Without),
            ],
        );
    }),
    ("find-untagged", |s| {
        find(s, "", &[]);
        s.find.press_untagged();
    }),
    ("find-nothing", |s| find(s, "marble fountain", &[])),
    ("find-long-name", |s| {
        find(
            s,
            "",
            &[(
                "Might come back from the insurance after the storm",
                Wanted::With,
            )],
        );
    }),
    ("find-deep", |s| {
        find(s, "", &[]);
        s.find.scrolled().set(4300.0);
        s.find.hold_place();
    }),
    ("highlight-pick", |s| {
        find(s, "", &[]);
        s.find.pick_up();
    }),
    ("highlight-lines", |s| highlight(s, "Undecided", "")),
    ("highlight-found", |s| highlight(s, "Undecided", "tile")),
    ("open-failed", |s| {
        s.book = Opened::Failed(words::open_problem(&OpenError::AlreadyOpen(PathBuf::from(
            "/home/someone/.local/share/black-phoebe",
        ))));
    }),
];

fn load(state: &mut State, fill: Fill) -> Option<HouseId> {
    let (fresh, house) = practice(fill);
    *state = fresh;
    house
}

fn book(state: &mut State, house: Option<HouseId>, open: Option<HeadingId>) {
    if let Some(house) = house {
        state.show_book(house, open);
    }
}

fn lines(state: &mut State, house: Option<HouseId>) {
    if let Some(house) = house {
        state.show_lines(house);
    }
}

fn find(state: &mut State, words: &str, tags: &[(&str, Wanted)]) {
    let house = load(state, Fill::Full);
    lines(state, house);
    state.find.search.replace_text(words);
    for (name, wanted) in tags {
        if let Some(tag) = tag_named(state, name) {
            state.find.press_tag(tag);
            state.find.want(tag, *wanted);
        }
    }
}

fn highlight(state: &mut State, name: &str, words: &str) {
    find(state, words, &[]);
    if let Some(tag) = tag_named(state, name) {
        state.find.highlight(tag);
    }
}

fn tag_named(state: &State, name: &str) -> Option<TagId> {
    state
        .store()
        .and_then(|store| store.ledger().tags().find(|(_, tag)| tag.name == name))
        .map(|(id, _)| id)
}

fn find_line(state: &State, wanted: fn(&Line) -> bool) -> Option<LineId> {
    state.store().and_then(|store| {
        store
            .ledger()
            .lines(&Filter::default())
            .find(|(_, line)| wanted(line))
            .map(|(id, _)| id)
    })
}

fn edit(state: &mut State, wanted: fn(&Line) -> bool) {
    let found =
        find_line(state, wanted).and_then(|id| Some((id, state.store()?.ledger().line(id)?.house)));
    if let Some((id, house)) = found {
        state.start_edit(id, Back::Book { house, open: None });
        state.edit(|line: &mut LineDraft| line.amount.focused = false);
    }
}

fn add(state: &mut State, house: Option<HouseId>) {
    if let Some(house) = house {
        state.start_line(house, None);
        state.edit(|line: &mut LineDraft| line.amount.focused = false);
    }
}

fn edit_heading(state: &mut State, name: &str) {
    if let Some(house) = load(state, Fill::Many)
        && let Some(heading) = heading_named(state, name)
    {
        state.show_book(house, Some(heading));
        state.start_heading_edit(house, heading);
    }
}

fn make_tag(state: &mut State, name: &str) {
    state.start_tag();
    state
        .text(|draft: &mut TagDraft| &mut draft.name)
        .replace_text(name);
    state.save_tag();
}

fn edit_tag(state: &mut State, name: &str) {
    let house = load(state, Fill::Tagged);
    if let (Some(house), Some(tag)) = (house, tag_named(state, name)) {
        state.start_line(house, None);
        state.show_tags();
        state.start_tag_edit(tag);
    }
}

fn heading_named(state: &State, name: &str) -> Option<HeadingId> {
    state
        .store()
        .and_then(|store| store.ledger().headings().find(|(_, h)| h.name == name))
        .map(|(id, _)| id)
}

fn fill_line(state: &mut State) {
    state.edit(|line: &mut LineDraft| line.amount.replace_text("1,284.50"));
    state.edit(|line: &mut LineDraft| line.payee.replace_text("Hilltop"));
    state.edit(|line: &mut LineDraft| line.date.replace_text("5/12/2026"));
    let materials = heading_named(state, "Materials");
    state.edit(|line: &mut LineDraft| line.heading = materials);
}
