use super::*;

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

#[test]
fn leaving_a_new_tag_keeps_the_list_where_it_was_scrolled() {
    let (mut rt, house) = every_line_of(Fill::Full);
    let first = rt.state.store().unwrap().ledger();
    let (line, _) = first.lines(&Filter::house(house)).next().unwrap();
    reveal(&mut rt, line);
    let [x, y, w, h] = rect(&rt, "every-line");
    rt.wheel(x + w / 2.0, y + h / 2.0, -2_000.0);
    settle(&mut rt);
    let before = scrolled_to(&rt);
    assert!(before > 1_000.0);
    rt.update(|s, _| s.start_tag());
    settle(&mut rt);
    tap(&mut rt, "back");
    assert!(matches!(&rt.state.page, Page::Lines(page) if page.reveal.is_none()));
    assert!((scrolled_to(&rt) - before).abs() < 1.0);
}
