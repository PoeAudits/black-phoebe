use std::collections::BTreeMap;

use rune::{Align, El, ScrollSpec, TextEdit, col, el, row, text, text_input};

use super::form::{Ask, Editing};
use super::his_pages::{Album, clips, whole_page};
use super::page::Page;
use super::parts::{self, BOTTOM, SIDE};
use super::state::State;
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{HouseId, Money};
use crate::look::{self, ACCENT, ACCENT_SOFT, CREAM, INK, INK_2, INK_3, PAPER, WHITE};
use crate::sorting::{
    Item, Payment, Place, Reply, ReplyError, Sorting, Standing, Topic, Waiting, Written,
};
use crate::store::{SettleError, Store};

const RAIL: f32 = 300.0;
const TICK: f32 = 28.0;

pub(super) struct SortPage {
    pub(super) topic: usize,
    pub(super) drafts: BTreeMap<Place, AnswerDraft>,
    ask: Ask,
    pub(super) album: Album,
}

pub(super) struct AnswerDraft {
    pub(super) pick: Pick,
    pub(super) words: TextEdit,
    pub(super) people: Vec<Person>,
    tried: bool,
}

pub(super) struct Person {
    pub(super) name: TextEdit,
    pub(super) amount: TextEdit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pick {
    Choice(usize),
    Split,
    Words,
}

#[derive(Clone, Copy)]
enum Field {
    Name(usize),
    Amount(usize),
    Words,
}

impl Editing for SortPage {
    fn changed(&self) -> bool {
        !self.drafts.is_empty()
    }

    fn ask(&mut self, ask: Ask) {
        self.ask = ask;
    }

    fn hush(&mut self) {
        for draft in self.drafts.values_mut() {
            draft.tried = false;
        }
    }
}

impl AnswerDraft {
    fn of_answer(item: &Item) -> Option<AnswerDraft> {
        let mut draft = AnswerDraft::new(item);
        match &item.answer.as_ref()?.reply {
            Reply::Choice(at) => draft.pick = Pick::Choice(*at),
            Reply::Words(words) => {
                draft.words.replace_text(words.as_str());
                draft.words.focused = true;
            }
            Reply::Split(payments) => {
                draft.pick = Pick::Split;
                draft.people = payments
                    .iter()
                    .map(|payment| Person {
                        name: TextEdit::new(payment.payee.clone()),
                        amount: TextEdit::new(words::typed_money(payment.money)),
                    })
                    .collect();
            }
        }
        Some(draft)
    }

    fn new(item: &Item) -> AnswerDraft {
        AnswerDraft {
            pick: Pick::Words,
            words: TextEdit::default(),
            people: item
                .people
                .iter()
                .map(|name| Person {
                    name: TextEdit::new(name.clone()),
                    amount: TextEdit::default(),
                })
                .collect(),
            tried: false,
        }
    }

    fn reply(&self, item: &Item) -> Result<Reply, String> {
        let reply = match self.pick {
            Pick::Choice(at) => Reply::Choice(at),
            Pick::Words => Reply::Words(self.words.text.trim().to_owned()),
            Pick::Split => Reply::Split(
                self.people
                    .iter()
                    .map(|person| {
                        if person.name.text.trim().is_empty()
                            || person.amount.text.trim().is_empty()
                        {
                            return Err(words::reply_problem(&ReplyError::UnfinishedSplit));
                        }
                        Ok(Payment {
                            payee: person.name.text.trim().to_owned(),
                            money: Money::parse(&person.amount.text)
                                .map_err(|error| words::money_problem(&error).to_owned())?,
                        })
                    })
                    .collect::<Result<_, String>>()?,
            ),
        };
        match item.new_lines(&reply) {
            Ok(_) => Ok(reply),
            Err(error) => Err(words::reply_problem(&error)),
        }
    }

