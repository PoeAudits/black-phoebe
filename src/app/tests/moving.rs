use super::*;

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
    let mut rt = started(state, WINDOW);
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
fn asking_to_close_with_nothing_changed_leaves_the_page_as_it_is() {
    let (mut rt, house) = runtime(Fill::Tagged);
    let house = house.unwrap();
    rt.update(|s, _| {
        s.start_line(house, None);
        s.show_tags();
    });
    settle(&mut rt);
    assert!(close_window(&mut rt));
    assert!(matches!(rt.state.page, Page::Tags));
}

#[test]
fn pressing_save_again_takes_the_last_problem_away() {
    let mut rt = adding_a_line();
    tap(&mut rt, "more-tags");
    tap(&mut rt, "new-tag");
    type_into(&mut rt, "tag-name", "Undecided");
    tap(&mut rt, "save-tag");
    assert!(problem_shown(&rt));
    rt.update(|s, _| s.edit(|draft: &mut TagDraft| draft.name.replace_text("")));
    tap(&mut rt, "save-tag");
    assert!(!problem_shown(&rt));
    assert!(shows_words(&rt, words::NAME_THE_TAG));
}

fn press_twice(rt: &mut Runtime<State>, key: &str) {
    settle(rt);
    reach(rt, key);
    let (x, y) = rt.find(key).unwrap();
    for _ in 0..2 {
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
    }
    settle(rt);
}

#[test]
fn pressing_a_button_twice_at_once_opens_its_page_once() {
    let mut rt = adding_a_line();
    press_twice(&mut rt, "new-heading");
    type_into(&mut rt, "heading-name", "Roofing");
    tap(&mut rt, "save-heading");
    let (roofing, _) = heading_named(&rt, "Roofing");
    assert_eq!(line_form(&rt).draft.heading, Some(roofing));

    tap(&mut rt, "more-tags");
    press_twice(&mut rt, "edit-tags");
    tap(&mut rt, "back");
    line_form(&rt);
}

#[test]
fn leaving_a_new_line_returns_to_the_house_it_was_started_from() {
    let (mut rt, house) = runtime(Fill::Tagged);
    let house = house.unwrap();
    let mut houses = rt.state.store().unwrap().ledger().houses();
    let (other, _) = houses.find(|(id, _)| *id != house).unwrap();
    drop(houses);
    rt.update(|s, _| {
        s.start_line(house, None);
        s.edit(|line: &mut LineDraft| line.house = other);
    });
    tap(&mut rt, "back");
    tap(&mut rt, "leave-discard");
    assert_eq!(open_book(&rt), (house, None));
}
