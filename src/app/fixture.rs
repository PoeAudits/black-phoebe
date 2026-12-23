use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::ledger::{
    Action, Amount, Applied, Colour, Date, Drawing, Heading, HeadingId, House, HouseId, Line,
    Miles, Money, MoneyError,
};
use crate::store::{ApplyError, OpenError, Store};

static NEXT: AtomicU32 = AtomicU32::new(0);

pub(super) struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fill {
    Empty,
    Bare,
    Few,
    Many,
    Long,
    One,
    Credits,
    Headings(usize),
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

pub(super) const LONG_NOTE: &str = "Picked up the second load of deck boards after the first \
    batch came warped from the yard, then waited almost an hour while they cut the posts to \
    length and found the right carriage bolts, washers and joist hangers for the back steps. \
    The clerk said the stain we wanted is on back order until next month, so I bought the \
    cedar tone instead and kept the receipt in the glove box in case it looks wrong on the \
    rails. Also grabbed two tubes of caulk, a box of screws and a new blade for the saw \
    before closing time.";

#[derive(Debug, thiserror::Error)]
pub(super) enum FixtureError {
    #[error("could not make a scratch folder {path}: {source}")]
    Folder { path: PathBuf, source: io::Error },
    #[error("could not clear the old scratch folder {path}: {source}")]
    Clear { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Open(#[from] OpenError),
    #[error(transparent)]
    Apply(#[from] ApplyError),
    #[error(transparent)]
    Money(#[from] MoneyError),
    #[error("the fixture did not get the id it expected")]
    Unexpected,
}

pub(super) struct Made {
    pub(super) store: Store,
    pub(super) scratch: Scratch,
    pub(super) houses: Vec<HouseId>,
}

pub(super) fn make(fill: Fill) -> Result<Made, FixtureError> {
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
    let mut store = Store::open(path)?;
    let houses = match fill {
        Fill::Empty => Vec::new(),
        Fill::Bare => bare(&mut store)?,
        Fill::Few => few(&mut store)?,
        Fill::Many => many(&mut store)?,
        Fill::Long => long(&mut store)?,
        Fill::One => one(&mut store)?,
        Fill::Credits => credits(&mut store)?,
        Fill::Headings(count) => headings(&mut store, count)?,
    };
    Ok(Made {
        store,
        scratch,
        houses,
    })
}

fn house(store: &mut Store, name: &str, town: &str) -> Result<HouseId, FixtureError> {
    let house = House {
        name: name.to_owned(),
        town: town.to_owned(),
    };
    match store.apply(Action::AddHouse(house))? {
        Applied::HouseAdded(id) => Ok(id),
        Applied::HouseOpened(_)
        | Applied::HeadingAdded(_)
        | Applied::HeadingEdited(_)
        | Applied::LineAdded(_)
        | Applied::LineEdited(_)
        | Applied::LineDeleted(_) => Err(FixtureError::Unexpected),
    }
}

fn heading(
    store: &mut Store,
    name: &str,
    colour: Colour,
    drawing: Drawing,
) -> Result<HeadingId, FixtureError> {
    let heading = Heading {
        name: name.to_owned(),
        colour,
        drawing,
    };
    match store.apply(Action::AddHeading(heading))? {
        Applied::HeadingAdded(id) => Ok(id),
        Applied::HouseAdded(_)
        | Applied::HouseOpened(_)
        | Applied::HeadingEdited(_)
        | Applied::LineAdded(_)
        | Applied::LineEdited(_)
        | Applied::LineDeleted(_) => Err(FixtureError::Unexpected),
    }
}

struct Entry<'a> {
    heading: HeadingId,
    amount: Amount,
    payee: &'a str,
    date: Option<(u16, u8, u8)>,
    note: &'a str,
}

type Row<'a> = (HeadingId, i64, &'a str, Option<(u16, u8, u8)>, &'a str);

fn dollars(cents: i64) -> Result<Amount, FixtureError> {
    Ok(Amount::Money(Money::from_cents(cents)?))
}

fn add(store: &mut Store, house: HouseId, entry: Entry) -> Result<(), FixtureError> {
    let line = Line {
        house,
        heading: entry.heading,
        amount: entry.amount,
        payee: entry.payee.to_owned(),
        date: entry.date.and_then(|(y, m, d)| Date::new(y, m, d).ok()),
        note: entry.note.to_owned(),
    };
    store.apply(Action::AddLine(line))?;
    Ok(())
}

fn bare(store: &mut Store) -> Result<Vec<HouseId>, FixtureError> {
    let wren = house(store, "14 Wren Lane", "Maple Hollow")?;
    store.apply(Action::OpenHouse(wren))?;
    Ok(vec![wren])
}

fn few(store: &mut Store) -> Result<Vec<HouseId>, FixtureError> {
    let wren = house(store, "14 Wren Lane", "Maple Hollow")?;
    let cedar = house(store, "203 Cedar Court", "Brookfield")?;
    let buy = heading(store, "Purchase", Colour::Blue, Drawing::Keys)?;
    let fix = heading(store, "Repairs", Colour::Red, Drawing::Hammer)?;
    let wood = heading(store, "Materials", Colour::Yellow, Drawing::Lumber)?;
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
    for (heading, cents, payee, date, note) in rows {
        add(
            store,
            wren,
            Entry {
                heading,
                amount: dollars(cents)?,
                payee,
                date,
                note,
            },
        )?;
    }
    store.apply(Action::OpenHouse(cedar))?;
    store.apply(Action::OpenHouse(wren))?;
    Ok(vec![wren, cedar])
}

fn one(store: &mut Store) -> Result<Vec<HouseId>, FixtureError> {
    let finch = house(store, "7 Finch Street", "Brookfield")?;
    let loan = heading(store, "Loan", Colour::Teal, Drawing::Bank)?;
    let rows = [
        (412_500, Some((2026, 3, 4)), "Points"),
        (96_210, Some((2026, 4, 1)), "April interest"),
        (96_210, Some((2026, 5, 1)), "May interest"),
        (96_210, None, "June interest"),
    ];
    for (cents, date, note) in rows {
        add(
            store,
            finch,
            Entry {
                heading: loan,
                amount: dollars(cents)?,
                payee: "Riverbend Credit Union",
                date,
                note,
            },
        )?;
    }
    store.apply(Action::OpenHouse(finch))?;
    Ok(vec![finch])
}

fn headings(store: &mut Store, count: usize) -> Result<Vec<HouseId>, FixtureError> {
    let houses = many(store)?;
    let Some(&pike) = houses.first() else {
        return Err(FixtureError::Unexpected);
    };
    let extra = count.saturating_sub(store.ledger().headings().count());
    let looks = Colour::ALL
        .into_iter()
        .cycle()
        .zip(Drawing::ALL.into_iter().cycle());
    for ((name, (colour, drawing)), share) in
        MORE_HEADINGS.into_iter().take(extra).zip(looks).zip(2i64..)
    {
        let id = heading(store, name, colour, drawing)?;
        let cents = 1_000_000 / share;
        add(
            store,
            pike,
            Entry {
                heading: id,
                amount: dollars(cents)?,
                payee: "Rivers & Sons",
                date: Some((2026, 11, 3)),
                note: name,
            },
        )?;
    }
    Ok(houses)
}

fn credits(store: &mut Store) -> Result<Vec<HouseId>, FixtureError> {
    let lark = house(store, "9 Lark Road", "Maple Hollow")?;
    let buy = heading(store, "Purchase", Colour::Blue, Drawing::Keys)?;
    let fix = heading(store, "Repairs", Colour::Red, Drawing::Hammer)?;
    let wood = heading(store, "Materials", Colour::Yellow, Drawing::Lumber)?;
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
    for (heading, cents, payee, date, note) in rows {
        add(
            store,
            lark,
            Entry {
                heading,
                amount: dollars(cents)?,
                payee,
                date,
                note,
            },
        )?;
    }
    store.apply(Action::OpenHouse(lark))?;
    Ok(vec![lark])
}

fn long(store: &mut Store) -> Result<Vec<HouseId>, FixtureError> {
    let houses = few(store)?;
    let Some(&wren) = houses.first() else {
        return Err(FixtureError::Unexpected);
    };
    let wood = heading(store, "Deck", Colour::Teal, Drawing::Lumber)?;
    let fix = heading(store, "Plumbing", Colour::Green, Drawing::Hammer)?;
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
    for n in 0..170_u16 {
        let i = usize::from(n);
        add(
            store,
            wren,
            Entry {
                heading: wood,
                amount: dollars(1_250 + i64::from(n) * 731 % 40_000)?,
                payee: payees[i % payees.len()],
                date: Some((
                    2026,
                    u8::try_from(1 + i % 12).unwrap_or(1),
                    u8::try_from(1 + i % 28).unwrap_or(1),
                )),
                note: notes[i % notes.len()],
            },
        )?;
    }
    add(
        store,
        wren,
        Entry {
            heading: fix,
            amount: dollars(-32_500)?,
            payee: "Valley Plumbing",
            date: Some((2026, 10, 3)),
            note: "Returned the spare water heater",
        },
    )?;
    add(
        store,
        wren,
        Entry {
            heading: wood,
            amount: dollars(84_310)?,
            payee: "Oak & Iron Lumber",
            date: Some((2026, 10, 4)),
            note: LONG_NOTE,
        },
    )?;
    Ok(houses)
}

fn many(store: &mut Store) -> Result<Vec<HouseId>, FixtureError> {
    let wren = house(store, "14 Wren Lane", "Maple Hollow")?;
    let cedar = house(store, "203 Cedar Court", "Brookfield")?;
    let pike = house(store, "9 Old Pike Road", "Stillwater")?;
    let finch = house(store, "57 Finch Street", "Maple Hollow")?;
    let buy = heading(store, "Purchase", Colour::Blue, Drawing::Keys)?;
    let fix = heading(store, "Repairs", Colour::Red, Drawing::Hammer)?;
    let bank = heading(store, "Loan", Colour::Teal, Drawing::Bank)?;
    let wood = heading(store, "Materials", Colour::Yellow, Drawing::Lumber)?;
    let crew = heading(store, "Labor", Colour::Green, Drawing::Handshake)?;
    let paper = heading(store, "Permits", Colour::Purple, Drawing::Papers)?;
    let tax = heading(store, "Taxes", Colour::Pink, Drawing::Coins)?;
    let power = heading(store, "Utilities", Colour::Orange, Drawing::Bulb)?;
    let rows: [Row; 26] = [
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
    for (heading, cents, payee, date, note) in rows {
        add(
            store,
            pike,
            Entry {
                heading,
                amount: dollars(cents)?,
                payee,
                date,
                note,
            },
        )?;
    }
    for (tenths, date, note) in [
        (184, Some((2026, 3, 20)), "Supply runs"),
        (92, Some((2026, 4, 3)), ""),
        (311, None, "To the county office"),
    ] {
        add(
            store,
            pike,
            Entry {
                heading: wood,
                amount: Amount::Miles(Miles::from_tenths(tenths)),
                payee: "Me",
                date,
                note,
            },
        )?;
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
            store,
            house,
            Entry {
                heading,
                amount: dollars(cents)?,
                payee,
                date: Some((2026, 6, 1)),
                note: "",
            },
        )?;
    }
    for id in [finch, cedar, wren, pike] {
        store.apply(Action::OpenHouse(id))?;
    }
    Ok(vec![pike, wren, cedar, finch])
}
