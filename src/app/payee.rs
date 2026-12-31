use std::collections::BTreeSet;

use rune::{El, TextEdit, col, el, row, text};

use super::form::{Draft, Form, focused};
use super::page::Page;
use super::parts;
use super::state::{Message, State};
use super::words;
use crate::ledger::{Action, Applied, Filter, Ledger, blank, person};
use crate::look::{self, INK, INK_2, INK_3, SAND};
use crate::store::Store;

const WIDE: f32 = 720.0;
const SUGGESTIONS: usize = 8;
const TELLING: usize = 3;

pub(super) struct PayeeDraft {
    from: String,
    pub(super) name: TextEdit,
}

impl Draft for PayeeDraft {
    type Value = String;
    type Made = String;
    type Problem = &'static str;
    type Target = ();

    fn value(&self) -> String {
        self.name.text.trim().to_owned()
    }

    fn made(&self) -> Result<String, &'static str> {
        let name = self.value();
        match blank(&name) {
            true => Err(words::NAME_THE_PAYEE),
            false => Ok(name),
        }
    }

    fn form(page: &mut Page) -> Option<&mut Form<PayeeDraft>> {
        match page {
            Page::Payee(form) => Some(form),
            _ => None,
        }
    }
}

impl State {
    pub(super) fn start_payee(&mut self, from: &str) {
        let mut name = focused();
        name.replace_text(from);
        let from = from.to_owned();
        self.cover(Page::Payee(Form::new(PayeeDraft { from, name }, ())));
    }

    pub(super) fn save_payee(&mut self) {
        let Some((to, ())) = self.attempt::<PayeeDraft>() else {
            return;
        };
        let Page::Payee(form) = &self.page else {
            return;
        };
        let from = form.draft.from.clone();
        let renamed = self.apply(Action::RenamePayee {
            from: from.clone(),
            to: to.clone(),
        });
        if let Some(Applied::PayeeRenamed { lines }) = renamed {
            self.close_page();
            if from != to {
                self.say(Message::Done(words::renamed(&from, &to, lines)));
            }
        }
    }
}

pub(super) fn view(state: &State, store: &Store, form: &Form<PayeeDraft>) -> El {
    let ledger = store.ledger();
    let draft = &form.draft;
    let typed = person(&draft.name.text);
    let names = alike(ledger, draft);
    let chips = (!names.is_empty()).then(|| {
        parts::labelled(
            parts::label("Or use a name already in the book"),
            row()
                .key("alike")
                .w_full()
                .flex_wrap()
                .gaps(10.0, 10.0)
                .children(names.into_iter().enumerate().map(|(at, name)| {
                    let owned = name.to_owned();
                    parts::choice_button(
                        &format!("alike/{at}"),
                        name,
                        None,
                        person(name) == typed,
                        move |s: &mut State| {
                            s.edit(|draft: &mut PayeeDraft| draft.name.replace_text(&owned));
                        },
                    )
                })),
        )
    });
    let sheet = parts::sheet(WIDE)
        .child(parts::labelled(
            parts::label("Name"),
            parts::boxed(
                parts::entry(
                    "payee-name",
                    &draft.name,
                    "A person, a store, a company",
                    |draft: &mut PayeeDraft| &mut draft.name,
                )
                .on_submit(|s: &mut State, _| s.save_payee()),
            ),
        ))
        .children(chips)
        .child(effect(ledger, draft, &typed))
        .child(parts::name_footer(
            form,
            "save-payee",
            "Save name",
            State::save_payee,
        ));
    parts::screen(
        state,
        parts::form_header("Back", "Edit this name", el()),
        col()
            .w_full()
            .gap(20.0)
            .items_center()
            .children(parts::asked(form.ask, "name", None))
            .child(sheet),
    )
}

fn effect(ledger: &Ledger, draft: &PayeeDraft, typed: &str) -> El {
    let mine: Vec<_> = ledger.lines(&Filter::payee(&draft.from)).collect();
    let houses: BTreeSet<_> = mine.iter().map(|(_, line)| line.house).collect();
    let joined = (!typed.is_empty() && *typed != person(&draft.from)).then(|| {
        let theirs = Filter::payee(typed);
        let (_, line) = ledger.lines(&theirs).last()?;
        Some(words::joining(&line.payee, ledger.lines(&theirs).count()))
    });
    col()
        .key("effect")
        .w_full()
        .padding(20.0)
        .gap(6.0)
        .radius(18.0)
        .fill(SAND.color())
        .children(joined.flatten().map(|joined| {
            text(joined)
                .key("joining")
                .font(look::STRONG)
                .color(INK.color())
                .wrap()
        }))
        .child(
            text(words::renaming(mine.len(), houses.len()))
                .key("renaming")
                .font(look::BODY)
                .color(INK_2.color())
                .wrap(),
        )
        .child(
            text("To change only one line, open that line instead.")
                .font(look::SMALL)
                .color(INK_3.color())
                .wrap(),
        )
}

fn alike<'a>(ledger: &'a Ledger, draft: &PayeeDraft) -> Vec<&'a str> {
    let from = person(&draft.from);
    let typed = person(&draft.name.text);
    let telling = |name: &str| -> BTreeSet<String> {
        name.split(|c: char| !c.is_alphanumeric())
            .filter(|word| word.chars().count() >= TELLING)
            .map(str::to_owned)
            .collect()
    };
    let words = telling(&from);
    let mut names: Vec<(bool, &str)> = (ledger.payees().into_iter())
        .filter(|name| person(name) != from)
        .filter_map(|name| {
            let other = person(name);
            let says = typed != from && !typed.is_empty() && other.contains(&typed);
            let shares = !telling(&other).is_disjoint(&words);
            (says || shares).then_some((!says, name))
        })
        .collect();
    names.sort_by_key(|(later, _)| *later);
    names
        .into_iter()
        .map(|(_, name)| name)
        .take(SUGGESTIONS)
        .collect()
}
