mod common;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use black_phoebe::format;
use black_phoebe::ledger::{
    Action, ActionError, Amount, Applied, CheckError, Colour, Date, Drawing, Filter, Heading,
    House, Join, Ledger, Line, LineId, Miles, Money, Tag, TagId, Tagged, Wanted,
};
use black_phoebe::recent::Recent;
use black_phoebe::store::{ApplyError, Store};
use common::{line_ids, play, search, step, steps, word};
use proptest::arbitrary::any;
use proptest::collection::vec;
use proptest::sample::select;
use serde_json::Value;

fn stored_line(ledger: &Ledger, id: LineId) -> Option<Line> {
    ledger
        .lines(&Filter::default())
        .find(|(found, _)| *found == id)
        .map(|(_, line)| line.clone())
}
use proptest::test_runner::{Config, TestCaseError, TestRunner};
use proptest::{prop_assert, prop_assert_eq, proptest};

fn added_days(ledger: &Ledger) -> Result<BTreeMap<LineId, Option<Date>>, ActionError> {
    let mut undated = ledger.clone();
    for (id, line) in ledger.lines(&Filter::default()) {
        let line = Line {
            date: None,
            ..line.clone()
        };
        undated.apply(Action::EditLine(id, line))?;
    }
    Ok(line_ids(&undated)
        .into_iter()
        .map(|id| (id, undated.day(id)))
        .collect())
}

fn sums(ledger: &Ledger, filter: &Filter) -> (i64, u64) {
    ledger
        .lines(filter)
        .fold((0, 0), |(cents, tenths), (_, line)| match line.amount {
            Amount::Money(money) => (cents + money.cents(), tenths),
            Amount::Mileage(_) => (cents, tenths),
            Amount::Miles(miles) => (cents, tenths + u64::from(miles.tenths())),
        })
}

fn shown(ledger: &Ledger, filter: &Filter) -> BTreeSet<LineId> {
    ledger.lines(filter).map(|(id, _)| id).collect()
}

fn with(join: Join, tags: &[TagId]) -> Filter {
    Filter {
        tagged: Tagged::chosen(join, tags.iter().map(|tag| (*tag, Wanted::With)).collect()),
        ..Filter::default()
    }
}

