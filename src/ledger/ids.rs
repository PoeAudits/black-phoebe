use std::fmt;

use serde::{Deserialize, Serialize};

macro_rules! ids {
    ($($name:ident is $word:literal),+ $(,)?) => {$(
        #[derive(
            Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(pub(super) u64);

        impl From<$name> for u64 {
            fn from(id: $name) -> u64 {
                id.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!($word, " {}"), self.0)
            }
        }
    )+};
}

ids! {
    HouseId is "house",
    HeadingId is "heading",
    TagId is "tag",
    LineId is "line",
}
