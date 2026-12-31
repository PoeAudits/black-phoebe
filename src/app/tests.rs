use std::collections::BTreeSet;
use std::path::Path;

use rune::{CloseResponse, Env, Key, KeyEvent, Mods, Runtime};

use super::add_heading::{HeadingDraft, HeadingTarget};
use super::add_house::HouseDraft;
use super::add_line::{Kind, LineDraft, LineForm, LineTarget, Unit};
use super::form::{Ask, Draft, Form};
use super::opening::{self, Opened};
use super::page::{Back, Page};
use super::payee::PayeeDraft;
use super::practice::fixture::{Fill, LONG_NOTE};
use super::practice::{practice, scenes};
use super::state::{Message, State};
use super::tags::{TagDraft, TagTarget};
use super::{app, close_request, spec, words};
use crate::ledger::{
    Amount, Colour, Date, Drawing, Filter, Heading, HeadingId, HouseId, Ledger, Line, LineId,
    Money, TagId,
};
use crate::look;
use crate::store::Store;

mod book;
mod every_line;
mod heading;
mod line;
mod mileage;
mod moving;
mod payees;
mod sort_out;
mod start;
mod tags;

fn runtime(fill: Fill) -> (Runtime<State>, Option<HouseId>) {
    runtime_at(fill, WINDOW.1)
}

fn runtime_at(fill: Fill, height: f32) -> (Runtime<State>, Option<HouseId>) {
    let (state, house) = practice(fill);
    (started(state, (1440.0, height)), house)
}

const WINDOW: (f32, f32) = (1440.0, 900.0);

fn started(state: State, size: (f32, f32)) -> Runtime<State> {
    let mut rt = app()
        .init(move || state)
        .headless_runtime(size, Env::new(false, 1.0));
    rt.frame(0.0);
    rt
}

fn started_in(folder: &Path) -> Runtime<State> {
    started(State::new(opening::in_folder(folder.to_path_buf())), WINDOW)
}

fn rect(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    let Some(found) = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
    else {
        panic!("nothing on screen is keyed {key}");
    };
    found.rect
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..4 {
        rt.frame(0.1);
    }
}

fn reach(rt: &mut Runtime<State>, key: &str) {
    let elements = rt.elements();
    let Some(found) = elements.iter().find(|e| e.key.as_deref() == Some(key)) else {
        return;
    };
    let y = found.rect[1] + found.rect[3] / 2.0;
    let Some(page) = elements
        .iter()
        .filter(|e| {
            matches!(
                e.key.as_deref(),
                Some("every-line" | "page" | "fields" | "headings")
            ) || e.key.as_deref().is_some_and(|key| key.starts_with("sort/"))
        })
        .find(|e| found.path.starts_with(&e.path))
        .map(|e| e.rect)
    else {
        return;
    };
    let bottom = page[1] + page[3];
    if y > bottom - 40.0 {
        rt.wheel(page[0] + page[2] / 2.0, page[1] + 40.0, bottom - 80.0 - y);
        settle(rt);
    }
}

fn first_panel_line(rt: &Runtime<State>) -> String {
    let [_, top, _, h] = rect(rt, "lines");
    let Some(key) = rt
        .elements()
        .into_iter()
        .filter(|e| e.rect[1] >= top && e.rect[1] < top + h)
        .find_map(|e| e.key.filter(|k| k.starts_with("line/")))
    else {
        panic!("the panel shows no lines");
    };
    key
}

fn tap(rt: &mut Runtime<State>, key: &str) {
    press_times(rt, key, 1);
}

fn press_times(rt: &mut Runtime<State>, key: &str, times: usize) {
    settle(rt);
    reach(rt, key);
    let Some((x, y)) = rt.find(key) else {
        panic!("nothing on screen is keyed {key}");
    };
    for _ in 0..times {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
    }
    settle(rt);
}

fn type_into(rt: &mut Runtime<State>, key: &str, words: &str) {
    tap(rt, key);
    type_words(rt, words);
}

fn lines(rt: &Runtime<State>) -> Vec<Line> {
    rt.state
        .store()
        .map(|store| {
            store
                .ledger()
                .lines(&Filter::default())
                .map(|(_, line)| line.clone())
                .collect()
        })
        .unwrap_or_default()
}

fn line_form(rt: &Runtime<State>) -> &LineForm {
    match &rt.state.page {
        Page::Line(form) => form,
        _ => panic!("not on the line form"),
    }
}

fn is_new_line(rt: &Runtime<State>) -> bool {
    line_form(rt).target == LineTarget::New
}

fn open_book(rt: &Runtime<State>) -> (HouseId, Option<HeadingId>) {
    match &rt.state.page {
        Page::Book(page) => (page.house, page.open),
        _ => panic!("not on the book"),
    }
}

