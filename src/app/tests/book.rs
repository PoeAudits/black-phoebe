use super::*;

fn panel_rows(rt: &Runtime<State>) -> usize {
    let [_, top, _, h] = rect(rt, "lines");
    rt.elements()
        .into_iter()
        .filter(|e| e.key.as_deref().is_some_and(|k| k.starts_with("line/")))
        .filter(|e| e.rect[1] >= top && e.rect[1] < top + h)
        .count()
}

#[test]
fn a_line_shows_its_date_and_nothing_in_its_place_when_it_has_none() {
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
            assert!(!shown.contains(&"Added"), "{name}: {shown:?}");
            let dates: Vec<&&str> = (shown.iter())
                .filter(|said| Date::parse(said).is_ok_and(|date| date.is_some()))
                .collect();
            let date = line.date.map(|date| date.to_string());
            assert_eq!(dates, date.iter().collect::<Vec<_>>(), "{name}: {shown:?}");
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
fn the_open_heading_shows_its_whole_name_beside_any_total() {
    let names = [
        "Deck",
        "Loan interest",
        "Subcontractors",
        "Professional fees",
    ];
    for cents in [1_250, 128_450, 1_284_500, 123_456_789] {
        let (mut rt, house, made) = bare_book(&names);
        for heading in &made {
            add_money(&mut rt, house, *heading, "Ollie Pratt", cents);
        }
        for size in [(1180.0, 760.0), (1300.0, 800.0), (1440.0, 900.0)] {
            rt.set_viewport(size, 1.0);
            for (name, heading) in names.iter().zip(&made) {
                rt.update(|s, _| s.show_book(house, Some(*heading)));
                settle(&mut rt);
                let (whole, _) = rune::text::measure(name, &[], look::PANEL, None);
                let [x, y, w, h] = rect(&rt, "panel-title");
                let [tx, ty, tw, _] = rect(&rt, "panel-total");
                let case = format!("{name} {cents} {size:?}");
                assert!(w + 0.5 >= whole, "{case} leaves {w} of {whole}");
                assert!(x + w <= tx || y + h <= ty, "{case} overlaps");
                let [ex, _, _, _] = rect(&rt, "edit-heading");
                assert!(tx + tw <= ex, "{case} runs under the button");
                let beside = ex - 14.0 - x >= whole.ceil() + 12.0 + tw + 1.0;
                assert_eq!(ty < y + h, beside, "{case} wraps only when it must");
            }
        }
    }
}
