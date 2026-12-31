use super::*;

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
fn every_block_of_a_single_payee_fits_inside_its_strip() {
    for size in [(1180.0, 760.0), (1440.0, 900.0)] {
        let (mut rt, house, made) = bare_book(&["Repairs"]);
        rt.set_viewport(size, 1.0);
        for _ in 0..8 {
            add_money(&mut rt, house, made[0], "Hilltop", 10_000);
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

fn payee_form(rt: &Runtime<State>) -> &Form<PayeeDraft> {
    match &rt.state.page {
        Page::Payee(form) => form,
        _ => panic!("not on the name form"),
    }
}

fn with_marco_twice() -> (Runtime<State>, HouseId) {
    let (mut rt, house, made) = bare_book(&["Repairs"]);
    add_money(&mut rt, house, made[0], "Marco Bell", 5_000);
    add_money(&mut rt, house, made[0], "Hilltop", 10_000);
    add_money(&mut rt, house, made[0], "marco", 20_000);
    add_money(&mut rt, house, made[0], "Marco", 30_000);
    (rt, house)
}

fn names(rt: &Runtime<State>) -> Vec<String> {
    lines(rt).into_iter().map(|line| line.payee).collect()
}

#[test]
fn pressing_a_payee_joins_it_with_a_name_already_in_the_book() {
    let (mut rt, house) = with_marco_twice();
    tap(&mut rt, "payee/1");
    assert_eq!(payee_form(&rt).draft.name.text, "Marco");
    worded(&rt, "This changes 2 lines in 1 house.");
    assert!(rt.find("joining").is_none());
    tap(&mut rt, "alike/0");
    assert_eq!(payee_form(&rt).draft.name.text, "Marco Bell");
    assert!(rt.find("joining").is_some());
    tap(&mut rt, "save-payee");
    assert_eq!(open_book(&rt), (house, None));
    assert!(shows_words(&rt, "Marco is now Marco Bell, on 2 lines."));
    assert_eq!(
        names(&rt),
        ["Marco Bell", "Hilltop", "Marco Bell", "Marco Bell"]
    );
}

#[test]
fn a_blank_name_is_not_saved_and_a_changed_one_is_asked_about() {
    let (mut rt, _) = with_marco_twice();
    let before = names(&rt);
    tap(&mut rt, "payee/1");
    rt.update(|s, _| s.edit(|draft: &mut PayeeDraft| draft.name.replace_text(" ")));
    tap(&mut rt, "save-payee");
    worded(&rt, words::NAME_THE_PAYEE);
    tap(&mut rt, "back");
    assert!(rt.find("leave-question").is_some());
    tap(&mut rt, "leave-discard");
    assert_eq!(names(&rt), before);
}

#[test]
fn a_payee_is_edited_from_the_full_list_too() {
    let mut rt = scene("book-many-all");
    tap(&mut rt, "all-payee/2");
    payee_form(&rt);
}

#[test]
fn the_only_payee_can_be_renamed() {
    let (mut rt, house, made) = bare_book(&["Repairs"]);
    add_money(&mut rt, house, made[0], "Marco", 5_000);
    tap(&mut rt, "only-payee");
    assert_eq!(payee_form(&rt).draft.name.text, "Marco");
}

#[test]
fn an_empty_name_is_not_joined_with_lines_that_have_none() {
    let (mut rt, house, made) = bare_book(&["Repairs"]);
    add_money(&mut rt, house, made[0], "", 5_000);
    add_money(&mut rt, house, made[0], "Marco", 9_000);
    tap(&mut rt, "payee/1");
    assert_eq!(payee_form(&rt).draft.name.text, "Marco");
    rt.update(|s, _| s.edit(|draft: &mut PayeeDraft| draft.name.replace_text(" ")));
    settle(&mut rt);
    assert!(rt.find("joining").is_none());
}
