use std::fs::{self, File, TryLockError};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::format::{self, DecodeError};
use crate::ledger::{Action, ActionError, Applied, House, HouseId, Ledger};
use crate::recent::Recent;

mod backup;

pub use backup::BackupError;

const BOOK: &str = "ledger.json";
const SETTINGS: &str = "settings.json";
const LOCK: &str = "ledger.lock";

#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    ledger: Ledger,
    recent: Recent,
    backup: Option<BackupError>,
    settings: Option<Box<SettingsError>>,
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
    #[error("could not flush the folder {path} to disk: {source}")]
    SyncDir { path: PathBuf, source: io::Error },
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
        let ledger = match fs::read_to_string(&path) {
            Ok(text) => format::decode(&text).map_err(|source| OpenError::BadBook {
                path: path.clone(),
                source,
            })?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ledger::default(),
            Err(source) => return Err(OpenError::Read { path, source }),
        };
        let (recent, settings) = match read_settings(&dir) {
            Ok(settings) => (settings.recent, None),
            Err(problem) => (Recent::default(), Some(Box::new(problem))),
        };
        Ok(Store {
            dir,
            ledger,
            recent,
            backup: None,
            settings,
            _lock: lock,
        })
    }

    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    pub fn backup_problem(&self) -> Option<&BackupError> {
        self.backup.as_ref()
    }

    pub fn settings_problem(&self) -> Option<&SettingsError> {
        self.settings.as_deref()
    }

    pub fn houses_by_recency(&self) -> Vec<(HouseId, &House)> {
        self.recent.houses(&self.ledger)
    }

    pub fn apply(&mut self, action: Action) -> Result<Applied, ApplyError> {
        let mut next = self.ledger.clone();
        let applied = next.apply(action)?;
        if next != self.ledger {
            let text = format::encode(&next).map_err(SaveError::Encode)?;
            self.backup = backup::today()
                .and_then(|today| backup::keep(&self.dir, BOOK, today))
                .err();
            write(&self.dir, BOOK, &text)?;
            self.ledger = next;
        }
        if self.recent.note(applied) {
            self.settings = save_settings(&self.dir, &self.recent).err().map(Box::new);
        }
        Ok(applied)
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
    let temp = dir.join(format!("{name}.tmp"));
    let mut file = File::create(&temp)
        .and_then(|mut file| file.write_all(text.as_bytes()).map(|()| file))
        .map_err(|source| SaveError::WriteTemp {
            path: temp.clone(),
            source,
        })?;
    file.flush()
        .and_then(|()| file.sync_all())
        .map_err(|source| SaveError::SyncTemp {
            path: temp.clone(),
            source,
        })?;
    drop(file);
    let path = dir.join(name);
    fs::rename(&temp, &path).map_err(|source| SaveError::Replace { path, source })?;
    sync_dir(dir)
}

#[cfg(unix)]
fn sync_dir(dir: &Path) -> Result<(), SaveError> {
    File::open(dir)
        .and_then(|folder| folder.sync_all())
        .map_err(|source| SaveError::SyncDir {
            path: dir.to_owned(),
            source,
        })
}

#[cfg(not(unix))]
fn sync_dir(_: &Path) -> Result<(), SaveError> {
    Ok(())
}
