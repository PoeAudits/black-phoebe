use rune::Tx;

use super::super::form::Form;
use super::super::page::{Back, Page};
use super::super::state::{Message, State};
use super::super::words;
use super::draft::{Kind, LineDraft, LineTarget, Unit};
use crate::ledger::{Action, Amount, Applied, HeadingId, HouseId, Line, LineId};

impl State {
    pub(in crate::app) fn start_line(&mut self, house: HouseId, heading: Option<HeadingId>) {
        let offered = heading.or_else(|| {
            let last = self.last_added.get(&house).copied();
            last.filter(|&last| self.has_lines(house, last))
        });
        self.show_book(house, None);
        self.show_line(LineDraft::new(house, offered), LineTarget::New);
    }

    pub(in crate::app) fn start_edit(&mut self, id: LineId, from: Back) {
        let Some(line) = self.stored_line(id) else {
            self.refuse(words::missing_line());
            return;
        };
        self.return_to(from, Some(id));
        self.show_line(LineDraft::from_line(&line), LineTarget::Stored { id, from });
    }

    pub(super) fn point_at_empty_amount(&self, tx: &mut Tx) {
        if matches!(&self.page, Page::Line(form) if form.draft.amount.text.trim().is_empty()) {
            tx.focus("amount", true);
        }
    }

    pub(in crate::app) fn choose_mileage(&mut self) {
        let last = (self.store())
            .and_then(|store| store.ledger().last_mileage())
            .map(|line| (line.amount, line.heading));
        let unit = match last {
            Some((Amount::Miles(_), _)) => Unit::Miles,
            Some((Amount::Money(_) | Amount::Mileage(_), _)) | None => Unit::Dollars,
        };
        let Page::Line(form) = &mut self.page else {
            return;
        };
        if matches!(form.draft.kind(), Kind::Mileage(_)) {
            return;
        }
        form.draft.choose(Kind::Mileage(unit));
        if let (LineTarget::New, Some((_, heading))) = (form.target, last)
            && form.draft.heading == form.start.heading()
        {
            form.draft.lend_heading(heading);
        }
    }

    fn show_line(&mut self, draft: LineDraft, target: LineTarget) {
        let rate = self.store().and_then(|store| store.ledger().last_rate());
        let mut form = Form::new(draft, target);
        form.draft.offer_rate(rate);
        form.draft.focus_amount();
        self.cover(Page::Line(form));
    }

    pub(in crate::app) fn save_line(&mut self) {
        match self.attempt::<LineDraft>() {
            Some((line, LineTarget::New)) => self.add_line(line),
            Some((line, LineTarget::Stored { id, from })) => self.change_line(id, line, from),
            None => {}
        }
    }

    fn add_line(&mut self, line: Line) {
        let Some(added) = self.today() else {
            self.refuse(words::no_today());
            return;
        };
        let (house, heading) = (line.house, line.heading);
        let drove = line.amount.is_mileage();
        if let Some(Applied::LineAdded(id)) = self.apply(Action::AddLine { line, added }) {
            if !drove {
                self.last_added.insert(house, heading);
            }
            let open = Some(heading);
            self.return_to(Back::Book { house, open }, Some(id));
        }
    }

    fn change_line(&mut self, id: LineId, line: Line, from: Back) {
        if self.apply(Action::EditLine(id, line.clone())).is_none() {
            return;
        }
        let house = line.house;
        match from {
            Back::Book { open, .. } => {
                let open = open.map(|_| line.heading);
                self.return_to(Back::Book { house, open }, Some(id));
            }
            Back::Lines { house: listed } if listed == house => self.return_to(from, Some(id)),
            Back::Lines { .. } => {
                self.return_to(from, None);
                let moved = self
                    .store()
                    .and_then(|s| s.ledger().house(house))
                    .map(|to| Message::Done(words::moved(&line, &to.name)));
                if let Some(moved) = moved {
                    self.say(moved);
                }
            }
        }
    }

    pub(in crate::app) fn delete_line(&mut self) {
        let Some(LineTarget::Stored { id, from }) = self.target::<LineDraft>() else {
            return;
        };
        let stored = self.stored_line(id);
        if self.apply(Action::DeleteLine(id)).is_some() {
            self.return_to(from, None);
            if let Some(line) = stored {
                self.say(Message::Done(words::deleted(&line)));
            }
        }
    }
}
