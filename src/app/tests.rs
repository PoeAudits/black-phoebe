use std::collections::BTreeSet;

use rune::{App, CloseResponse, Env, Key, KeyEvent, Mods, Runtime};

use super::add_heading::{HeadingDraft, HeadingTarget};
use super::add_house::HouseDraft;
use super::add_line::{LineDraft, LineForm, LineTarget};
use super::form::{Ask, Draft, Form};
use super::opening::{self, Opened};
use super::page::{Back, Page};
use super::practice::fixture::{Fill, LONG_NOTE};
use super::practice::{practice, scenes};
use super::state::{Message, State};
use super::tags::{TagDraft, TagTarget};
use super::{app, close_request, spec, words};
use crate::ledger::{
    Amount, Colour, Date, Drawing, Filter, Heading, HeadingId, HouseId, Ledger, Line, LineId,
    Miles, Money, TagId,
};
use crate::look;
use crate::store::Store;

fn runtime(fill: Fill) -> (Runtime<State>, Option<HouseId>) {
    runtime_at(fill, 900.0)
}

fn runtime_at(fill: Fill, height: f32) -> (Runtime<State>, Option<HouseId>) {
    let (state, house) = practice(fill);
    let app = App::new(spec()).init(move || state);
    let mut rt = app.headless_runtime((1440.0, height), Env::new(false, 1.0));
    rt.frame(0.0);
    (rt, house)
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

fn panel_rows(rt: &Runtime<State>) -> usize {
    let [_, top, _, h] = rect(rt, "lines");
    rt.elements()
        .into_iter()
        .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("line/")))
        .filter(|e| e.rect[1] >= top && e.rect[1] < top + h)
        .count()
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
            )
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
    settle(rt);
    reach(rt, key);
    let Some((x, y)) = rt.find(key) else {
        panic!("nothing on screen is keyed {key}");
    };
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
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

fn heading_form(rt: &Runtime<State>) -> &Form<HeadingDraft> {
    match &rt.state.page {
        Page::Heading(form) => form,
        _ => panic!("not on the heading form"),
    }
}

fn tag_form(rt: &Runtime<State>) -> &Form<TagDraft> {
    match &rt.state.page {
        Page::Tag(form) => form,
        _ => panic!("not on the tag form"),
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
    matches!(rt.state.message, Some(Message::Problem(_)))
}

#[test]
fn a_first_house_heading_and_expense_are_saved_from_an_empty_book() {
    let (mut rt, _) = runtime(Fill::Empty);
    tap(&mut rt, "add-first-house");
    type_into(&mut rt, "house-name", "5 Test Row");
    tap(&mut rt, "save-house");
    assert!(matches!(rt.state.page, Page::Book(_)));
    tap(&mut rt, "add-first-line");
    type_into(&mut rt, "amount", "1,250.75");
    tap(&mut rt, "new-heading");
    type_into(&mut rt, "heading-name", "Repairs");
    tap(&mut rt, "colour/teal");
    tap(&mut rt, "drawing/bank");
    tap(&mut rt, "save-heading");
    type_into(&mut rt, "payee", "Test Plumbing");
    tap(&mut rt, "save");

    assert!(matches!(rt.state.page, Page::Book(_)));
    let saved = lines(&rt);
    assert_eq!(saved.len(), 1);
    assert_eq!(
        saved[0].amount,
        Amount::Money(Money::from_cents(125_075).unwrap())
    );
    assert_eq!(saved[0].payee, "Test Plumbing");
    assert_eq!(saved[0].date, None);
    let store = rt.state.store().map(|s| s.ledger().clone());
    let heading = store
        .as_ref()
        .and_then(|ledger| ledger.heading(saved[0].heading).cloned());
    assert_eq!(heading.map(|h| h.name), Some("Repairs".to_string()));
}

#[test]
fn choosing_credit_saves_the_amount_as_a_credit() {
    let (mut rt, house) = runtime(Fill::Few);
    let before = lines(&rt).len();
    tap(&mut rt, &words::key("house", house.unwrap()));
    tap(&mut rt, "add-line");
    type_into(&mut rt, "amount", "25.50");
    tap(&mut rt, "credit");
    tap(&mut rt, "expense");
    tap(&mut rt, "credit");
    let heading = first_heading(&rt);
    tap(&mut rt, &words::key("pick", heading));
    assert_eq!(shown_text(&rt, "status-verb").as_deref(), Some("Takes off"));
    tap(&mut rt, "save");

    let saved = lines(&rt);
    assert_eq!(saved.len(), before + 1);
    assert_eq!(
        saved.last().map(|l| l.amount),
        Some(Amount::Money(Money::from_cents(-2_550).unwrap()))
    );
}

#[test]
fn saving_without_a_heading_keeps_the_page_and_saves_nothing() {
    let (mut rt, house) = runtime(Fill::Few);
    let before = lines(&rt).len();
    tap(&mut rt, &words::key("house", house.unwrap()));
    tap(&mut rt, "add-line");
    type_into(&mut rt, "amount", "40");
    tap(&mut rt, "save");

    assert!(is_new_line(&rt));
    assert!(line_form(&rt).problem().is_some());
    assert_eq!(lines(&rt).len(), before);
}

#[test]
fn a_typed_date_is_saved_and_a_blank_one_stays_blank() {
    let (mut rt, house) = runtime(Fill::Few);
    tap(&mut rt, &words::key("house", house.unwrap()));
    tap(&mut rt, "add-line");
    type_into(&mut rt, "amount", "12");
    type_into(&mut rt, "date", "3/9/2026");
    let heading = first_heading(&rt);
    tap(&mut rt, &words::key("pick", heading));
    tap(&mut rt, "save");

    let twelve = Amount::Money(Money::from_cents(1_200).unwrap());
    let saved = lines(&rt);
    let new = saved.iter().find(|l| l.amount == twelve).unwrap();
    assert_eq!(new.date.map(|d| d.to_string()).as_deref(), Some("3/9/2026"));
}

#[test]
fn a_new_line_with_an_old_date_is_in_view_after_saving() {
    let (mut rt, _) = runtime(Fill::Long);
    let (long, house) = line_with_note(&rt, LONG_NOTE);
    let ledger = rt.state.store().unwrap().ledger();
    let heading = ledger.line(long).unwrap().heading;
    tap(&mut rt, &words::key("house", house));
    tap(&mut rt, "add-line");
    type_into(&mut rt, "amount", "12");
    type_into(&mut rt, "date", "1/2/1990");
    tap(&mut rt, &words::key("pick", heading));
    tap(&mut rt, "save");

    let old = Date::new(1990, 1, 2).ok();
    let store = rt.state.store().unwrap();
    let all = Filter::default();
    let (id, _) = store
        .ledger()
        .lines(&all)
        .find(|(_, l)| l.date == old)
        .unwrap();
    assert_ne!(first_panel_line(&rt), words::key("line", id));
    assert!(!shown_text(&rt, "lines-page").unwrap().contains("Page 1 "));
    let [_, top, _, h] = rect(&rt, "lines");
    let [_, y, _, _] = rect(&rt, &words::key("line", id));
    assert!(y >= top && y < top + h);
}

fn with_a_new_undated_line(clock: fn() -> Option<Date>) -> Runtime<State> {
    let (mut rt, house) = runtime(Fill::Few);
    rt.update(|s, _| s.clock = clock);
    tap(&mut rt, &words::key("house", house.unwrap()));
    tap(&mut rt, "add-line");
    type_into(&mut rt, "amount", "12");
    let heading = first_heading(&rt);
    tap(&mut rt, &words::key("pick", heading));
    tap(&mut rt, "save");
    rt
}

#[test]
fn a_line_without_a_date_keeps_the_day_it_was_added() {
    let rt = with_a_new_undated_line(|| Date::new(2026, 12, 21).ok());
    let store = rt.state.store().unwrap();
    let (id, line) = store.ledger().lines(&Filter::default()).last().unwrap();
    assert_eq!(line.date, None);
    assert_eq!(
        store.ledger().day(id),
        Some(Date::new(2026, 12, 21).unwrap())
    );
    assert_eq!(first_panel_line(&rt), words::key("line", id));
}

#[test]
fn a_line_is_not_saved_when_the_day_cannot_be_read() {
    let rt = with_a_new_undated_line(|| None);
    let (untouched, _) = runtime(Fill::Few);
    assert_eq!(lines(&rt), lines(&untouched));
    assert!(is_new_line(&rt));
    assert_eq!(line_form(&rt).draft.amount.text, "12");
    assert!(rt.find("notice").is_some());
    assert!(texts(&rt).contains(&words::no_today()));
}

#[test]
fn only_a_line_without_a_date_is_labelled_added() {
    for (name, area) in [("book-few", "lines"), ("lines-few", "every-line")] {
        let rt = scene(name);
        let store = rt.state.store().unwrap();
        let elements = rt.elements();
        let [_, top, _, h] = rect(&rt, area);
        let (mut dated, mut undated) = (0, 0);
        for (id, line) in store.ledger().lines(&Filter::default()) {
            let key = words::key("line", id);
            let row = elements
                .iter()
                .filter(|e| e.rect[1] >= top && e.rect[1] < top + h)
                .find(|e| e.key.as_deref() == Some(key.as_str()));
            let Some(row) = row else {
                continue;
            };
            let inside = format!("{}/", row.path);
            let shown: Vec<&str> = elements
                .iter()
                .filter(|e| e.path.starts_with(&inside))
                .filter_map(|e| e.text.as_deref())
                .collect();
            let day = store.ledger().day(id).unwrap().to_string();
            assert!(shown.contains(&day.as_str()), "{name}: {shown:?}");
            assert_eq!(
                shown.contains(&"Added"),
                line.date.is_none(),
                "{name}: {shown:?}"
            );
            match line.date {
                Some(_) => dated += 1,
                None => undated += 1,
            }
        }
        assert!(dated > 0 && undated > 0, "{name}: {dated} and {undated}");
    }
}

#[test]
fn tapping_the_open_card_again_shows_the_latest_lines() {
    let (mut rt, house) = runtime(Fill::Few);
    tap(&mut rt, &words::key("house", house.unwrap()));
    assert_eq!(
        shown_text(&rt, "panel-title").as_deref(),
        Some("Latest lines")
    );
    let heading = first_heading(&rt);
    tap(&mut rt, &words::key("heading-card", heading));
    assert_eq!(open_book(&rt).1, Some(heading));
    tap(&mut rt, &words::key("heading-card", heading));
    assert_eq!(open_book(&rt).1, None);
    assert_eq!(
        shown_text(&rt, "panel-title").as_deref(),
        Some("Latest lines")
    );
}

#[test]
fn the_pages_of_lines_turn_and_stop_at_both_ends() {
    let (mut rt, house) = runtime(Fill::Many);
    tap(&mut rt, &words::key("house", house.unwrap()));
    assert_eq!(
        shown_text(&rt, "lines-page").as_deref(),
        Some("Page 1 of 3")
    );
    tap(&mut rt, "lines-previous");
    assert_eq!(
        shown_text(&rt, "lines-page").as_deref(),
        Some("Page 1 of 3")
    );
    for _ in 0..4 {
        tap(&mut rt, "lines-next");
    }
    assert_eq!(
        shown_text(&rt, "lines-page").as_deref(),
        Some("Page 3 of 3")
    );
    tap(&mut rt, "every-line");
    assert!(matches!(rt.state.page, Page::Lines(_)));
}

#[test]
fn the_whole_book_page_fits_a_window_of_1440_by_900() {
    for fill in [Fill::Many, Fill::Long] {
        let (mut rt, house) = runtime(fill);
        tap(&mut rt, &words::key("house", house.unwrap()));
        for key in ["basis-row", "bar", "who-got-paid", "heading-cards", "panel"] {
            let [_, y, _, h] = rect(&rt, key);
            assert!(y + h <= 900.0, "{key} ends at {}", y + h);
        }
    }
}

#[test]
fn the_book_page_fits_1440_by_900_with_8_12_or_20_headings() {
    for count in [8, 12, 20] {
        let (mut rt, house) = runtime(Fill::Headings(count));
        tap(&mut rt, &words::key("house", house.unwrap()));
        settle(&mut rt);
        for key in ["basis-row", "bar", "who-got-paid", "heading-cards", "panel"] {
            let [_, y, _, h] = rect(&rt, key);
            assert!(y + h <= 900.0, "{count} headings: {key} ends at {}", y + h);
        }
        let cards = rt
            .elements()
            .into_iter()
            .filter(|e| {
                e.key
                    .as_deref()
                    .is_some_and(|k| k.starts_with("heading-card/"))
            })
            .count();
        assert_eq!(cards, count, "{count} headings");
    }
}

#[test]
fn a_taller_window_shows_more_lines_on_a_page() {
    let (mut short, house) = runtime_at(Fill::Long, 760.0);
    tap(&mut short, &words::key("house", house.unwrap()));
    let (mut tall, house) = runtime_at(Fill::Long, 1500.0);
    tap(&mut tall, &words::key("house", house.unwrap()));
    assert!(panel_rows(&short) >= 3);
    assert!(panel_rows(&tall) > panel_rows(&short));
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

#[test]
fn tapping_a_line_opens_it_with_every_field_filled_in() {
    let (mut rt, _) = runtime(Fill::Long);
    let (id, house) = line_with_note(&rt, LONG_NOTE);
    tap(&mut rt, &words::key("house", house));
    tap(&mut rt, "every-line");
    tap(&mut rt, &words::key("line", id));
    let from = Back::Lines { house };
    assert_eq!(line_form(&rt).target, LineTarget::Stored { id, from });
    assert_eq!(line_form(&rt).draft.note.text, LONG_NOTE);
    assert_eq!(line_form(&rt).draft.payee.text, "Oak & Iron Lumber");
    assert_eq!(line_form(&rt).draft.amount.text, "843.10");
    assert!(rt.find("delete-line").is_some());
    assert!(rt.find("house-picker").is_some());
}

#[test]
fn leaving_an_untouched_line_goes_straight_back() {
    let (mut rt, house) = runtime(Fill::Many);
    tap(&mut rt, &words::key("house", house.unwrap()));
    let key = first_panel_line(&rt);
    tap(&mut rt, &key);
    tap(&mut rt, "back");
    assert!(matches!(rt.state.page, Page::Book(_)));
    assert!(rt.find(&key).is_some());
}

#[test]
fn leaving_a_changed_line_asks_first_and_discarding_keeps_the_old_line() {
    let (mut rt, house) = runtime(Fill::Many);
    tap(&mut rt, &words::key("house", house.unwrap()));
    let key = first_panel_line(&rt);
    let before = lines(&rt);
    tap(&mut rt, &key);
    type_into(&mut rt, "note", " and rollers");
    tap(&mut rt, "back");
    assert!(rt.find("leave-question").is_some());
    tap(&mut rt, "leave-stay");
    assert!(rt.find("leave-question").is_none());
    assert!(line_form(&rt).draft.note.text.ends_with("and rollers"));
    tap(&mut rt, "back");
    tap(&mut rt, "leave-discard");
    assert!(matches!(rt.state.page, Page::Book(_)));
    assert_eq!(lines(&rt), before);
}

#[test]
fn a_saved_change_returns_to_the_book_with_the_line_in_view() {
    let (mut rt, _) = runtime(Fill::Long);
    let (id, house) = line_with_note(&rt, LONG_NOTE);
    tap(&mut rt, &words::key("house", house));
    rt.update(|s, _| s.start_edit(id, Back::Book { house, open: None }));
    settle(&mut rt);
    type_into(&mut rt, "payee", " Co.");
    let [x, y, w, h] = rect(&rt, "fields");
    rt.wheel(x + w / 2.0, y + h / 2.0, -100_000.0);
    tap(&mut rt, "save");
    assert!(matches!(rt.state.page, Page::Book(_)));
    let [_, top, _, h] = rect(&rt, "lines");
    let [_, y, _, _] = rect(&rt, &words::key("line", id));
    assert!(y >= top && y < top + h);
    let saved = lines(&rt);
    assert!(saved.iter().any(|l| l.payee == "Oak & Iron Lumber Co."));
}

#[test]
fn the_end_of_the_master_list_shows_its_last_line_and_padding() {
    let (mut rt, house) = runtime(Fill::Long);
    tap(&mut rt, &words::key("house", house.unwrap()));
    tap(&mut rt, "every-line");
    let [x, y, w, h] = rect(&rt, "every-line");
    rt.wheel(x + w / 2.0, y + h / 2.0, -100_000.0);
    settle(&mut rt);
    let [_, top, _, tall] = rect(&rt, "rows");
    assert!((top + tall - (y + h)).abs() < 1.0);
    let lowest = rows_shown(&rt)
        .iter()
        .map(|key| {
            let [_, row, _, height] = rect(&rt, key);
            row + height
        })
        .fold(f32::MIN, f32::max);
    assert!(lowest > y && lowest <= y + h, "{lowest} in {y}..{}", y + h);
}

#[test]
fn every_text_on_the_book_and_master_list_is_set_in_the_bundled_face() {
    let (mut rt, house) = runtime(Fill::Many);
    tap(&mut rt, &words::key("house", house.unwrap()));
    let book: Vec<_> = rt.elements();
    tap(&mut rt, "every-line");
    let written: Vec<_> = book
        .into_iter()
        .chain(rt.elements())
        .filter(|e| e.text.is_some())
        .collect();
    assert!(written.len() > 40);
    for element in written {
        let family = element
            .text_style
            .as_ref()
            .and_then(|s| s.family.as_deref());
        assert_eq!(family, Some(spec().families.0), "{:?}", element.text);
    }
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
    let state = State::new(opening::in_folder(folder.path().to_path_buf()));
    let app = app().init(move || state);
    let mut rt = app.headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    rt.frame(0.0);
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
            Amount::Miles(_) => panic!("the scripts add no miles"),
        })
        .collect()
}

