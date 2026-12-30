use rune::{El, TextEdit, col, el, row, text};

use super::add_line::LineDraft;
use super::form::{Draft, Form, focused, named};
use super::page::Page;
use super::parts;
use super::state::{Message, State};
use super::words;
use crate::art::{self, Icon};
use crate::ledger::{Action, Applied, Colour, Tag, TagId};
use crate::look::{self, INK, INK_2, INK_3, PAPER};
use crate::store::Store;

const WIDE: f32 = 720.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TagTarget {
    New,
    Stored(TagId),
}

pub(super) struct TagDraft {
    pub(super) name: TextEdit,
    pub(super) colour: Colour,
}

impl TagDraft {
    pub(super) fn from_tag(tag: &Tag) -> TagDraft {
        TagDraft {
            name: TextEdit::new(tag.name.clone()),
            colour: tag.colour,
        }
    }
}

impl Draft for TagDraft {
    type Value = Tag;
    type Made = Tag;
    type Problem = &'static str;
    type Target = TagTarget;

    fn value(&self) -> Tag {
        Tag {
            name: self.name.text.clone(),
            colour: self.colour,
        }
        .tidied()
    }

    fn made(&self) -> Result<Tag, &'static str> {
        named(self.value(), |tag| &tag.name, words::NAME_THE_TAG)
    }

    fn form(page: &mut Page) -> Option<&mut Form<TagDraft>> {
        match page {
            Page::Tag(form) => Some(form),
            _ => None,
        }
    }
}

impl State {
    pub(super) fn show_tags(&mut self) {
        self.cover(Page::Tags);
    }

    pub(super) fn start_tag(&mut self) {
        let Some(store) = self.store() else {
            return;
        };
        let draft = TagDraft {
            name: focused(),
            colour: store.ledger().unused_tag_colour(),
        };
        if let Page::Lines(page) = &mut self.page {
            page.reveal = None;
            self.find.hold_place();
        }
        self.cover(Page::Tag(Form::new(draft, TagTarget::New)));
    }

    pub(super) fn start_tag_edit(&mut self, id: TagId) {
        let Some(tag) = self.store().and_then(|s| s.ledger().tag(id)) else {
            self.refuse(words::missing_tag());
            return;
        };
        let draft = TagDraft::from_tag(tag);
        self.cover(Page::Tag(Form::new(draft, TagTarget::Stored(id))));
    }

    pub(super) fn save_tag(&mut self) {
        let Some((tag, target)) = self.attempt::<TagDraft>() else {
            return;
        };
        let Some(applied) = self.apply(match target {
            TagTarget::New => Action::AddTag(tag),
            TagTarget::Stored(id) => Action::EditTag(id, tag),
        }) else {
            return;
        };
        self.close_page();
        if let Applied::TagAdded(id) = applied {
            match self.page {
                Page::Lines(_) => self.find.highlight(id),
                _ => self.edit(|line: &mut LineDraft| line.toggle_tag(id)),
            }
        }
    }

    pub(super) fn delete_tag(&mut self) {
        let Some(TagTarget::Stored(id)) = self.target::<TagDraft>() else {
            return;
        };
        let Some(tag) = self.store().and_then(|s| s.ledger().tag(id)).cloned() else {
            self.refuse(words::missing_tag());
            return;
        };
        if self.apply(Action::DeleteTag(id)).is_none() {
            return;
        }
        self.find.forget(id);
        self.edit_covered(|line: &mut Form<LineDraft>| line.forget_tag(id));
        self.close_page();
        if (self.store()).is_none_or(|s| s.ledger().tags().next().is_none()) {
            while matches!(self.page, Page::Tags) {
                self.close_page();
            }
        }
        self.message = Some(Message::Done(words::deleted_tag(&tag.name)));
    }
}

