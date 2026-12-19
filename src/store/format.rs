use serde::Serialize;
use serde_json::Value;

use super::OpenError;
use crate::ledger::Ledger;

const APP: &str = "black-phoebe";
pub const VERSION: u64 = 1;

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

pub fn decode(text: &str) -> Result<Ledger, OpenError> {
    let mut file: Value = serde_json::from_str(text).map_err(OpenError::NotJson)?;
    if file.get("app").and_then(Value::as_str) != Some(APP) {
        return Err(OpenError::NotABook);
    }
    let version = file
        .get("version")
        .and_then(Value::as_u64)
        .ok_or(OpenError::NoVersion)?;
    if version > VERSION {
        return Err(OpenError::NewerVersion {
            found: version,
            supported: VERSION,
        });
    }
    if version < VERSION {
        return Err(OpenError::UnknownVersion(version));
    }
    let ledger = file
        .get_mut("ledger")
        .map(Value::take)
        .ok_or(OpenError::NoLedger)?;
    serde_json::from_value(ledger).map_err(OpenError::BadLedger)
}