    fn typed(&self) -> Money {
        self.people
            .iter()
            .filter_map(|person| Money::parse(&person.amount.text).ok())
            .sum()
    }
}

impl State {
    pub(super) fn start_sorting(&mut self, house: Option<&str>) {
        let Some(sorting) = self.store().and_then(Store::sorting) else {
            return;
        };
        let topic = sorting.first_open(house);
        self.cover(Page::Sort(Box::new(SortPage {
            topic,
            drafts: BTreeMap::new(),
            ask: Ask::Nothing,
            album: Album::default(),
        })));
        self.load_clips();
    }

    pub(super) fn show_topic(&mut self, topic: usize) {
        if let Page::Sort(page) = &mut self.page {
            page.topic = topic;
        }
        self.load_clips();
    }

    pub(super) fn pick_answer(&mut self, place: Place, pick: Pick) {
        let item = self.store().and_then(Store::sorting);
        let Some(item) = item.and_then(|sorting| sorting.item(place)).cloned() else {
            return;
        };
        if let Page::Sort(page) = &mut self.page {
            let draft = page
                .drafts
                .entry(place)
                .or_insert_with(|| AnswerDraft::new(&item));
            draft.pick = pick;
            draft.tried = false;
            draft.words.focused = pick == Pick::Words;
            for (at, person) in draft.people.iter_mut().enumerate() {
                person.amount.focused = pick == Pick::Split && at == 0;
            }
        }
    }

    fn answer_text(&mut self, place: Place, field: Field) -> &mut TextEdit {
        let State { page, unheard, .. } = self;
        let Page::Sort(page) = page else {
            return unheard;
        };
        let Some(draft) = page.drafts.get_mut(&place) else {
            return unheard;
        };
        match field {
            Field::Words => &mut draft.words,
            Field::Name(at) => draft
                .people
                .get_mut(at)
                .map_or(unheard, |person| &mut person.name),
            Field::Amount(at) => draft
                .people
                .get_mut(at)
                .map_or(unheard, |person| &mut person.amount),
        }
    }

    pub(super) fn save_answer(&mut self, place: Place) {
        let Some(added) = self.today() else {
            self.refuse(words::no_today());
            return;
        };
        let Page::Sort(page) = &mut self.page else {
            return;
        };
        page.ask = Ask::Nothing;
        let Some(draft) = page.drafts.get_mut(&place) else {
            self.refuse(words::PICK_AN_ANSWER.to_owned());
            return;
        };
        draft.tried = true;
        let item = self.store().and_then(Store::sorting);
        let Some(item) = item.and_then(|sorting| sorting.item(place)).cloned() else {
            return;
        };
        let Page::Sort(page) = &self.page else {
            return;
        };
        let Some(Ok(reply)) = page.drafts.get(&place).map(|draft| draft.reply(&item)) else {
            return;
        };
        if self.settling(|store| store.settle(place, reply, added)) {
            self.forget_draft(place);
        }
    }

    pub(super) fn change_answer(&mut self, place: Place) {
        if !self.settling(|store| store.can_change(place)) {
            return;
        }
        let item = self.store().and_then(Store::sorting);
        let item = item.and_then(|sorting| sorting.item(place));
        let Some(draft) = item.and_then(AnswerDraft::of_answer) else {
            return;
        };
        if let Page::Sort(page) = &mut self.page {
            page.drafts.insert(place, draft);
        }
    }

    pub(super) fn part_lines(&mut self, place: Place) {
        let more = self
            .store()
            .and_then(Store::sorting)
            .and_then(|sorting| sorting.item(place))
            .map_or(0, |item| item.lines.len().saturating_sub(1));
        if !self.settling(|store| store.take_apart(place)) {
            return;
        }
        self.load_clips();
        self.forget_draft(place);
        if let Page::Sort(page) = &mut self.page {
            page.drafts = std::mem::take(&mut page.drafts)
                .into_iter()
                .map(
                    |(at, draft)| match at.topic == place.topic && at.item > place.item {
                        true => (
                            Place {
                                item: at.item + more,
                                ..at
                            },
                            draft,
                        ),
                        false => (at, draft),
                    },
                )
                .collect();
        }
    }

    pub(super) fn forget_draft(&mut self, place: Place) {
        if let Page::Sort(page) = &mut self.page {
            page.drafts.remove(&place);
        }
    }

