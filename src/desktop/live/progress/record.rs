//! A display name never becomes part of a path. Save the original setup
//! bytes, even after later rounds have changed the draft's target and cap.
use super::store;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Record<'a> {
    version: u8,
    name: String,
    #[serde(borrow)]
    setup: &'a RawValue,
}

const INVALID: &str = "Could not read this study. Keep it and try the app that saved it.";

pub(super) fn encode(name: String, original: &[u8]) -> Result<Vec<u8>, String> {
    if !store::valid_name(&name) {
        return Err("Use a study name of up to 64 characters on one line.".into());
    }
    let data = Record {
        version: 1,
        name,
        setup: serde_json::from_slice(original).map_err(|_| INVALID)?,
    };
    serde_json::to_vec(&data).map_err(|_| "Could not save the study name.".into())
}

pub(super) fn decode(recipe: &[u8]) -> Result<(String, &[u8]), String> {
    let record: Record<'_> = serde_json::from_slice(recipe).map_err(|_| INVALID)?;
    if record.version != 1 || !store::valid_name(&record.name) {
        return Err(INVALID.into());
    }
    Ok((record.name, record.setup.get().as_bytes()))
}
