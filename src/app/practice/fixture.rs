use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::num::TryFromIntError;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::format;
use crate::ledger::{
    Action, ActionError, Amount, Applied, Colour, Date, DateError, Drawing, Filter, Heading,
    HeadingId, House, HouseId, Ledger, Line, Miles, Money, MoneyError, Rate, Tag, TagId, Trip,
};
use crate::store::{self, ApplyError, OpenError, Store};

static NEXT: AtomicU32 = AtomicU32::new(0);

pub(in crate::app) struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Fill {
    Empty,
    Bare,
    Few,
    Many,
    Long,
    One,
    Credits,
    Headings(usize),
    Tagged,
    Full,
}

const MORE_HEADINGS: [&str; 12] = [
    "Insurance",
    "Inspection",
    "Appraisal",
    "Survey",
    "Roofing",
    "Plumbing",
    "Electric",
    "Painting",
    "Flooring",
    "Landscaping",
    "Cleaning",
    "Moving",
];

const TAGS: [(&str, Colour); 8] = [
    ("Undecided", Colour::Yellow),
    ("Kitchen study", Colour::Green),
    ("Ask the county", Colour::Pink),
    ("Tools", Colour::Blue),
    ("Rental half", Colour::Purple),
    (
        "Might come back from the insurance after the storm",
        Colour::Orange,
    ),
    ("Paid in cash", Colour::Teal),
    ("Shared", Colour::Grey),
];

pub(in crate::app) const LONG_NOTE: &str = "Picked up the second load of deck boards after the first \
    batch came warped from the yard, then waited almost an hour while they cut the posts to \
    length and found the right carriage bolts, washers and joist hangers for the back steps. \
    The clerk said the stain we wanted is on back order until next month, so I bought the \
    cedar tone instead and kept the receipt in the glove box in case it looks wrong on the \
    rails. Also grabbed two tubes of caulk, a box of screws and a new blade for the saw \
    before closing time.";