    fn settling(&mut self, go: impl FnOnce(&mut Store) -> Result<(), SettleError>) -> bool {
        self.dismiss_message();
        match self.store_mut().map(go) {
            Some(Ok(())) => true,
            Some(Err(error)) => {
                self.refuse(words::settle_problem(&error));
                false
            }
            None => false,
        }
    }
}

pub(super) fn banner(store: &Store) -> Option<El> {
    let waiting = store.waiting(None)?;
    if waiting.lines == 0 {
        return None;
    }
    let (title, rest) = match waiting.unanswered {
        0 => (
            format!("{} answered in your words", words::lines(waiting.lines)),
            "You’ve answered every question.",
        ),
        n => (
            format!("{} to sort out", words::lines(n)),
            "Each line needs an answer from you.",
        ),
    };
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(4.0)
        .child(
            text(title)
                .key("sort-out-title")
                .font(look::TILE)
                .color(INK.color()),
        )
        .child(
            text(format!(
                "{} from your Word documents isn’t in the book yet. {rest}",
                waiting.money
            ))
            .key("sort-out-money")
            .font(look::BODY)
            .color(INK_2.color())
            .wrap(),
        );
    Some(
        row()
            .key("sort-out")
            .label("Sort out the lines")
            .focusable(true)
            .w_full()
            .px(28.0)
            .py(20.0)
            .gap(22.0)
            .radius(28.0)
            .center_y()
            .fill(ACCENT_SOFT.color())
            .border(1.5, ACCENT.alpha(0.35))
            .hover_border(ACCENT.color())
            .press_scale(0.99)
            .on_press(|s: &mut State| s.start_sorting(None))
            .child(art::receipt().size(64.0, 64.0))
            .child(words)
            .child(parts::icon_disc(Icon::Go, 48.0, INK, CREAM)),
    )
}

pub(super) fn reminder(store: &Store, house: HouseId) -> Option<El> {
    let name = &store.ledger().house(house)?.name;
    let waiting = store.waiting(Some(name))?;
    if waiting.lines == 0 {
        return None;
    }
    let words = format!(
        "{} to sort out, {}",
        words::lines(waiting.lines),
        waiting.money
    );
    let name = name.clone();
    Some(
        row()
            .key("sort-out")
            .label(words.clone())
            .focusable(true)
            .h(40.0)
            .pl(16.0)
            .pr(12.0)
            .gap(8.0)
            .radius(20.0)
            .center_y()
            .fill(ACCENT_SOFT.color())
            .hover_fill(ACCENT.alpha(0.25))
            .on_press(move |s: &mut State| s.start_sorting(Some(&name)))
            .child(
                text(words)
                    .font(look::SMALL_STRONG)
                    .color(ACCENT.color())
                    .max_lines(1),
            )
            .child(art::icon(Icon::Go, ACCENT.color()).size(18.0, 18.0)),
    )
}

pub(super) fn view(state: &State, store: &Store, page: &SortPage) -> El {
    let nothing = Sorting::default();
    let sorting = store.sorting().unwrap_or(&nothing);
    let header = parts::form_header("Back", "Lines to sort out", el());
    let rail = col()
        .w(RAIL)
        .gap(12.0)
        .children(
            sorting
                .topics
                .iter()
                .enumerate()
                .map(|(at, topic)| topic_tile(at, topic, at == page.topic)),
        )
        .children(store.waiting(None).map(progress));
    let main = sorting.topics.get(page.topic).map(|topic| {
        col()
            .key(words::key("sort", page.topic as u64))
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .scroll(ScrollSpec::default())
            .child(topic_page(store, sorting, page, topic).w_full().pb(BOTTOM))
    });
    let middle = col()
        .px(SIDE)
        .gap(16.0)
        .children(parts::asked(page.ask, "answer", None))
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .gap(32.0)
                .items_start()
                .child(rail)
                .children(main),
        );
    let base = parts::frame(state, header, middle);
    match whole_page(sorting, &page.album) {
        Some(over) => el().w_full().h_full().child(base).child(over),
        None => base,
    }
}

