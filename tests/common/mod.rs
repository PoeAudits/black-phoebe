use std::fmt::Debug;

use black_phoebe::ledger::{
    Action, Amount, Colour, Date, Drawing, Filter, Heading, HeadingId, House, HouseId, Ledger,
    Line, LineId, Miles, Money,
};
use proptest::arbitrary::any;
use proptest::collection::vec;
use proptest::option;
use proptest::prop_oneof;
use proptest::sample::select;
use proptest::strategy::{Just, Strategy};
use serde::de::DeserializeOwned;

#[derive(Debug, Clone)]
pub enum Pick<T> {
    Existing(usize, T),
    Stranger(T),
}

#[derive(Debug, Clone)]
pub enum Step {
    AddHouse(House),
    Open(Pick<HouseId>),
    AddHeading(Heading),
    EditHeading(Pick<HeadingId>, Heading),
    AddLine(Pick<HouseId>, Pick<HeadingId>, Line, Date),
    EditLine(Pick<LineId>, Pick<HouseId>, Pick<HeadingId>, Line),
    DeleteLine(Pick<LineId>),
}

impl Step {
    pub fn action(&self, ledger: &Ledger) -> Action {
        let houses = || ledger.houses().map(|(id, _)| id).collect::<Vec<_>>();
        let headings = || ledger.headings().map(|(id, _)| id).collect::<Vec<_>>();
        let lines = || line_ids(ledger);
        match self {
            Step::AddHouse(house) => Action::AddHouse(house.clone()),
            Step::Open(house) => Action::OpenHouse(resolve(house, &houses())),
            Step::AddHeading(heading) => Action::AddHeading(heading.clone()),
            Step::EditHeading(id, heading) => {
                Action::EditHeading(resolve(id, &headings()), heading.clone())
            }
            Step::AddLine(house, heading, line, added) => Action::AddLine {
                line: Line {
                    house: resolve(house, &houses()),
                    heading: resolve(heading, &headings()),
                    ..line.clone()
                },
                added: *added,
            },
            Step::EditLine(id, house, heading, line) => Action::EditLine(
                resolve(id, &lines()),
                Line {
                    house: resolve(house, &houses()),
                    heading: resolve(heading, &headings()),
                    ..line.clone()
                },
            ),
            Step::DeleteLine(id) => Action::DeleteLine(resolve(id, &lines())),
        }
    }
}

pub fn line_ids(ledger: &Ledger) -> Vec<LineId> {
    ledger.lines(&Filter::default()).map(|(id, _)| id).collect()
}

pub fn steps() -> impl Strategy<Value = Vec<Step>> {
    vec(step(), 0..40)
}

pub fn play(steps: &[Step]) -> Ledger {
    let mut ledger = Ledger::default();
    for step in steps {
        ledger.apply(step.action(&ledger)).ok();
    }
    ledger
}

fn resolve<T: Copy>(pick: &Pick<T>, existing: &[T]) -> T {
    match pick {
        Pick::Existing(i, _) if !existing.is_empty() => existing[i % existing.len()],
        Pick::Existing(_, stranger) | Pick::Stranger(stranger) => *stranger,
    }
}

pub fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        2 => house().prop_map(Step::AddHouse),
        1 => pick().prop_map(Step::Open),
        2 => heading().prop_map(Step::AddHeading),
        1 => (pick(), heading()).prop_map(|(id, heading)| Step::EditHeading(id, heading)),
        6 => (pick(), pick(), line(), date()).prop_map(|(house, heading, line, added)| Step::AddLine(house, heading, line, added)),
        2 => (pick(), pick(), pick(), line()).prop_map(|(id, house, heading, line)| Step::EditLine(id, house, heading, line)),
        1 => pick().prop_map(Step::DeleteLine),
    ]
}

fn stranger<T: DeserializeOwned + Debug>() -> impl Strategy<Value = T> {
    (1_000_000u64..2_000_000).prop_filter_map("an id", |n| {
        serde_json::from_value(serde_json::Value::from(n)).ok()
    })
}

fn pick<T: DeserializeOwned + Debug + Clone>() -> impl Strategy<Value = Pick<T>> {
    prop_oneof![
        9 => (any::<usize>(), stranger()).prop_map(|(i, fallback)| Pick::Existing(i, fallback)),
        1 => stranger().prop_map(Pick::Stranger),
    ]
}

fn name() -> impl Strategy<Value = String> {
    "[ a-zA-Z0-9]{0,12}"
}

fn house() -> impl Strategy<Value = House> {
    (name(), "\\PC{0,10}").prop_map(|(name, town)| House { name, town })
}

fn heading() -> impl Strategy<Value = Heading> {
    (
        name(),
        select(Colour::ALL.to_vec()),
        select(Drawing::ALL.to_vec()),
    )
        .prop_map(|(name, colour, drawing)| Heading {
            name,
            colour,
            drawing,
        })
}

fn line() -> impl Strategy<Value = Line> {
    (
        stranger(),
        stranger(),
        amount(),
        payee(),
        option::of(date()),
        "\\PC{0,20}",
    )
        .prop_map(|(house, heading, amount, payee, date, note)| Line {
            house,
            heading,
            amount,
            payee,
            date,
            note,
        })
}

fn amount() -> impl Strategy<Value = Amount> {
    let money = prop_oneof![
        -100_000i64..=100_000,
        -Money::LIMIT_CENTS..=Money::LIMIT_CENTS,
    ]
    .prop_filter_map("an amount in range", |cents| Money::from_cents(cents).ok());
    prop_oneof![
        4 => money.prop_map(Amount::Money),
        1 => any::<u32>().prop_map(|tenths| Amount::Miles(Miles::from_tenths(tenths))),
    ]
}

fn payee() -> impl Strategy<Value = String> {
    prop_oneof![
        "\\PC{0,12}",
        select(vec![
            "Marco",
            " marco",
            "MARCO  ",
            "Home Depot",
            "home  depot",
            ""
        ])
        .prop_map(str::to_owned),
    ]
}

fn date() -> impl Strategy<Value = Date> {
    prop_oneof![
        (1u16..=9999, 1u8..=12, 1u8..=28),
        (Just(2026u16), Just(3u8), 1u8..=3),
    ]
    .prop_filter_map("a real date", |(y, m, d)| Date::new(y, m, d).ok())
}
