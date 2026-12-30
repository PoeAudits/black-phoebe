use super::super::form::Form;
use super::super::page::{Back, Page};
use super::super::state::{Message, State};
use super::super::words;
use super::draft::{LineDraft, LineTarget};
use crate::ledger::{Action, Applied, HeadingId, HouseId, Line, LineId};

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
        if let Back::Lines { .. } = from {
            self.find.hold_place();
        }
        self.return_to(from, Some(id));
        self.show_line(LineDraft::from_line(&line), LineTarget::Stored { id, from });
    }

    fn show_line(&mut self, draft: LineDraft, target: LineTarget) {
        let mut form = Form::new(draft, target);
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
        if let Some(Applied::LineAdded(id)) = self.apply(Action::AddLine { line, added }) {
            self.last_added.insert(house, heading);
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
