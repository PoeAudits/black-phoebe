use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LocationError {
    #[error("HOME is not set, so there is nowhere to keep the book")]
    NoHome,
    #[error("HOME is {0:?}, which is not an absolute path")]
    HomeNotAbsolute(PathBuf),
}

pub fn data_dir(var: impl Fn(&'static str) -> Option<OsString>) -> Result<PathBuf, LocationError> {
    let xdg = var("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute());
    if let Some(base) = xdg {
        return Ok(base.join("black-phoebe"));
    }
    let home = var("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .ok_or(LocationError::NoHome)?;
    if !home.is_absolute() {
        return Err(LocationError::HomeNotAbsolute(home));
    }
    Ok(home.join(".local/share/black-phoebe"))
}

#[cfg(test)]
mod tests;
