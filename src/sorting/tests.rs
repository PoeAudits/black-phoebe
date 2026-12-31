use super::*;

fn written(cents: i64) -> Written {
    Written {
        house: "12 Sample Street".to_owned(),
        page: 1,
        under: String::new(),
        before: String::new(),
        text: "Marco/Dana".to_owned(),
        after: String::new(),
        mark: None,
        money: Money::from_cents(cents).unwrap(),
        heading: "Labor".to_owned(),
        payee: "Marco/Dana".to_owned(),
        note: String::new(),
        tags: Vec::new(),
        picture: None,
    }
}

fn item(cents: &[i64], adds: Vec<Put>) -> Item {
    Item {
        hint: "All of them".to_owned(),
        about: String::new(),
        lines: cents.iter().copied().map(written).collect(),
        choices: vec![Choice {
            label: "This".to_owned(),
            adds,
        }],
        pictures: Vec::new(),
        people: vec!["Marco".to_owned(), "Dana".to_owned()],
        apart: true,
        answer: None,
    }
}

fn half(part: Part) -> Put {
    Put {
        part,
        ..Put::default()
    }
}

fn cents(item: &Item, reply: &Reply) -> Vec<i64> {
    let lines = item.new_lines(reply).unwrap();
    lines.iter().map(|line| line.money.cents()).collect()
}

fn pay(payee: &str, cents: i64) -> Payment {
    Payment {
        payee: payee.to_owned(),
        money: Money::from_cents(cents).unwrap(),
    }
}

#[test]
fn halves_never_lose_a_cent() {
    let halves = vec![half(Part::FirstHalf), half(Part::SecondHalf)];
    let item = item(&[80_001, 1, 200], halves);
    assert_eq!(
        cents(&item, &Reply::Choice(0)),
        [40_001, 40_000, 1, 100, 100]
    );
}

#[test]
fn money_coming_back_is_a_credit() {
    let back = Put {
        credit: true,
        ..Put::default()
    };
    assert_eq!(cents(&item(&[500], vec![back]), &Reply::Choice(0)), [-500]);
}

#[test]
fn a_split_must_name_everyone_and_add_up() {
    let item = item(&[1_000], Vec::new());
    let split = |parts: Vec<Payment>| item.new_lines(&Reply::Split(parts));
    assert_eq!(
        split(vec![pay("Marco", 600), pay("Dana", 300)]),
        Err(ReplyError::DoesNotAddUp(item.money()))
    );
    for parts in [
        vec![pay(" ", 600), pay("Dana", 400)],
        vec![pay("Marco", 1_400), pay("Dana", -400)],
    ] {
        assert_eq!(split(parts), Err(ReplyError::UnfinishedSplit));
    }
    let made = split(vec![pay("Marco", 600), pay("Dana ", 400)]).unwrap();
    assert_eq!(made[1].payee, "Dana");
}

#[test]
fn lines_taken_apart_stand_where_they_stood_together() {
    let sorting = Sorting {
        topics: vec![Topic {
            title: String::new(),
            ask: String::new(),
            items: vec![
                item(&[1], Vec::new()),
                item(&[2, 3], Vec::new()),
                item(&[4], Vec::new()),
            ],
        }],
    };
    let parted = sorting.parted(Place { topic: 0, item: 1 }).unwrap();
    let left: Vec<i64> = parted.topics[0]
        .items
        .iter()
        .map(|item| item.money().cents())
        .collect();
    assert_eq!(left, [1, 2, 3, 4]);
    assert_eq!(
        parted.waiting(None, |_| true),
        sorting.waiting(None, |_| true)
    );
    assert!(sorting.parted(Place { topic: 0, item: 0 }).is_none());
}