fn progress(waiting: Waiting) -> El {
    let words = match waiting.lines {
        n if n > 0 && waiting.unanswered == 0 => format!(
            "Every question is answered. {}, {} in all, still need to be added from your written answers.",
            words::lines(n),
            waiting.money
        ),
        0 => "Every line is settled. Thank you!".to_owned(),
        n => format!(
            "{} still to settle, {} in all. You can stop and come back any time.",
            words::lines(n),
            waiting.money
        ),
    };
    text(words)
        .key("sort-progress")
        .font(look::SMALL)
        .color(INK_2.color())
        .wrap()
        .px(8.0)
        .pt(6.0)
}

fn topic_tile(at: usize, topic: &Topic, open: bool) -> El {
    let (answered, all) = (topic.answered(), topic.items.len());
    let done = answered == all;
    let (fill, ink, faint) = match open {
        true => (INK, CREAM, look::FAINT_ON_DARK),
        false => (PAPER, INK, INK_3),
    };
    let mark = match done {
        true => art::icon(Icon::Check, INK.color()).size(20.0, 20.0),
        false => text((at + 1).to_string())
            .font(look::STRONG)
            .color(INK.color()),
    };
    row()
        .key(words::key("topic", at as u64))
        .label(topic.title.clone())
        .focusable(true)
        .w_full()
        .px(16.0)
        .py(14.0)
        .gap(14.0)
        .radius(20.0)
        .center_y()
        .fill(fill.color())
        .border(1.0, look::line())
        .hover_border(INK.alpha(0.5))
        .on_press(move |s: &mut State| s.show_topic(at))
        .child(
            el().size(38.0, 38.0)
                .radius(19.0)
                .center()
                .fill(
                    if done {
                        look::tag(crate::ledger::Colour::Green)
                    } else {
                        look::SAND
                    }
                    .color(),
                )
                .child(mark),
        )
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(2.0)
                .child(
                    text(topic.title.clone())
                        .font(look::ROW)
                        .color(ink.color())
                        .wrap(),
                )
                .child(
                    text(format!("{answered} of {all} answered"))
                        .font(look::DETAIL)
                        .color(faint.color()),
                ),
        )
}

fn topic_page(store: &Store, sorting: &Sorting, page: &SortPage, topic: &Topic) -> El {
    let cards = topic.items.iter().enumerate().map(|(at, item)| {
        let place = Place {
            topic: page.topic,
            item: at,
        };
        match &item.answer {
            Some(answer) if !page.drafts.contains_key(&place) => {
                let standing = item.standing(|id| store.ledger().line(id).is_some());
                answered(place, item, &answer.reply, standing)
            }
            _ => question(place, item, page),
        }
    });
    let next = (topic.answered() == topic.items.len())
        .then(|| sorting.first_open(None))
        .filter(|next| sorting.topics[*next].answered() < sorting.topics[*next].items.len());
    col()
        .gap(20.0)
        .child(
            col()
                .w_full()
                .gap(8.0)
                .pb(4.0)
                .child(
                    text(topic.title.clone())
                        .key("topic-title")
                        .font(look::HEADING)
                        .color(INK.color())
                        .wrap(),
                )
                .child(
                    text(topic.ask.clone())
                        .font(look::BODY)
                        .color(INK_2.color())
                        .wrap(),
                ),
        )
        .children(cards)
        .children(next.map(|next| {
            row().child(parts::dark_button(
                "next-topic",
                "Next question",
                Icon::Go,
                move |s: &mut State| s.show_topic(next),
            ))
        }))
}

fn card(place: Place) -> El {
    col()
        .key(item_key("item", place))
        .w_full()
        .radius(28.0)
        .fill(PAPER.color())
        .border(1.0, look::line())
}

pub(super) fn item_key(kind: &str, place: Place) -> String {
    format!("{kind}/{}/{}", place.topic, place.item)
}

