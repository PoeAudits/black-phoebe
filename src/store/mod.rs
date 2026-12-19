use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::ledger::{Action, ActionError, Applied, Ledger};

mod format;

const FILE_NAME: &str = "ledger.json";
const TEMP_NAME: &str = "ledger.json.tmp";

#[derive(Debug)]
pub struct Store {
    dir: PathBuf,
    ledger: Ledger,
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("could not read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("the book file is not valid JSON: {0}")]
    NotJson(serde_json::Error),
    #[error("the file is not a Black Phoebe book")]
    NotABook,
    #[error("the book file does not say which version it is")]
    NoVersion,
    #[error("the book file is version {found}, newer than this app's {supported}: update the app")]
    NewerVersion { found: u64, supported: u64 },
    #[error("the book file is version {0}, which this app does not know")]
    UnknownVersion(u64),
    #[error("the book file holds no ledger")]
    NoLedger,
    #[error("the book file's ledger is damaged: {0}")]
    BadLedger(serde_json::Error),
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("could not write the book as JSON: {0}")]
    Encode(serde_json::Error),
    #[error("could not create the folder {path}: {source}")]
    CreateDir { path: PathBuf, source: io::Error },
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

impl Store {
    pub fn open(dir: PathBuf) -> Result<Store, OpenError> {
        let path = dir.join(FILE_NAME);
        let ledger = match fs::read_to_string(&path) {
            Ok(text) => format::decode(&text)?,
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ledger::default(),
            Err(source) => return Err(OpenError::Read { path, source }),
        };
        Ok(Store { dir, ledger })
    }

    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    pub fn apply(&mut self, action: Action) -> Result<Applied, ApplyError> {
        let mut next = self.ledger.clone();
        let applied = next.apply(action)?;
        save(&self.dir, &next)?;
        self.ledger = next;
        Ok(applied)
    }
}

fn save(dir: &Path, ledger: &Ledger) -> Result<(), SaveError> {
    let text = format::encode(ledger).map_err(SaveError::Encode)?;
    fs::create_dir_all(dir).map_err(|source| SaveError::CreateDir {
        path: dir.to_owned(),
        source,
    })?;
    let temp = dir.join(TEMP_NAME);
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
    let path = dir.join(FILE_NAME);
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
