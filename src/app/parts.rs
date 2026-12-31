use rune::{Align, El, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input};

use super::form::{Ask, Draft, Exit, Form};
use super::state::{Message, State, Warning};
use super::words::{self, Trouble};
use crate::art::{self, Frame, HouseLook, Icon};
use crate::ledger::{Colour, Drawing, Heading, HouseId, Tag};
use crate::look::{self, CREAM, INK, INK_2, INK_3, OUTLINE, PAPER, SAND, Srgb, WHITE};
use crate::store::Store;

pub(super) const SIDE: f32 = 64.0;
pub(super) const BOTTOM: f32 = 28.0;
const SLOT: f32 = 300.0;

pub(super) fn screen(state: &State, header: El, body: El) -> El {
    frame(
        state,
        header,
        col()
            .key("page")
            .scroll(ScrollSpec::default())
            .child(body.w_full().px(SIDE).pb(BOTTOM)),
    )
}

pub(super) fn frame(state: &State, header: El, middle: El) -> El {
    col()
        .w_full()
        .h_full()
        .min_h(0.0)
        .gradient(look::DAWN.color(), CREAM.color())
        .child(header)
        .children(notice(state))
        .children(done(state))
        .child(middle.w_full().grow(1.0).min_h(0.0))
}

pub(super) fn close_button(
    key: &str,
    label: &str,
    ink: Srgb,
    go: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    el().key(key)
        .label(label)
        .focusable(true)
        .size(40.0, 40.0)
        .radius(20.0)
        .center()
        .hover_fill(ink.alpha(0.12))
        .on_press_tx(go)
        .child(art::icon(Icon::Close, ink.color()).size(20.0, 20.0))
}

fn done(state: &State) -> Option<El> {
    let Some(Message::Done(words)) = state.message() else {
        return None;
    };
    let toast = row()
        .key("done")
        .role("status")
        .min_w(0.0)
        .shrink()
        .pl(20.0)
        .pr(8.0)
        .py(8.0)
        .radius(26.0)
        .gap(12.0)
        .center_y()
        .fill(INK.color())
        .shadow(4.0, 0.0, INK.alpha(0.18))
        .child(art::icon(Icon::Check, CREAM.color()).size(22.0, 22.0))
        .child(
            text(words.clone())
                .key("done-words")
                .font(look::STRONG)
                .color(CREAM.color())
                .shrink()
                .min_w(0.0)
                .wrap(),
        )
        .child(close_button("done-close", "Dismiss", CREAM, |s, _| {
            s.dismiss_message();
        }));
    Some(
        row()
            .w_full()
            .px(SIDE)
            .pb(16.0)
            .justify_center()
            .child(toast),
    )
}

pub(super) fn header(left: El, middle: El, right: El) -> El {
    row()
        .w_full()
        .px(SIDE)
        .pt(18.0)
        .pb(10.0)
        .center_y()
        .gap(24.0)
        .child(row().w(SLOT).child(left))
        .child(row().grow(1.0).justify_center().child(middle))
        .child(row().w(SLOT).justify_end().child(right))
}

pub(super) fn back(words: &str) -> El {
    row()
        .key("back")
        .label(words)
        .focusable(true)
        .h(52.0)
        .px(20.0)
        .radius(26.0)
        .gap(10.0)
        .center_y()
        .hover_fill(INK.alpha(0.06))
        .on_press(|s: &mut State| s.leave())
        .child(art::icon(Icon::Back, INK_2.color()).size(24.0, 24.0))
        .child(text(words).font(look::BUTTON).color(INK_2.color()))
}

pub(super) fn form_header(back_to: &str, title: &str, right: El) -> El {
    header(
        back(back_to),
        text(title).font(look::HEADING).color(INK.color()),
        right,
    )
}

