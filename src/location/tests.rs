use std::ffi::OsString;
use std::path::PathBuf;

use proptest::prop_assert_eq;
use proptest::proptest;

use super::{LocationError, data_dir};

fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let owned: Vec<(String, OsString)> = pairs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), OsString::from(v)))
        .collect();
    move |key| owned.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone())
}

#[test]
fn an_absolute_xdg_data_home_wins() {
    let dir = data_dir(env(&[("XDG_DATA_HOME", "/data"), ("HOME", "/home/a")]));
    assert_eq!(dir, Ok(PathBuf::from("/data/black-phoebe")));
}

#[test]
fn without_xdg_data_home_the_book_lives_under_home() {
    let dir = data_dir(env(&[("HOME", "/home/a")]));
    assert_eq!(dir, Ok(PathBuf::from("/home/a/.local/share/black-phoebe")));
}

#[test]
fn a_relative_or_empty_xdg_data_home_is_ignored() {
    for xdg in ["", "relative/data"] {
        let dir = data_dir(env(&[("XDG_DATA_HOME", xdg), ("HOME", "/home/a")]));
        assert_eq!(dir, Ok(PathBuf::from("/home/a/.local/share/black-phoebe")));
    }
}

#[test]
fn no_home_and_no_xdg_is_an_error() {
    assert_eq!(data_dir(env(&[])), Err(LocationError::NoHome));
    assert_eq!(data_dir(env(&[("HOME", "")])), Err(LocationError::NoHome));
}

#[test]
fn a_relative_home_is_an_error() {
    assert_eq!(
        data_dir(env(&[("HOME", "home/a")])),
        Err(LocationError::HomeNotAbsolute(PathBuf::from("home/a")))
    );
}

proptest! {
    #[test]
    fn the_folder_is_always_named_black_phoebe(xdg in "(/[a-z]{1,8}){0,3}", home in "(/[a-z]{1,8}){1,3}") {
        let dir = data_dir(env(&[("XDG_DATA_HOME", &xdg), ("HOME", &home)]));
        prop_assert_eq!(dir.map(|d| d.ends_with("black-phoebe")), Ok(true));
    }
}