pub(super) fn list(state: &State, store: &Store) -> El {
    let ledger = store.ledger();
    parts::screen(
        state,
        parts::form_header("Back", "Edit tags", el()),
        col()
            .w_full()
            .items_center()
            .child(
                col()
                    .w(WIDE)
                    .gap(12.0)
                    .children(ledger.tags().map(|(id, tag)| {
                        row()
                            .key(words::key("edit-tag", id))
                            .label(format!("Edit {}", tag.name))
                            .focusable(true)
                            .w_full()
                            .h(72.0)
                            .px(28.0)
                            .gap(20.0)
                            .radius(20.0)
                            .center_y()
                            .fill(PAPER.color())
                            .border(1.0, look::line())
                            .hover_border(INK.alpha(0.4))
                            .on_press(move |s: &mut State| s.start_tag_edit(id))
                            .child(row().grow(1.0).min_w(0.0).child(parts::tag_mark(tag, 22.0)))
                            .child(
                                text(words::tagged(ledger.lines_tagged(id)))
                                    .key("count")
                                    .font(look::SMALL)
                                    .color(INK_2.color())
                                    .max_lines(1),
                            )
                            .child(art::icon(Icon::Edit, INK_2.color()).size(20.0, 20.0))
                    })),
            ),
    )
}

pub(super) fn form(state: &State, store: &Store, form: &Form<TagDraft>) -> El {
    let ledger = store.ledger();
    let (title, save, delete, stored, lines) = match form.target {
        TagTarget::New => ("New tag", "Save tag", el(), None, 0),
        TagTarget::Stored(id) => {
            let lines = ledger.lines_tagged(id);
            (
                "Edit this tag",
                "Save changes",
                parts::delete_button("delete-tag", "Delete this tag"),
                ledger.tag(id),
                lines,
            )
        }
    };
    let sure = stored.map(|tag| {
        parts::delete_question(words::delete_tag_question(&tag.name, lines), |s, _| {
            s.delete_tag()
        })
    });
    let question = parts::asked(form.ask, "tag", sure);
    let draft = &form.draft;
    let shown = draft.made().unwrap_or_else(|_| Tag {
        name: words::shown_name(""),
        colour: draft.colour,
    });
    let sheet = parts::sheet(WIDE)
        .child(parts::labelled(
            parts::label("Name"),
            parts::field("tag-name", &draft.name, "Name", |draft: &mut TagDraft| {
                &mut draft.name
            }),
        ))
        .child(parts::labelled(
            parts::label("Colour"),
            el().w_full()
                .equal_columns(5)
                .gaps(12.0, 12.0)
                .children(Colour::ALL.map(|colour| swatch(colour, colour == draft.colour))),
        ))
        .child(parts::labelled(
            parts::label("How it will look"),
            row()
                .key("preview")
                .w_full()
                .h(40.0)
                .gap(16.0)
                .center_y()
                .child(
                    row()
                        .min_w(0.0)
                        .shrink()
                        .child(parts::tag_mark(&shown, 22.0)),
                )
                .children(stored.map(|_| {
                    text(words::tagged(lines))
                        .key("count")
                        .font(look::SMALL)
                        .color(INK_3.color())
                        .max_lines(1)
                })),
        ))
        .child(parts::name_footer(form, "save-tag", save, State::save_tag));
    parts::screen(
        state,
        parts::form_header("Back", title, delete),
        col()
            .w_full()
            .gap(20.0)
            .items_center()
            .children(question)
            .child(sheet),
    )
}

fn swatch(colour: Colour, picked: bool) -> El {
    el().key(words::choice_key("tag-colour", words::colour(colour)))
        .label(words::colour(colour))
        .checked(picked)
        .focusable(true)
        .w_full()
        .h(60.0)
        .radius(12.0)
        .center()
        .fill(look::tag(colour).color())
        .border(
            if picked { 2.5 } else { 1.0 },
            if picked { INK.color() } else { look::line() },
        )
        .hover_border(INK.alpha(0.6))
        .on_press(move |s: &mut State| s.edit(|draft: &mut TagDraft| draft.colour = colour))
        .children(picked.then(|| art::icon(Icon::Check, INK.color()).size(26.0, 26.0)))
}