pub(super) fn icon_disc(icon: Icon, size: f32, fill: Srgb, ink: Srgb) -> El {
    el().size(size, size)
        .radius(size / 2.0)
        .fill(fill.color())
        .center()
        .child(art::icon(icon, ink.color()).size(size * 0.5, size * 0.5))
}

pub(super) fn outline_button(
    key: &str,
    words: &str,
    icon: Option<Icon>,
    go: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(key)
        .label(words)
        .focusable(true)
        .h(48.0)
        .px(20.0)
        .gap(8.0)
        .radius(24.0)
        .center_y()
        .fill(PAPER.color())
        .border(1.5, INK.alpha(0.3))
        .hover_border(INK.color())
        .press_scale(0.98)
        .on_press(go)
        .children(icon.map(|icon| art::icon(icon, INK.color()).size(20.0, 20.0)))
        .child(
            text(words)
                .font(look::BUTTON)
                .color(INK.color())
                .max_lines(1),
        )
}

pub(super) fn sand_button(
    key: &str,
    words: &str,
    icon: Option<Icon>,
    go: impl Fn(&mut State) + 'static,
) -> El {
    choice_button(key, words, icon, false, go)
}

pub(super) fn choice_button(
    key: &str,
    words: &str,
    icon: Option<Icon>,
    chosen: bool,
    go: impl Fn(&mut State) + 'static,
) -> El {
    let (fill, hover, ink) = match chosen {
        true => (INK, INK, CREAM),
        false => (SAND, look::SAND_HOVER, INK),
    };
    let icon = if chosen { Some(Icon::Check) } else { icon };
    row()
        .key(key)
        .label(words)
        .focusable(true)
        .h(46.0)
        .px(18.0)
        .gap(8.0)
        .radius(23.0)
        .center_y()
        .fill(fill.color())
        .hover_fill(hover.color())
        .on_press(go)
        .children(icon.map(|icon| art::icon(icon, ink.color()).size(18.0, 18.0)))
        .child(text(words).font(look::BODY).color(ink.color()).max_lines(1))
}

pub(super) fn dark_button(
    key: &str,
    words: &str,
    icon: Icon,
    go: impl Fn(&mut State) + 'static,
) -> El {
    row()
        .key(key)
        .label(words)
        .focusable(true)
        .h(60.0)
        .pl(10.0)
        .pr(28.0)
        .radius(30.0)
        .gap(14.0)
        .center_y()
        .fill(INK.color())
        .hover_fill(look::DARK_HOVER.color())
        .press_scale(0.98)
        .on_press(go)
        .child(icon_disc(icon, 40.0, PAPER, INK))
        .child(text(words).font(look::BUTTON).color(CREAM.color()))
}

pub(super) fn save_button(
    key: &str,
    words: &str,
    ready: bool,
    go: impl Fn(&mut State) + 'static,
) -> El {
    let (fill, ink) = if ready {
        (INK.color(), CREAM.color())
    } else {
        (INK.alpha(0.12), INK_3.color())
    };
    row()
        .key(key)
        .label(words)
        .focusable(true)
        .h(64.0)
        .px(34.0)
        .radius(32.0)
        .gap(12.0)
        .center()
        .fill(fill)
        .press_scale(0.98)
        .on_press(go)
        .child(art::icon(Icon::Check, ink).size(24.0, 24.0))
        .child(text(words).font(look::TILE).color(ink))
}

pub(super) fn eyebrow(words: impl Into<String>) -> El {
    text(words.into().to_uppercase())
        .font(look::EYEBROW)
        .color(INK_3.color())
}

pub(super) fn label(words: &str) -> El {
    text(words).font(look::STRONG).color(INK.color())
}

pub(super) fn labelled(label: El, field: El) -> El {
    col().gap(14.0).child(label).child(field)
}

fn sheet_face(width: f32) -> El {
    col()
        .key("sheet")
        .w(width)
        .radius(28.0)
        .fill(PAPER.color())
        .border(1.0, look::line())
}

