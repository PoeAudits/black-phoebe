use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Heading {
    Acquisition,
    Labor,
    Financing,
    Materials,
    NickRyanPartnership,
    PermitsFeesTaxes,
    AdditionalFinancingCosts,
    Utilities,
}

impl Heading {
    pub const ALL: [Heading; 8] = [
        Heading::Acquisition,
        Heading::Labor,
        Heading::Financing,
        Heading::Materials,
        Heading::NickRyanPartnership,
        Heading::PermitsFeesTaxes,
        Heading::AdditionalFinancingCosts,
        Heading::Utilities,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Heading::Acquisition => "Acquisition",
            Heading::Labor => "Labor",
            Heading::Financing => "Financing",
            Heading::Materials => "Materials",
            Heading::NickRyanPartnership => "Nick Ryan partnership",
            Heading::PermitsFeesTaxes => "Permits/Fees/Taxes",
            Heading::AdditionalFinancingCosts => "Additional Financing Costs",
            Heading::Utilities => "Utilities",
        }
    }

    pub(super) fn index(self) -> usize {
        match self {
            Heading::Acquisition => 0,
            Heading::Labor => 1,
            Heading::Financing => 2,
            Heading::Materials => 3,
            Heading::NickRyanPartnership => 4,
            Heading::PermitsFeesTaxes => 5,
            Heading::AdditionalFinancingCosts => 6,
            Heading::Utilities => 7,
        }
    }
}