fn question(place: Place, item: &Item, page: &SortPage) -> El {
    let draft = page.drafts.get(&place);
    let his = clips(place, item, &page.album).unwrap_or_else(|| paper(item));
    let pick = draft.map(|draft| draft.pick);
    let choices = item
        .choices
        .iter()
        .enumerate()
        .map(|(at, choice)| tick(place, Pick::Choice(at), &choice.label, pick));
    let split = item
        .can_split()
        .then(|| tick(place, Pick::Split, "Each was paid a different amount", pick));
    let split_fields = draft
        .filter(|draft| draft.pick == Pick::Split)
        .map(|draft| split_fields(place, item, draft));
    let words_field = draft
        .filter(|draft| draft.pick == Pick::Words)
        .map(|draft| words_field(place, draft));
    let part = (item.can_part() && draft.is_none()).then(|| {
        row().pt(4.0).child(parts::outline_button(
            &item_key("part", place),
            "Answer them one at a time",
            None,
            move |s: &mut State| s.part_lines(place),
        ))
    });
    let problem = draft
        .filter(|draft| draft.tried)
        .and_then(|draft| draft.reply(item).err());
    let ready = draft.is_some_and(|draft| draft.reply(item).is_ok());
    let save = match draft.map(|draft| draft.pick) {
        Some(Pick::Words) => "Save my answer",
        Some(Pick::Choice(at)) if item.choices.get(at).is_some_and(|c| c.adds.is_empty()) => {
            "Leave it out"
        }
        Some(_) | None => "Put it in the book",
    };
    let hints = [&item.hint, &item.about]
        .into_iter()
        .filter(|hint| !hint.is_empty())
        .map(|hint| {
            text(hint.clone())
                .font(look::NOTE)
                .color(INK_2.color())
                .wrap()
                .pb(8.0)
        });
    let answers = col()
        .w_full()
        .min_w(0.0)
        .gap(8.0)
        .children(hints)
        .children(choices)
        .children(split)
        .children(split_fields)
        .child(tick(
            place,
            Pick::Words,
            "Something else, I’ll write it",
            pick,
        ))
        .children(words_field)
        .children(problem.map(|why| parts::problem(&why)))
        .children(draft.map(|_| {
            row()
                .pt(8.0)
                .flex_wrap()
                .gaps(12.0, 12.0)
                .center_y()
                .child(
                    parts::save_button(
                        &item_key("save-answer", place),
                        save,
                        ready,
                        move |s: &mut State| s.save_answer(place),
                    )
                    .h(56.0),
                )
                .child(parts::outline_button(
                    &item_key("never-mind", place),
                    "Never mind",
                    None,
                    move |s: &mut State| s.forget_draft(place),
                ))
        }))
        .children(part);
    card(place).padding(24.0).child(
        el().w_full()
            .equal_columns(2)
            .gaps(28.0, 28.0)
            .items_start()
            .child(his.w_full().min_w(0.0))
            .child(answers),
    )
}

fn tick(place: Place, pick: Pick, label: &str, picked: Option<Pick>) -> El {
    let on = picked == Some(pick);
    let kind = match pick {
        Pick::Choice(at) => format!("choice-{at}"),
        Pick::Split => "choice-split".to_owned(),
        Pick::Words => "choice-words".to_owned(),
    };
    let square = el().size(TICK, TICK).radius(8.0).center();
    let square = match on {
        true => square
            .fill(INK.color())
            .child(art::icon(Icon::Check, CREAM.color()).size(20.0, 20.0)),
        false => square.fill(WHITE.color()).border(2.0, INK.alpha(0.35)),
    };
    row()
        .key(item_key(&kind, place))
        .role("radio")
        .label(label)
        .checked(on)
        .focusable(true)
        .w_full()
        .min_h(52.0)
        .px(14.0)
        .py(10.0)
        .gap(14.0)
        .radius(16.0)
        .center_y()
        .fill(if on { look::SAND } else { PAPER }.color())
        .hover_fill(look::SAND.color())
        .on_press(move |s: &mut State| s.pick_answer(place, pick))
        .child(square)
        .child(
            text(label)
                .font(look::BODY)
                .color(INK.color())
                .wrap()
                .grow(1.0)
                .min_w(0.0),
        )
}

