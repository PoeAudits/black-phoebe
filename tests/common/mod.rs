use black_phoebe::ledger::{Action, Date, Heading, HouseId, Ledger, Line, Money, When};
use proptest::arbitrary::any;
use proptest::collection::vec;
use proptest::prop_oneof;
use proptest::sample::select;
use proptest::strategy::{Just, Strategy};

#[derive(Debug, Clone)]
pub enum Target {
    Existing(usize, HouseId),
    Stranger(HouseId),
}

#[derive(Debug, Clone)]
pub enum Step {
    AddHouse { name: String, town: String },
    Open(Target),
    AddLine(Target, Line),
}

impl Step {
    pub fn action(&self, ledger: &Ledger) -> Action {
        match self {
            Step::AddHouse { name, town } => Action::AddHouse {
                name: name.clone(),
                town: town.clone(),
            },
            Step::Open(target) => Action::OpenHouse(resolve(target, ledger)),
            Step::AddLine(target, line) => Action::AddLine {
                house: resolve(target, ledger),
                line: line.clone(),
            },
        }
    }
}

pub fn steps() -> impl Strategy<Value = Vec<Step>> {
    vec(step(), 0..30)
}

pub fn play(steps: &[Step]) -> Ledger {
    let mut ledger = Ledger::default();
    for step in steps {
        ledger.apply(step.action(&ledger)).ok();
    }
    ledger
}

fn resolve(target: &Target, ledger: &Ledger) -> HouseId {
    let houses = ledger.houses_by_recency();
    match target {
        Target::Existing(i, _) if !houses.is_empty() => houses[i % houses.len()].0,
        Target::Existing(_, stranger) | Target::Stranger(stranger) => *stranger,
    }
}

fn stranger() -> impl Strategy<Value = HouseId> {
    (1_000_000u64..2_000_000).prop_filter_map("a house id", |n| {
        serde_json::from_value(serde_json::Value::from(n)).ok()
    })
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        2 => ("[ a-zA-Z0-9]{0,12}", "\\PC{0,10}")
            .prop_map(|(name, town)| Step::AddHouse { name, town }),
        1 => target().prop_map(Step::Open),
        4 => (target(), line()).prop_map(|(target, line)| Step::AddLine(target, line)),
    ]
}

fn target() -> impl Strategy<Value = Target> {
    prop_oneof![
        9 => (any::<usize>(), stranger()).prop_map(|(i, fallback)| Target::Existing(i, fallback)),
        1 => stranger().prop_map(Target::Stranger),
    ]
}

fn line() -> impl Strategy<Value = Line> {
    let amount = prop_oneof![
        -100_000i64..=100_000,
        -Money::LIMIT_CENTS..=Money::LIMIT_CENTS,
    ]
    .prop_filter_map("an amount in range", |cents| Money::from_cents(cents).ok());
    (
        select(Heading::ALL.to_vec()),
        amount,
        "\\PC{0,12}",
        when(),
        "\\PC{0,20}",
    )
        .prop_map(|(heading, amount, payee, when, note)| Line {
            heading,
            amount,
            payee,
            when,
            note,
        })
}

fn when() -> impl Strategy<Value = When> {
    prop_oneof![
        Just(When::Undated),
        date().prop_map(When::On),
        date().prop_map(When::Through),
    ]
}

fn date() -> impl Strategy<Value = Date> {
    (1u16..=9999, 1u8..=12, 1u8..=28)
        .prop_filter_map("a real date", |(y, m, d)| Date::new(y, m, d).ok())
}