pub(super) fn sheet(width: f32) -> El {
    sheet_face(width).padding(36.0).gap(30.0)
}

pub(super) fn dashed_card(key: &str, width: f32, strength: f32) -> El {
    col()
        .key(key)
        .w_full()
        .border(width, INK.alpha(strength))
        .border_dash(10.0, 8.0)
}

pub(super) fn empty_card(key: &str) -> El {
    dashed_card(key, 2.0, 0.12)
        .py(56.0)
        .radius(32.0)
        .fill(PAPER.color())
        .items_center()
        .gap(14.0)
}

pub(super) fn add_card(key: &str, label: &str, go: impl Fn(&mut State) + 'static) -> El {
    dashed_card(key, 2.5, 0.18)
        .label(label)
        .focusable(true)
        .center()
        .gap(14.0)
        .hover_fill(PAPER.alpha(0.8))
        .on_press(go)
        .child(icon_disc(Icon::Plus, 64.0, INK, CREAM))
        .child(text(label).font(look::TILE).color(INK_2.color()))
}

pub(super) fn add_row(key: &str, label: &str, go: impl Fn(&mut State) + 'static) -> El {
    row()
        .key(key)
        .w_full()
        .border(2.5, INK.alpha(0.18))
        .border_dash(10.0, 8.0)
        .label(label)
        .focusable(true)
        .px(16.0)
        .gap(14.0)
        .center_y()
        .hover_fill(PAPER.alpha(0.8))
        .on_press(go)
        .child(icon_disc(Icon::Plus, 48.0, INK, CREAM))
        .child(text(label).font(look::STRONG).color(INK_2.color()))
}

pub(super) fn tile(base: El, colour: Colour, picked: bool) -> El {
    let tones = look::tones(colour);
    match picked {
        true => base
            .fill(tones.tint.color())
            .border(3.0, tones.full.color()),
        false => base.fill(PAPER.color()).border(1.0, look::line()),
    }
}

pub(super) fn heading_tile(
    name: String,
    (colour, drawing): (Colour, Drawing),
    size: f32,
    picked: bool,
) -> El {
    let face = if picked { Face::Paper } else { Face::Tint };
    tile(col(), colour, picked)
        .w_full()
        .radius(24.0)
        .gap(10.0)
        .center()
        .child(disc((colour, drawing), size, face))
        .child(
            text(name)
                .key("name")
                .font(look::TILE)
                .color(INK.color())
                .max_lines(1),
        )
}

pub(super) fn colour_mark(colour: Colour) -> El {
    el().size(18.0, 18.0)
        .radius(5.0)
        .fill(look::heading(colour).color())
        .border(2.0, OUTLINE.color())
}

pub(super) fn scrolling_sheet(width: f32, fade: f32, fields: El, footer: El) -> El {
    sheet_face(width)
        .shrink()
        .min_h(0.0)
        .child(
            col()
                .key("fields")
                .w_full()
                .shrink()
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(fade)
                .scroll_margin(2.0 * fade)
                .child(fields.w_full()),
        )
        .child(footer.w_full())
}

pub(super) fn save_row(status: El, button: El) -> El {
    row()
        .w_full()
        .gap(20.0)
        .center_y()
        .child(status.min_w(0.0))
        .child(button)
}

pub(super) fn name_footer<D: Draft>(
    form: &Form<D>,
    key: &str,
    save: &str,
    go: fn(&mut State),
) -> El {
    save_row(
        row()
            .grow(1.0)
            .children(form.problem().map(|why| problem(&why))),
        save_button(key, save, form.ready(), go),
    )
}

pub(super) fn field<D: Draft>(
    key: &str,
    edit: &TextEdit,
    hint: &str,
    pick: fn(&mut D) -> &mut TextEdit,
) -> El {
    boxed(entry(key, edit, hint, pick))
}

