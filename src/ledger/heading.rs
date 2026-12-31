use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Heading {
    pub name: String,
    pub colour: Colour,
    pub drawing: Drawing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Colour {
    Red,
    Orange,
    Yellow,
    Green,
    Teal,
    Blue,
    Purple,
    Pink,
    Brown,
    Grey,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Drawing {
    Keys,
    Hammer,
    Bank,
    Lumber,
    Handshake,
    Papers,
    Coins,
    Bulb,
    Car,
}

impl Colour {
    pub const ALL: [Colour; 10] = [
        Colour::Red,
        Colour::Orange,
        Colour::Yellow,
        Colour::Green,
        Colour::Teal,
        Colour::Blue,
        Colour::Purple,
        Colour::Pink,
        Colour::Brown,
        Colour::Grey,
    ];
}

impl Drawing {
    pub const ALL: [Drawing; 9] = [
        Drawing::Keys,
        Drawing::Hammer,
        Drawing::Bank,
        Drawing::Lumber,
        Drawing::Handshake,
        Drawing::Papers,
        Drawing::Coins,
        Drawing::Bulb,
        Drawing::Car,
    ];
}

impl Heading {
    pub fn tidied(self) -> Heading {
        Heading {
            name: self.name.trim().to_owned(),
            ..self
        }
    }
}