proptest! {
    #[test]
    fn every_change_that_is_made_keeps_the_rules(steps in steps()) {
        let mut ledger = Ledger::default();
        for step in &steps {
            let before = ledger.clone();
            let action = step.action(&ledger);
            match ledger.apply(action.clone()) {
                Ok(applied) => {
                    prop_assert_eq!(ledger.check(), Ok(()));
                    let changed = before != ledger;
                    match applied {
                        Applied::HeadingEdited(_) | Applied::TagEdited(_) | Applied::LineEdited(_) | Applied::PayeeRenamed { .. } => {}
                        _ => prop_assert!(changed),
                    }
                }
                Err(_) => prop_assert_eq!(&ledger, &before),
            }
        }
    }

    #[test]
    fn a_line_worth_nothing_is_refused_and_changes_nothing(steps in steps(), miles in any::<bool>()) {
        let ledger = play(&steps);
        let nothing = match miles {
            true => Amount::Miles(Miles::from_tenths(0)),
            false => Amount::Money(Money::default()),
        };
        for (id, line) in ledger.lines(&Filter::default()) {
            let line = Line { amount: nothing, ..line.clone() };
            let added = Date::new(2026, 12, 20).unwrap();
            for action in [Action::EditLine(id, line.clone()), Action::AddLine { line, added }] {
                let mut next = ledger.clone();
                prop_assert_eq!(next.apply(action), Err(ActionError::ZeroAmount));
                prop_assert_eq!(&next, &ledger);
            }
        }
    }

    #[test]
    fn each_action_does_what_it_says(steps in steps()) {
        let mut ledger = Ledger::default();
        for step in &steps {
            let action = step.action(&ledger);
            let before = ledger.clone();
            let Ok(applied) = ledger.apply(action.clone()) else { continue };
            match (action, applied) {
                (Action::AddHouse(house), Applied::HouseAdded(id)) => {
                    let stored = ledger.house(id).cloned();
                    prop_assert_eq!(stored.as_ref().map(|h| h.name.as_str()), Some(house.name.trim()));
                    prop_assert_eq!(stored.as_ref().map(|h| h.town.as_str()), Some(house.town.trim()));
                }
                (Action::AddHeading(heading), Applied::HeadingAdded(id))
                | (Action::EditHeading(_, heading), Applied::HeadingEdited(id)) => {
                    let stored = ledger.heading(id).cloned();
                    prop_assert_eq!(stored.as_ref().map(|h| h.name.as_str()), Some(heading.name.trim()));
                    prop_assert_eq!(stored.map(|h| (h.colour, h.drawing)), Some((heading.colour, heading.drawing)));
                }
                (Action::AddTag(tag), Applied::TagAdded(id)) => {
                    let wanted = Tag { name: tag.name.trim().to_owned(), ..tag };
                    prop_assert_eq!(ledger.tag(id), Some(&wanted));
                }
                (Action::EditTag(asked, tag), Applied::TagEdited(id)) => {
                    prop_assert_eq!(asked, id);
                    let wanted = Tag { name: tag.name.trim().to_owned(), ..tag };
                    prop_assert_eq!(ledger.tag(id), Some(&wanted));
                }
                (Action::DeleteTag(asked), Applied::TagDeleted(id)) => {
                    prop_assert_eq!(asked, id);
                    prop_assert_eq!(ledger.tag(id), None);
                }
                (Action::AddLine { line, added }, Applied::LineAdded(id)) => {
                    prop_assert_eq!(ledger.day(id), line.date.or(Some(added)));
                    let all = Filter::default();
                    let stored = ledger.lines(&all).find(|(found, _)| *found == id).map(|(_, l)| l.clone());
                    prop_assert_eq!(stored, Some(line.tidied()));
                }
                (Action::EditLine(asked, line), Applied::LineEdited(id)) => {
                    prop_assert_eq!(asked, id);
                    prop_assert_eq!(stored_line(&ledger, id), Some(line.tidied()));
                }
                (Action::DeleteLine(asked), Applied::LineDeleted(id)) => {
                    prop_assert_eq!(asked, id);
                    prop_assert_eq!(stored_line(&ledger, id), None);
                }
                (Action::RenamePayee { from, to }, Applied::PayeeRenamed { lines }) => {
                    let (from, to) = (Filter::payee(&from), to.trim());
                    let was = before.lines(&from).count();
                    prop_assert!(lines > 0);
                    prop_assert_eq!(lines, was);
                    for (id, line) in before.lines(&Filter::default()) {
                        let payee = match before.lines(&from).any(|(renamed, _)| renamed == id) {
                            true => to.to_owned(),
                            false => line.payee.clone(),
                        };
                        prop_assert_eq!(stored_line(&ledger, id), Some(Line { payee, ..line.clone() }));
                    }
                }
                (action, applied) => prop_assert!(false, "{action:?} gave {applied:?}"),
            }
        }
    }

    #[test]
    fn lines_run_by_their_date_or_added_day_then_by_id(steps in steps()) {
        let ledger = play(&steps);
        let houses = ledger.houses().map(|(id, _)| Filter::house(id));
        for filter in houses.chain([Filter::default(), Filter::payee("marco")]) {
            let places: Vec<_> = ledger
                .lines(&filter)
                .map(|(id, _)| (ledger.day(id), id))
                .collect();
            prop_assert!(places.iter().all(|(day, _)| day.is_some()));
            prop_assert!(places.is_sorted(), "{places:?}");
        }
    }

    #[test]
    fn editing_any_line_leaves_every_added_day_unchanged(steps in steps()) {
        let mut ledger = Ledger::default();
        for step in &steps {
            let before = ledger.clone();
            let action = step.action(&ledger);
            let edit = matches!(action, Action::EditLine(..));
            if ledger.apply(action).is_err() || !edit {
                continue;
            }
            for (id, line) in ledger.lines(&Filter::default()) {
                if let Some(date) = line.date {
                    prop_assert_eq!(ledger.day(id), Some(date));
                }
            }
            let (now, was) = (added_days(&ledger), added_days(&before));
            prop_assert!(now.is_ok());
            prop_assert_eq!(now, was);
        }
    }

    #[test]
    fn editing_a_line_keeps_its_id_and_leaves_the_others_alone(steps in steps()) {
        let mut ledger = Ledger::default();
        for step in &steps {
            let before = ledger.clone();
            let action = step.action(&ledger);
            let Action::EditLine(id, line) = action.clone() else {
                ledger.apply(action).ok();
                continue;
            };
            if ledger.apply(action).is_err() {
                continue;
            }
            let others = |ledger: &Ledger| -> Vec<LineId> {
                line_ids(ledger).into_iter().filter(|other| *other != id).collect()
            };
            prop_assert_eq!(others(&ledger), others(&before));
            prop_assert_eq!(line_ids(&ledger).len(), line_ids(&before).len());
            for (other, was) in before.lines(&Filter::default()) {
                let wanted = if other == id { line.clone().tidied() } else { was.clone() };
                prop_assert_eq!(stored_line(&ledger, other), Some(wanted));
            }
        }
    }

    #[test]
    fn deleting_a_line_removes_just_it_and_takes_its_amount_off_the_totals(steps in steps()) {
        let mut ledger = Ledger::default();
        for step in &steps {
            let before = ledger.clone();
            let action = step.action(&ledger);
            let Action::DeleteLine(id) = action else {
                ledger.apply(action).ok();
                continue;
            };
            let Some(gone) = stored_line(&before, id) else {
                prop_assert_eq!(ledger.apply(action), Err(ActionError::NoSuchLine(id)));
                prop_assert_eq!(&ledger, &before);
                continue;
            };
            prop_assert_eq!(ledger.apply(action), Ok(Applied::LineDeleted(id)));
            let left: Vec<_> = line_ids(&before).into_iter().filter(|other| *other != id).collect();
            prop_assert_eq!(line_ids(&ledger), left);
            let cents = match gone.amount {
                Amount::Money(money) => money.cents(),
                Amount::Mileage(_) | Amount::Miles(_) => 0,
            };
            for filter in [Filter::default(), Filter::house(gone.house)] {
                let (was, now) = (before.totals(&filter), ledger.totals(&filter));
                prop_assert_eq!(now.basis().cents(), was.basis().cents() - cents);
                prop_assert_eq!(
                    now.heading(gone.heading).money.cents(),
                    was.heading(gone.heading).money.cents() - cents
                );
            }
        }
    }

    #[test]
    fn editing_or_deleting_a_tag_leaves_every_line_otherwise_unchanged(steps in steps()) {
        let mut ledger = play(&steps);
        let tags: Vec<_> = ledger.tags().map(|(id, tag)| (id, tag.clone())).collect();
        for (id, tag) in tags {
            let before = ledger.clone();
            let renamed = Tag { name: format!("{} again and again", tag.name), ..tag };
            prop_assert_eq!(ledger.apply(Action::EditTag(id, renamed)), Ok(Applied::TagEdited(id)));
            let everything = Filter::default();
            prop_assert!(ledger.lines(&everything).eq(before.lines(&everything)));
            let carrying = before.lines(&everything).filter(|(_, l)| l.tags.contains(&id)).count();
            prop_assert_eq!(before.lines_tagged(id), carrying);
            prop_assert_eq!(ledger.apply(Action::DeleteTag(id)), Ok(Applied::TagDeleted(id)));
            prop_assert_eq!(ledger.lines_tagged(id), 0);
            prop_assert_eq!(line_ids(&ledger), line_ids(&before));
            prop_assert_eq!(added_days(&ledger).ok(), added_days(&before).ok());
            for (line_id, was) in before.lines(&everything) {
                let mut wanted = was.clone();
                wanted.tags.remove(&id);
                prop_assert_eq!(ledger.line(line_id), Some(&wanted));
            }
            let houses = before.houses().map(|(house, _)| Filter::house(house));
            for filter in houses.chain([everything]) {
                let (now, was) = (ledger.totals(&filter), before.totals(&filter));
                prop_assert_eq!(now.basis(), was.basis());
                prop_assert_eq!(now.mileage(), was.mileage());
                prop_assert_eq!(now.lines(), was.lines());
                for (heading, _) in before.headings() {
                    prop_assert_eq!(now.heading(heading).money, was.heading(heading).money);
                }
            }
        }
        prop_assert_eq!(ledger.tags().count(), 0);
    }

    #[test]
    fn no_two_tags_share_a_name_ignoring_case_apostrophes_and_surrounding_spaces(
        steps in steps(),
        spaces in " {0,3}",
        upper in any::<bool>(),
        mark in select(vec!["'", "\u{2018}", "\u{2019}"]),
    ) {
        let ledger = play(&steps);
        let plain: BTreeSet<_> = ledger
            .tags()
            .map(|(_, tag)| tag.name.trim().to_lowercase().replace('\u{2019}', "'"))
            .collect();
        prop_assert_eq!(plain.len(), ledger.tags().count());
        for (_, tag) in ledger.tags() {
            let name = if upper { tag.name.to_uppercase() } else { tag.name.to_lowercase() };
            let name = name.replace(['\'', '\u{2019}'], mark);
            let again = Tag { name: format!("{spaces}{name}{spaces}"), colour: tag.colour };
            let mut tried = ledger.clone();
            let refused = tried.apply(Action::AddTag(again));
            let shares = matches!(refused, Err(ActionError::Breaks(CheckError::TagsShareName { .. })));
            prop_assert!(shares, "{refused:?}");
            prop_assert_eq!(&tried, &ledger);
        }
    }

    #[test]
    fn a_line_that_is_not_there_gives_no_such_line_and_changes_nothing(steps in steps()) {
        let mut ledger = Ledger::default();
        for step in &steps {
            let before = ledger.clone();
            let action = step.action(&ledger);
            let id = match &action {
                Action::EditLine(id, _) | Action::DeleteLine(id) => *id,
                _ => {
                    ledger.apply(action).ok();
                    continue;
                }
            };
            let result = ledger.apply(action);
            if line_ids(&before).contains(&id) {
                continue;
            }
            prop_assert_eq!(result, Err(ActionError::NoSuchLine(id)));
            prop_assert_eq!(&ledger, &before);
        }
    }

    #[test]
    fn totals_add_up_the_lines_and_keep_miles_out_of_the_basis(steps in steps(), search in search()) {
        let ledger = play(&steps);
        let houses = ledger.houses().map(|(id, _)| Filter::house(id));
        for filter in houses.chain([Filter::default(), Filter::payee("marco"), search.filter(&ledger)]) {
            let totals = ledger.totals(&filter);
            let (cents, tenths) = sums(&ledger, &filter);
            prop_assert_eq!(totals.basis().cents(), cents);
            prop_assert_eq!(u64::from(totals.mileage().miles.tenths()), tenths.min(u64::from(u32::MAX)));
            prop_assert_eq!(totals.lines(), ledger.lines(&filter).count());
            for (heading, _) in ledger.headings() {
                let lines: Vec<_> = ledger.lines(&filter).filter(|(_, line)| line.heading == heading).collect();
                let money = lines.iter().filter_map(|(_, l)| match l.amount {
                    Amount::Money(money) => Some(money.cents()),
                    Amount::Mileage(_) | Amount::Miles(_) => None,
                }).sum::<i64>();
                let mileage = lines.iter().filter_map(|(_, l)| match l.amount {
                    Amount::Mileage(money) => Some(money.cents()),
                    Amount::Money(_) | Amount::Miles(_) => None,
                }).sum::<i64>();
                let miles = lines.iter().filter_map(|(_, l)| match l.amount {
                    Amount::Miles(miles) => Some(miles),
                    Amount::Money(_) | Amount::Mileage(_) => None,
                }).sum::<Miles>();
                prop_assert_eq!(totals.heading(heading).money.cents(), money);
                prop_assert_eq!(totals.heading(heading).mileage.money.cents(), mileage);
                prop_assert_eq!(totals.heading(heading).mileage.miles, miles);
                prop_assert_eq!(totals.heading(heading).lines, lines.len());
            }
        }
    }

    #[test]
    fn a_tag_splits_the_lines_into_those_with_it_and_those_without(steps in steps(), search in search()) {
        let ledger = play(&steps);
        let whole = Filter {
            tagged: Tagged::Any,
            ..search.filter(&ledger)
        };
        for (tag, _) in ledger.tags() {
            for join in [Join::Either, Join::Both] {
                let half = |wanted| Filter {
                    tagged: Tagged::chosen(join, [(tag, wanted)].into()),
                    ..whole.clone()
                };
                let (with, without) = (shown(&ledger, &half(Wanted::With)), shown(&ledger, &half(Wanted::Without)));
                prop_assert!(with.is_disjoint(&without));
                prop_assert_eq!(with.union(&without).copied().collect::<BTreeSet<_>>(), shown(&ledger, &whole));
                prop_assert!(ledger.lines(&half(Wanted::With)).all(|(_, line)| line.tags.contains(&tag)));
            }
        }
    }

    #[test]
    fn two_tags_together_show_the_lines_with_both_or_with_either(steps in steps()) {
        let ledger = play(&steps);
        let one = |tag| shown(&ledger, &with(Join::Either, &[tag]));
        for (a, _) in ledger.tags() {
            for (b, _) in ledger.tags() {
                prop_assert_eq!(shown(&ledger, &with(Join::Either, &[a, b])), &one(a) | &one(b));
                prop_assert_eq!(shown(&ledger, &with(Join::Both, &[a, b])), &one(a) & &one(b));
            }
        }
    }

    #[test]
    fn no_tags_shows_exactly_the_lines_that_no_tag_would_show(steps in steps()) {
        let ledger = play(&steps);
        let untagged = shown(&ledger, &Filter { tagged: Tagged::Untagged, ..Filter::default() });
        let mut rest = shown(&ledger, &Filter::default());
        for (tag, _) in ledger.tags() {
            rest = &rest - &shown(&ledger, &with(Join::Either, &[tag]));
        }
        prop_assert_eq!(untagged, rest);
    }

    #[test]
    fn an_empty_filter_shows_every_line(steps in steps()) {
        let ledger = play(&steps);
        let added = ledger.houses().map(|(id, _)| ledger.lines(&Filter::house(id)).count()).sum::<usize>();
        let blank = Filter { words: "  ".to_owned(), ..Filter::default() };
        prop_assert_eq!(shown(&ledger, &Filter::default()).len(), added);
        prop_assert_eq!(shown(&ledger, &blank), shown(&ledger, &Filter::default()));
        prop_assert_eq!(with(Join::Either, &[]), Filter::default());
        prop_assert_eq!(with(Join::Both, &[]), Filter::default());
    }

    #[test]
    fn another_search_word_never_adds_lines(steps in steps(), search in search(), word in word()) {
        let ledger = play(&steps);
        let filter = search.filter(&ledger);
        for words in [format!("{} {word}", filter.words), format!("{word} {}", filter.words)] {
            let narrower = Filter { words, ..filter.clone() };
            prop_assert!(shown(&ledger, &narrower).is_subset(&shown(&ledger, &filter)));
        }
    }

    #[test]
    fn a_line_is_found_by_each_form_of_what_it_shows(steps in steps()) {
        let ledger = play(&steps);
        for (id, line) in ledger.lines(&Filter::default()) {
            let amount = line.amount.to_string();
            let heading = ledger.heading(line.heading).map(|heading| heading.name.clone());
            let tags = line.tags.iter().filter_map(|tag| ledger.tag(*tag)).map(|tag| tag.name.clone());
            let forms = [
                line.payee.clone(),
                line.note.clone(),
                amount.replace(',', ""),
                amount.replace('$', ""),
                amount.replace([',', '$'], ""),
                amount,
            ];
            let day = line.date.map(|day| day.to_string());
            for words in forms.into_iter().chain(heading).chain(tags).chain(day) {
                let found = shown(&ledger, &Filter { words: words.clone(), ..Filter::default() });
                prop_assert!(found.contains(&id), "{words:?} does not find {line:?}");
            }
        }
    }

    #[test]
    fn commas_between_search_words_change_nothing(
        steps in steps(),
        search in search(),
        words in vec("[a-zA-Z0-9$]{1,2}", 1..4),
        comma in select(vec![", ", " ,", " , ", ",, "]),
    ) {
        let ledger = play(&steps);
        let saying = |words| Filter { words, ..search.filter(&ledger) };
        prop_assert_eq!(
            shown(&ledger, &saying(words.join(comma))),
            shown(&ledger, &saying(words.join(" ")))
        );
    }

    #[test]
    fn a_heading_filter_shows_exactly_that_headings_lines(steps in steps()) {
        let ledger = play(&steps);
        let houses = ledger.houses().map(|(id, _)| Filter::house(id));
        for filter in houses.chain([Filter::default(), Filter::payee("marco")]) {
            for (heading, _) in ledger.headings() {
                let under = Filter { heading: Some(heading), ..filter.clone() };
                let wanted: Vec<LineId> = ledger
                    .lines(&filter)
                    .filter(|(_, line)| line.heading == heading)
                    .map(|(id, _)| id)
                    .collect();
                let found: Vec<LineId> = ledger.lines(&under).map(|(id, _)| id).collect();
                prop_assert_eq!(found, wanted);
            }
        }
    }

    #[test]
    fn a_house_filter_shows_exactly_that_houses_lines(steps in steps()) {
        let ledger = play(&steps);
        let all = ledger.lines(&Filter::default()).count();
        let mut seen = 0;
        for (id, _) in ledger.houses() {
            for (_, line) in ledger.lines(&Filter::house(id)) {
                prop_assert_eq!(line.house, id);
                seen += 1;
            }
        }
        prop_assert_eq!(seen, all);
    }

    #[test]
    fn a_payee_is_one_person_however_its_apostrophe_is_typed(
        (words, marks) in (
            vec("[a-z]{1,6}", 2..4),
            vec(select(vec!['\'', '\u{2018}', '\u{2019}']), 1..6),
        )
    ) {
        let spellings: Vec<String> = marks.iter().map(|mark| words.join(&mark.to_string())).collect();
        let mut ledger = Ledger::default();
        ledger.apply(Action::AddHouse(House { name: "12 Sample Street".to_owned(), town: String::new() })).unwrap();
        ledger.apply(Action::AddHeading(Heading {
            name: "Repairs".to_owned(),
            colour: Colour::Blue,
            drawing: Drawing::Keys,
        })).unwrap();
        let house = ledger.houses().next().unwrap().0;
        let heading = ledger.headings().next().unwrap().0;
        for spelling in &spellings {
            let line = Line {
                house,
                heading,
                amount: Amount::Money(Money::from_cents(1_000).unwrap()),
                payee: spelling.clone(),
                date: None,
                note: String::new(),
                tags: BTreeSet::new(),
            };
            ledger.apply(Action::AddLine { line, added: Date::new(2026, 12, 20).unwrap() }).unwrap();
        }
        let last = spellings.last().unwrap();
        prop_assert_eq!(ledger.payees(), vec![last.as_str()]);
        let paid = ledger.paid(&Filter::house(house));
        prop_assert_eq!(paid.len(), 1);
        prop_assert_eq!(&paid[0].name, last);
        for spelling in &spellings {
            let theirs: Vec<&String> = ledger.lines(&Filter::payee(spelling)).map(|(_, l)| &l.payee).collect();
            prop_assert_eq!(theirs, spellings.iter().collect::<Vec<_>>());
        }
    }

    #[test]
    fn payee_suggestions_name_each_person_once(steps in steps()) {
        let ledger = play(&steps);
        let payees = ledger.payees();
        for (i, payee) in payees.iter().enumerate() {
            prop_assert!(!payee.trim().is_empty());
            prop_assert!(ledger.lines(&Filter::payee(payee)).next().is_some());
            for other in &payees[i + 1..] {
                prop_assert!(ledger.lines(&Filter::payee(payee)).all(|(_, l)| l.payee != *other));
            }
        }
        for (_, line) in ledger.lines(&Filter::default()) {
            let suggested = payees.iter().any(|payee| {
                ledger.lines(&Filter::payee(payee)).any(|(_, l)| l.payee == line.payee)
            });
            prop_assert_eq!(suggested, !line.payee.trim().is_empty());
        }
    }

    #[test]
    fn the_last_house_opened_comes_first_and_every_house_shows_once(
        steps in steps(),
        opened in vec(any::<usize>(), 1..12),
    ) {
        let ledger = play(&steps);
        let mut recent = Recent::default();
        let houses: Vec<_> = ledger.houses().map(|(id, _)| id).collect();
        for pick in opened.iter().filter(|_| !houses.is_empty()) {
            let id = houses[pick % houses.len()];
            recent.opened(id);
            let listed: Vec<_> = recent.houses(&ledger).into_iter().map(|(id, _)| id).collect();
            let all: BTreeSet<_> = ledger.houses().map(|(id, _)| id).collect();
            prop_assert_eq!(listed.len(), all.len());
            prop_assert_eq!(listed.iter().copied().collect::<BTreeSet<_>>(), all);
            prop_assert_eq!(listed.first(), Some(&id));
        }
    }

    #[test]
    fn the_book_reads_back_as_it_was_written(steps in steps()) {
        let ledger = play(&steps);
        let text = format::encode(&ledger).map_err(|e| TestCaseError::fail(e.to_string()))?;
        prop_assert_eq!(format::decode(text.as_bytes()).ok(), Some(ledger));
    }

    #[test]
    fn a_book_from_before_tags_opens_as_the_same_book_with_none(steps in steps()) {
        let mut ledger = play(&steps);
        let tags: Vec<TagId> = ledger.tags().map(|(id, _)| id).collect();
        for tag in tags {
            ledger.apply(Action::DeleteTag(tag)).unwrap();
        }
        let mut file: Value = serde_json::from_str(&format::encode(&ledger).unwrap()).unwrap();
        file["version"] = 1.into();
        file["ledger"].as_object_mut().unwrap().remove("tags").unwrap();
        for line in file["ledger"]["lines"].as_object_mut().unwrap().values_mut() {
            line.as_object_mut().unwrap().remove("tags").unwrap();
        }
        prop_assert_eq!(format::decode(file.to_string().as_bytes()).ok(), Some(ledger));
    }
}