pub(super) fn boxed(entry: El) -> El {
    row()
        .w_full()
        .h(64.0)
        .px(20.0)
        .radius(16.0)
        .fill(WHITE.color())
        .border(1.5, INK.alpha(0.14))
        .center_y()
        .child(entry)
}

pub(super) fn entry<D: Draft>(
    key: &str,
    edit: &TextEdit,
    hint: &str,
    pick: fn(&mut D) -> &mut TextEdit,
) -> El {
    text_input(edit, look::BODY)
        .single_line()
        .key(key)
        .label(hint)
        .w_full()
        .align_y(Align::Center)
        .color(INK.color())
        .placeholder(hint, INK_3.color())
        .on_edit(move |s: &mut State| s.text(pick))
}

fn question(key: &'static str, words: String, buttons: [El; 2]) -> El {
    col()
        .key(key)
        .role("alertdialog")
        .label(words.clone())
        .w_full()
        .padding(24.0)
        .gap(18.0)
        .radius(22.0)
        .fill(PAPER.color())
        .border(2.0, INK.alpha(0.7))
        .on_mount(move |_: &mut State, tx: &mut Tx| tx.scroll_center_in("page", key))
        .child(
            text(words)
                .key(format!("{key}-words"))
                .font(look::STRONG)
                .color(INK.color())
                .wrap(),
        )
        .child(row().gap(12.0).children(buttons))
}

pub(super) fn answer(key: &str, words: &str, fill: Srgb, go: fn(&mut State, &mut Tx)) -> El {
    let ink = if fill == PAPER { INK } else { CREAM };
    row()
        .key(key)
        .label(words)
        .focusable(true)
        .h(52.0)
        .px(26.0)
        .radius(26.0)
        .center()
        .fill(fill.color())
        .border(1.5, INK.alpha(0.2))
        .press_scale(0.97)
        .on_press_tx(go)
        .child(text(words).font(look::BUTTON).color(ink.color()))
}

pub(super) fn asked(ask: Ask, changed: &str, delete: Option<El>) -> Option<El> {
    match ask {
        Ask::Nothing => None,
        Ask::Delete => delete,
        Ask::Leave(exit) => Some(leave_question(changed, exit)),
    }
}

fn leave_question(changed: &str, exit: Exit) -> El {
    question(
        "leave-question",
        format!("You changed this {changed}. Leave without saving the changes?"),
        [
            answer("leave-stay", "Keep editing", INK, |s, _| s.keep_editing()),
            answer(
                "leave-discard",
                "Discard changes",
                PAPER,
                match exit {
                    Exit::Page => |s, _| s.close_page(),
                    Exit::Window => |s, tx| {
                        s.close_page();
                        if !s.ask_before_closing() {
                            tx.close_window();
                        }
                    },
                },
            ),
        ],
    )
}

pub(super) fn delete_question(words: String, go: fn(&mut State, &mut Tx)) -> El {
    question(
        "delete-question",
        words,
        [
            answer("delete-confirm", "Delete", look::ALARM, go),
            answer("delete-keep", "Keep it", PAPER, |s, _| s.keep_editing()),
        ],
    )
}

pub(super) fn delete_button(key: &str, words: &str) -> El {
    row()
        .key(key)
        .label(words)
        .focusable(true)
        .h(52.0)
        .px(24.0)
        .gap(10.0)
        .radius(26.0)
        .center_y()
        .border(1.5, look::ALARM.alpha(0.45))
        .hover_fill(look::ALARM.alpha(0.06))
        .press_scale(0.97)
        .on_press(|s: &mut State| s.ask_delete())
        .child(art::icon(Icon::Trash, look::ALARM.color()).size(22.0, 22.0))
        .child(text(words).font(look::BUTTON).color(look::ALARM.color()))
}

pub(super) fn tag_mark(tag: &Tag, size: f32) -> El {
    row()
        .min_w(0.0)
        .shrink()
        .px(size * 0.45)
        .radius(size * 0.25)
        .center_y()
        .fill(look::tag(tag.colour).color())
        .child(
            text(tag.name.clone())
                .font(look::tag_text(size))
                .color(INK.color())
                .shrink()
                .min_w(0.0)
                .truncate(),
        )
}