#[test]
fn the_add_house_script_saves_a_house_and_shows_its_empty_book() {
    let played = play("add-house");
    assert!(played.shows("empty-book"));
    let ledger = played.saved();
    let houses: Vec<_> = ledger.houses().map(|(_, h)| h.clone()).collect();
    assert_eq!(houses.len(), 1);
    assert_eq!(houses[0].name, "12 Sample Street");
    assert_eq!(houses[0].town, "Testville");
}

#[test]
fn the_add_heading_script_saves_a_heading_and_returns_to_the_add_page() {
    let played = play("add-heading");
    assert!(is_new_line(&played.rt));
    assert!(played.shows("pick/2"));
    let ledger = played.saved();
    let headings: Vec<_> = ledger.headings().map(|(_, h)| h.clone()).collect();
    assert_eq!(headings.len(), 1);
    assert_eq!(headings[0].name, "Repairs");
    assert_eq!(headings[0].colour, Colour::Teal);
    assert_eq!(headings[0].drawing, Drawing::Bank);
}

#[test]
fn the_add_expense_script_saves_every_field_of_the_line() {
    let played = play("add-expense");
    assert_eq!(played.text("panel-title").as_deref(), Some("Repairs"));
    assert!(played.shows("line/3"));
    let lines = money_lines(&played.saved());
    assert_eq!(lines.len(), 1);
    let (cents, line) = &lines[0];
    assert_eq!(*cents, 125_075);
    assert_eq!(line.payee, "Test Plumbing");
    assert_eq!(line.date, Some(Date::new(2026, 3, 9).unwrap()));
    assert_eq!(line.note, "New water heater");
}

#[test]
fn the_add_credit_script_saves_a_credit() {
    let played = play("add-credit");
    assert!(played.shows("line/4"));
    let cents: Vec<i64> = money_lines(&played.saved()).iter().map(|l| l.0).collect();
    assert_eq!(cents, vec![125_075, -2_550]);
}

#[test]
fn the_open_heading_script_shows_that_headings_lines() {
    let played = play("open-heading");
    assert_eq!(played.text("panel-title").as_deref(), Some("Repairs"));
    assert_eq!(money_lines(&played.saved()).len(), 1);
}

#[test]
fn the_unselect_heading_script_shows_the_latest_lines() {
    let played = play("unselect-heading");
    assert_eq!(open_book(&played.rt).1, None);
    assert_eq!(played.text("panel-title").as_deref(), Some("Latest lines"));
}

#[test]
fn the_page_lines_script_turns_to_the_second_page() {
    let played = play("page-lines");
    assert_eq!(played.text("lines-page").as_deref(), Some("Page 2 of 2"));
    assert_eq!(money_lines(&played.saved()).len(), 13);
}

#[test]
fn the_master_list_script_shows_the_heading_band_and_its_line() {
    let played = play("master-list");
    assert!(matches!(played.rt.state.page, Page::Lines(_)));
    assert!(played.shows("band/2"));
    assert!(played.shows("line/3"));
    let opened = play_to("master-list", "opened");
    assert!(matches!(
        line_form(&opened.rt).target,
        LineTarget::Stored {
            from: Back::Lines { .. },
            ..
        }
    ));
    assert_eq!(line_form(&opened.rt).draft.payee.text, "Test Plumbing");
}

#[test]
fn the_edit_line_script_changes_the_amount_payee_and_heading_in_place() {
    let changed = play_to("edit-line", "changed");
    assert!(changed.shows("pick/4"));
    assert_eq!(line_form(&changed.rt).draft.amount.text, "980.40");
    let played = play("edit-line");
    let open = open_book(&played.rt)
        .1
        .map(|open| words::key("heading", open));
    assert_eq!(open.as_deref(), Some("heading/4"));
    assert!(played.shows("line/3"));
    assert!(played.shows("panel-total"));
    let ledger = played.saved();
    let saved: Vec<_> = ledger.lines(&Filter::default()).collect();
    assert_eq!(saved.len(), 1);
    let (id, line) = saved[0];
    assert_eq!(words::key("line", id), "line/3");
    assert_eq!(
        line.amount,
        Amount::Money(Money::from_cents(98_040).unwrap())
    );
    assert_eq!(line.payee, "Ace Plumbing");
    assert_eq!(
        ledger.heading(line.heading).map(|h| h.name.as_str()),
        Some("Plumbing")
    );
}

#[test]
fn the_move_line_script_moves_the_line_to_the_other_house() {
    let picked = play_to("move-line", "picked");
    let form = line_form(&picked.rt);
    let LineTarget::Stored {
        id,
        from: Back::Lines { house: from },
    } = form.target
    else {
        panic!("the move-line script is not editing a line from the master list");
    };
    assert_eq!(form.ask, Ask::Nothing);
    assert_eq!(words::key("house", form.draft.house), "house/4");
    assert_eq!(words::key("line", id), "line/3");
    assert_eq!(words::key("house", from), "house/1");
    assert!(picked.shows("house-pick/4"));
    let played = play("move-line");
    assert_eq!(words::key("house", listed_house(&played.rt)), "house/1");
    assert!(!played.shows("line/3"));
    assert_eq!(
        played.text("done-words").as_deref(),
        Some("Test Plumbing, $1,250.75, is now in 40 Second Avenue.")
    );
    let ledger = played.saved();
    let saved: Vec<_> = ledger.lines(&Filter::default()).collect();
    assert_eq!(saved.len(), 1);
    assert_eq!(words::key("house", saved[0].1.house), "house/4");
    assert_eq!(words::key("heading", saved[0].1.heading), "heading/2");
    assert_eq!(saved[0].1.payee, "Test Plumbing");
}

