use proptest::prelude::{prop_assert_eq, proptest};
use proptest::sample::select;

use super::*;
use crate::ledger::Tag;

fn tag_form(rt: &Runtime<State>) -> &Form<TagDraft> {
    match &rt.state.page {
        Page::Tag(form) => form,
        _ => panic!("not on the tag form"),
    }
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

#[test]
fn a_deleted_tag_is_never_told_beside_a_problem_with_the_line() {
    let mut rt = adding_a_line();
    rt.update(|s, _| s.edit(|line: &mut LineDraft| line.heading = None));
    tap(&mut rt, "save");
    assert!(line_form(&rt).problem().is_some());
    for tag in every_tag(&rt) {
        delete_tag(&mut rt, tag);
    }
    assert!(rt.find("done").is_some());
    assert_eq!(line_form(&rt).problem(), None);
    tap(&mut rt, "save");
    assert_eq!(rt.state.message(), None);
    assert!(line_form(&rt).problem().is_some());
}

#[test]
fn a_refused_name_and_a_missing_name_are_never_told_together() {
    let mut rt = adding_a_line();
    rt.update(|s, _| {
        s.start_tag();
        s.text(|tag: &mut TagDraft| &mut tag.name)
            .replace_text("Undecided");
        s.save_tag();
        s.text(|tag: &mut TagDraft| &mut tag.name).replace_text("");
    });
    settle(&mut rt);
    assert!(problem_shown(&rt));
    assert_eq!(tag_form(&rt).problem(), None);
    rt.update(|s, _| s.save_tag());
    assert!(!problem_shown(&rt));
    assert!(tag_form(&rt).problem().is_some());
}

proptest! {
    #[test]
    fn a_tag_opened_for_editing_is_unchanged_until_he_changes_it(
        name in "[A-Za-z&]([A-Za-z& ]{0,20}[A-Za-z&])?",
        colour in select(Colour::ALL.to_vec()),
    ) {
        let tag = Tag { name, colour };
        prop_assert_eq!(TagDraft::from_tag(&tag).made(), Ok(tag));
    }
}
