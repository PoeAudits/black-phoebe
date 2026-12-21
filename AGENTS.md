Edit this file only with the user's express approval.

# black-phoebe

Black Phoebe: a Windows desktop app that keeps a property renovation business's expenses, totals and reports in one place

`make check` checks the project. `GLOSSARY.md` defines its terms; `docs/coding-standards.md` holds its standards.

## Driving the app

Build with `cargo build --release`; the binary `target/release/black-phoebe` takes Rune's headless flags (the `tooling` feature is on). Rune's README, sections "Agent tooling" and "Testing an app headless", documents every flag and script event.

A headless run without `--scene` opens the real store in `$XDG_DATA_HOME/black-phoebe` and saves there. Always set `XDG_DATA_HOME` to a new temp folder; without it the run refuses and shows a trouble screen. A run with `--scene NAME` shows invented fixture data instead and saves nothing that lasts; `--list-scenes` names them.

```sh
B=target/release/black-phoebe
$B --snap out.png --scene book-many --settle
$B --tree tree.json --scene add-credit --settle
D=$(mktemp -d)
XDG_DATA_HOME=$D $B --script scripts/add-expense.json --snap end.png --tree end.json --at mark:end
cat $D/black-phoebe/ledger.json
```

`scripts/` holds one script per flow, each starting from an empty book. `src/app/tests.rs` replays every one of them in-process and checks the saved book; add a test there when you add a script. Script rules:

- Tap a field before a `type` event, and give `type` events `"every": 0.02` with the next event at least 0.1 s after the typing ends; otherwise later taps cut the text short.
- Space taps about 0.3 s apart and end with `{"type": "mark", "name": "end"}`, then capture with `--at mark:end`.
- A tap on an element that is off screen fails the run; scroll it into view with a `wheel` event first.

Keys name what an element is. A repeated item is `kind/<n>`, where `<n>` is the number of its ledger id; one counter numbers houses, headings and lines together, so in a new book the first house is 1, the first heading 2 and the first line 3. Read ids from `--tree`, whose elements carry `key` and `text`.

- Houses: `house/<n>`, `add-house`, `add-first-house`, `continue`; Add a house: `house-name`, `house-town`, `save-house`.
- Book: `back`, `add-line`, `add-first-line`, `basis`, `every-line`, `bar-segment/<n>`, `bar-label/<n>`, `heading-card/<n>`, `panel-title` (a heading's name, or `Latest` when none is open), `panel-total`, `line/<n>` (tap to show its whole note), `lines-previous`, `lines-next`, `lines-page`.
- Master list: `every-line` (the scroll), `band/<n>`, `line/<n>`, `empty-lines`.
- Add an expense: `amount`, `expense`, `credit`, `payee`, `payee/<i>` (suggestions), `today`, `date`, `note`, `pick/<n>`, `new-heading`, `status-verb`, `save`.
- New heading: `heading-name`, `colour/<colour>`, `drawing/<drawing>`, `save-heading`.
- Problems: `notice`, `notice-close`, `trouble`, `try-again`.

An action on one item gets a child key under the item's key, such as `line/<n>/edit` and `line/<n>/remove`, which later rounds add.

Worked example: add an expense to a new book and check it saved.

```sh
D=$(mktemp -d)
XDG_DATA_HOME=$D target/release/black-phoebe --script scripts/add-expense.json --tree $D/tree.json --at mark:end
jq '.ledger.lines' $D/black-phoebe/ledger.json
jq -r '.elements[] | select(.key == "panel-title") | .text' $D/tree.json
```

The ledger holds line `3` under heading 2 with `{"cents": 125075}`, payee "Test Plumbing" and date "2026-03-09", and the panel title reads "Repairs".
