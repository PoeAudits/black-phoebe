mod common;

use std::collections::BTreeSet;

use black_phoebe::ledger::{Action, Applied, Filter, Heading, Ledger, Line};
use black_phoebe::store::{ApplyError, Store};
use common::{play, steps};
use proptest::{prop_assert, prop_assert_eq, proptest};

fn charges_minus_credits<'a>(lines: impl Iterator<Item = &'a Line>) -> i64 {
    let lines: Vec<&Line> = lines.collect();
    let charges: i64 = lines
        .iter()
        .filter(|line| !line.amount.is_credit())
        .map(|line| line.amount.cents())
        .sum();
    let credits: i64 = lines
        .iter()
        .filter(|line| line.amount.is_credit())
        .map(|line| line.amount.cents().abs())
        .sum();
    charges - credits
}

proptest! {
    #[test]
    fn saving_then_loading_gives_back_the_same_ledger(steps in steps()) {
        let dir = tempfile::tempdir().unwrap();
        let mut store = Store::open(dir.path().to_owned()).unwrap();
        for step in &steps {
            let applied = store.apply(step.action(store.ledger()));
            prop_assert!(!matches!(applied, Err(ApplyError::NotSaved(_))), "{applied:?}");
        }
        prop_assert_eq!(store.ledger(), &play(&steps));
        let reopened = Store::open(dir.path().to_owned()).unwrap();
        prop_assert_eq!(reopened.ledger(), store.ledger());
    }

    #[test]
    fn totals_are_the_lines_with_credits_subtracted(steps in steps()) {
        let ledger = play(&steps);
        let houses = ledger.houses_by_recency();
        let every_line = || houses.iter().flat_map(|(_, house)| house.lines.values());
        let everything = ledger.totals(&Filter::default());
        prop_assert_eq!(everything.basis().cents(), charges_minus_credits(every_line()));
        for heading in Heading::ALL {
            prop_assert_eq!(
                everything.heading(heading).cents(),
                charges_minus_credits(every_line().filter(|line| line.heading == heading))
            );
        }
        let mut per_house = 0;
        for (id, house) in &houses {
            let totals = ledger.totals(&Filter::house(*id));
            prop_assert_eq!(totals.basis().cents(), charges_minus_credits(house.lines.values()));
            for heading in Heading::ALL {
                prop_assert_eq!(
                    totals.heading(heading).cents(),
                    charges_minus_credits(house.lines.values().filter(|line| line.heading == heading))
                );
            }
            per_house += totals.basis().cents();
        }
        prop_assert_eq!(per_house, everything.basis().cents());
    }

    #[test]
    fn every_change_keeps_the_ledger_consistent(steps in steps()) {
        let mut ledger = Ledger::default();
        for step in &steps {
            let before = ledger.clone();
            let action = step.action(&ledger);
            let valid = match &action {
                Action::AddHouse { name, .. } => !name.trim().is_empty(),
                Action::OpenHouse(house) | Action::AddLine { house, .. } => before.house(*house).is_some(),
            };
            let applied = ledger.apply(action.clone());
            prop_assert_eq!(applied.is_ok(), valid, "{:?} gave {:?}", action, applied);
            match (action, applied) {
                (_, Err(_)) => prop_assert_eq!(&ledger, &before),
                (Action::AddHouse { name, town }, Ok(Applied::HouseAdded(id))) => {
                    prop_assert!(before.house(id).is_none());
                    let house = ledger.house(id).unwrap();
                    prop_assert_eq!(&house.name, name.trim());
                    prop_assert_eq!(&house.town, town.trim());
                    prop_assert_eq!(ledger.houses_by_recency()[0].0, id);
                }
                (Action::OpenHouse(house), Ok(Applied::HouseOpened(id))) => {
                    prop_assert_eq!(house, id);
                    prop_assert_eq!(ledger.houses_by_recency()[0].0, id);
                    prop_assert_eq!(ledger.house(id).map(|h| &h.lines), before.house(id).map(|h| &h.lines));
                }
                (Action::AddLine { house, line }, Ok(Applied::LineAdded(id))) => {
                    prop_assert!(before.lines(&Filter::default()).all(|(_, old, _)| old != id));
                    prop_assert_eq!(ledger.house(house).and_then(|h| h.lines.get(&id)), Some(&line));
                }
                (action, applied) => prop_assert!(false, "{action:?} gave the wrong outcome {applied:?}"),
            }
            let houses = ledger.houses_by_recency();
            let line_ids: Vec<_> = ledger.lines(&Filter::default()).map(|(_, id, _)| id).collect();
            prop_assert_eq!(line_ids.iter().collect::<BTreeSet<_>>().len(), line_ids.len());
            prop_assert_eq!(
                line_ids.len(),
                houses.iter().map(|(_, house)| house.lines.len()).sum::<usize>()
            );
            let text = serde_json::to_string(&ledger).unwrap();
            prop_assert_eq!(serde_json::from_str::<Ledger>(&text).ok(), Some(ledger.clone()));
        }
    }
}
