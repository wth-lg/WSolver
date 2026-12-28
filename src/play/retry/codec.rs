//! Versioned local bytes. The snapshot checksum catches accidental damage.
use super::*;
use crate::navigation::snapshot::checksum;

pub(super) mod exact {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(value: &f64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_u64(value.to_bits())
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
        u64::deserialize(d).map(f64::from_bits)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Kind")]
pub(super) enum Verb {
    Check,
    Bet,
    Fold,
    Call,
    Raise,
    AllIn,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Action", deny_unknown_fields)]
pub(super) struct Move {
    #[serde(with = "Verb")]
    kind: Kind,
    amount: f32,
}

#[derive(Serialize, Deserialize)]
#[serde(remote = "Stop")]
pub(super) enum Reason {
    Target,
    Iterations,
    Deadline,
}

const VERSION: &[u8; 8] = b"WSRetry1";

pub(super) fn encode(version: &[u8; 8], record: &impl Serialize) -> Vec<u8> {
    let mut bytes = version.to_vec();
    serde_json::to_writer(&mut bytes, record).expect("validated finite record");
    bytes.extend(checksum(&bytes).to_le_bytes());
    debug_assert!(bytes.len() <= Retry::MAX_BYTES);
    bytes
}

pub(super) fn decode<T: serde::de::DeserializeOwned>(
    version: &[u8; 8],
    bytes: &[u8],
) -> Result<T, &'static str> {
    if bytes.len() > Retry::MAX_BYTES {
        return Err("The retry record is too large.");
    }
    if !bytes.starts_with(version) {
        return Err("Unrecognized retry version.");
    }
    let (body, saved) = bytes.split_at(bytes.len() - 8);
    if body.len() < version.len() || checksum(body).to_le_bytes() != saved {
        return Err("The retry record is incomplete or damaged.");
    }
    serde_json::from_slice(&body[version.len()..]).map_err(|_| "Malformed retry record.")
}

impl Retry {
    /// Includes the version, score convention and checksum.
    pub const MAX_BYTES: usize = 4096;

    pub fn encode(&self) -> Vec<u8> {
        encode(VERSION, &self.record)
    }

    /// Revalidate even if the checksum matches. Reject edits and unknown versions.
    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let retry = Self::admit(decode(VERSION, bytes)?)?;
        if retry.encode() != bytes {
            return Err("Noncanonical retry record.");
        }
        Ok(retry)
    }
}
