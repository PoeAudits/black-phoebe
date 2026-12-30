use super::Money;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    whole: Money,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Share {
    part: Money,
    whole: Money,
}

impl Split {
    pub fn of(parts: impl IntoIterator<Item = Money>) -> Split {
        Split {
            whole: parts.into_iter().filter(|part| !part.is_credit()).sum(),
        }
    }

    pub fn whole(self) -> Money {
        self.whole
    }

    pub fn share(self, part: Money) -> Share {
        Share {
            part,
            whole: self.whole,
        }
    }
}

impl Share {
    pub fn is_none(self) -> bool {
        !self.part.is_expense() || !self.whole.is_expense()
    }

    pub fn thousandths(self) -> i64 {
        match self.is_none() {
            true => 0,
            false => self.part.cents().saturating_mul(1000) / self.whole.cents(),
        }
    }
}
