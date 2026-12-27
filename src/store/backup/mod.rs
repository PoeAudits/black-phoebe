use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::{BOOK, ReplaceError, replace};
use crate::ledger::{Date, DateError};

const KEEP: usize = 3;
const STEM: &str = "ledger";
const EXTENSION: &str = "json";

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("the clock gave a day that is not a date, so no copy was made: {0}")]
    ClockDate(DateError),
    #[error("could not look at the book {path}: {source}")]
    LookAtBook { path: PathBuf, source: io::Error },
    #[error("could not copy the book to {path}: {source}")]
    Copy { path: PathBuf, source: io::Error },
    #[error("could not flush the copy {path} to disk: {source}")]
    SyncCopy { path: PathBuf, source: io::Error },
    #[error("could not finish the copy {path}: {source}")]
    FinishCopy { path: PathBuf, source: io::Error },
    #[error("could not look in the folder {path}: {source}")]
    ListFolder { path: PathBuf, source: io::Error },
    #[error("could not remove the old copy {path}: {source}")]
    RemoveOld { path: PathBuf, source: io::Error },
    #[error("the copy {path} is named for a day that is not on the calendar: {source}")]
    CopyDay { path: PathBuf, source: DateError },
}

pub fn today() -> Result<Date, BackupError> {
    Date::today().map_err(BackupError::ClockDate)
}

pub fn keep(dir: &Path, today: Date) -> Result<(), BackupError> {
    let name = format!("{STEM}.{}.{EXTENSION}", String::from(today));
    if dir.join(&name).exists() {
        return Ok(());
    }
    let original = dir.join(BOOK);
    match fs::metadata(&original) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(BackupError::LookAtBook {
                path: original,
                source,
            });
        }
    }
    replace(dir, &name, |temp| fs::copy(&original, temp).map(|_| ())).map_err(
        |error| match error {
            ReplaceError::Fill { path, source } => BackupError::Copy { path, source },
            ReplaceError::Sync { path, source } => BackupError::SyncCopy { path, source },
            ReplaceError::Rename { path, source } => BackupError::FinishCopy { path, source },
        },
    )?;
    let all = copies(dir)?;
    let extra = all.len().saturating_sub(KEEP);
    for (_, path) in all.into_iter().take(extra) {
        fs::remove_file(&path).map_err(|source| BackupError::RemoveOld { path, source })?;
    }
    Ok(())
}

pub fn copies(dir: &Path) -> Result<Vec<(Date, PathBuf)>, BackupError> {
    let entries = fs::read_dir(dir).map_err(|source| BackupError::ListFolder {
        path: dir.to_owned(),
        source,
    })?;
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| BackupError::ListFolder {
            path: dir.to_owned(),
            source,
        })?;
        let name = entry.file_name();
        let Some(day) = name
            .to_str()
            .and_then(|name| name.strip_prefix(STEM))
            .and_then(|rest| rest.strip_prefix('.'))
            .and_then(|rest| rest.strip_suffix(EXTENSION))
            .and_then(|rest| rest.strip_suffix('.'))
        else {
            continue;
        };
        match Date::try_from(day.to_owned()) {
            Ok(day) => found.push((day, entry.path())),
            Err(DateError::NotIsoDate(_)) => {}
            Err(source) => {
                return Err(BackupError::CopyDay {
                    path: entry.path(),
                    source,
                });
            }
        }
    }
    found.sort();
    Ok(found)
}

#[cfg(test)]
mod tests;
