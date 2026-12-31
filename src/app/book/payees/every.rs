use rune::{El, ScrollSpec, col, el, row, text};

use super::super::super::words::{self, shown_name};
use super::{Group, amount, detail, editable, pencil, swatch};
use crate::ledger::blank;
use crate::look::{self, INK};

const TALLEST: f32 = 288.0;

pub(super) fn view(groups: &[Group]) -> El {
    let rows = groups.iter().enumerate().map(|(at, group)| {
        let name = shown_name(&group.paid.name);
        let money = group.paid.net();
        let share = group.share;
        let line = row()
            .key(format!("all-payee/{}", at + 1))
            .label(match blank(&group.paid.name) {
                true => format!("{name}, {money}"),
                false => format!("{name}, {money}. Edit the name"),
            })
            .w_full()
            .h(46.0)
            .gap(14.0)
            .center_y()
            .border_sides([0.0, 0.0, 1.0, 0.0], look::line())
            .child(right(30.0, detail((at + 1).to_string())))
            .child(swatch(None, el().fill(group.fill.color()), INK, 18.0))
            .child(
                text(name)
                    .key("name")
                    .font(look::ROW)
                    .color(INK.color())
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate(),
            )
            .child(right(90.0, detail(words::lines(group.paid.lines))))
            .child(
                row()
                    .w(56.0)
                    .justify_end()
                    .children((!share.is_none()).then(|| detail(words::percent(share)))),
            )
            .child(row().min_w(140.0).justify_end().child(amount(money)))
            .child(pencil(&group.paid.name));
        editable(line, &group.paid.name)
    });
    col()
        .key("all-payees")
        .w_full()
        .max_h(TALLEST)
        .scroll(ScrollSpec::default())
        .child(col().w_full().pr(12.0).children(rows))
}

fn right(width: f32, inside: El) -> El {
    row().w(width).justify_end().child(inside)
}