#[test]
fn the_delete_line_script_asks_in_plain_words_then_deletes_the_line() {
    let asked = play_to("delete-line", "asked");
    assert_eq!(
        asked.text("delete-question-words").as_deref(),
        Some("Delete Test Plumbing, $1,250.75? This can't be undone.")
    );
    assert!(asked.shows("delete-keep"));
    let played = play("delete-line");
    assert!(matches!(played.rt.state.page, Page::Book(_)));
    assert!(!played.shows("line/3"));
    assert_eq!(
        played.text("done-words").as_deref(),
        Some("Test Plumbing, $1,250.75, was deleted.")
    );
    assert!(money_lines(&played.saved()).is_empty());
}

#[test]
fn the_delete_keep_script_keeps_the_line() {
    let kept = play_to("delete-keep", "kept");
    assert!(kept.shows("delete-line"));
    assert!(!kept.shows("delete-question"));
    let played = play("delete-keep");
    assert!(matches!(played.rt.state.page, Page::Book(_)));
    assert!(played.shows("line/3"));
    assert_eq!(money_lines(&played.saved()).len(), 1);
}

#[test]
fn the_see_all_payees_script_lists_every_payee_of_the_picked_heading() {
    let played = play_to("see-all-payees", "all");
    assert_eq!(played.text("payees-title").as_deref(), Some("Repairs"));
    assert!(played.shows("payees-back"));
    assert!(played.shows("all-payee/9"));
    assert!(!played.shows("payee-strip"));
}

#[test]
fn the_see_all_payees_script_ends_on_the_whole_house_chart() {
    let played = play("see-all-payees");
    assert_eq!(open_book(&played.rt).1, None);
    assert_eq!(
        played.text("payees-title").as_deref(),
        Some("The whole house")
    );
    assert!(played.shows("see-all-payees"));
    assert!(played.shows("payee-strip"));
}

#[test]
fn the_bar_everyone_else_script_opens_and_closes_the_full_list() {
    let all = play_to("bar-everyone-else", "all");
    assert_eq!(all.text("payees-title").as_deref(), Some("The whole house"));
    assert!(all.shows("all-payee/9"));
    let chart = play_to("bar-everyone-else", "chart");
    assert!(chart.shows("payee/rest"));
    assert!(!chart.shows("all-payees"));
    let end = play("bar-everyone-else");
    assert_eq!(end.text("payees-title").as_deref(), Some("Repairs"));
    assert_eq!(end.text("panel-title").as_deref(), Some("Repairs"));
}

const FAKE_HOME: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/target/try-again-home");

fn home_without_xdg(name: &'static str) -> Option<std::ffi::OsString> {
    (name == "HOME").then(|| FAKE_HOME.into())
}

#[test]
fn try_again_in_an_agent_run_without_xdg_never_opens_a_book_under_home() {
    match std::fs::remove_dir_all(FAKE_HOME) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => panic!("could not clear {FAKE_HOME}: {error}"),
    }
    let state = State::new(opening::for_agent(home_without_xdg));
    let app = App::new(spec()).init(move || state);
    let mut rt = app.headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    rt.frame(0.0);
    for _ in 0..3 {
        tap(&mut rt, "try-again");
        assert!(matches!(rt.state.book, Opened::Failed(_)));
    }
    assert!(!std::path::Path::new(FAKE_HOME).exists());
}

#[test]
fn try_again_on_the_open_failed_scene_opens_a_fresh_practice_book() {
    let (mut state, _) = practice(Fill::Empty);
    let Some((_, open_failed)) = scenes::ALL.iter().find(|(name, _)| *name == "open-failed") else {
        panic!("there is no open-failed scene");
    };
    open_failed(&mut state);
    let app = App::new(spec()).init(move || state);
    let mut rt = app.headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    rt.frame(0.0);
    tap(&mut rt, "try-again");
    let Opened::Ready(book) = &rt.state.book else {
        panic!("try again did not open the practice book");
    };
    assert!(book.store.houses_by_recency().is_empty());
}

#[test]
fn closing_the_window_with_unsaved_changes_asks_before_dropping_them() {
    let asked = play_to("close-edit", "asked");
    assert!(!asked.closed);
    assert!(asked.shows("leave-question"));
    let stayed = play_to("close-edit", "stayed");
    assert!(!stayed.shows("leave-question"));
    assert_eq!(line_form(&stayed.rt).draft.amount.text, "980.40");
    let played = play("close-edit");
    assert!(played.closed);
    let cents: Vec<i64> = money_lines(&played.saved()).iter().map(|l| l.0).collect();
    assert_eq!(cents, vec![125_075]);
}

#[test]
fn closing_the_window_with_nothing_unsaved_closes_without_asking() {
    let folder = tempfile::tempdir().unwrap();
    let state = State::new(opening::in_folder(folder.path().to_path_buf()));
    let mut rt = app()
        .init(move || state)
        .headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    rt.frame(0.0);
    assert!(close_window(&mut rt));
}

#[test]
fn back_from_a_filled_in_add_form_asks_and_an_empty_one_does_not() {
    let empty = play_to("leave-add", "left-empty");
    assert!(matches!(empty.rt.state.page, Page::Book(_)));
    assert!(!empty.shows("leave-question"));
    let asked = play_to("leave-add", "asked");
    assert!(asked.shows("leave-question"));
    assert!(asked.shows("leave-discard"));
    let stayed = play_to("leave-add", "stayed");
    assert!(matches!(stayed.rt.state.page, Page::Line(_)));
    assert_eq!(line_form(&stayed.rt).draft.payee.text, "Test Plumbing");
    let played = play("leave-add");
    assert!(matches!(played.rt.state.page, Page::Book(_)));
    assert!(money_lines(&played.saved()).is_empty());
}

fn shows_words(rt: &Runtime<State>, words: &str) -> bool {
    rt.elements()
        .into_iter()
        .any(|e| e.text.as_deref() == Some(words))
}

#[test]
fn today_is_read_when_it_is_shown_not_when_the_app_starts() {
    let (mut rt, house) = runtime(Fill::Few);
    rt.update(|s, _| s.clock = || Date::new(2026, 12, 21).ok());
    settle(&mut rt);
    assert!(shows_words(&rt, "MONDAY, DECEMBER 21"));
    rt.update(|s, _| s.clock = || Date::new(2026, 12, 22).ok());
    settle(&mut rt);
    assert!(shows_words(&rt, "TUESDAY, DECEMBER 22"));
    assert!(!shows_words(&rt, "MONDAY, DECEMBER 21"));
    rt.update(|s, _| s.start_line(house.unwrap(), None));
    settle(&mut rt);
    rt.update(|s, _| s.clock = || Date::new(2026, 12, 23).ok());
    settle(&mut rt);
    tap(&mut rt, "today");
    assert_eq!(line_form(&rt).draft.date.text, "12/23/2026");
}

fn scene(name: &str) -> Runtime<State> {
    scene_at(name, (1440.0, 900.0))
}

fn scene_at(name: &str, size: (f32, f32)) -> Runtime<State> {
    let (mut state, _) = practice(Fill::Empty);
    let Some((_, set)) = scenes::ALL.iter().find(|(named, _)| *named == name) else {
        panic!("there is no {name} scene");
    };
    set(&mut state);
    let mut rt = app()
        .init(move || state)
        .headless_runtime(size, Env::new(false, 1.0));
    settle(&mut rt);
    rt
}

fn texts(rt: &Runtime<State>) -> Vec<String> {
    rt.elements().into_iter().filter_map(|e| e.text).collect()
}

#[test]
fn a_payee_whose_net_is_a_credit_gets_no_block_and_no_number() {
    let rt = scene("book-credits");
    assert!(rt.find("payee-block/1").is_some());
    assert!(rt.find("payee-block/2").is_some());
    assert!(rt.find("payee-block/3").is_none());
    assert!(rt.find("payee/3").is_some());
    let shown = texts(&rt);
    assert!(shown.iter().any(|t| t == "Credit $50.00"));
    let odd: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|e| e.path.contains("/who-got-paid/"))
        .filter(|e| matches!(e.text.as_deref(), Some("0%" | "3")))
        .map(|e| (e.path, e.key, e.text))
        .collect();
    assert!(odd.is_empty(), "{odd:?}");
}

#[test]
fn a_payee_with_only_a_refund_is_not_said_to_have_got_all_the_money() {
    let rt = scene("book-credits-materials");
    let said = shown_text(&rt, "single-sentence").unwrap();
    assert!(!said.contains("went to"), "{said}");
    assert!(said.contains("Nothing was paid under Materials"), "{said}");
    assert!(said.contains("Credit $50.00"), "{said}");
    assert!(!texts(&rt).iter().any(|t| t.starts_with("100%")));
}

#[test]
fn a_refund_draws_no_block_beside_the_payments() {
    let rt = scene("book-credits-repairs");
    let said = shown_text(&rt, "single-sentence").unwrap();
    assert!(
        said.contains("$1,840.00 paid, and Credit $150.00 came back"),
        "{said}"
    );
    let elements = rt.elements();
    let strip = elements
        .iter()
        .find(|e| e.key.as_deref() == Some("payee-lines"))
        .map(|e| format!("{}/", e.path))
        .unwrap();
    let blocks = elements
        .iter()
        .filter(|e| {
            e.path
                .strip_prefix(&strip)
                .is_some_and(|rest| !rest.contains('/'))
        })
        .count();
    assert_eq!(blocks, 2);
}

#[test]
fn settings_that_cannot_be_read_are_told_and_the_book_still_opens() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir(folder.path().join("settings.json")).unwrap();
    let state = State::new(opening::in_folder(folder.path().to_path_buf()));
    let mut rt = app()
        .init(move || state)
        .headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    settle(&mut rt);
    assert!(matches!(rt.state.book, Opened::Ready(_)));
    assert!(rt.find("notice").is_some());
    assert!(
        texts(&rt)
            .iter()
            .any(|t| t.starts_with("The order of recent houses could not be read"))
    );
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

#[test]
fn edit_is_offered_only_while_a_heading_is_open() {
    let (mut rt, house) = runtime(Fill::Many);
    let (id, _) = heading_named(&rt, "Materials");
    tap(&mut rt, &words::key("house", house.unwrap()));
    assert!(rt.find("edit-heading").is_none());
    tap(&mut rt, &words::key("heading-card", id));
    assert!(rt.find("edit-heading").is_some());
}

#[test]
fn editing_a_heading_opens_the_form_with_its_name_colour_and_drawing() {
    let (rt, _, id) = editing_materials();
    assert!(matches!(
        heading_form(&rt).target,
        HeadingTarget::Stored { id: opened, .. } if opened == id
    ));
    let (_, stored) = heading_named(&rt, "Materials");
    assert_eq!(heading_form(&rt).draft.name.text, "Materials");
    assert_eq!(heading_form(&rt).draft.colour, stored.colour);
    assert_eq!(heading_form(&rt).draft.drawing, stored.drawing);
    assert!(shows_words(&rt, "Edit this heading"));
}

#[test]
fn a_blank_heading_name_is_refused_when_editing() {
    let (mut rt, _, _) = editing_materials();
    let (_, before) = heading_named(&rt, "Materials");
    rt.update(|s, _| {
        s.text(|draft: &mut HeadingDraft| &mut draft.name)
            .replace_text("   ")
    });
    tap(&mut rt, "save-heading");
    assert!(matches!(rt.state.page, Page::Heading(_)));
    assert!(shows_words(&rt, "Give the heading a name."));
    assert_eq!(heading_named(&rt, "Materials").1, before);
}

#[test]
fn leaving_an_untouched_heading_goes_straight_back_to_it() {
    let (mut rt, house, id) = editing_materials();
    tap(&mut rt, "back");
    assert_eq!(open_book(&rt), (house, Some(id)));
}

#[test]
fn leaving_a_changed_heading_asks_first_and_discarding_keeps_the_old_one() {
    for change in ["colour/pink", "drawing/bulb", "heading-name"] {
        let (mut rt, house, id) = editing_materials();
        let (_, before) = heading_named(&rt, "Materials");
        type_into(&mut rt, change, "x");
        tap(&mut rt, "back");
        assert!(rt.find("leave-question").is_some(), "{change}");
        tap(&mut rt, "leave-stay");
        assert!(rt.find("leave-question").is_none());
        assert_ne!(heading_form(&rt).draft.made().as_ref(), Ok(&before));
        tap(&mut rt, "back");
        tap(&mut rt, "leave-discard");
        assert_eq!(open_book(&rt), (house, Some(id)));
        assert_eq!(heading_named(&rt, "Materials").1, before);
    }
}