fn split_fields(place: Place, item: &Item, draft: &AnswerDraft) -> El {
    let people = draft.people.iter().enumerate().map(|(at, person)| {
        row()
            .w_full()
            .gap(10.0)
            .child(
                boxed(
                    place,
                    &format!("person-{at}"),
                    "Name",
                    &person.name,
                    Field::Name(at),
                )
                .grow(1.0)
                .min_w(0.0),
            )
            .child(
                boxed(
                    place,
                    &format!("part-{at}"),
                    "Amount",
                    &person.amount,
                    Field::Amount(at),
                )
                .w(140.0),
            )
    });
    let (typed, whole) = (draft.typed(), item.money());
    let sum = match typed == whole {
        true => format!("Adds up to {whole}"),
        false => format!("{typed} of {whole} so far"),
    };
    col()
        .w_full()
        .pl(14.0)
        .py(4.0)
        .gap(10.0)
        .children(people)
        .child(
            text(sum)
                .key(item_key("split-sum", place))
                .font(look::SMALL_STRONG)
                .color(if typed == whole { look::CREDIT } else { INK_3 }.color()),
        )
}

fn boxed(place: Place, kind: &str, hint: &str, edit: &TextEdit, field: Field) -> El {
    parts::boxed(
        text_input(edit, look::BODY)
            .single_line()
            .key(item_key(kind, place))
            .label(hint)
            .w_full()
            .align_y(Align::Center)
            .color(INK.color())
            .placeholder(hint, INK_3.color())
            .on_edit(move |s: &mut State| s.answer_text(place, field))
            .on_submit(move |s: &mut State, _| s.save_answer(place)),
    )
    .h(52.0)
    .px(16.0)
}

fn words_field(place: Place, draft: &AnswerDraft) -> El {
    col()
        .w_full()
        .px(18.0)
        .py(14.0)
        .radius(16.0)
        .fill(WHITE.color())
        .border(1.5, INK.alpha(0.14))
        .child(rune::auto_grow(
            text_input(&draft.words, look::BODY)
                .key(item_key("words", place))
                .label("Your answer")
                .w_full()
                .color(INK.color())
                .placeholder("What should happen with this?", INK_3.color())
                .reveal_caret_on_focus(true)
                .on_edit(move |s: &mut State| s.answer_text(place, Field::Words))
                .on_submit(move |s: &mut State, _| {
                    s.answer_text(place, Field::Words).insert("\n");
                }),
            3,
            10,
        ))
}

pub(super) fn in_all(item: &Item) -> String {
    format!(
        "{}, {} in all",
        words::lines(item.lines.len()),
        item.money()
    )
}

pub(super) fn page_words(page: u32, under: &str) -> String {
    match under.is_empty() {
        true => format!("Page {page}"),
        false => format!("Page {page}, under {under}"),
    }
}

fn paper(item: &Item) -> El {
    let single = item.lines.len() == 1;
    let mut groups: Vec<(&str, u32, &str, Vec<&Written>)> = Vec::new();
    for line in &item.lines {
        match groups.last_mut() {
            Some((house, page, under, lines))
                if (*house, *page, *under) == (&line.house, line.page, &line.under) =>
            {
                lines.push(line);
            }
            _ => groups.push((&line.house, line.page, &line.under, vec![line])),
        }
    }
    let mut last = None;
    let total = (!single).then(|| {
        text(in_all(item))
            .font(look::SMALL_STRONG)
            .color(INK.color())
    });
    col()
        .gap(18.0)
        .padding(22.0)
        .radius(6.0)
        .fill(WHITE.color())
        .border(1.0, INK.alpha(0.12))
        .shadow(10.0, 3.0, INK.alpha(0.08))
        .children(groups.into_iter().map(|(house, page, under, lines)| {
            let named = (last != Some(house)).then(|| {
                text(format!("Your {house} document"))
                    .font(look::DETAIL)
                    .color(INK_3.color())
                    .wrap()
            });
            last = Some(house);
            let place = page_words(page, under);
            col()
                .w_full()
                .gap(if single { 6.0 } else { 14.0 })
                .child(
                    col().gap(2.0).pb(6.0).children(named).child(
                        text(place)
                            .font(look::SMALL_STRONG)
                            .color(ACCENT.color())
                            .wrap(),
                    ),
                )
                .children(lines.into_iter().map(|line| match single {
                    true => excerpt(line),
                    false => listed(line),
                }))
        }))
        .children(total)
}

