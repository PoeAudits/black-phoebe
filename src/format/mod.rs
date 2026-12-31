use serde::Serialize;
use serde_json::{Value, json};

use crate::ledger::{CheckError, Ledger};

const APP: &str = "black-phoebe";
const VERSION: u64 = 3;

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error("the book file is not text: {0}")]
    NotText(std::str::Utf8Error),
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

pub fn decode(bytes: &[u8]) -> Result<Ledger, DecodeError> {
    let text = std::str::from_utf8(bytes).map_err(DecodeError::NotText)?;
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
    if version == 0 {
        return Err(DecodeError::UnknownVersion(version));
    }
    let mut raw = file
        .get_mut("ledger")
        .map(Value::take)
        .ok_or(DecodeError::NoLedger)?;
    if version == 1 {
        add_tags(&mut raw);
    }
    if version <= 2 {
        add_rates(&mut raw);
    }
    let ledger: Ledger = serde_json::from_value(raw).map_err(DecodeError::BadShape)?;
    ledger.check().map_err(DecodeError::BreaksRule)?;
    Ok(ledger)
}

fn add_rates(ledger: &mut Value) {
    let lines = ledger.get_mut("lines").and_then(Value::as_object_mut);
    for line in lines.into_iter().flat_map(|lines| lines.values_mut()) {
        let Some(amount) = line.get_mut("amount") else {
            continue;
        };
        if let Some(tenths) = amount.get("tenth_miles").cloned() {
            *amount = json!({ "miles": { "tenth_miles": tenths, "tenth_cents_a_mile": 0 } });
        }
    }
}

fn add_tags(ledger: &mut Value) {
    if let Some(lines) = ledger.get_mut("lines").and_then(Value::as_object_mut) {
        for line in lines.values_mut().filter_map(Value::as_object_mut) {
            line.entry("tags").or_insert_with(|| json!([]));
        }
    }
    if let Some(ledger) = ledger.as_object_mut() {
        ledger.entry("tags").or_insert_with(|| json!({}));
    }
}