#[test]
fn closing_the_window_asks_only_when_the_heading_was_changed() {
    let (mut rt, _, _) = editing_materials();
    assert!(close_window(&mut rt));
    tap(&mut rt, "colour/pink");
    assert!(!close_window(&mut rt));
    assert!(rt.find("leave-question").is_some());
    tap(&mut rt, "leave-discard");
    assert_eq!(rt.shell_request, Some(rune::Shell::Close));
}

#[test]
fn leaving_the_new_heading_page_keeps_the_line_being_written() {
    let (mut rt, house) = runtime(Fill::Many);
    rt.update(|s, _| s.start_line(house.unwrap(), None));
    type_into(&mut rt, "amount", "12.50");
    tap(&mut rt, "new-heading");
    assert!(rt.find("shared-heading").is_none());
    tap(&mut rt, "back");
    assert!(matches!(rt.state.page, Page::Line(_)));
    assert_eq!(line_form(&rt).draft.amount.text, "12.50");
    tap(&mut rt, "new-heading");
    assert!(!close_window(&mut rt));
    assert!(matches!(rt.state.page, Page::Line(_)));
    assert!(rt.find("leave-question").is_some());
}

#[test]
fn the_other_houses_note_shows_only_when_another_house_uses_the_heading() {
    let (mut rt, _) = runtime(Fill::Many);
    let mut uses: Vec<(HouseId, HeadingId)> =
        lines(&rt).iter().map(|l| (l.house, l.heading)).collect();
    uses.sort_unstable();
    uses.dedup();
    let mut seen = [false; 2];
    for &(house, heading) in &uses {
        let others = uses
            .iter()
            .filter(|&&(other, used)| used == heading && other != house)
            .count();
        rt.update(|s, _| s.start_heading_edit(house, heading));
        settle(&mut rt);
        let note = (others > 0).then(|| words::also_in_other_houses(others));
        assert_eq!(shown_text(&rt, "shared-heading-words"), note);
        seen[usize::from(others > 0)] = true;
    }
    assert_eq!(seen, [true, true]);
}

#[test]
fn the_edit_heading_script_changes_the_heading_and_returns_to_it() {
    let opened = play_to("edit-heading", "opened");
    assert_eq!(heading_form(&opened.rt).draft.name.text, "Repairs");
    assert_eq!(
        opened.text("shared-heading-words").as_deref(),
        Some("Also used in 1 other house. It will change there too.")
    );
    assert!(play_to("edit-heading", "asked").shows("leave-question"));
    let played = play("edit-heading");
    let (id, heading) = heading_named(&played.rt, "Plumbing");
    assert_eq!(open_book(&played.rt).1, Some(id));
    assert_eq!(played.text("panel-title").as_deref(), Some("Plumbing"));
    assert_eq!(heading.colour, Colour::Teal);
    assert_eq!(heading.drawing, Drawing::Bank);
    let ledger = played.saved();
    let saved: Vec<_> = ledger.headings().map(|(_, h)| h.clone()).collect();
    assert_eq!(saved, vec![heading]);
}

#[test]
fn a_heading_that_cannot_be_saved_keeps_the_page_and_the_changes() {
    let mut played = play_to("edit-heading", "changed");
    std::fs::remove_dir_all(played._folder.path()).unwrap();
    tap(&mut played.rt, "save-heading");
    assert!(matches!(played.rt.state.page, Page::Heading(_)));
    assert!(problem_shown(&played.rt));
    assert_eq!(heading_form(&played.rt).draft.name.text, "Plumbing");
    assert_eq!(heading_form(&played.rt).draft.colour, Colour::Teal);
    assert_eq!(heading_form(&played.rt).draft.drawing, Drawing::Bank);
    assert_eq!(heading_named(&played.rt, "Repairs").1.name, "Repairs");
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

fn adding_a_line() -> Runtime<State> {
    let (mut rt, house) = runtime(Fill::Tagged);
    rt.update(|s, _| s.start_line(house.unwrap(), None));
    type_into(&mut rt, "amount", "12.50");
    rt
}

fn editing_the_undecided_tag() -> Runtime<State> {
    let mut rt = adding_a_line();
    let id = tag_named(&rt, "Undecided");
    tap(&mut rt, "more-tags");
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

#[test]
fn an_edited_line_opens_with_its_tags_and_saves_changes_to_them() {
    let (mut rt, id) = opened_line("Paint");
    let undecided = tag_named(&rt, "Undecided");
    let study = tag_named(&rt, "Kitchen study");
    let before = stored_line(&rt, id);
    assert_eq!(line_form(&rt).draft.tags, [undecided].into());
    tap(&mut rt, &words::key("tag", undecided));
    tap(&mut rt, &words::key("tag", study));
    tap(&mut rt, "save");
    assert!(matches!(rt.state.page, Page::Lines(_)));
    let tags = [study].into();
    assert_eq!(stored_line(&rt, id), Line { tags, ..before });
}

#[test]
fn a_changed_tag_is_an_unsaved_change_to_the_line() {
    let (mut rt, id) = opened_line("Paint");
    let before = stored_line(&rt, id);
    let study = words::key("tag", tag_named(&rt, "Kitchen study"));
    tap(&mut rt, &study);
    tap(&mut rt, "back");
    assert!(rt.find("leave-question").is_some());
    tap(&mut rt, "leave-stay");
    tap(&mut rt, &study);
    tap(&mut rt, "back");
    assert!(matches!(rt.state.page, Page::Lines(_)));
    assert_eq!(stored_line(&rt, id), before);
}

#[test]
fn every_tag_shows_at_once_when_the_line_has_one_that_would_be_hidden() {
    let rt = adding_a_line();
    assert!(rt.find("more-tags").is_some());
    let last = tag_named(&rt, "Shared");
    assert!(rt.find(&words::key("tag", last)).is_none());
    let (rt, _) = opened_line("Half year");
    assert!(rt.find("more-tags").is_none());
    assert!(rt.find(&words::key("tag", last)).is_some());
}

#[test]
fn the_opened_tag_row_closes_again_unless_that_would_hide_a_chosen_tag() {
    let mut rt = scene_at("find-untouched", (1180.0, 760.0));
    let first = words::key("find-tag", tag_named(&rt, "Undecided"));
    let last = words::key("find-tag", tag_named(&rt, "Shared"));
    let closed = rect(&rt, "find-tags")[3];
    assert!(rt.find("find-fewer-tags").is_none());
    tap(&mut rt, "find-more-tags");
    settle(&mut rt);
    assert!(rt.find("find-more-tags").is_none());
    assert!(rect(&rt, "find-tags")[3] > closed);
    tap(&mut rt, &last);
    assert!(rt.find("find-fewer-tags").is_none());
    assert!(rt.find("find-more-tags").is_none());
    tap(&mut rt, &last);
    tap(&mut rt, &first);
    tap(&mut rt, "find-fewer-tags");
    settle(&mut rt);
    assert!(rt.find("find-more-tags").is_some());
    assert!(rt.find(&last).is_none());
    assert!(rt.find(&first).is_some());
    assert_eq!(rect(&rt, "find-tags")[3], closed);
}

#[test]
fn a_new_tag_goes_on_the_line_and_keeps_everything_typed() {
    let mut rt = adding_a_line();
    type_into(&mut rt, "payee", "Hilltop");
    type_into(&mut rt, "note", "Nails");
    tap(&mut rt, "more-tags");
    tap(&mut rt, "new-tag");
    type_into(&mut rt, "tag-name", " Garage ");
    tap(&mut rt, "save-tag");
    assert!(matches!(rt.state.page, Page::Line(_)));
    let draft = &line_form(&rt).draft;
    assert_eq!(draft.amount.text, "12.50");
    assert_eq!(draft.payee.text, "Hilltop");
    assert_eq!(draft.note.text, "Nails");
    assert_eq!(draft.tags, [tag_named(&rt, "Garage")].into());
}

#[test]
fn a_blank_or_repeated_tag_name_keeps_the_page_and_says_why() {
    let mut rt = adding_a_line();
    tap(&mut rt, "more-tags");
    tap(&mut rt, "new-tag");
    tap(&mut rt, "save-tag");
    assert!(shows_words(&rt, "Give the tag a name."));
    type_into(&mut rt, "tag-name", "UNDECIDED ");
    tap(&mut rt, "save-tag");
    assert!(matches!(rt.state.page, Page::Tag(_)));
    assert!(shows_words(&rt, "You already have a tag with that name."));
    assert_eq!(tag_form(&rt).draft.name.text, "UNDECIDED ");
}

#[test]
fn leaving_a_changed_tag_asks_first_and_discarding_keeps_the_old_one() {
    for change in ["tag-colour/pink", "tag-name"] {
        let mut rt = editing_the_undecided_tag();
        type_into(&mut rt, change, "x");
        tap(&mut rt, "back");
        assert!(rt.find("leave-question").is_some(), "{change}");
        tap(&mut rt, "leave-discard");
        assert!(matches!(rt.state.page, Page::Tags));
        let id = tag_named(&rt, "Undecided");
        let store = rt.state.store().unwrap();
        assert_eq!(store.ledger().tag(id).unwrap().colour, Colour::Yellow);
    }
}

#[test]
fn closing_the_window_from_a_tag_asks_about_the_tag_and_then_the_line() {
    let mut rt = editing_the_undecided_tag();
    tap(&mut rt, "tag-colour/pink");
    assert!(!close_window(&mut rt));
    assert!(matches!(rt.state.page, Page::Tag(_)));
    tap(&mut rt, "leave-discard");
    assert_eq!(rt.shell_request, None);
    assert!(matches!(rt.state.page, Page::Line(_)));
    assert_eq!(line_form(&rt).draft.amount.text, "12.50");
    assert!(rt.find("leave-question").is_some());
    tap(&mut rt, "leave-discard");
    assert_eq!(rt.shell_request, Some(rune::Shell::Close));
}

#[test]
fn deleting_a_tag_asks_with_its_count_and_takes_it_off_the_line_being_written() {
    let mut rt = adding_a_line();
    let id = tag_named(&rt, "Undecided");
    tap(&mut rt, &words::key("tag", id));
    tap(&mut rt, "more-tags");
    tap(&mut rt, "edit-tags");
    tap(&mut rt, &words::key("edit-tag", id));
    let tagged = lines(&rt).iter().filter(|l| l.tags.contains(&id)).count();
    let before = lines(&rt).len();
    tap(&mut rt, "delete-tag");
    assert_eq!(
        shown_text(&rt, "delete-question-words"),
        Some(words::delete_tag_question("Undecided", tagged))
    );
    tap(&mut rt, "delete-keep");
    assert!(matches!(
        tag_form(&rt).target,
        TagTarget::Stored(opened) if opened == id
    ));
    tap(&mut rt, "delete-tag");
    tap(&mut rt, "delete-confirm");
    assert!(matches!(rt.state.page, Page::Tags));
    assert_eq!(lines(&rt).len(), before);
    assert!(lines(&rt).iter().all(|l| !l.tags.contains(&id)));
    tap(&mut rt, "back");
    assert!(line_form(&rt).draft.tags.is_empty());
    assert_eq!(line_form(&rt).draft.amount.text, "12.50");
}

#[test]
fn the_deleted_message_covers_no_words_and_goes_when_save_is_pressed() {
    let mut rt = adding_a_line();
    let store = rt.state.store().unwrap();
    let tags: Vec<_> = store.ledger().tags().map(|(id, _)| id).collect();
    for tag in tags {
        rt.update(move |s, _| {
            s.show_tags();
            s.start_tag_edit(tag);
            s.delete_tag();
        });
        settle(&mut rt);
        let [x, y, w, h] = rect(&rt, "done");
        for found in rt.elements() {
            let [left, top, wide, tall] = found.rect;
            let apart = left >= x + w || left + wide <= x || top >= y + h || top + tall <= y;
            let inside = left >= x && left + wide <= x + w && top >= y && top + tall <= y + h;
            assert!(found.text.is_none() || apart || inside, "{:?}", found.text);
        }
    }
    assert!(matches!(rt.state.page, Page::Line(_)));
    tap(&mut rt, "save");
    assert!(matches!(rt.state.page, Page::Line(_)));
    assert!(rt.find("done").is_none());
}

#[test]
fn the_deleted_message_does_not_follow_him_to_the_new_heading_page() {
    let mut rt = adding_a_line();
    let store = rt.state.store().unwrap();
    let tags: Vec<_> = store.ledger().tags().map(|(id, _)| id).collect();
    rt.update(|s, _| {
        for tag in tags {
            s.show_tags();
            s.start_tag_edit(tag);
            s.delete_tag();
        }
    });
    settle(&mut rt);
    assert!(matches!(rt.state.page, Page::Line(_)));
    assert!(rt.find("done").is_some());
    tap(&mut rt, "new-heading");
    assert!(matches!(rt.state.page, Page::Heading(_)));
    assert!(rt.find("done").is_none());
}

#[test]
fn every_move_to_another_page_leaves_the_messages_behind() {
    let mut rt = adding_a_line();
    let house = line_form(&rt).draft.house;
    let (line, _) = line_with_note(&rt, "Caulk");
    let (heading, _) = heading_named(&rt, "Materials");
    let tag = tag_named(&rt, "Undecided");
    let from = Back::Lines { house };
    let moves: [&dyn Fn(&mut State); 14] = [
        &|s| s.show_tags(),
        &|s| s.start_tag_edit(tag),
        &|s| s.leave(),
        &|s| s.leave(),
        &|s| s.start_tag(),
        &|s| s.leave(),
        &|s| s.start_heading(),
        &|s| assert!(s.ask_before_closing()),
        &|s| s.show_lines(house),
        &|s| s.start_edit(line, from),
        &|s| s.start_heading_edit(house, heading),
        &|s| s.show_houses(),
        &|s| s.start_house(),
        &|s| s.show_book(house, None),
    ];
    for (at, go) in moves.into_iter().enumerate() {
        let before = std::mem::discriminant(&rt.state.page);
        rt.state.message = Some(Message::Done("Deleted.".to_owned()));
        go(&mut rt.state);
        let after = std::mem::discriminant(&rt.state.page);
        assert_ne!(after, before, "move {at}");
        assert_eq!(rt.state.message, None, "move {at}");
    }
}

#[test]
fn opening_a_heading_or_a_tag_that_is_gone_does_not_speak_of_saving() {
    let mut rt = adding_a_line();
    let house = line_form(&rt).draft.house;
    let heading: HeadingId = serde_json::from_str("999999").unwrap();
    rt.update(|s, _| s.start_heading_edit(house, heading));
    settle(&mut rt);
    worded(
        &rt,
        "That heading is not in the book any more, so nothing was changed.",
    );
    let tag: TagId = serde_json::from_str("999999").unwrap();
    rt.update(|s, _| s.start_tag_edit(tag));
    settle(&mut rt);
    worded(
        &rt,
        "That tag is not in the book any more, so nothing was changed.",
    );
}

#[test]
fn rows_say_the_names_of_their_tags() {
    let (mut rt, _) = runtime(Fill::Tagged);
    let (id, house) = line_with_note(&rt, "Caulk");
    let pages: [fn(&mut State, HouseId); 2] =
        [State::show_lines, |s, house| s.show_book(house, None)];
    for show in pages {
        rt.update(|s, _| show(s, house));
        settle(&mut rt);
        let key = Some(words::key("line", id));
        let elements = rt.elements();
        let row = elements.iter().find(|e| e.key == key).unwrap();
        assert_eq!(
            row.label.as_deref(),
            Some("Corner Hardware, $98.65, Undecided, Kitchen study")
        );
    }
}

fn reveal(rt: &mut Runtime<State>, id: LineId) {
    rt.update(|s, _| match &mut s.page {
        Page::Book(page) => page.reveal = Some(id),
        Page::Lines(page) => page.reveal = Some(id),
        _ => panic!("this page shows no lines"),
    });
    settle(rt);
}

fn whole_tags_of_shingles(name: &str, size: (f32, f32), px: f32) -> usize {
    let mut rt = scene_at(name, size);
    let id = line_with_note(&rt, "Shingles").0;
    reveal(&mut rt, id);
    settle(&mut rt);
    let [x, y, w, h] = rect(&rt, &words::key("line", id));
    let inside: Vec<_> = rt
        .elements()
        .into_iter()
        .filter(|e| e.rect[1] >= y && e.rect[1] + e.rect[3] <= y + h)
        .filter(|e| e.rect[0] >= x && e.rect[0] + e.rect[2] <= x + w)
        .collect();
    let line = stored_line(&rt, id);
    let ledger = rt.state.store().unwrap().ledger();
    let shown = line
        .tags
        .iter()
        .filter_map(|tag| ledger.tag(*tag))
        .filter_map(|tag| {
            let mark = inside
                .iter()
                .find(|e| e.text.as_deref() == Some(&tag.name))?;
            let (whole, _) = rune::text::measure(&tag.name, &[], look::tag_text(px), None);
            assert!(mark.rect[2] + 0.5 >= whole, "{} is cut", tag.name);
            Some(())
        })
        .count();
    let hidden = inside
        .iter()
        .find(|e| e.key.as_deref() == Some("tags-hidden"))
        .and_then(|e| e.text.clone());
    assert_eq!(hidden, Some(format!("+{}", line.tags.len() - shown)));
    shown
}

#[test]
fn a_row_shows_the_tags_that_fit_whole_and_counts_the_rest() {
    for (scene, px) in [("tagged-lines", 15.0), ("tagged-book", 13.0)] {
        let small = whole_tags_of_shingles(scene, (1180.0, 760.0), px);
        let large = whole_tags_of_shingles(scene, (1440.0, 900.0), px);
        assert!(small >= 1);
        assert!(large > small);
    }
}

#[test]
fn a_note_of_several_lines_stays_inside_its_row_and_whole_in_the_form() {
    let (mut rt, id) = opened_line("Paint");
    let house = stored_line(&rt, id).house;
    rt.update(|s, _| {
        s.edit(|line: &mut LineDraft| {
            line.note
                .replace_text("First coat\nSecond coat\n\nThird coat")
        })
    });
    tap(&mut rt, "save");
    let pages: [fn(&mut State, HouseId); 2] =
        [State::show_lines, |s, house| s.show_book(house, None)];
    for show in pages {
        rt.update(|s, _| show(s, house));
        reveal(&mut rt, id);
        let [_, top, _, h] = rect(&rt, &words::key("line", id));
        let [_, note_top, _, note_h] = worded(&rt, "First coat Second coat Third coat");
        assert!(note_top >= top && note_top + note_h <= top + h);
    }
    tap(&mut rt, &words::key("line", id));
    assert_eq!(
        line_form(&rt).draft.note.text,
        "First coat\nSecond coat\n\nThird coat"
    );
}

#[test]
fn the_tag_line_script_tags_two_lines_and_renames_the_tag() {
    let tagged = play_to("tag-line", "tagged");
    assert_eq!(line_form(&tagged.rt).draft.tags.len(), 1);
    let ledger = play("tag-line").saved();
    let tags: Vec<_> = ledger.tags().map(|(id, tag)| (id, tag.clone())).collect();
    let [(id, tag)] = &tags[..] else {
        panic!("the script makes one tag, not {tags:?}");
    };
    assert_eq!(tag.name, "Ask first");
    assert_eq!(tag.colour, Colour::Pink);
    let lines = money_lines(&ledger);
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|(_, line)| line.tags == [*id].into()));
}

