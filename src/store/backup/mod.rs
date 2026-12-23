use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use crate::ledger::{Date, DateError};

const KEEP: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kept {
    NoBookYet,
    AlreadyMade(PathBuf),
    Made {
        copy: PathBuf,
        removed: Vec<PathBuf>,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum BackupError {
    #[error("the clock says the year is {0}, so no copy was made")]
    ClockYear(i16),
    #[error("the clock says the month is {0}, so no copy was made")]
    ClockMonth(i8),
    #[error("the clock says the day is {0}, so no copy was made")]
    ClockDay(i8),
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
    let now = jiff::Zoned::now().date();
    let year = u16::try_from(now.year()).map_err(|_| BackupError::ClockYear(now.year()))?;
    let month = u8::try_from(now.month()).map_err(|_| BackupError::ClockMonth(now.month()))?;
    let day = u8::try_from(now.day()).map_err(|_| BackupError::ClockDay(now.day()))?;
    Date::new(year, month, day).map_err(BackupError::ClockDate)
}

pub fn keep(dir: &Path, book: &str, today: Date) -> Result<Kept, BackupError> {
    let copy = dir.join(copy_name(book, today));
    if copy.exists() {
        return Ok(Kept::AlreadyMade(copy));
    }
    let original = dir.join(book);
    match fs::metadata(&original) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Kept::NoBookYet),
        Err(source) => {
            return Err(BackupError::LookAtBook {
                path: original,
                source,
            });
        }
    }
    let temp = dir.join(format!("{}.tmp", copy_name(book, today)));
    fs::copy(&original, &temp).map_err(|source| BackupError::Copy {
        path: temp.clone(),
        source,
    })?;
    File::open(&temp)
        .and_then(|file| file.sync_all())
        .map_err(|source| BackupError::SyncCopy {
            path: temp.clone(),
            source,
        })?;
    fs::rename(&temp, &copy).map_err(|source| BackupError::FinishCopy {
        path: copy.clone(),
        source,
    })?;
    let all = copies(dir, book)?;
    let extra = all.len().saturating_sub(KEEP);
    let mut removed = Vec::new();
    for (_, path) in all.into_iter().take(extra) {
        fs::remove_file(&path).map_err(|source| BackupError::RemoveOld {
            path: path.clone(),
            source,
        })?;
        removed.push(path);
    }
    Ok(Kept::Made { copy, removed })
}

pub fn copies(dir: &Path, book: &str) -> Result<Vec<(Date, PathBuf)>, BackupError> {
    let (stem, extension) = split(book);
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
            .and_then(|name| name.strip_prefix(stem))
            .and_then(|rest| rest.strip_prefix('.'))
            .and_then(|rest| rest.strip_suffix(extension))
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

fn copy_name(book: &str, day: Date) -> String {
    let (stem, extension) = split(book);
    format!("{stem}.{}.{extension}", String::from(day))
}

fn split(book: &str) -> (&str, &str) {
    book.rsplit_once('.').unwrap_or((book, ""))
}

#[cfg(test)]
mod tests;
