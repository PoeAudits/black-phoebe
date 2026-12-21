use rune::{App, Env, Key, KeyEvent, Mods, Runtime};

use super::{
    Amount, Fill, Filter, HeadingId, HouseId, Line, Money, Page, State, scenes, spec, words,
};

fn runtime(fill: Fill) -> (Runtime<State>, Vec<HouseId>) {
    let (state, houses) = scenes::practice(fill);
    let app = App::new(spec()).init(move || state);
    let mut rt = app.headless_runtime((1440.0, 900.0), Env::new(false, 1.0));
    rt.frame(0.0);
    (rt, houses)
}

fn settle(rt: &mut Runtime<State>) {
    for _ in 0..4 {
        rt.frame(0.1);
    }
}

fn tap(rt: &mut Runtime<State>, key: &str) {
    settle(rt);
    let Some((x, y)) = rt.find(key) else {
        panic!("nothing on screen is keyed {key}");
    };
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn type_into(rt: &mut Runtime<State>, key: &str, words: &str) {
    tap(rt, key);
    for c in words.chars() {
        rt.key(KeyEvent {
            key: Key::Text(c.to_string()),
            mods: Mods::default(),
        });
        rt.frame(0.02);
    }
    settle(rt);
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

#[test]
fn a_first_house_heading_and_expense_are_saved_from_an_empty_book() {
    let (mut rt, _) = runtime(Fill::Empty);
    tap(&mut rt, "add-first-house");
    type_into(&mut rt, "house-name", "5 Test Row");
    tap(&mut rt, "save-house");
    assert!(matches!(rt.state.page, Page::Book { .. }));
    tap(&mut rt, "add-first-line");
    type_into(&mut rt, "amount", "1,250.75");
    tap(&mut rt, "new-heading");
    type_into(&mut rt, "heading-name", "Repairs");
    tap(&mut rt, "colour/teal");
    tap(&mut rt, "drawing/bank");
    tap(&mut rt, "save-heading");
    type_into(&mut rt, "payee", "Test Plumbing");
    tap(&mut rt, "save");

    assert!(matches!(rt.state.page, Page::Book { .. }));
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
    let (mut rt, houses) = runtime(Fill::Few);
    let before = lines(&rt).len();
    tap(&mut rt, &words::key("house", houses[0]));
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
    let (mut rt, houses) = runtime(Fill::Few);
    let before = lines(&rt).len();
    tap(&mut rt, &words::key("house", houses[0]));
    tap(&mut rt, "add-line");
    type_into(&mut rt, "amount", "40");
    tap(&mut rt, "save");

    assert!(matches!(rt.state.page, Page::AddLine { .. }));
    assert!(rt.state.line.tried);
    assert_eq!(lines(&rt).len(), before);
}

#[test]
fn a_typed_date_is_saved_and_a_blank_one_stays_blank() {
    let (mut rt, houses) = runtime(Fill::Few);
    tap(&mut rt, &words::key("house", houses[0]));
    tap(&mut rt, "add-line");
    type_into(&mut rt, "amount", "12");
    type_into(&mut rt, "date", "3/9/2026");
    let heading = first_heading(&rt);
    tap(&mut rt, &words::key("pick", heading));
    tap(&mut rt, "save");

    let saved = lines(&rt);
    let date = saved.last().and_then(|l| l.date).map(|d| d.to_string());
    assert_eq!(date.as_deref(), Some("3/9/2026"));
}

#[test]
fn tapping_the_open_card_again_shows_the_latest_lines() {
    let (mut rt, houses) = runtime(Fill::Few);
    tap(&mut rt, &words::key("house", houses[0]));
    assert_eq!(shown_text(&rt, "panel-title").as_deref(), Some("Latest"));
    let heading = first_heading(&rt);
    tap(&mut rt, &words::key("heading-card", heading));
    assert!(matches!(rt.state.page, Page::Book { open: Some(open), .. } if open == heading));
    tap(&mut rt, &words::key("heading-card", heading));
    assert!(matches!(rt.state.page, Page::Book { open: None, .. }));
    assert_eq!(shown_text(&rt, "panel-title").as_deref(), Some("Latest"));
}

#[test]
fn the_pages_of_lines_turn_and_stop_at_both_ends() {
    let (mut rt, houses) = runtime(Fill::Many);
    tap(&mut rt, &words::key("house", houses[0]));
    assert_eq!(
        shown_text(&rt, "lines-page").as_deref(),
        Some("Page 1 of 4")
    );
    tap(&mut rt, "lines-previous");
    assert_eq!(rt.state.sheet, 0);
    for _ in 0..5 {
        tap(&mut rt, "lines-next");
    }
    assert_eq!(
        shown_text(&rt, "lines-page").as_deref(),
        Some("Page 4 of 4")
    );
    tap(&mut rt, "every-line");
    assert!(matches!(rt.state.page, Page::Lines { .. }));
}
