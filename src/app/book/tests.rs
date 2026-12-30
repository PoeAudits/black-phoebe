use proptest::{prop_assert, proptest};

use super::widths;
use crate::ledger::Money;

proptest! {
    #[test]
    fn widths_fill_the_room_and_none_is_narrower_than_the_least(
        cents in proptest::collection::vec(1i64..1_000_000_000, 1..40),
        room in 200.0f32..1400.0,
        least in 1.0f32..20.0,
    ) {
        let parts: Vec<Money> = cents.iter().map(|c| Money::from_cents(*c).unwrap()).collect();
        let widths = widths(&parts, room, least);
        let floor = least.min(room / parts.len() as f32);
        prop_assert!((widths.iter().sum::<f32>() - room).abs() < 0.5, "{widths:?}");
        prop_assert!(widths.iter().all(|width| *width >= floor - 0.01), "{widths:?}");
    }
}
