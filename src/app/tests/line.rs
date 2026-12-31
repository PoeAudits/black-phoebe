use super::*;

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

fn click_across(rt: &mut Runtime<State>, key: &str, part: f32) {
    let [x, y, w, h] = rect(rt, key);
    let (x, y) = (x + w * part, y + h / 2.0);
    rt.pointer_down(x, y);
    rt.pointer_move(x + 1.0, y);
    rt.pointer_up(x + 1.0, y);
    settle(rt);
    rt.frame(1.0);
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
fn every_tag_shows_without_scrolling_in_the_smallest_window() {
    let mut rt = scene_at("tags-few", (1180.0, 760.0));
    for id in every_tag(&rt) {
        let [_, y, _, h] = rect(&rt, &words::key("tag", id));
        assert!(y + h <= 760.0, "{id} ends at {}", y + h);
    }
    let [_, y, _, h] = rect(&rt, "new-tag");
    assert!(y + h <= 760.0);
    tap(&mut rt, "edit-tags");
    assert!(matches!(rt.state.page, Page::Tags));
}

#[test]
fn heading_cards_stay_inside_the_window() {
    for (size, columns) in [((1180.0, 760.0), 1), ((1440.0, 900.0), 2)] {
        let (mut rt, _, made) = bare_book(&["Permits/Fees/Taxes", "Subcontractors/Trades"]);
        rt.set_viewport(size, 1.0);
        settle(&mut rt);
        tap(&mut rt, "add-line");
        let cards: Vec<[f32; 4]> = made
            .iter()
            .map(|id| rect(&rt, &words::key("pick", *id)))
            .collect();
        for [x, _, w, _] in &cards {
            assert!(x + w <= size.0 - 32.0, "{size:?}: a card ends at {}", x + w);
        }
        let beside = cards[0][1] == cards[1][1];
        assert_eq!(beside, columns == 2, "{size:?}");
    }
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