fn his(line: &Written) -> El {
    let words = text(line.text.clone())
        .font(look::STRONG)
        .color(INK.color())
        .min_w(0.0)
        .shrink()
        .wrap();
    row().w_full().child(match line.mark {
        Some(colour) => row()
            .min_w(0.0)
            .shrink()
            .px(6.0)
            .radius(3.0)
            .fill(look::tag(colour).color())
            .child(words),
        None => words,
    })
}

fn around(words: &str) -> El {
    text(words).font(look::NOTE).color(INK_3.alpha(0.8)).wrap()
}

fn excerpt(line: &Written) -> El {
    col()
        .w_full()
        .gap(8.0)
        .children((!line.before.is_empty()).then(|| around(&line.before)))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_start()
                .child(art::icon(Icon::Go, ACCENT.color()).size(22.0, 22.0))
                .child(his(line).grow(1.0).min_w(0.0)),
        )
        .children((!line.after.is_empty()).then(|| around(&line.after)))
}

fn listed(line: &Written) -> El {
    let near = match (line.before.as_str(), line.after.as_str()) {
        ("", "") => None,
        ("", after) => Some(format!("above {after}")),
        (before, _) => Some(format!("below {before}")),
    };
    col()
        .w_full()
        .gap(2.0)
        .child(his(line))
        .children(near.map(|near| text(near).font(look::DETAIL).color(INK_3.color()).wrap()))
}

fn answered(place: Place, item: &Item, reply: &Reply, standing: Standing) -> El {
    let what = match item.lines.as_slice() {
        [line] => format!("{} (page {})", line.text, line.page),
        lines => format!(
            "{}, {} in all, starting with {}",
            words::lines(lines.len()),
            item.money(),
            lines.first().map_or("", |line| line.text.as_str()),
        ),
    };
    let said = match reply {
        Reply::Choice(at) => item
            .choices
            .get(*at)
            .map_or(String::new(), |choice| choice.label.clone()),
        Reply::Split(payments) => payments
            .iter()
            .map(|payment| format!("{} {}", payment.payee, payment.money))
            .collect::<Vec<_>>()
            .join(", "),
        Reply::Words(words) => format!("“{words}”"),
    };
    let state = match standing {
        Standing::Unanswered | Standing::Written => "Answer saved, not in the book yet",
        Standing::LeftOut => "Left out of the book",
        Standing::InBook => "In the book",
        Standing::Gone => "Its lines are no longer in the book",
    };
    let waiting = !matches!(standing, Standing::LeftOut | Standing::InBook);
    card(place).px(24.0).py(18.0).child(
        row()
            .w_full()
            .gap(18.0)
            .center_y()
            .child(
                el().size(40.0, 40.0)
                    .radius(20.0)
                    .center()
                    .fill(
                        look::tag(match waiting {
                            true => crate::ledger::Colour::Yellow,
                            false => crate::ledger::Colour::Green,
                        })
                        .color(),
                    )
                    .child(
                        art::icon(if waiting { Icon::Edit } else { Icon::Check }, INK.color())
                            .size(22.0, 22.0),
                    ),
            )
            .child(
                col()
                    .grow(1.0)
                    .min_w(0.0)
                    .gap(3.0)
                    .child(text(what).font(look::SMALL).color(INK_2.color()).wrap())
                    .child(
                        text(said)
                            .key(item_key("said", place))
                            .font(look::STRONG)
                            .color(INK.color())
                            .wrap(),
                    )
                    .child(
                        text(state)
                            .key(item_key("result", place))
                            .font(look::SMALL)
                            .color(INK_3.color()),
                    ),
            )
            .child(parts::outline_button(
                &item_key("change", place),
                "Change",
                None,
                move |s: &mut State| s.change_answer(place),
            )),
    )
}
