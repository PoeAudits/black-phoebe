use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::format::{self, DecodeError};
use crate::ledger::{Action, ActionError, Applied, House, HouseId, Ledger};
use crate::recent::Recent;
use crate::sorting::Sorting;

mod backup;
mod settle;

pub use backup::BackupError;
pub use settle::{PICTURES, SORTING, SettleError};

pub const BOOK: &str = "ledger.json";
const SETTINGS: &str = "settings.json";
const LOCK: &str = "ledger.lock";

#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    ledger: Ledger,
    recent: Recent,
    sorting: Option<Sorting>,
    worries: Vec<Worry>,
    _lock: File,
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("could not create the folder {path}: {source}")]
    CreateDir { path: PathBuf, source: io::Error },
    #[error("could not open the lock file {path}: {source}")]
    OpenLock { path: PathBuf, source: io::Error },
    #[error("could not lock {path}: {source}")]
    Lock { path: PathBuf, source: io::Error },
    #[error("the book in {0} is already open in another copy of the app")]
    AlreadyOpen(PathBuf),
    #[error("could not read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("{path} cannot be opened: {source}")]
    BadBook { path: PathBuf, source: DecodeError },
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("could not write the book as JSON: {0}")]
    Encode(serde_json::Error),
    #[error("could not write {path}: {source}")]
    WriteTemp { path: PathBuf, source: io::Error },
    #[error("could not flush {path} to disk: {source}")]
    SyncTemp { path: PathBuf, source: io::Error },
    #[error("could not replace {path}: {source}")]
    Replace { path: PathBuf, source: io::Error },
}