#[derive(Debug, thiserror::Error)]
pub(in crate::app) enum FixtureError {
    #[error("could not make a scratch folder {path}: {source}")]
    Folder { path: PathBuf, source: io::Error },
    #[error("could not clear the old scratch folder {path}: {source}")]
    Clear { path: PathBuf, source: io::Error },
    #[error("could not write the practice book as JSON: {0}")]
    Encode(serde_json::Error),
    #[error("could not write the practice book {path}: {source}")]
    Write { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Open(#[from] OpenError),
    #[error(transparent)]
    Rejected(#[from] ActionError),
    #[error(transparent)]
    OpenHouse(#[from] ApplyError),
    #[error(transparent)]
    Money(#[from] MoneyError),
    #[error("a fixture day is not a date: {0}")]
    Day(#[from] DateError),
    #[error("a fixture month or day is too large: {0}")]
    Calendar(#[from] TryFromIntError),
    #[error("the fixture did not get the id it expected")]
    Unexpected,
    #[error("the tagged practice book has no house to fill with lines")]
    NoHouseToFill,
    #[error("adding the practice tag {0} did not give a tag")]
    TagNotAdded(&'static str),
}

pub(in crate::app) struct Made {
    pub(in crate::app) store: Store,
    pub(in crate::app) scratch: Scratch,
    pub(in crate::app) house: Option<HouseId>,
}

pub(in crate::app) fn make(fill: Fill) -> Result<Made, FixtureError> {
    let path = std::env::temp_dir().join(format!(
        "black-phoebe-fixture-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    match fs::remove_dir_all(&path) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(source) => {
            return Err(FixtureError::Clear {
                path: path.clone(),
                source,
            });
        }
    }
    fs::create_dir_all(&path).map_err(|source| FixtureError::Folder {
        path: path.clone(),
        source,
    })?;
    let scratch = Scratch(path.clone());
    let mut ledger = Ledger::default();
    let opened = match fill {
        Fill::Empty => Vec::new(),
        Fill::Bare => bare(&mut ledger)?,
        Fill::Few => few(&mut ledger)?,
        Fill::Many => many(&mut ledger)?,
        Fill::Long => long(&mut ledger)?,
        Fill::One => one(&mut ledger)?,
        Fill::Credits => credits(&mut ledger)?,
        Fill::Tagged => tagged(&mut ledger)?,
        Fill::Full => full(&mut ledger)?,
        Fill::Headings(count) => headings(&mut ledger, count)?,
    };
    let book = path.join(store::BOOK);
    let text = format::encode(&ledger).map_err(FixtureError::Encode)?;
    fs::write(&book, text).map_err(|source| FixtureError::Write { path: book, source })?;
    let mut store = Store::open(path)?;
    for &house in &opened {
        store.open_house(house);
    }
    Ok(Made {
        store,
        scratch,
        house: opened.last().copied(),
    })
}

fn house(ledger: &mut Ledger, name: &str, town: &str) -> Result<HouseId, FixtureError> {
    let house = House {
        name: name.to_owned(),
        town: town.to_owned(),
    };
    let Applied::HouseAdded(id) = ledger.apply(Action::AddHouse(house))? else {
        return Err(FixtureError::Unexpected);
    };
    Ok(id)
}

fn heading(
    ledger: &mut Ledger,
    name: &str,
    colour: Colour,
    drawing: Drawing,
) -> Result<HeadingId, FixtureError> {
    let heading = Heading {
        name: name.to_owned(),
        colour,
        drawing,
    };
    let Applied::HeadingAdded(id) = ledger.apply(Action::AddHeading(heading))? else {
        return Err(FixtureError::Unexpected);
    };
    Ok(id)
}

type Row<'a, A> = (HeadingId, A, &'a str, Option<(u16, u8, u8)>, &'a str);

fn add(ledger: &mut Ledger, house: HouseId, row: Row<i64>) -> Result<(), FixtureError> {
    let (heading, cents, payee, date, note) = row;
    let amount = Amount::Money(Money::from_cents(cents)?);
    put(ledger, house, (heading, amount, payee, date, note))
}

fn put(ledger: &mut Ledger, house: HouseId, row: Row<Amount>) -> Result<(), FixtureError> {
    let (heading, amount, payee, date, note) = row;
    let line = Line {
        house,
        heading,
        amount,
        payee: payee.to_owned(),
        date: date.map(|(y, m, d)| Date::new(y, m, d)).transpose()?,
        note: note.to_owned(),
        tags: BTreeSet::new(),
    };
    ledger.apply(Action::AddLine {
        line,
        added: Date::new(2026, 12, 10)?,
    })?;
    Ok(())
}

fn bare(ledger: &mut Ledger) -> Result<Vec<HouseId>, FixtureError> {
    let wren = house(ledger, "14 Wren Lane", "Maple Hollow")?;
    Ok(vec![wren])
}

fn few(ledger: &mut Ledger) -> Result<Vec<HouseId>, FixtureError> {
    let wren = house(ledger, "14 Wren Lane", "Maple Hollow")?;
    let cedar = house(ledger, "203 Cedar Court", "Brookfield")?;
    let buy = heading(ledger, "Purchase", Colour::Blue, Drawing::Keys)?;
    let fix = heading(ledger, "Repairs", Colour::Red, Drawing::Hammer)?;
    let wood = heading(ledger, "Materials", Colour::Yellow, Drawing::Lumber)?;
    let rows = [
        (
            buy,
            8_450_000,
            "Sunrise Title Co.",
            Some((2026, 9, 2)),
            "Closing",
        ),
        (fix, 120_000, "Ollie Pratt", Some((2026, 9, 14)), "Gutters"),
        (wood, 46_218, "Hilltop Supply", Some((2026, 9, 16)), ""),
        (wood, 18_940, "Hilltop Supply", None, "Trim boards"),
    ];
    for row in rows {
        add(ledger, wren, row)?;
    }
    Ok(vec![cedar, wren])
}

fn one(ledger: &mut Ledger) -> Result<Vec<HouseId>, FixtureError> {
    let finch = house(ledger, "7 Finch Street", "Brookfield")?;
    let loan = heading(ledger, "Loan", Colour::Teal, Drawing::Bank)?;
    let rows = [
        (412_500, Some((2026, 3, 4)), "Points"),
        (96_210, Some((2026, 4, 1)), "April interest"),
        (96_210, Some((2026, 5, 1)), "May interest"),
        (96_210, None, "June interest"),
    ];
    for (cents, date, note) in rows {
        add(
            ledger,
            finch,
            (loan, cents, "Riverbend Credit Union", date, note),
        )?;
    }
    Ok(vec![finch])
}

fn headings(ledger: &mut Ledger, count: usize) -> Result<Vec<HouseId>, FixtureError> {
    let opened = many(ledger)?;
    let Some(&pike) = opened.last() else {
        return Err(FixtureError::Unexpected);
    };
    let extra = count.saturating_sub(ledger.headings().count());
    let looks = Colour::ALL
        .into_iter()
        .cycle()
        .zip(Drawing::ALL.into_iter().cycle());
    for ((name, (colour, drawing)), share) in
        MORE_HEADINGS.into_iter().take(extra).zip(looks).zip(2i64..)
    {
        let id = heading(ledger, name, colour, drawing)?;
        add(
            ledger,
            pike,
            (
                id,
                1_000_000 / share,
                "Rivers & Sons",
                Some((2026, 11, 3)),
                name,
            ),
        )?;
    }
    Ok(opened)
}

fn credits(ledger: &mut Ledger) -> Result<Vec<HouseId>, FixtureError> {
    let lark = house(ledger, "9 Lark Road", "Maple Hollow")?;
    let buy = heading(ledger, "Purchase", Colour::Blue, Drawing::Keys)?;
    let fix = heading(ledger, "Repairs", Colour::Red, Drawing::Hammer)?;
    let wood = heading(ledger, "Materials", Colour::Yellow, Drawing::Lumber)?;
    let rows = [
        (
            buy,
            8_450_000,
            "Sunrise Title Co.",
            Some((2026, 9, 2)),
            "Closing",
        ),
        (fix, 120_000, "Ollie Pratt", Some((2026, 9, 14)), "Gutters"),
        (
            fix,
            64_000,
            "Ollie Pratt",
            Some((2026, 9, 21)),
            "Porch steps",
        ),
        (
            fix,
            -15_000,
            "Ollie Pratt",
            Some((2026, 9, 28)),
            "Unused shingles",
        ),
        (
            wood,
            -5_000,
            "Hilltop Supply",
            Some((2026, 10, 2)),
            "Returned trim",
        ),
    ];
    for row in rows {
        add(ledger, lark, row)?;
    }
    Ok(vec![lark])
}

fn long(ledger: &mut Ledger) -> Result<Vec<HouseId>, FixtureError> {
    let opened = few(ledger)?;
    let Some(&wren) = opened.last() else {
        return Err(FixtureError::Unexpected);
    };
    let wood = heading(ledger, "Deck", Colour::Teal, Drawing::Lumber)?;
    let fix = heading(ledger, "Plumbing", Colour::Green, Drawing::Hammer)?;
    let payees = [
        "Hilltop Supply",
        "Corner Hardware",
        "Oak & Iron Lumber",
        "Hilltop Supply",
        "Ridgeline Rentals",
        " Corner Hardware  ",
        "Bay Fasteners",
        "Hilltop Supply",
        "Pine Street Paint",
        "Cobb Concrete",
        "Hilltop Supply",
        "Delta Deck Co.",
        "Oak & Iron Lumber",
        "Summit Stain",
        "Hilltop Supply",
        "Fern Glass",
        "Marsh Hauling",
    ];
    let notes = ["Deck boards", "", "Screws and hangers", "Posts"];
    for n in 0..170_u8 {
        let i = usize::from(n);
        add(
            ledger,
            wren,
            (
                wood,
                1_250 + i64::from(n) * 731 % 40_000,
                payees[i % payees.len()],
                Some((2026, 1 + n % 12, 1 + n % 28)),
                notes[i % notes.len()],
            ),
        )?;
    }
    add(
        ledger,
        wren,
        (
            fix,
            -32_500,
            "Valley Plumbing",
            Some((2026, 10, 3)),
            "Returned the spare water heater",
        ),
    )?;
    add(
        ledger,
        wren,
        (
            wood,
            84_310,
            "Oak & Iron Lumber",
            Some((2026, 10, 4)),
            LONG_NOTE,
        ),
    )?;
    Ok(opened)
}

fn many(ledger: &mut Ledger) -> Result<Vec<HouseId>, FixtureError> {
    let wren = house(ledger, "14 Wren Lane", "Maple Hollow")?;
    let cedar = house(ledger, "203 Cedar Court", "Brookfield")?;
    let pike = house(ledger, "9 Old Pike Road", "Stillwater")?;
    let finch = house(ledger, "57 Finch Street", "Maple Hollow")?;
    let buy = heading(ledger, "Purchase", Colour::Blue, Drawing::Keys)?;
    let fix = heading(ledger, "Repairs", Colour::Red, Drawing::Hammer)?;
    let bank = heading(ledger, "Loan", Colour::Teal, Drawing::Bank)?;
    let wood = heading(ledger, "Materials", Colour::Yellow, Drawing::Lumber)?;
    let crew = heading(ledger, "Labor", Colour::Green, Drawing::Handshake)?;
    let paper = heading(ledger, "Permits", Colour::Purple, Drawing::Papers)?;
    let tax = heading(ledger, "Taxes", Colour::Pink, Drawing::Coins)?;
    let power = heading(ledger, "Utilities", Colour::Orange, Drawing::Bulb)?;
    let rows: [Row<i64>; 26] = [
        (
            buy,
            11_275_000,
            "Sunrise Title Co.",
            Some((2026, 3, 4)),
            "Closing",
        ),
        (
            bank,
            412_500,
            "Riverbend Credit Union",
            Some((2026, 3, 4)),
            "Points",
        ),
        (
            bank,
            96_210,
            "Riverbend Credit Union",
            Some((2026, 4, 1)),
            "Interest",
        ),
        (
            bank,
            96_210,
            "Riverbend Credit Union",
            Some((2026, 5, 1)),
            "Interest",
        ),
        (fix, 640_000, "Ollie Pratt", Some((2026, 3, 18)), "New roof"),
        (
            fix,
            185_000,
            "Ollie Pratt",
            Some((2026, 4, 2)),
            "Porch steps",
        ),
        (
            fix,
            92_500,
            "Bright Spark Electric",
            Some((2026, 4, 9)),
            "Panel",
        ),
        (fix, 38_000, "Clearwater Plumbing", None, "Kitchen sink"),
        (
            wood,
            128_744,
            "Hilltop Supply",
            Some((2026, 3, 20)),
            "Shingles",
        ),
        (wood, 46_218, "Hilltop Supply", Some((2026, 3, 27)), ""),
        (
            wood,
            -8_412,
            "Hilltop Supply",
            Some((2026, 3, 29)),
            "Returned nails",
        ),
        (wood, 31_999, "Corner Hardware", Some((2026, 4, 3)), "Paint"),
        (wood, 12_050, "Corner Hardware", None, ""),
        (
            wood,
            64_300,
            "Oak & Iron Lumber",
            Some((2026, 4, 12)),
            "Deck boards",
        ),
        (
            crew,
            220_000,
            "Dee Marsh",
            Some((2026, 3, 22)),
            "Demo, 4 days",
        ),
        (crew, 165_000, "Dee Marsh", Some((2026, 4, 5)), "Drywall"),
        (
            crew,
            48_000,
            "Sam Whitlock",
            Some((2026, 4, 6)),
            "Haul away",
        ),
        (
            paper,
            35_000,
            "Stillwater County",
            Some((2026, 3, 10)),
            "Roof permit",
        ),
        (
            paper,
            12_500,
            "Stillwater County",
            Some((2026, 4, 10)),
            "Inspection",
        ),
        (
            tax,
            184_312,
            "Stillwater County",
            Some((2026, 4, 15)),
            "Half year",
        ),
        (power, 14_877, "Valley Power", Some((2026, 4, 2)), ""),
        (power, 6_210, "Valley Water", Some((2026, 4, 2)), ""),
        (power, 15_102, "Valley Power", Some((2026, 5, 2)), ""),
        (
            fix,
            27_500,
            "Clearwater Plumbing",
            Some((2026, 5, 6)),
            "Water heater",
        ),
        (
            crew,
            -20_000,
            "Sam Whitlock",
            Some((2026, 5, 8)),
            "Paid back",
        ),
        (wood, 9_865, "Corner Hardware", Some((2026, 5, 9)), "Caulk"),
    ];
    for row in rows {
        add(ledger, pike, row)?;
    }
    for (tenths, date, note) in [
        (184, Some((2026, 3, 20)), "Supply runs"),
        (92, Some((2026, 4, 3)), ""),
        (311, None, "To the county office"),
    ] {
        let miles = Amount::Miles(Trip {
            miles: Miles::from_tenths(tenths),
            rate: Rate::from_tenth_cents(700).unwrap_or_default(),
        });
        put(ledger, pike, (wood, miles, "Me", date, note))?;
    }
    let small = [
        (wren, buy, 8_450_000, "Sunrise Title Co."),
        (wren, fix, 120_000, "Ollie Pratt"),
        (cedar, buy, 15_990_000, "Sunrise Title Co."),
        (cedar, wood, 52_000, "Hilltop Supply"),
        (finch, buy, 6_300_000, "Sunrise Title Co."),
    ];
    for (house, heading, cents, payee) in small {
        add(
            ledger,
            house,
            (heading, cents, payee, Some((2026, 6, 1)), ""),
        )?;
    }
    Ok(vec![finch, cedar, wren, pike])
}

fn full(ledger: &mut Ledger) -> Result<Vec<HouseId>, FixtureError> {
    let opened = tagged(ledger)?;
    let Some(&pike) = opened.last() else {
        return Err(FixtureError::NoHouseToFill);
    };
    let tags: Vec<TagId> = ledger.tags().map(|(id, _)| id).collect();
    let headings: Vec<HeadingId> = ledger.headings().map(|(id, _)| id).collect();
    let owners = [
        "Alder", "Birch", "Cobb", "Delta", "Elm", "Fern", "Grove", "Harbor", "Iris",
    ];
    let trades = [
        "Lumber", "Tile", "Glass", "Paint", "Rentals", "Hauling", "Supply",
    ];
    let notes = [
        "Deck boards",
        "",
        "Joe’s order, screws and hangers",
        "Primer",
        "Sheet metal",
    ];
    for n in 0..271_u16 {
        let i = usize::from(n);
        let heading = match n % 8 {
            0..5 => headings[3],
            _ => headings[i / 8 % headings.len()],
        };
        let line = Line {
            house: pike,
            heading,
            amount: Amount::Money(Money::from_cents(1_250 + i64::from(n) * 7_310 % 190_000)?),
            payee: format!("{} {}", owners[i % owners.len()], trades[i % trades.len()]),
            date: Some(Date::new(
                2026,
                u8::try_from(1 + n / 28)?,
                u8::try_from(1 + n % 28)?,
            )?),
            note: notes[i % notes.len()].to_owned(),
            tags: tags
                .iter()
                .enumerate()
                .filter(|(at, _)| i % (3 + 2 * at) == 1)
                .map(|(_, id)| *id)
                .collect(),
        };
        ledger.apply(Action::AddLine {
            line,
            added: Date::new(2026, 12, 10)?,
        })?;
    }
    Ok(opened)
}

fn tagged(ledger: &mut Ledger) -> Result<Vec<HouseId>, FixtureError> {
    let opened = many(ledger)?;
    let mut tags = Vec::new();
    for (name, colour) in TAGS {
        let tag = Tag {
            name: name.to_owned(),
            colour,
        };
        let Applied::TagAdded(id) = ledger.apply(Action::AddTag(tag))? else {
            return Err(FixtureError::TagNotAdded(name));
        };
        tags.push(id);
    }
    for (note, picked) in [
        ("Paint", &[0_usize][..]),
        ("Caulk", &[0, 1]),
        ("Deck boards", &[5]),
        ("Returned nails", &[1, 2, 3]),
        ("Shingles", &[0, 1, 2, 3, 4, 5, 6, 7]),
        ("To the county office", &[2, 7]),
        ("New roof", &[3]),
        ("Porch steps", &[1, 4, 6]),
        ("Kitchen sink", &[5, 0, 2]),
        ("Points", &[2]),
        ("Half year", &[6, 7]),
    ] {
        let found = ledger
            .lines(&Filter::default())
            .find(|(_, line)| line.note == note)
            .map(|(id, line)| (id, line.clone()));
        if let Some((id, mut line)) = found {
            line.tags = picked.iter().map(|&at| tags[at]).collect();
            ledger.apply(Action::EditLine(id, line))?;
        }
    }
    Ok(opened)
}
