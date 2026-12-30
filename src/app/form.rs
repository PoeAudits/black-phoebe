use std::fmt::Display;

use rune::TextEdit;

use super::page::Page;
use crate::ledger::blank;

pub(super) trait Draft: Sized + 'static {
    type Value: PartialEq;
    type Made;
    type Problem: Display;
    type Target: Copy;

    fn value(&self) -> Self::Value;
    fn made(&self) -> Result<Self::Made, Self::Problem>;
    fn form(page: &mut Page) -> Option<&mut Form<Self>>;
}

pub(super) struct Form<D: Draft> {
    pub(super) draft: D,
    pub(super) target: D::Target,
    pub(super) ask: Ask,
    pub(super) start: D::Value,
    tried: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Ask {
    Nothing,
    Delete,
    Leave(Exit),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Exit {
    Page,
    Window,
}

pub(super) trait Editing {
    fn changed(&self) -> bool;
    fn ask(&mut self, ask: Ask);
    fn hush(&mut self);
}

impl<D: Draft> Form<D> {
    pub(super) fn new(draft: D, target: D::Target) -> Box<Form<D>> {
        Box::new(Form {
            start: draft.value(),
            draft,
            target,
            ask: Ask::Nothing,
            tried: false,
        })
    }

    pub(super) fn ready(&self) -> bool {
        self.draft.made().is_ok()
    }

    pub(super) fn problem(&self) -> Option<String> {
        if !self.tried {
            return None;
        }
        self.draft.made().err().map(|problem| problem.to_string())
    }

    pub(super) fn attempt(&mut self) -> Option<(D::Made, D::Target)> {
        self.tried = true;
        Some((self.draft.made().ok()?, self.target))
    }
}

impl<D: Draft> Editing for Form<D> {
    fn changed(&self) -> bool {
        self.draft.value() != self.start
    }

    fn ask(&mut self, ask: Ask) {
        self.ask = ask;
    }

    fn hush(&mut self) {
        self.tried = false;
    }
}

pub(super) fn named<T>(
    made: T,
    name: fn(&T) -> &str,
    problem: &'static str,
) -> Result<T, &'static str> {
    match blank(name(&made)) {
        true => Err(problem),
        false => Ok(made),
    }
}

pub(super) fn focused() -> TextEdit {
    let mut edit = TextEdit::default();
    edit.focused = true;
    edit
}
