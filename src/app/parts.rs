use rune::{Align, Color, El, ScrollSpec, TextEdit, Tx, col, el, row, text, text_input};

use super::state::{Exit, State};
use super::words::{self, Trouble};
use crate::art::{self, Frame, HouseLook, Icon};
use crate::ledger::{Heading, HouseId, Tag};
use crate::look::{self, CREAM, INK, INK_2, INK_3, PAPER, Srgb, WHITE};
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

fn dismiss(key: &str, hover: Color, ink: Color, size: f32, go: fn(&mut State)) -> El {
    el().key(key)
        .label("Dismiss")
        .focusable(true)
        .size(40.0, 40.0)
        .radius(20.0)
        .center()
        .hover_fill(hover)
        .on_press(go)
        .child(art::icon(Icon::Close, ink).size(size, size))
}

fn done(state: &State) -> Option<El> {
    let words = state.done.clone()?;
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
            text(words)
                .key("done-words")
                .font(look::STRONG)
                .color(CREAM.color())
                .shrink()
                .min_w(0.0)
                .wrap(),
        )
        .child(dismiss(
            "done-close",
            CREAM.alpha(0.14),
            CREAM.color(),
            20.0,
            |s| s.done = None,
        ));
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

pub(super) fn back(key: &str, words: &str, go: impl Fn(&mut State) + 'static) -> El {
    row()
        .key(key)
        .label(words)
        .focusable(true)
        .h(52.0)
        .px(20.0)
        .radius(26.0)
        .gap(10.0)
        .center_y()
        .hover_fill(INK.alpha(0.06))
        .on_press(go)
        .child(art::icon(Icon::Back, INK_2.color()).size(24.0, 24.0))
        .child(text(words).font(look::BUTTON).color(INK_2.color()))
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
        .child(
            el().size(40.0, 40.0)
                .radius(20.0)
                .fill(PAPER.color())
                .center()
                .child(art::icon(icon, INK.color()).size(22.0, 22.0)),
        )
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
        .child(text(words).font(look::style(22.0, 650.0)).color(ink))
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

pub(super) fn scrolling_sheet(width: f32, fade: f32, fields: El, footer: El) -> El {
    col()
        .key("sheet")
        .w(width)
        .shrink()
        .min_h(0.0)
        .radius(28.0)
        .fill(PAPER.color())
        .border(1.0, look::line())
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

pub(super) fn field(
    key: &str,
    edit: &TextEdit,
    hint: &str,
    pick: fn(&mut State) -> &mut TextEdit,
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

pub(super) fn entry(
    key: &str,
    edit: &TextEdit,
    hint: &str,
    pick: fn(&mut State) -> &mut TextEdit,
) -> El {
    text_input(edit, look::BODY)
        .single_line()
        .key(key)
        .label(hint)
        .w_full()
        .align_y(Align::Center)
        .color(INK.color())
        .placeholder(hint, INK_3.color())
        .on_edit(pick)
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

pub(super) fn leave_question(changed: &str, exit: Exit) -> El {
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
                    Exit::Page => |s, _| s.discard_changes(),
                    Exit::Window => |s, tx| {
                        s.discard_changes();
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
                .font(look::style(size, 600.0))
                .color(INK.color())
                .shrink()
                .min_w(0.0)
                .truncate(),
        )
}

pub(super) fn tag_mark_width(tag: &Tag, size: f32) -> f32 {
    let (name, _) = rune::text::measure(&tag.name, &[], look::style(size, 600.0), None);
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
    let backup = state.store().and_then(Store::backup_problem).map(|_| {
        "Today's spare copy of the book could not be made. Your work is still saved.".to_owned()
    });
    let settings = state
        .store()
        .and_then(Store::settings_problem)
        .map(|problem| words::settings_problem(problem).to_owned());
    let words = state.notice.clone().or(backup).or(settings)?;
    Some(
        row().key("notice").w_full().px(SIDE).pb(12.0).child(
            row()
                .w_full()
                .px(24.0)
                .py(16.0)
                .radius(18.0)
                .gap(16.0)
                .center_y()
                .fill(Srgb::hex(0xf6dfd2).color())
                .child(
                    text(words)
                        .font(look::BODY)
                        .color(Srgb::hex(0x7a2f1c).color())
                        .wrap()
                        .grow(1.0),
                )
                .child(dismiss(
                    "notice-close",
                    INK.alpha(0.08),
                    INK_2.color(),
                    22.0,
                    |s| s.notice = None,
                )),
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
    store
        .ledger()
        .houses()
        .position(|(id, _)| id == house)
        .map_or(HouseLook::Craftsman, HouseLook::nth)
}

pub(super) fn thumb(store: &Store, house: HouseId, size: f32) -> El {
    art::house(house_look(store, house), Frame::Thumb)
        .size(size, size)
        .radius(size / 2.0)
        .clip_rounded(size / 2.0)
}

pub(super) fn disc(heading: &Heading, size: f32, on_tint: bool) -> El {
    let tones = look::tones(heading.colour);
    el().size(size, size)
        .radius(size / 2.0)
        .fill(match on_tint {
            true => PAPER.color(),
            false => tones.tint.color(),
        })
        .center()
        .child(art::heading(heading.drawing, heading.colour).size(size * 0.72, size * 0.72))
}

pub(super) fn ring_disc(heading: &Heading, size: f32) -> El {
    el().size(size, size)
        .radius(size / 2.0)
        .fill(PAPER.color())
        .border(2.0, look::OUTLINE.color())
        .center()
        .child(art::heading(heading.drawing, heading.colour).size(size * 0.7, size * 0.7))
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
