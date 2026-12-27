use rune::{El, el, row, text};

use super::super::parts;
use super::super::state::{Form, State};
use super::super::words;
use crate::art::{self, Icon};
use crate::ledger::{HouseId, Tag, TagId};
use crate::look::{self, INK, INK_2, INK_3, PAPER, Srgb};
use crate::store::Store;

const ROOM: f32 = 556.0;
const GAP: f32 = 10.0;
const LABEL: f32 = 52.0;
const MORE: f32 = 84.0;
const WIDEST: f32 = 300.0;
const SLIP: f32 = 20.0;
const PAD: f32 = 14.0;
const BETWEEN: f32 = 8.0;

pub(super) fn row_of(state: &State, store: &Store, house: HouseId, form: Form) -> El {
    let tags: Vec<(TagId, &Tag)> = store.ledger().tags().collect();
    let title = row()
        .h(46.0)
        .min_w(LABEL)
        .center_y()
        .child(parts::label("Tags"));
    let new = button("new-tag", "New tag", Some(Icon::Plus), move |s| {
        s.start_tag(house, form)
    });
    if tags.is_empty() {
        return row()
            .key("tags")
            .w_full()
            .gap(GAP)
            .center_y()
            .child(title)
            .child(text("optional").font(look::SMALL).color(INK_3.color()))
            .child(el().grow(1.0))
            .child(new);
    }
    let chosen = &state.line.tags;
    let fits = fitting(&tags);
    let open = state.line.every_tag || tags[fits..].iter().any(|(id, _)| chosen.contains(id));
    let shown = if open { tags.len() } else { fits };
    let chips = tags[..shown]
        .iter()
        .map(|(id, tag)| chip(*id, tag, chosen.contains(id)));
    let rest = match open {
        true => vec![
            new,
            button("edit-tags", "Edit tags", Some(Icon::Edit), move |s| {
                s.show_tags(house, form)
            }),
        ],
        false => vec![button("more-tags", "More", None, |s| {
            s.line.every_tag = true
        })],
    };
    row()
        .key("tags")
        .role("group")
        .label("Tags")
        .w_full()
        .flex_wrap()
        .gaps(GAP, GAP)
        .center_y()
        .child(title)
        .children(chips)
        .children(rest)
}

fn fitting(tags: &[(TagId, &Tag)]) -> usize {
    tags.iter()
        .scan(LABEL + GAP + MORE, |used, (_, tag)| {
            let (name, _) = rune::text::measure(&tag.name, &[], look::BODY, None);
            *used += name.min(WIDEST).ceil() + SLIP + BETWEEN + 2.0 * PAD + GAP;
            Some(*used)
        })
        .take_while(|used| *used <= ROOM)
        .count()
}

fn chip(id: TagId, tag: &Tag, chosen: bool) -> El {
    let colour = look::tag(tag.colour);
    let (fill, edge) = match chosen {
        true => (colour.color(), INK.color()),
        false => (PAPER.color(), INK.alpha(0.18)),
    };
    let slip = match chosen {
        true => art::icon(Icon::Check, INK.color()).size(SLIP, SLIP),
        false => el().size(SLIP, SLIP).radius(5.0).fill(colour.color()),
    };
    row()
        .key(words::key("tag", id))
        .role("checkbox")
        .label(tag.name.clone())
        .checked(chosen)
        .focusable(true)
        .h(46.0)
        .px(PAD)
        .gap(BETWEEN)
        .radius(10.0)
        .center_y()
        .fill(fill)
        .border(1.5, edge)
        .hover_border(INK.alpha(0.6))
        .on_press(move |s: &mut State| {
            if !s.line.tags.remove(&id) {
                s.line.tags.insert(id);
            }
        })
        .child(slip)
        .child(
            text(tag.name.clone())
                .font(look::BODY)
                .color(INK.color())
                .max_w(WIDEST)
                .truncate(),
        )
}

fn button(key: &str, words: &str, icon: Option<Icon>, go: impl Fn(&mut State) + 'static) -> El {
    row()
        .key(key)
        .label(words)
        .focusable(true)
        .h(46.0)
        .px(18.0)
        .gap(BETWEEN)
        .radius(23.0)
        .center_y()
        .fill(look::SAND.color())
        .hover_fill(Srgb::hex(0xe6dacb).color())
        .on_press(go)
        .children(icon.map(|icon| art::icon(icon, INK_2.color()).size(18.0, 18.0)))
        .child(text(words).font(look::BODY).color(INK.color()).max_lines(1))
}