fn listed_house(rt: &Runtime<State>) -> HouseId {
    match &rt.state.page {
        Page::Lines(page) => page.house,
        _ => panic!("not on the every-line page"),
    }
}

fn first_heading(rt: &Runtime<State>) -> HeadingId {
    let heading = rt
        .state
        .store()
        .and_then(|s| s.ledger().headings().next().map(|(id, _)| id));
    let Some(heading) = heading else {
        panic!("the practice book has no headings");
    };
    heading
}

fn shown_text(rt: &Runtime<State>, key: &str) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.text.clone())
}

fn problem_shown(rt: &Runtime<State>) -> bool {
    matches!(rt.state.message(), Some(Message::Problem(_)))
}

fn line_with_note(rt: &Runtime<State>, note: &str) -> (LineId, HouseId) {
    let Some(found) = rt.state.store().and_then(|s| {
        s.ledger()
            .lines(&Filter::default())
            .find(|(_, l)| l.note == note)
            .map(|(id, l)| (id, l.house))
    }) else {
        panic!("the practice book has no line with the note {note}");
    };
    found
}

struct Played {
    rt: Runtime<State>,
    closed: bool,
    _folder: tempfile::TempDir,
}

fn play(script: &str) -> Played {
    play_to(script, "end")
}

fn play_to(script: &str, stop: &str) -> Played {
    let folder = tempfile::tempdir().unwrap();
    let mut rt = started_in(folder.path());
    let path = format!("{}/scripts/{script}.json", env!("CARGO_MANIFEST_DIR"));
    let events: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut closed = false;
    let mut reached = false;
    for event in events {
        if event["close_request"].as_bool() == Some(true) {
            settle(&mut rt);
            closed = close_window(&mut rt);
            if closed {
                break;
            }
            continue;
        }
        match event["type"].as_str() {
            Some("tap") => tap(&mut rt, event["key"].as_str().unwrap()),
            Some("type") => {
                for c in event["text"].as_str().unwrap().chars() {
                    press(&mut rt, Key::Text(c.to_string()));
                }
            }
            Some("key") => {
                let name = event["name"].as_str().unwrap();
                let key = match event["cmd"].as_bool() {
                    Some(true) => Key::Command(name.chars().next().unwrap()),
                    _ => Key::Text(name.to_string()),
                };
                rt.key(KeyEvent {
                    key,
                    mods: Mods {
                        cmd: event["cmd"].as_bool().unwrap_or(false),
                        ..Mods::default()
                    },
                });
                rt.frame(0.02);
            }
            Some("mark") => {
                settle(&mut rt);
                if event["name"].as_str() == Some(stop) {
                    reached = true;
                    break;
                }
            }
            other => panic!("the scripts use no {other:?} events"),
        }
    }
    assert!(
        reached || stop == "end",
        "{script} has no mark named {stop}"
    );
    let closed = closed || rt.shell_request == Some(rune::Shell::Close);
    Played {
        rt,
        closed,
        _folder: folder,
    }
}

impl Played {
    fn shows(&self, key: &str) -> bool {
        self.rt.find(key).is_some()
    }

    fn text(&self, key: &str) -> Option<String> {
        shown_text(&self.rt, key)
    }

    fn saved(self) -> Ledger {
        let Played { rt, _folder, .. } = self;
        drop(rt);
        Store::open(_folder.path().to_path_buf())
            .unwrap()
            .ledger()
            .clone()
    }
}

fn money_lines(ledger: &Ledger) -> Vec<(i64, Line)> {
    ledger
        .lines(&Filter::default())
        .map(|(_, line)| match line.amount {
            Amount::Money(money) => (money.cents(), line.clone()),
            Amount::Mileage(_) | Amount::Miles(_) => panic!("the scripts add no mileage"),
        })
        .collect()
}

fn shows_words(rt: &Runtime<State>, words: &str) -> bool {
    rt.elements()
        .into_iter()
        .any(|e| e.text.as_deref() == Some(words))
}

fn scene(name: &str) -> Runtime<State> {
    scene_at(name, WINDOW)
}

fn scene_at(name: &str, size: (f32, f32)) -> Runtime<State> {
    let (mut state, _) = practice(Fill::Empty);
    let Some((_, set)) = scenes::ALL.iter().find(|(named, _)| *named == name) else {
        panic!("there is no {name} scene");
    };
    set(&mut state);
    let mut rt = started(state, size);
    settle(&mut rt);
    rt
}

fn texts(rt: &Runtime<State>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.text).collect()
}

