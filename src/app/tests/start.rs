use super::*;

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
fn the_add_house_script_saves_a_house_and_shows_its_empty_book() {
    let played = play("add-house");
    assert!(played.shows("empty-book"));
    let ledger = played.saved();
    let houses: Vec<_> = ledger.houses().map(|(_, h)| h.clone()).collect();
    assert_eq!(houses.len(), 1);
    assert_eq!(houses[0].name, "12 Sample Street");
    assert_eq!(houses[0].town, "Testville");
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
    let mut rt = started(state, WINDOW);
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
    let mut rt = started(state, WINDOW);
    tap(&mut rt, "try-again");
    let Opened::Ready(book) = &rt.state.book else {
        panic!("try again did not open the practice book");
    };
    assert!(book.store.houses_by_recency().is_empty());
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

#[test]
fn settings_that_cannot_be_read_are_told_and_the_book_still_opens() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::create_dir(folder.path().join("settings.json")).unwrap();
    let state = State::new(opening::in_folder(folder.path().to_path_buf()));
    let mut rt = started(state, WINDOW);
    settle(&mut rt);
    assert!(matches!(rt.state.book, Opened::Ready(_)));
    assert!(rt.find("notice").is_some());
    assert!(
        texts(&rt)
            .iter()
            .any(|t| t.starts_with("The order of recent houses could not be read"))
    );
}

#[test]
fn dismissing_a_warning_about_the_spare_copy_makes_it_go_away() {
    let folder = tempfile::tempdir().unwrap();
    let today = String::from(Date::today().unwrap());
    let state = State::new(opening::in_folder(folder.path().to_path_buf()));
    let mut rt = started(state, WINDOW);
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
fn a_book_from_a_newer_app_says_to_update() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(
        folder.path().join("ledger.json"),
        r#"{"app": "black-phoebe", "version": 99, "ledger": {}}"#,
    )
    .unwrap();
    let state = State::new(opening::in_folder(folder.path().to_path_buf()));
    let mut rt = started(state, WINDOW);
    settle(&mut rt);
    let said = texts(&rt).join(" ");
    assert!(said.contains("newer Black Phoebe"), "{said}");
    assert!(said.contains("Update Black Phoebe"), "{said}");
}