#[test]
fn work_on_tags_that_cannot_be_saved_stays_on_the_page() {
    let mut played = play_to("tag-line", "tag");
    std::fs::remove_dir_all(played._folder.path()).unwrap();
    tap(&mut played.rt, "save-tag");
    assert!(matches!(played.rt.state.page, Page::Tag(_)));
    assert!(problem_shown(&played.rt));
    assert_eq!(tag_form(&played.rt).draft.name.text, "Undecided");
    let mut played = play_to("tag-line", "tagged");
    std::fs::remove_dir_all(played._folder.path()).unwrap();
    tap(&mut played.rt, "save");
    assert!(matches!(played.rt.state.page, Page::Line(_)));
    assert!(problem_shown(&played.rt));
    assert_eq!(line_form(&played.rt).draft.tags.len(), 1);
}

fn every_line_of(fill: Fill) -> (Runtime<State>, HouseId) {
    let (mut rt, house) = runtime(fill);
    let house = house.unwrap();
    rt.update(|s, _| {
        s.open_house(house);
        s.show_lines(house);
    });
    settle(&mut rt);
    (rt, house)
}

fn rows_shown(rt: &Runtime<State>) -> BTreeSet<String> {
    rt.elements()
        .into_iter()
        .filter_map(|e| e.key)
        .filter(|key| key.starts_with("line/"))
        .collect()
}

fn rows_where(
    rt: &Runtime<State>,
    house: HouseId,
    wanted: impl Fn(&Line) -> bool,
) -> BTreeSet<String> {
    let store = rt.state.store().unwrap();
    store
        .ledger()
        .lines(&Filter::house(house))
        .filter(|(_, line)| wanted(line))
        .map(|(id, _)| words::key("line", id))
        .collect()
}

fn total_of_rows(rt: &Runtime<State>, rows: &BTreeSet<String>) -> String {
    let store = rt.state.store().unwrap();
    let cents = store
        .ledger()
        .lines(&Filter::default())
        .filter(|(id, _)| rows.contains(&words::key("line", *id)))
        .filter_map(|(_, line)| match line.amount {
            Amount::Money(money) => Some(money.cents()),
            Amount::Miles(_) => None,
        })
        .sum();
    Money::from_cents(cents).unwrap().to_string()
}

fn miles_of_rows(rt: &Runtime<State>, rows: &BTreeSet<String>) -> Miles {
    let store = rt.state.store().unwrap();
    store
        .ledger()
        .lines(&Filter::default())
        .filter(|(id, _)| rows.contains(&words::key("line", *id)))
        .filter_map(|(_, line)| match line.amount {
            Amount::Money(_) => None,
            Amount::Miles(miles) => Some(miles),
        })
        .sum()
}

fn scrolled_to(rt: &Runtime<State>) -> f32 {
    rect(rt, "every-line")[1] - rect(rt, "rows")[1]
}

#[test]
fn typing_in_the_search_finds_a_line_by_anything_it_shows() {
    let (mut rt, house) = every_line_of(Fill::Full);
    let all = rows_shown(&rt);
    assert_eq!(all.len(), 300);
    let wanted = rows_where(&rt, house, |l| {
        l.payee == "Harbor Lumber" && l.amount.to_string() == "$1,329.50"
    });
    assert_eq!(wanted.len(), 1);
    for typed in [
        "harbor LUMBER",
        "boards deck",
        "purchase",
        "undecided",
        "1329.50",
        "1,329.50",
        "$1,329.50",
        "3/15/2026",
        "3/15 harbor 1329 deck",
    ] {
        type_into(&mut rt, "find-words", typed);
        let found = rows_shown(&rt);
        assert!(found.is_superset(&wanted), "{typed} does not find the line");
        assert!(found.len() < all.len(), "{typed} finds everything");
        tap(&mut rt, "clear-words");
        assert_eq!(rows_shown(&rt), all);
    }
    let joes = rows_where(&rt, house, |l| l.note.starts_with("Joe\u{2019}s"));
    for typed in ["joe's", "JOE\u{2019}S"] {
        type_into(&mut rt, "find-words", typed);
        assert_eq!(rows_shown(&rt), joes);
        tap(&mut rt, "clear-words");
    }
}