pub(super) fn tag_mark_width(tag: &Tag, size: f32) -> f32 {
    let (name, _) = rune::text::measure(&tag.name, &[], look::tag_text(size), None);
    name.ceil() + 2.0 * size * 0.45
}

pub(super) fn problem(words: &str) -> El {
    text(words)
        .font(look::STRONG)
        .color(look::ALARM.color())
        .shrink()
        .min_w(0.0)
        .wrap()
}

fn notice(state: &State) -> Option<El> {
    let words = match state.warning()? {
        Warning::Problem(why) => why,
        Warning::Worry(worry) => words::worry(worry),
    };
    Some(
        row().key("notice").w_full().px(SIDE).pb(12.0).child(
            row()
                .w_full()
                .px(24.0)
                .py(16.0)
                .radius(18.0)
                .gap(16.0)
                .center_y()
                .fill(look::ALARM_SOFT.color())
                .child(
                    text(words.to_owned())
                        .font(look::BODY)
                        .color(look::ALARM_DEEP.color())
                        .wrap()
                        .grow(1.0),
                )
                .child(close_button("notice-close", "Dismiss", INK_2, |s, _| {
                    s.dismiss_warning();
                })),
        ),
    )
}

pub(super) fn trouble(trouble: &Trouble) -> El {
    col()
        .key("trouble")
        .w_full()
        .h_full()
        .fill(CREAM.color())
        .center()
        .gap(18.0)
        .child(art::bird(INK.color(), CREAM.color()).size(96.0, 96.0))
        .child(text(trouble.words).font(look::HEADING).color(INK.color()))
        .child(
            text(trouble.hint.clone())
                .font(look::BODY)
                .color(INK_2.color())
                .wrap()
                .max_w(760.0),
        )
        .child(el().h(10.0))
        .child(dark_button(
            "try-again",
            "Try again",
            Icon::Go,
            |s: &mut State| s.retry(),
        ))
}

pub(super) fn house_look(store: &Store, house: HouseId) -> HouseLook {
    HouseLook::nth(
        store
            .ledger()
            .houses()
            .take_while(|(id, _)| *id != house)
            .count(),
    )
}

pub(super) fn next_house_look(store: &Store) -> HouseLook {
    HouseLook::nth(store.ledger().houses().count())
}

pub(super) fn thumb(store: &Store, house: HouseId, size: f32) -> El {
    art::house(house_look(store, house), Frame::Thumb)
        .size(size, size)
        .radius(size / 2.0)
        .clip_rounded(size / 2.0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Face {
    Tint,
    Paper,
    Ring,
}

pub(super) fn disc((colour, drawing): (Colour, Drawing), size: f32, face: Face) -> El {
    let fill = match face {
        Face::Tint => look::tones(colour).tint,
        Face::Paper | Face::Ring => PAPER,
    };
    let disc = el()
        .size(size, size)
        .radius(size / 2.0)
        .fill(fill.color())
        .center()
        .child(art::heading(drawing, colour).size(size * 0.72, size * 0.72));
    match face {
        Face::Tint | Face::Paper => disc,
        Face::Ring => disc.border(2.0, OUTLINE.color()),
    }
}

pub(super) fn ring_disc(heading: &Heading, size: f32) -> El {
    disc((heading.colour, heading.drawing), size, Face::Ring)
}

pub(super) fn house_title(store: &Store, house: HouseId) -> El {
    let name = store
        .ledger()
        .house(house)
        .map_or(String::new(), |h| h.name.clone());
    row()
        .gap(16.0)
        .center_y()
        .child(thumb(store, house, 56.0))
        .child(
            text(name)
                .font(look::HEADING)
                .color(INK.color())
                .max_lines(1),
        )
}