#[test]
fn a_reopened_store_holds_every_change() {
    let few = Config {
        cases: 12,
        ..Config::default()
    };
    let made = RefCell::new(BTreeSet::new());
    let failed = |e: &dyn std::error::Error| TestCaseError::fail(e.to_string());
    let outcome = TestRunner::new(few).run(&vec(step(), 30..50), |steps| {
        let dir = tempfile::tempdir().map_err(|e| failed(&e))?;
        let mut store = Store::open(dir.path().join("book")).map_err(|e| failed(&e))?;
        let mut model = Ledger::default();
        let start = [
            Action::AddHouse(House {
                name: "1 First".to_owned(),
                town: String::new(),
            }),
            Action::AddHeading(Heading {
                name: "Repairs".to_owned(),
                colour: Colour::Blue,
                drawing: Drawing::Keys,
            }),
        ];
        for action in start {
            prop_assert_eq!(store.apply(action.clone()).ok(), model.apply(action).ok());
        }
        for step in &steps {
            let action = step.action(store.ledger());
            match (store.apply(action.clone()), model.apply(action)) {
                (Ok(saved), Ok(applied)) => {
                    prop_assert_eq!(saved, applied);
                    made.borrow_mut().insert(kind(&applied));
                }
                (Err(ApplyError::Rejected(refused)), Err(error)) => prop_assert_eq!(refused, error),
                (saved, applied) => prop_assert!(false, "{saved:?} but {applied:?}"),
            }
        }
        drop(store);
        let store = Store::open(dir.path().join("book")).map_err(|e| failed(&e))?;
        prop_assert_eq!(store.ledger(), &model);
        Ok(())
    });
    assert!(outcome.is_ok(), "{outcome:?}");
    assert_eq!(made.borrow().len(), 10, "{made:?}");
}

fn kind(applied: &Applied) -> &'static str {
    match applied {
        Applied::HouseAdded(_) => "house added",
        Applied::HeadingAdded(_) => "heading added",
        Applied::HeadingEdited(_) => "heading edited",
        Applied::TagAdded(_) => "tag added",
        Applied::TagEdited(_) => "tag edited",
        Applied::TagDeleted(_) => "tag deleted",
        Applied::LineAdded(_) => "line added",
        Applied::LineEdited(_) => "line edited",
        Applied::LineDeleted(_) => "line deleted",
        Applied::PayeeRenamed { .. } => "payee renamed",
    }
}
