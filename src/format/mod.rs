use serde::Serialize;
use serde_json::Value;

use crate::ledger::{CheckError, Ledger};

const APP: &str = "black-phoebe";
const VERSION: u64 = 1;

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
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
    BadShape(serde_json::Error),
    #[error("the book file's ledger breaks a rule: {0}")]
    BreaksRule(CheckError),
}

#[derive(Serialize)]
struct File<'a> {
    app: &'static str,
    version: u64,
    ledger: &'a Ledger,
}

pub fn encode(ledger: &Ledger) -> Result<String, serde_json::Error> {
    let mut text = serde_json::to_string_pretty(&File {
        app: APP,
        version: VERSION,
        ledger,
    })?;
    text.push('\n');
    Ok(text)
}

pub fn decode(text: &str) -> Result<Ledger, DecodeError> {
    let mut file: Value = serde_json::from_str(text).map_err(DecodeError::NotJson)?;
    if file.get("app").and_then(Value::as_str) != Some(APP) {
        return Err(DecodeError::NotABook);
    }
    let version = file
        .get("version")
        .and_then(Value::as_u64)
        .ok_or(DecodeError::NoVersion)?;
    if version > VERSION {
        return Err(DecodeError::NewerVersion {
            found: version,
            supported: VERSION,
        });
    }
    if version < VERSION {
        return Err(DecodeError::UnknownVersion(version));
    }
    let raw = file
        .get_mut("ledger")
        .map(Value::take)
        .ok_or(DecodeError::NoLedger)?;
    let ledger: Ledger = serde_json::from_value(raw).map_err(DecodeError::BadShape)?;
    ledger.check().map_err(DecodeError::BreaksRule)?;
    Ok(ledger)
}
