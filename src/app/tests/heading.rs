use proptest::prelude::{prop_assert_eq, proptest};
use proptest::sample::select;

use super::*;

fn heading_form(rt: &Runtime<State>) -> &Form<HeadingDraft> {
    match &rt.state.page {
        Page::Heading(form) => form,
        _ => panic!("not on the heading form"),
    }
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

proptest! {
    #[test]
    fn a_heading_opened_for_editing_is_unchanged_until_he_changes_it(
        name in "[A-Za-z&]([A-Za-z& ]{0,20}[A-Za-z&])?",
        colour in select(Colour::ALL.to_vec()),
        drawing in select(Drawing::ALL.to_vec()),
    ) {
        let heading = Heading { name, colour, drawing };
        prop_assert_eq!(HeadingDraft::from_heading(&heading).made(), Ok(heading));
    }
}
