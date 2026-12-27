use serde::{Deserialize, Serialize};

use super::Colour;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tag {
    pub name: String,
    pub colour: Colour,
}

impl Tag {
    pub(super) fn trimmed(self) -> Tag {
        Tag {
            name: self.name.trim().to_owned(),
            ..self
        }
    }
}