#[derive(Debug, thiserror::Error)]
pub enum Worry {
    #[error("the book was saved, but the folder {path} could not be flushed to disk: {source}")]
    Unflushed { path: PathBuf, source: io::Error },
    #[error(transparent)]
    Backup(BackupError),
    #[error(transparent)]
    Settings(SettingsError),
    #[error("the list of lines to sort out could not be read: {0}")]
    Sorting(io::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum ApplyError {
    #[error(transparent)]
    Rejected(#[from] ActionError),
    #[error("the change was not saved, so it was not made: {0}")]
    NotSaved(#[from] SaveError),
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("could not read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("{path} cannot be read as settings: {source}")]
    Parse {
        path: PathBuf,
        source: serde_json::Error,
    },
    #[error("could not write the settings as JSON: {0}")]
    Encode(serde_json::Error),
    #[error("could not save the settings: {0}")]
    Write(SaveError),
}

#[derive(Default, Serialize, Deserialize)]
struct Settings {
    recent: Recent,
}

impl Store {
    pub fn open(dir: PathBuf) -> Result<Store, OpenError> {
        fs::create_dir_all(&dir).map_err(|source| OpenError::CreateDir {
            path: dir.clone(),
            source,
        })?;
        let lock_path = dir.join(LOCK);
        let lock = File::options()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&lock_path)
            .map_err(|source| OpenError::OpenLock {
                path: lock_path.clone(),
                source,
            })?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => return Err(OpenError::AlreadyOpen(dir)),
            Err(TryLockError::Error(source)) => {
                return Err(OpenError::Lock {
                    path: lock_path,
                    source,
                });
            }
        }
        let path = dir.join(BOOK);
        let ledger = match fs::read(&path) {
            Ok(bytes) => format::decode(&bytes).map_err(|source| OpenError::BadBook {
                path: path.clone(),
                source,
            })?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ledger::default(),
            Err(source) => return Err(OpenError::Read { path, source }),
        };
        let (recent, mut worries) = match read_settings(&dir) {
            Ok(settings) => (settings.recent, Vec::new()),
            Err(problem) => (Recent::default(), vec![Worry::Settings(problem)]),
        };
        let sorting = settle::read(&dir).unwrap_or_else(|problem| {
            worries.push(Worry::Sorting(problem));
            None
        });
        Ok(Store {
            dir,
            ledger,
            recent,
            sorting,
            worries,
            _lock: lock,
        })
    }

    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    pub fn worry(&self) -> Option<&Worry> {
        self.worries.first()
    }

    pub fn dismiss_worry(&mut self) {
        if !self.worries.is_empty() {
            self.worries.remove(0);
        }
    }

    pub fn houses_by_recency(&self) -> Vec<(HouseId, &House)> {
        self.recent.houses(&self.ledger)
    }

    pub fn apply(&mut self, action: Action) -> Result<Applied, ApplyError> {
        let sorting = self.sorting_after(&action);
        let (next, applied) = self.ledger.applied(action)?;
        match sorting {
            Some(sorting) => self.save_both(next, sorting)?,
            None if next != self.ledger => self.save(next)?,
            None => {}
        }
        if let Applied::HouseAdded(id) = applied {
            self.note_opened(id);
        }
        Ok(applied)
    }

    pub fn open_house(&mut self, id: HouseId) -> bool {
        let known = self.ledger.house(id).is_some();
        if known {
            self.note_opened(id);
        }
        known
    }

    fn save(&mut self, next: Ledger) -> Result<(), SaveError> {
        let text = format::encode(&next).map_err(SaveError::Encode)?;
        let backup = backup::keep_today(&self.dir);
        write(&self.dir, BOOK, &text)?;
        self.ledger = next;
        self.worries
            .retain(|worry| !matches!(worry, Worry::Backup(_) | Worry::Unflushed { .. }));
        self.worries.extend(backup.err().map(Worry::Backup));
        self.worries
            .extend(sync_dir(&self.dir).err().map(|source| Worry::Unflushed {
                path: self.dir.clone(),
                source,
            }));
        Ok(())
    }

    fn note_opened(&mut self, id: HouseId) {
        if self.recent.opened(id) {
            self.worries
                .retain(|worry| !matches!(worry, Worry::Settings(_)));
            self.worries.extend(
                save_settings(&self.dir, &self.recent)
                    .err()
                    .map(Worry::Settings),
            );
        }
    }
}

fn read_settings(dir: &Path) -> Result<Settings, SettingsError> {
    let path = dir.join(SETTINGS);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(source) => return Err(SettingsError::Read { path, source }),
    };
    serde_json::from_str(&text).map_err(|source| SettingsError::Parse { path, source })
}

fn save_settings(dir: &Path, recent: &Recent) -> Result<(), SettingsError> {
    let settings = Settings {
        recent: recent.clone(),
    };
    let text = serde_json::to_string(&settings).map_err(SettingsError::Encode)?;
    write(dir, SETTINGS, &text).map_err(SettingsError::Write)
}

fn write(dir: &Path, name: &str, text: &str) -> Result<(), SaveError> {
    replace(dir, name, |temp| fs::write(temp, text)).map_err(|error| match error {
        ReplaceError::Fill { path, source } => SaveError::WriteTemp { path, source },
        ReplaceError::Sync { path, source } => SaveError::SyncTemp { path, source },
        ReplaceError::Rename { path, source } => SaveError::Replace { path, source },
    })
}

enum ReplaceError {
    Fill { path: PathBuf, source: io::Error },
    Sync { path: PathBuf, source: io::Error },
    Rename { path: PathBuf, source: io::Error },
}

fn replace(
    dir: &Path,
    name: &str,
    fill: impl FnOnce(&Path) -> io::Result<()>,
) -> Result<(), ReplaceError> {
    let temp = dir.join(format!("{name}.tmp"));
    fill(&temp).map_err(|source| ReplaceError::Fill {
        path: temp.clone(),
        source,
    })?;
    File::options()
        .write(true)
        .open(&temp)
        .and_then(|file| file.sync_all())
        .map_err(|source| ReplaceError::Sync {
            path: temp.clone(),
            source,
        })?;
    let path = dir.join(name);
    fs::rename(&temp, &path).map_err(|source| ReplaceError::Rename { path, source })
}

#[cfg(unix)]
fn sync_dir(dir: &Path) -> io::Result<()> {
    File::open(dir)?.sync_all()
}

#[cfg(not(unix))]
fn sync_dir(_: &Path) -> io::Result<()> {
    Ok(())
}
