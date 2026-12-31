use std::collections::BTreeSet;
use std::fmt::Debug;

use black_phoebe::ledger::{
    Action, Amount, Colour, Date, Drawing, Filter, Heading, HeadingId, House, HouseId, Join,
    Ledger, Line, LineId, Miles, Money, Rate, Tag, TagId, Tagged, Trip, Wanted,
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
    AddHeading(Heading),
    EditHeading(Pick<HeadingId>, Heading),
    AddTag(Tag),
    EditTag(Pick<TagId>, Tag),
    DeleteTag(Pick<TagId>),
    AddLine(Pick<HouseId>, Pick<HeadingId>, Vec<Pick<TagId>>, Line, Date),
    EditLine(
        Pick<LineId>,
        Pick<HouseId>,
        Pick<HeadingId>,
        Vec<Pick<TagId>>,
        Line,
    ),
    DeleteLine(Pick<LineId>),
    RenamePayee(String, String),
}

impl Step {
    pub fn action(&self, ledger: &Ledger) -> Action {
        let houses = || ledger.houses().map(|(id, _)| id).collect::<Vec<_>>();
        let headings = || ledger.headings().map(|(id, _)| id).collect::<Vec<_>>();
        let tags = || ledger.tags().map(|(id, _)| id).collect::<Vec<_>>();
        let chosen = |picks: &[Pick<TagId>]| {
            let tags = tags();
            let known = picks.iter().filter(|_| !tags.is_empty());
            known.map(|pick| resolve(pick, &tags)).collect()
        };
        let lines = || line_ids(ledger);
        match self {
            Step::AddHouse(house) => Action::AddHouse(house.clone()),
            Step::AddHeading(heading) => Action::AddHeading(heading.clone()),
            Step::EditHeading(id, heading) => {
                Action::EditHeading(resolve(id, &headings()), heading.clone())
            }
            Step::AddTag(tag) => Action::AddTag(tag.clone()),
            Step::EditTag(id, tag) => Action::EditTag(resolve(id, &tags()), tag.clone()),
            Step::DeleteTag(id) => Action::DeleteTag(resolve(id, &tags())),
            Step::AddLine(house, heading, picks, line, added) => Action::AddLine {
                line: Line {
                    house: resolve(house, &houses()),
                    heading: resolve(heading, &headings()),
                    tags: chosen(picks),
                    ..line.clone()
                },
                added: *added,
            },
            Step::EditLine(id, house, heading, picks, line) => Action::EditLine(
                resolve(id, &lines()),
                Line {
                    house: resolve(house, &houses()),
                    heading: resolve(heading, &headings()),
                    tags: chosen(picks),
                    ..line.clone()
                },
            ),
            Step::DeleteLine(id) => Action::DeleteLine(resolve(id, &lines())),
            Step::RenamePayee(from, to) => Action::RenamePayee {
                from: from.clone(),
                to: to.clone(),
            },
        }
    }
}

pub fn line_ids(ledger: &Ledger) -> Vec<LineId> {
    ledger.lines(&Filter::default()).map(|(id, _)| id).collect()
}

pub fn steps() -> impl Strategy<Value = Vec<Step>> {
    vec(step(), 0..40)
}

#[derive(Debug, Clone)]
pub struct Search {
    house: Option<Pick<HouseId>>,
    heading: Option<Pick<HeadingId>>,
    payee: Option<String>,
    words: String,
    untagged: bool,
    join: Join,
    tags: Vec<(Pick<TagId>, Wanted)>,
}

impl Search {
    pub fn filter(&self, ledger: &Ledger) -> Filter {
        let houses = ledger.houses().map(|(id, _)| id).collect::<Vec<_>>();
        let headings = ledger.headings().map(|(id, _)| id).collect::<Vec<_>>();
        let tags = ledger.tags().map(|(id, _)| id).collect::<Vec<_>>();
        Filter {
            house: self.house.as_ref().map(|pick| resolve(pick, &houses)),
            heading: self.heading.as_ref().map(|pick| resolve(pick, &headings)),
            payee: self.payee.clone(),
            words: self.words.clone(),
            tagged: match self.untagged {
                true => Tagged::Untagged,
                false => Tagged::chosen(
                    self.join,
                    self.tags
                        .iter()
                        .map(|(pick, wanted)| (resolve(pick, &tags), *wanted))
                        .collect(),
                ),
            },
        }
    }
}

pub fn word() -> impl Strategy<Value = String> {
    prop_oneof![
        "[a-zA-Z0-9]{1,2}",
        "\\PC{1,3}",
        select(vec![
            "marco",
            "DEPOT",
            "$",
            "2026",
            "credit",
            "mi",
            "undecided"
        ])
        .prop_map(str::to_owned),
    ]
}

pub fn search() -> impl Strategy<Value = Search> {
    (
        option::weighted(0.3, pick()),
        option::weighted(0.2, pick()),
        option::weighted(0.2, payee()),
        prop_oneof![
            2 => Just(String::new()),
            1 => vec(word(), 1..3).prop_map(|words| words.join(" ")),
        ],
        any::<bool>(),
        select(vec![Join::Either, Join::Both]),
        vec((pick(), select(vec![Wanted::With, Wanted::Without])), 0..4),
    )
        .prop_map(
            |(house, heading, payee, words, untagged, join, tags)| Search {
                house,
                heading,
                payee,
                words,
                untagged,
                join,
                tags,
            },
        )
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
        2 => heading().prop_map(Step::AddHeading),
        1 => (pick(), heading()).prop_map(|(id, heading)| Step::EditHeading(id, heading)),
        2 => tag().prop_map(Step::AddTag),
        1 => (pick(), tag()).prop_map(|(id, tag)| Step::EditTag(id, tag)),
        1 => pick().prop_map(Step::DeleteTag),
        6 => (pick(), pick(), vec(pick(), 0..4), line(), date()).prop_map(|(house, heading, tags, line, added)| Step::AddLine(house, heading, tags, line, added)),
        2 => (pick(), pick(), pick(), vec(pick(), 0..4), line()).prop_map(|(id, house, heading, tags, line)| Step::EditLine(id, house, heading, tags, line)),
        1 => pick().prop_map(Step::DeleteLine),
        2 => (payee(), payee()).prop_map(|(from, to)| Step::RenamePayee(from, to)),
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

fn tag() -> impl Strategy<Value = Tag> {
    let name = prop_oneof![
        name(),
        select(vec![
            "Undecided",
            " undecided",
            "UNDECIDED ",
            "Dana's",
            "dana\u{2019}s"
        ])
        .prop_map(str::to_owned),
    ];
    (name, select(Colour::ALL.to_vec())).prop_map(|(name, colour)| Tag { name, colour })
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
            tags: BTreeSet::new(),
        })
}

fn amount() -> impl Strategy<Value = Amount> {
    let money = prop_oneof![
        -100_000i64..=100_000,
        -Money::LIMIT_CENTS..=Money::LIMIT_CENTS,
    ]
    .prop_filter_map("an amount in range", |cents| Money::from_cents(cents).ok());
    prop_oneof![
        4 => money.clone().prop_map(Amount::Money),
        1 => money.prop_map(Amount::Mileage),
        1 => (any::<u32>(), 0..Rate::LIMIT).prop_map(|(tenths, rate)| Amount::Miles(Trip {
            miles: Miles::from_tenths(tenths),
            rate: Rate::from_tenth_cents(rate).unwrap(),
        })),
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