#[test]
fn the_search_narrows_with_every_letter_typed() {
    let (mut rt, _) = every_line_of(Fill::Full);
    tap(&mut rt, "find-words");
    let mut before = rows_shown(&rt);
    let every = before.len();
    for letter in "birch tile".chars() {
        press(&mut rt, Key::Text(letter.to_string()));
        let now = rows_shown(&rt);
        assert!(now.is_subset(&before));
        before = now;
    }
    assert!(!before.is_empty() && before.len() < every);
}

#[test]
fn the_total_and_its_label_are_those_of_the_lines_shown() {
    let (mut rt, house) = every_line_of(Fill::Full);
    let basis = shown_text(&rt, "shown-total").unwrap();
    let every = rows_shown(&rt);
    assert_eq!(basis, format!("Total Basis {}", total_of_rows(&rt, &every)));
    let undecided = tag_named(&rt, "Undecided");
    let study = tag_named(&rt, "Kitchen study");
    let has = |tag: TagId| move |l: &Line| l.tags.contains(&tag);
    let mut check = |press: &str, rows: BTreeSet<String>, said: &str| {
        tap(&mut rt, press);
        assert_eq!(rows_shown(&rt), rows, "after {press}");
        assert_eq!(
            shown_text(&rt, "shown-total").unwrap(),
            format!(
                "Total of these {} lines {}",
                rows.len(),
                total_of_rows(&rt, &rows)
            )
        );
        assert_eq!(
            shown_text(&rt, "shown-lines").unwrap(),
            words::with_miles(
                format!("Showing {} of 300 lines {said}", rows.len()),
                miles_of_rows(&rt, &rows)
            )
        );
    };
    let (base, _) = every_line_of(Fill::Full);
    check(
        &words::key("find-tag", undecided),
        rows_where(&base, house, has(undecided)),
        "with Undecided",
    );
    check(
        &words::key("find-tag", study),
        rows_where(&base, house, |l| has(undecided)(l) || has(study)(l)),
        "with Undecided or Kitchen study",
    );
    check(
        "find-both",
        rows_where(&base, house, |l| has(undecided)(l) && has(study)(l)),
        "with Undecided and Kitchen study",
    );
    check(
        &words::key("find-without", study),
        rows_where(&base, house, |l| has(undecided)(l) && !has(study)(l)),
        "with Undecided, but without Kitchen study",
    );
    check(
        &words::key("find-without", undecided),
        rows_where(&base, house, |l| !has(undecided)(l) && !has(study)(l)),
        "without Undecided or Kitchen study",
    );
    check(
        "find-untagged",
        rows_where(&base, house, |l| l.tags.is_empty()),
        "with no tags",
    );
    tap(&mut rt, "show-all");
    assert_eq!(rows_shown(&rt), every);
    assert_eq!(shown_text(&rt, "shown-total").unwrap(), basis);
}

#[test]
fn miles_among_the_lines_shown_are_said_to_be_kept_apart() {
    let (mut rt, _) = every_line_of(Fill::Full);
    assert_eq!(
        shown_text(&rt, "shown-lines").unwrap(),
        "300 lines · 58.7 mi kept apart"
    );
    type_into(&mut rt, "find-words", "18.4 mi");
    assert_eq!(
        shown_text(&rt, "shown-total").unwrap(),
        "Total of this 1 line $0.00"
    );
    assert_eq!(
        shown_text(&rt, "shown-lines").unwrap(),
        "Showing 1 of 300 lines that say \u{201c}18.4 mi\u{201d} · 18.4 mi kept apart"
    );
    worded(&rt, "1 line · 18.4 mi kept apart");
    tap(&mut rt, "clear-words");
    type_into(&mut rt, "find-words", "harbor");
    assert!(!rows_shown(&rt).is_empty());
    assert!(!texts(&rt).iter().any(|said| said.contains("kept apart")));
}

#[test]
fn headings_with_no_lines_shown_are_left_out() {
    let (mut rt, _) = every_line_of(Fill::Full);
    let bands = |rt: &Runtime<State>| {
        rt.elements()
            .into_iter()
            .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("band/")))
            .count()
    };
    let every = bands(&rt);
    type_into(&mut rt, "find-words", "materials");
    assert!(every > 1);
    assert_eq!(bands(&rt), 1);
}

#[test]
fn the_heading_of_the_lines_on_screen_stays_in_view() {
    let (mut rt, _) = every_line_of(Fill::Full);
    let materials = words::key("band", heading_named(&rt, "Materials").0);
    let [x, y, w, h] = rect(&rt, "every-line");
    rt.wheel(x + w / 2.0, y + h / 2.0, -4_300.0);
    settle(&mut rt);
    assert!((rect(&rt, &materials)[1] - y).abs() < 1.0);
}

#[test]
fn nothing_found_says_so_and_offers_every_line() {
    let (mut rt, _) = every_line_of(Fill::Full);
    type_into(&mut rt, "find-words", "marble fountain");
    assert!(rows_shown(&rt).is_empty());
    assert!(rt.find("nothing-found").is_some());
    tap(&mut rt, "show-all");
    assert!(rt.find("nothing-found").is_none());
    assert_eq!(rows_shown(&rt).len(), 300);
}

#[test]
fn highlighting_marks_and_unmarks_lines_without_opening_them() {
    let (mut rt, house) = every_line_of(Fill::Full);
    let undecided = tag_named(&rt, "Undecided");
    type_into(&mut rt, "find-words", "primer");
    tap(&mut rt, &words::key("find-tag", undecided));
    let rows = rows_shown(&rt);
    let ids: Vec<LineId> = rt
        .state
        .store()
        .unwrap()
        .ledger()
        .lines(&Filter::house(house))
        .map(|(id, _)| id)
        .filter(|id| rows.contains(&words::key("line", *id)))
        .take(2)
        .collect();
    tap(&mut rt, "highlight");
    tap(&mut rt, &words::key("highlight-with", undecided));
    assert_eq!(
        shown_text(&rt, "highlighting-tag").unwrap(),
        "Highlighting: Undecided"
    );
    for id in &ids {
        let [_, before, _, _] = rect(&rt, &words::key("line", *id));
        tap(&mut rt, &words::key("line", *id));
        assert!(matches!(rt.state.page, Page::Lines(_)));
        assert!(!stored_line(&rt, *id).tags.contains(&undecided));
        assert_eq!(rows_shown(&rt), rows);
        assert!((rect(&rt, &words::key("line", *id))[1] - before).abs() < 1.0);
    }
    assert!(
        shown_text(&rt, "shown-lines")
            .unwrap()
            .ends_with("and the ones you just pressed")
    );
    tap(&mut rt, &words::key("line", ids[0]));
    assert!(stored_line(&rt, ids[0]).tags.contains(&undecided));
    tap(&mut rt, "highlight-done");
    let left = rows_shown(&rt);
    assert_eq!(left.len(), rows.len() - 1);
    assert!(!left.contains(&words::key("line", ids[1])));
    tap(&mut rt, &words::key("line", ids[0]));
    assert!(matches!(rt.state.page, Page::Line(_)));
}

#[test]
fn a_mark_that_cannot_be_saved_is_noticed_and_not_shown() {
    let mut played = play_to("mark-lines", "ready");
    let rows = rows_shown(&played.rt);
    std::fs::remove_dir_all(played._folder.path()).unwrap();
    for row in &rows {
        tap(&mut played.rt, row);
        assert!(problem_shown(&played.rt));
        assert!(lines(&played.rt).iter().all(|line| line.tags.is_empty()));
        let elements = played.rt.elements();
        let shown = elements.iter().find(|e| e.key.as_ref() == Some(row));
        assert!(!shown.unwrap().label.as_ref().unwrap().contains("Undecided"));
    }
}

#[test]
fn a_tag_can_be_made_from_the_list_and_used_at_once() {
    let (mut rt, house) = every_line_of(Fill::Many);
    assert!(rt.find("find-tags").is_none());
    type_into(&mut rt, "find-words", "a");
    let rows = rows_shown(&rt);
    tap(&mut rt, "highlight");
    tap(&mut rt, "back");
    assert_eq!(listed_house(&rt), house);
    assert_eq!(rows_shown(&rt), rows);
    tap(&mut rt, "highlight");
    type_into(&mut rt, "tag-name", "Undecided");
    tap(&mut rt, "save-tag");
    assert_eq!(rows_shown(&rt), rows);
    let made = tag_named(&rt, "Undecided");
    let row = rows.first().unwrap();
    tap(&mut rt, row);
    assert_eq!(
        rows_where(&rt, house, |l| l.tags.contains(&made)),
        [row.clone()].into()
    );
}

#[test]
fn a_line_opened_from_a_filtered_list_goes_back_to_the_same_place() {
    let leave: [fn(&mut Runtime<State>); 4] = [
        |rt| tap(rt, "back"),
        |rt| {
            type_into(rt, "note", " again");
            tap(rt, "save");
        },
        |rt| {
            tap(rt, "delete-line");
            tap(rt, "delete-confirm");
        },
        |rt| {
            let houses = rt.state.store().unwrap().ledger().houses();
            let (cedar, _) = houses
                .into_iter()
                .find(|(_, house)| house.name == "203 Cedar Court")
                .unwrap();
            tap(rt, &words::key("house-pick", cedar));
            tap(rt, "save");
            let done = shown_text(rt, "done-words").unwrap();
            assert!(done.ends_with("is now in 203 Cedar Court."), "{done}");
        },
    ];
    for (at, leave) in leave.into_iter().enumerate() {
        let (mut rt, _) = every_line_of(Fill::Full);
        let undecided = tag_named(&rt, "Undecided");
        type_into(&mut rt, "find-words", "materials");
        tap(&mut rt, &words::key("find-tag", undecided));
        let [x, y, w, h] = rect(&rt, "every-line");
        rt.wheel(x + w / 2.0, y + h / 2.0, -1_500.0);
        settle(&mut rt);
        let place = scrolled_to(&rt);
        assert!(place > 1_000.0);
        let rows = rows_shown(&rt);
        let row = rows
            .iter()
            .find(|key| {
                let [_, top, _, tall] = rect(&rt, key);
                top > y + 150.0 && top + tall < y + h - 100.0
            })
            .unwrap();
        tap(&mut rt, row);
        assert!(matches!(rt.state.page, Page::Line(_)));
        leave(&mut rt);
        settle(&mut rt);
        assert_eq!(rt.state.find.search.text, "materials");
        assert!((scrolled_to(&rt) - place).abs() < 1.0);
        let left = rows_shown(&rt);
        assert_eq!(left.len(), rows.len() - usize::from(at >= 2));
        assert!(left.is_subset(&rows));
    }
}

#[test]
fn leaving_the_house_clears_its_search_and_tags() {
    let (mut rt, house) = every_line_of(Fill::Full);
    let undecided = tag_named(&rt, "Undecided");
    type_into(&mut rt, "find-words", "tile");
    tap(&mut rt, &words::key("find-tag", undecided));
    assert!(rows_shown(&rt).len() < 300);
    tap(&mut rt, "back");
    tap(&mut rt, "back");
    assert!(matches!(rt.state.page, Page::Houses));
    tap(&mut rt, &words::key("house", house));
    tap(&mut rt, "every-line");
    assert_eq!(rows_shown(&rt).len(), 300);
    assert!(rt.find("show-all").is_none());
}

#[test]
fn the_find_lines_script_searches_filters_and_clears() {
    let at = |mark| play_to("find-lines", mark).text("shown-total").unwrap();
    assert_eq!(at("all"), "Total Basis $1,296.75");
    assert_eq!(at("searched"), "Total of this 1 line $12.25");
    assert_eq!(at("by-tag"), "Total of this 1 line $1,284.50");
    assert_eq!(at("without-tag"), "Total of this 1 line $12.25");
    assert_eq!(at("end"), "Total Basis $1,296.75");
}

