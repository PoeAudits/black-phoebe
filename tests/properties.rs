mod common;

use std::collections::BTreeSet;

use black_phoebe::format;
use black_phoebe::ledger::{Action, Amount, Applied, Filter, Ledger, Miles};
use black_phoebe::recent::Recent;
use black_phoebe::store::Store;
use common::{play, steps};
use proptest::test_runner::{Config, TestCaseError, TestRunner};
use proptest::{prop_assert, prop_assert_eq, proptest};

fn sums(ledger: &Ledger, filter: &Filter) -> (i64, u64) {
    ledger
        .lines(filter)
        .fold((0, 0), |(cents, tenths), (_, line)| match line.amount {
            Amount::Money(money) => (cents + money.cents(), tenths),
            Amount::Miles(miles) => (cents, tenths + u64::from(miles.tenths())),
        })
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
                    prop_assert_eq!(changed, !matches!(applied, Applied::HouseOpened(_)));
                }
                Err(_) => prop_assert_eq!(&ledger, &before),
            }
        }
    }

    #[test]
    fn each_action_does_what_it_says(steps in steps()) {
        let mut ledger = Ledger::default();
        for step in &steps {
            let action = step.action(&ledger);
            let Ok(applied) = ledger.apply(action.clone()) else { continue };
            match (action, applied) {
                (Action::AddHouse(house), Applied::HouseAdded(id)) => {
                    let stored = ledger.house(id).cloned();
                    prop_assert_eq!(stored.as_ref().map(|h| h.name.as_str()), Some(house.name.trim()));
                    prop_assert_eq!(stored.as_ref().map(|h| h.town.as_str()), Some(house.town.trim()));
                }
                (Action::OpenHouse(asked), Applied::HouseOpened(id)) => prop_assert_eq!(asked, id),
                (Action::AddHeading(heading), Applied::HeadingAdded(id))
                | (Action::EditHeading(_, heading), Applied::HeadingEdited(id)) => {
                    let stored = ledger.heading(id).cloned();
                    prop_assert_eq!(stored.as_ref().map(|h| h.name.as_str()), Some(heading.name.trim()));
                    prop_assert_eq!(stored.map(|h| (h.colour, h.drawing)), Some((heading.colour, heading.drawing)));
                }
                (Action::AddLine(line), Applied::LineAdded(id)) => {
                    let all = Filter::default();
                    let stored = ledger.lines(&all).find(|(found, _)| *found == id).map(|(_, l)| l.clone());
                    prop_assert_eq!(stored, Some(line));
                }
                (action, applied) => prop_assert!(false, "{action:?} gave {applied:?}"),
            }
        }
    }

    #[test]
    fn totals_add_up_the_lines_and_keep_miles_out_of_the_basis(steps in steps()) {
        let ledger = play(&steps);
        let houses = ledger.houses().map(|(id, _)| Filter::house(id));
        for filter in houses.chain([Filter::default(), Filter::payee("marco")]) {
            let totals = ledger.totals(&filter);
            let (cents, tenths) = sums(&ledger, &filter);
            prop_assert_eq!(totals.basis().cents(), cents);
            prop_assert_eq!(u64::from(totals.miles().tenths()), tenths.min(u64::from(u32::MAX)));
            for (heading, _) in ledger.headings() {
                let lines: Vec<_> = ledger.lines(&filter).filter(|(_, line)| line.heading == heading).collect();
                let money = lines.iter().filter_map(|(_, l)| match l.amount {
                    Amount::Money(money) => Some(money.cents()),
                    Amount::Miles(_) => None,
                }).sum::<i64>();
                let miles = lines.iter().filter_map(|(_, l)| match l.amount {
                    Amount::Miles(miles) => Some(miles),
                    Amount::Money(_) => None,
                }).sum::<Miles>();
                prop_assert_eq!(totals.heading(heading).money.cents(), money);
                prop_assert_eq!(totals.heading(heading).miles, miles);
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
    fn the_last_house_added_or_opened_comes_first_and_every_house_shows_once(steps in steps()) {
        let mut ledger = Ledger::default();
        let mut recent = Recent::default();
        for step in &steps {
            let Ok(applied) = ledger.apply(step.action(&ledger)) else { continue };
            recent.note(applied);
            let listed: Vec<_> = recent.houses(&ledger).into_iter().map(|(id, _)| id).collect();
            let all: BTreeSet<_> = ledger.houses().map(|(id, _)| id).collect();
            prop_assert_eq!(listed.len(), all.len());
            prop_assert_eq!(listed.iter().copied().collect::<BTreeSet<_>>(), all);
            if let Applied::HouseAdded(id) | Applied::HouseOpened(id) = applied {
                prop_assert_eq!(listed.first(), Some(&id));
            }
        }
    }

    #[test]
    fn the_book_reads_back_as_it_was_written(steps in steps()) {
        let ledger = play(&steps);
        let text = format::encode(&ledger).map_err(|e| TestCaseError::fail(e.to_string()))?;
        prop_assert_eq!(format::decode(&text).ok(), Some(ledger));
    }
}

#[test]
fn a_reopened_store_holds_every_change() {
    let few = Config {
        cases: 3,
        ..Config::default()
    };
    let outcome = TestRunner::new(few).run(&steps(), |steps| {
        let dir = tempfile::tempdir().map_err(|e| TestCaseError::fail(e.to_string()))?;
        let path = dir.path().join("book");
        let ledger = {
            let mut store =
                Store::open(path.clone()).map_err(|e| TestCaseError::fail(e.to_string()))?;
            for step in &steps {
                store.apply(step.action(store.ledger())).ok();
            }
            store.ledger().clone()
        };
        let store = Store::open(path).map_err(|e| TestCaseError::fail(e.to_string()))?;
        prop_assert_eq!(store.ledger(), &ledger);
        prop_assert_eq!(ledger, play(&steps));
        Ok(())
    });
    assert!(outcome.is_ok(), "{outcome:?}");
}