fn heading_named(rt: &Runtime<State>, name: &str) -> (HeadingId, Heading) {
    let Some(found) = rt.state.store().and_then(|s| {
        s.ledger()
            .headings()
            .find(|(_, h)| h.name == name)
            .map(|(id, h)| (id, h.clone()))
    }) else {
        panic!("the practice book has no {name} heading");
    };
    found
}

fn editing_materials() -> (Runtime<State>, HouseId, HeadingId) {
    let (mut rt, house) = runtime(Fill::Many);
    let house = house.unwrap();
    let (id, _) = heading_named(&rt, "Materials");
    tap(&mut rt, &words::key("house", house));
    tap(&mut rt, &words::key("heading-card", id));
    tap(&mut rt, "edit-heading");
    (rt, house, id)
}

fn close_window(rt: &mut Runtime<State>) -> bool {
    let mut response = CloseResponse::Defer;
    rt.update(|s, tx| response = close_request(s, tx));
    settle(rt);
    response == CloseResponse::Close
}

fn tag_named(rt: &Runtime<State>, name: &str) -> TagId {
    let Some(id) = rt.state.store().and_then(|store| {
        let mut tags = store.ledger().tags();
        tags.find(|(_, tag)| tag.name == name).map(|(id, _)| id)
    }) else {
        panic!("the practice book has no {name} tag");
    };
    id
}

fn every_tag(rt: &Runtime<State>) -> Vec<TagId> {
    let ledger = rt.state.store().unwrap().ledger();
    ledger.tags().map(|(id, _)| id).collect()
}

fn delete_tag(rt: &mut Runtime<State>, id: TagId) {
    rt.update(|s, _| {
        s.show_tags();
        s.start_tag_edit(id);
        s.delete_tag();
    });
    settle(rt);
}

fn adding_a_line() -> Runtime<State> {
    let (mut rt, house) = runtime(Fill::Tagged);
    rt.update(|s, _| s.start_line(house.unwrap(), None));
    type_into(&mut rt, "amount", "12.50");
    rt
}

fn editing_the_undecided_tag() -> Runtime<State> {
    let mut rt = adding_a_line();
    let id = tag_named(&rt, "Undecided");
    tap(&mut rt, "edit-tags");
    tap(&mut rt, &words::key("edit-tag", id));
    rt
}

fn stored_line(rt: &Runtime<State>, id: LineId) -> Line {
    let store = rt.state.store().unwrap();
    store.ledger().line(id).unwrap().clone()
}

fn opened_line(note: &str) -> (Runtime<State>, LineId) {
    let (mut rt, _) = runtime(Fill::Tagged);
    let (id, house) = line_with_note(&rt, note);
    let from = Back::Lines { house };
    rt.update(|s, _| s.start_edit(id, from));
    settle(&mut rt);
    (rt, id)
}

fn reveal(rt: &mut Runtime<State>, id: LineId) {
    rt.update(|s, _| match &mut s.page {
        Page::Book(page) => page.reveal = Some(id),
        Page::Lines(page) => page.reveal = Some(id),
        _ => panic!("this page shows no lines"),
    });
    settle(rt);
}

fn type_words(rt: &mut Runtime<State>, words: &str) {
    for c in words.chars() {
        press(rt, Key::Text(c.to_string()));
    }
    settle(rt);
}

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    rt.frame(0.02);
}

fn money(cents: i64) -> Amount {
    Amount::Money(Money::from_cents(cents).unwrap())
}

fn worded(rt: &Runtime<State>, words: &str) -> [f32; 4] {
    let Some(found) = rt
        .elements()
        .into_iter()
        .find(|e| e.text.as_deref() == Some(words))
    else {
        panic!("nothing on screen says {words}");
    };
    found.rect
}

fn add_money(rt: &mut Runtime<State>, house: HouseId, heading: HeadingId, payee: &str, cents: i64) {
    rt.update(|s, _| {
        s.start_line(house, Some(heading));
        s.edit(|line: &mut LineDraft| {
            let money = Money::from_cents(cents).unwrap();
            line.amount.replace_text(money.to_string());
            line.payee.replace_text(payee);
        });
        s.save_line();
        s.show_book(house, None);
    });
    settle(rt);
}

fn bare_book(headings: &[&str]) -> (Runtime<State>, HouseId, Vec<HeadingId>) {
    let (mut rt, house) = runtime(Fill::Bare);
    let house = house.unwrap();
    let made = headings
        .iter()
        .map(|name| {
            rt.update(|s, _| {
                s.start_line(house, None);
                s.start_heading();
                s.text(|draft: &mut HeadingDraft| &mut draft.name)
                    .replace_text(*name);
                s.save_heading();
            });
            line_form(&rt).draft.heading.unwrap()
        })
        .collect();
    rt.update(|s, _| s.show_book(house, None));
    settle(&mut rt);
    (rt, house, made)
}
