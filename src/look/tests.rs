use super::{FAMILY, FONTS};

#[test]
fn every_bundled_face_registers_under_the_family_the_app_asks_for() {
    for &face in FONTS {
        let names = rune::text::add_font(face);
        assert!(names.iter().any(|n| n == FAMILY), "{names:?}");
    }
}