#[test]
fn the_mark_lines_script_marks_three_lines_and_unmarks_one() {
    let tagged = |mark| {
        let ledger = play_to("mark-lines", mark).saved();
        money_lines(&ledger)
            .into_iter()
            .filter(|(_, line)| !line.tags.is_empty())
            .map(|(_, line)| line.payee)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        tagged("marked"),
        ["Corner Hardware", "Test Plumbing", "Sample Paint"]
    );
    assert_eq!(tagged("unmarked"), ["Corner Hardware", "Sample Paint"]);
    assert!(play("mark-lines").shows("highlight"));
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

fn click_across(rt: &mut Runtime<State>, key: &str, part: f32) {
    let [x, y, w, h] = rect(rt, key);
    let (x, y) = (x + w * part, y + h / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_move(x + 1.0, y);
    rt.pointer_up(x + 1.0, y);
    settle(rt);
    rt.frame(1.0);
}

fn money(cents: i64) -> Amount {
    Amount::Money(Money::from_cents(cents).unwrap())
}

#[test]
fn typing_as_soon_as_a_line_opens_replaces_its_amount() {
    let (mut rt, id) = opened_line("Paint");
    type_words(&mut rt, "48500");
    assert_eq!(line_form(&rt).draft.amount.text, "48500");
    tap(&mut rt, "save");
    assert_eq!(stored_line(&rt, id).amount, money(4_850_000));
}

#[test]
fn typing_after_one_click_anywhere_in_the_amount_replaces_it() {
    for part in [0.01, 0.1, 0.2, 0.4, 0.5, 0.9] {
        let (mut rt, id) = opened_line("Paint");
        click_across(&mut rt, "amount", part);
        type_words(&mut rt, "48500");
        assert_eq!(
            line_form(&rt).draft.amount.text,
            "48500",
            "clicked at {part}"
        );
        tap(&mut rt, "save");
        assert_eq!(stored_line(&rt, id).amount, money(4_850_000));
    }
}

#[test]
fn a_second_click_in_the_amount_changes_one_digit() {
    let (mut rt, _) = opened_line("Paint");
    let before = line_form(&rt).draft.amount.text.clone();
    click_across(&mut rt, "amount", 0.01);
    click_across(&mut rt, "amount", 0.01);
    press(&mut rt, Key::Delete);
    type_words(&mut rt, "9");
    assert_eq!(
        line_form(&rt).draft.amount.text,
        format!("9{}", &before[1..])
    );
}

#[test]
fn an_arrow_key_after_opening_a_line_changes_one_digit() {
    for clicks in [0, 1] {
        let (mut rt, _) = opened_line("Paint");
        let before = line_form(&rt).draft.amount.text.clone();
        for _ in 0..clicks {
            click_across(&mut rt, "amount", 0.5);
        }
        press(&mut rt, Key::Left);
        type_words(&mut rt, "9");
        assert_eq!(line_form(&rt).draft.amount.text, format!("9{before}"));
    }
}

#[test]
fn coming_back_to_the_amount_from_another_box_replaces_it() {
    let (mut rt, _) = opened_line("Paint");
    tap(&mut rt, "payee");
    click_across(&mut rt, "amount", 0.1);
    type_words(&mut rt, "48500");
    assert_eq!(line_form(&rt).draft.amount.text, "48500");
    tap(&mut rt, "payee");
    rt.update(|_, tx| tx.focus("amount", true));
    settle(&mut rt);
    type_words(&mut rt, "49000");
    assert_eq!(line_form(&rt).draft.amount.text, "49000");
}

#[test]
fn a_pause_while_typing_an_amount_keeps_what_is_typed() {
    let (mut rt, _) = opened_line("Paint");
    click_across(&mut rt, "amount", 0.5);
    type_words(&mut rt, "485");
    rt.frame(5.0);
    type_words(&mut rt, "00");
    assert_eq!(line_form(&rt).draft.amount.text, "48500");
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

#[test]
fn what_is_wrong_with_a_line_never_runs_under_the_save_button() {
    for (key, typed, says) in [
        ("amount", "1.234", "Use at most two numbers after the dot."),
        ("amount", "ten", "Type the amount as a number, like 125.50."),
        (
            "date",
            "1/2/0202",
            "That year is too early. Check it, like 12/20/2026.",
        ),
    ] {
        let (mut rt, _) = opened_line("Paint");
        rt.update(|s, _| s.edit(|line: &mut LineDraft| line.date.replace_text("")));
        type_into(&mut rt, key, typed);
        tap(&mut rt, "save");
        let [x, y, w, h] = worded(&rt, says);
        let [save, _, _, _] = rect(&rt, "save");
        let [left, top, _, tall] = rect(&rt, "sheet");
        assert!(x >= left && x + w <= save, "{says} ends at {}", x + w);
        assert!(y >= top && y + h <= top + tall, "{says} leaves the card");
    }
}

#[test]
fn a_new_line_starts_with_the_heading_open_in_the_book() {
    let (mut rt, house) = runtime(Fill::Few);
    let house = house.unwrap();
    let heading = first_heading(&rt);
    tap(&mut rt, &words::key("house", house));
    tap(&mut rt, &words::key("heading-card", heading));
    tap(&mut rt, "add-line");
    assert_eq!(line_form(&rt).draft.heading, Some(heading));
    tap(&mut rt, "back");
    assert!(matches!(rt.state.page, Page::Book(_)));
}

#[test]
fn a_new_line_starts_with_the_heading_of_the_last_line_added_to_that_house() {
    let (mut rt, house) = runtime(Fill::Few);
    let house = house.unwrap();
    let heading = first_heading(&rt);
    tap(&mut rt, &words::key("house", house));
    tap(&mut rt, "add-line");
    assert_eq!(line_form(&rt).draft.heading, None);
    type_words(&mut rt, "12");
    tap(&mut rt, &words::key("pick", heading));
    tap(&mut rt, "save");
    rt.update(|s, _| s.show_book(house, None));
    settle(&mut rt);
    tap(&mut rt, "add-line");
    assert_eq!(line_form(&rt).draft.heading, Some(heading));
    tap(&mut rt, "back");
    assert!(matches!(rt.state.page, Page::Book(_)));
    rt.update(|s, _| {
        s.start_house();
        s.text(|draft: &mut HouseDraft| &mut draft.name)
            .replace_text("8 Sample Lane");
        s.save_house();
    });
    settle(&mut rt);
    tap(&mut rt, "add-first-line");
    assert_eq!(line_form(&rt).draft.heading, None);
}

#[test]
fn changing_a_remembered_heading_counts_as_typed_and_is_saved() {
    let (mut rt, house) = runtime(Fill::Few);
    let house = house.unwrap();
    let first = first_heading(&rt);
    let Some(second) = rt
        .state
        .store()
        .and_then(|s| s.ledger().headings().nth(1).map(|(id, _)| id))
    else {
        panic!("the practice book has one heading");
    };
    rt.update(|s, _| {
        s.show_book(house, Some(first));
        s.start_line(house, Some(first));
    });
    settle(&mut rt);
    tap(&mut rt, &words::key("pick", second));
    tap(&mut rt, "back");
    assert!(rt.find("leave-question").is_some());
    tap(&mut rt, "leave-stay");
    type_into(&mut rt, "amount", "77.01");
    tap(&mut rt, "save");
    let saved = lines(&rt);
    let added = saved.iter().find(|l| l.amount == money(7_701)).unwrap();
    assert_eq!(added.heading, second);
}

#[test]
fn enter_in_the_amount_payee_or_date_saves_the_line_once() {
    for key in ["amount", "payee", "date"] {
        let mut rt = adding_a_line();
        let before = lines(&rt).len();
        let heading = first_heading(&rt);
        tap(&mut rt, &words::key("pick", heading));
        tap(&mut rt, key);
        press(&mut rt, Key::Enter);
        press(&mut rt, Key::Enter);
        settle(&mut rt);
        assert!(matches!(rt.state.page, Page::Book(_)), "{key}");
        let saved = lines(&rt);
        assert_eq!(saved.len(), before + 1, "{key}");
        assert!(saved.iter().any(|l| l.amount == money(1_250)), "{key}");
    }
}

#[test]
fn enter_on_an_incomplete_line_says_what_is_missing_and_saves_nothing() {
    for key in ["amount", "payee", "date"] {
        let mut rt = adding_a_line();
        let before = lines(&rt).len();
        tap(&mut rt, key);
        press(&mut rt, Key::Enter);
        settle(&mut rt);
        assert!(shows_words(&rt, "Pick a heading."), "{key}");
        assert_eq!(lines(&rt).len(), before, "{key}");
    }
}

#[test]
fn enter_in_the_note_adds_a_line_to_it() {
    let (mut rt, id) = opened_line("Paint");
    tap(&mut rt, "note");
    press(&mut rt, Key::End);
    press(&mut rt, Key::Enter);
    type_words(&mut rt, "Two coats");
    assert!(matches!(rt.state.page, Page::Line(_)));
    tap(&mut rt, "save");
    assert_eq!(stored_line(&rt, id).note, "Paint\nTwo coats");
}

#[test]
fn a_payee_is_suggested_whichever_apostrophe_is_typed() {
    for (kept, typed) in [
        ("Joe\u{2019}s Sample Shop", "joe's"),
        ("Joe's Sample Shop", "JOE\u{2019}S"),
    ] {
        let mut rt = adding_a_line();
        let heading = first_heading(&rt);
        tap(&mut rt, &words::key("pick", heading));
        type_into(&mut rt, "payee", kept);
        tap(&mut rt, "save");
        tap(&mut rt, "add-line");
        type_into(&mut rt, "payee", typed);
        assert!(shows_words(&rt, kept), "{typed} does not suggest {kept}");
        assert!(rt.find("payee/1").is_none());
        tap(&mut rt, "payee/0");
        assert_eq!(line_form(&rt).draft.payee.text, kept);
    }
}

#[test]
fn save_is_in_reach_on_every_line_form_in_the_smallest_window() {
    let mut forms = 0;
    for (name, _) in scenes::ALL {
        let rt = scene_at(name, (1180.0, 760.0));
        if !matches!(rt.state.page, Page::Line(_)) {
            continue;
        }
        forms += 1;
        let [_, top, _, h] = rect(&rt, "save");
        assert!(top + h <= 760.0, "{name}: save ends at {}", top + h);
        let [_, fields_top, _, fields_h] = rect(&rt, "fields");
        assert!(fields_top + fields_h <= top, "{name}: save covers fields");
        assert!(fields_h >= 200.0, "{name}: {fields_h} left for the fields");
    }
    assert!(forms > 10);
}

#[test]
fn save_and_what_is_wrong_are_in_reach_on_every_heading_form_in_the_smallest_window() {
    let mut nameless = 0;
    for (name, _) in scenes::ALL {
        let mut rt = scene_at(name, (1180.0, 760.0));
        if !matches!(rt.state.page, Page::Heading(_)) {
            continue;
        }
        let [_, top, _, h] = rect(&rt, "save-heading");
        assert!(top + h <= 760.0, "{name}: save ends at {}", top + h);
        if heading_form(&rt).draft.name.text.trim().is_empty() {
            nameless += 1;
            tap(&mut rt, "save-heading");
            let [_, says, _, tall] = worded(&rt, "Give the heading a name.");
            assert!(says + tall <= 760.0, "{name}: message at {says}");
        }
        tap(&mut rt, "drawing/bulb");
        assert_eq!(heading_form(&rt).draft.drawing, Drawing::Bulb);
    }
    assert!(nameless > 1);
}

#[test]
fn the_last_field_is_reached_above_save_with_every_tag_shown() {
    let mut rt = scene_at("tags-open", (1180.0, 760.0));
    let [x, y, w, h] = rect(&rt, "fields");
    rt.wheel(x + w / 2.0, y + h / 2.0, -100_000.0);
    settle(&mut rt);
    let [_, last, _, tall] = rect(&rt, "edit-tags");
    assert!(last >= y && last + tall <= y + h);
    tap(&mut rt, "edit-tags");
    assert!(matches!(rt.state.page, Page::Tags));
}

#[test]
fn tabbing_to_the_note_brings_it_above_save_in_the_smallest_window() {
    let mut rt = scene_at("edit-line", (1180.0, 760.0));
    for _ in 0..12 {
        if line_form(&rt).draft.note.focused {
            break;
        }
        press(&mut rt, Key::Tab);
        settle(&mut rt);
    }
    assert!(line_form(&rt).draft.note.focused);
    let [_, y, _, h] = rect(&rt, "fields");
    let [_, note, _, tall] = rect(&rt, "note");
    assert!(note >= y && note + tall + 24.0 <= y + h);
}

#[test]
fn enter_leaves_a_focused_button_to_itself() {
    let mut rt = adding_a_line();
    let before = lines(&rt).len();
    let heading = first_heading(&rt);
    tap(&mut rt, &words::key("pick", heading));
    rt.update(|_, tx| tx.focus("today", true));
    settle(&mut rt);
    press(&mut rt, Key::Enter);
    settle(&mut rt);
    assert!(matches!(rt.state.page, Page::Line(_)));
    assert_eq!(lines(&rt).len(), before);
}

#[test]
fn a_comma_where_a_dot_belongs_is_asked_about_and_not_saved() {
    let mut rt = adding_a_line();
    let before = lines(&rt);
    rt.update(|s, _| s.edit(|line: &mut LineDraft| line.amount.replace_text("12,50")));
    tap(&mut rt, "save");
    worded(
        &rt,
        "Check the comma. Type 1,250.00, or use a dot for cents, like 12.50.",
    );
    assert_eq!(lines(&rt), before);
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

#[test]
fn the_bar_and_the_cards_give_a_heading_the_same_share() {
    let (mut rt, house, headings) = bare_book(&["Repairs", "Materials"]);
    add_money(&mut rt, house, headings[0], "Hilltop", 100_000);
    add_money(&mut rt, house, headings[1], "Hilltop", -50_000);
    let elements = rt.elements();
    let card = elements
        .iter()
        .find(|e| e.key == Some(words::key("heading-card", headings[0])))
        .unwrap();
    let share = elements
        .iter()
        .find(|e| e.key.as_deref() == Some("share") && e.path.starts_with(&card.path))
        .and_then(|e| e.text.clone());
    assert_eq!(share.as_deref(), Some("100%"));
    let segment = elements
        .iter()
        .find(|e| e.key == Some(words::key("bar-segment", headings[0])))
        .and_then(|e| e.label.clone());
    assert_eq!(segment.as_deref(), Some("Repairs 100%"));
}

#[test]
fn every_block_of_a_single_payee_fits_inside_its_strip() {
    for size in [(1180.0, 760.0), (1440.0, 900.0)] {
        let (state, house) = practice(Fill::Bare);
        let house = house.unwrap();
        let mut rt = app()
            .init(move || state)
            .headless_runtime(size, Env::new(false, 1.0));
        rt.frame(0.0);
        rt.update(|s, _| {
            s.start_line(house, None);
            s.start_heading();
            s.text(|draft: &mut HeadingDraft| &mut draft.name)
                .replace_text("Repairs");
            s.save_heading();
        });
        let heading = line_form(&rt).draft.heading.unwrap();
        for _ in 0..8 {
            add_money(&mut rt, house, heading, "Hilltop", 10_000);
        }
        let strip = rect(&rt, "payee-lines");
        let path = rt
            .elements()
            .iter()
            .find(|e| e.key.as_deref() == Some("payee-lines"))
            .map(|e| format!("{}/", e.path))
            .unwrap();
        let blocks: Vec<[f32; 4]> = rt
            .elements()
            .into_iter()
            .filter(|e| {
                e.path
                    .strip_prefix(&path)
                    .is_some_and(|rest| !rest.contains('/'))
            })
            .map(|e| e.rect)
            .collect();
        assert_eq!(blocks.len(), 8);
        let end = blocks.iter().map(|b| b[0] + b[2]).fold(0.0, f32::max);
        assert!((strip[0] + strip[2] - end).abs() < 4.0, "{strip:?} {end}");
    }
}

#[test]
fn a_payment_among_everyone_else_is_not_hidden_by_a_bigger_credit() {
    let (mut rt, house, headings) = bare_book(&["Repairs"]);
    for n in 1..=7 {
        add_money(
            &mut rt,
            house,
            headings[0],
            &format!("Payee {n}"),
            100_000 * n,
        );
    }
    add_money(&mut rt, house, headings[0], "Small", 10_000);
    add_money(&mut rt, house, headings[0], "Back", -20_000);
    assert!(rt.find("payee-block/rest").is_some());
    let path = rt
        .elements()
        .iter()
        .find(|e| e.key.as_deref() == Some("payee/rest"))
        .map(|e| e.path.clone())
        .unwrap();
    let said: Vec<String> = rt
        .elements()
        .into_iter()
        .filter(|e| e.path.starts_with(&path))
        .filter_map(|e| e.text)
        .collect();
    assert!(said.contains(&"$100.00".to_owned()), "{said:?}");
    assert!(said.contains(&"Credit $200.00".to_owned()), "{said:?}");
}

#[test]
fn work_typed_on_any_new_page_is_asked_about_before_it_is_dropped() {
    type Start = (&'static str, fn(&mut State, HouseId));
    let starts: [Start; 4] = [
        ("house-name", |s, _| s.start_house()),
        ("heading-name", |s, house| {
            s.start_line(house, None);
            s.start_heading();
        }),
        ("tag-name", |s, house| {
            s.start_line(house, None);
            s.start_tag();
        }),
        ("tag-name", |s, house| {
            s.show_lines(house);
            s.start_tag();
        }),
    ];
    for (field, start) in starts {
        let (mut rt, house) = runtime(Fill::Many);
        let house = house.unwrap();
        rt.update(|s, _| start(s, house));
        settle(&mut rt);
        assert!(!rt.state.ask_before_closing(), "{field}");
        rt.update(|s, _| start(s, house));
        settle(&mut rt);
        type_into(&mut rt, field, "Half typed");
        tap(&mut rt, "back");
        assert!(rt.find("leave-question").is_some(), "{field}");
        tap(&mut rt, "leave-stay");
        assert!(typed_name(&rt, field).contains("Half typed"), "{field}");
        assert!(!close_window(&mut rt), "{field}");
        tap(&mut rt, "leave-discard");
        assert_eq!(rt.shell_request, Some(rune::Shell::Close), "{field}");
    }
}

fn typed_name(rt: &Runtime<State>, field: &str) -> String {
    match &rt.state.page {
        Page::AddHouse(form) => form.draft.name.text.clone(),
        Page::Heading(form) => form.draft.name.text.clone(),
        Page::Tag(form) => form.draft.name.text.clone(),
        _ => panic!("no page with {field}"),
    }
}

#[test]
fn dismissing_a_warning_about_the_spare_copy_makes_it_go_away() {
    let folder = tempfile::tempdir().unwrap();
    let today = String::from(Date::today().unwrap());
    let state = State::new(opening::in_folder(folder.path().to_path_buf()));
    let mut rt = app()
        .init(move || state)
        .headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    settle(&mut rt);
    for name in ["1 First", "2 Second"] {
        assert!(rt.find("notice").is_none());
        rt.update(|s, _| {
            s.start_house();
            s.text(|draft: &mut HouseDraft| &mut draft.name)
                .replace_text(name);
            s.save_house();
        });
        settle(&mut rt);
        std::fs::create_dir_all(folder.path().join(format!("ledger.{today}.json.tmp"))).unwrap();
    }
    assert!(texts(&rt).join(" ").contains("spare copy"));
    tap(&mut rt, "notice-close");
    assert!(rt.find("notice").is_none());
}

#[test]
fn choosing_expense_turns_a_typed_credit_into_an_expense() {
    for typed in ["-5", "Credit 5", "credit $5.00"] {
        let mut rt = adding_a_line();
        rt.update(|s, _| s.edit(|line: &mut LineDraft| line.amount.replace_text(typed)));
        settle(&mut rt);
        tap(&mut rt, "expense");
        let line = line_form(&rt).draft.value().amount().cloned();
        assert_eq!(line, Some(money(500)), "{typed}");
        tap(&mut rt, "credit");
        let line = line_form(&rt).draft.value().amount().cloned();
        assert_eq!(line, Some(money(-500)), "{typed}");
    }
}

#[test]
fn deleting_the_last_line_of_the_open_heading_opens_the_whole_house() {
    let (mut rt, house, headings) = bare_book(&["Repairs", "Materials"]);
    add_money(&mut rt, house, headings[0], "Hilltop", 10_000);
    add_money(&mut rt, house, headings[1], "Hilltop", 20_000);
    tap(&mut rt, &words::key("heading-card", headings[0]));
    let key = first_panel_line(&rt);
    tap(&mut rt, &key);
    tap(&mut rt, "delete-line");
    tap(&mut rt, "delete-confirm");
    assert_eq!(open_book(&rt), (house, None));
    tap(&mut rt, "add-line");
    assert_eq!(line_form(&rt).draft.heading, Some(headings[1]));
}

#[test]
fn a_heading_emptied_by_deleting_the_line_just_added_is_not_offered_again() {
    let (mut rt, house, headings) = bare_book(&["Repairs"]);
    add_money(&mut rt, house, headings[0], "Hilltop", 10_000);
    let key = first_panel_line(&rt);
    tap(&mut rt, &key);
    tap(&mut rt, "delete-line");
    tap(&mut rt, "delete-confirm");
    rt.update(|s, _| s.start_line(house, None));
    settle(&mut rt);
    assert_eq!(line_form(&rt).draft.heading, None);
}

#[test]
fn a_book_from_a_newer_app_says_to_update() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(
        folder.path().join("ledger.json"),
        r#"{"app": "black-phoebe", "version": 99, "ledger": {}}"#,
    )
    .unwrap();
    let state = State::new(opening::in_folder(folder.path().to_path_buf()));
    let mut rt = app()
        .init(move || state)
        .headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    settle(&mut rt);
    let said = texts(&rt).join(" ");
    assert!(said.contains("newer Black Phoebe"), "{said}");
    assert!(said.contains("Update Black Phoebe"), "{said}");
}

#[test]
fn the_payees_title_and_count_never_overlap() {
    for scene in ["book-many", "book-many-all", "book-many-materials"] {
        for size in [(1180.0, 760.0), (1240.0, 800.0), (1440.0, 900.0)] {
            let rt = scene_at(scene, size);
            let [x, y, w, h] = rect(&rt, "payees-title");
            let [cx, cy, _, _] = rect(&rt, "payees-count");
            assert!(x + w <= cx || y + h <= cy, "{scene} at {size:?}");
        }
    }
}

#[test]
fn the_whole_house_title_is_never_cut_short() {
    const WHOLE: f32 = 199.0;
    for scene in ["book-many", "book-many-all"] {
        for size in [(1180.0, 760.0), (1240.0, 800.0), (1440.0, 900.0)] {
            let shown = rect(&scene_at(scene, size), "payees-title")[2];
            assert!(shown >= WHOLE, "{scene} at {size:?} has {shown}");
        }
    }
}

#[test]
fn the_open_heading_keeps_room_for_its_name_beside_a_long_total() {
    for size in [(1180.0, 760.0), (1240.0, 800.0), (1440.0, 900.0)] {
        let rt = scene_at("book-credits-materials", size);
        let [x, y, w, h] = rect(&rt, "panel-title");
        assert!(w >= 110.0, "{size:?} leaves {w}");
        let [tx, ty, _, _] = rect(&rt, "panel-total");
        assert!(x + w <= tx || y + h <= ty, "{size:?}");
    }
}
