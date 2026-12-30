//! A rank can be suited or unsuited. A physical card only counts once.
use super::*;
use crate::desktop::fields::card_tokens;
use chop_solver::cards::{parse_rank, parse_suit};

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(super) struct Query {
    pub text: String,
    needed: [u8; 13],
    exact: u64,
}

impl Query {
    pub fn empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn matches(&self, ranks: &[u8; 13], present: u64) -> bool {
        // Counts include exact cards. Ac A needs both Ac and a second ace.
        self.empty()
            || (self.exact & present == self.exact
                && ranks
                    .iter()
                    .zip(self.needed)
                    .all(|(have, need)| *have >= need))
    }
}

impl From<Query> for String {
    fn from(q: Query) -> Self {
        q.text
    }
}

impl TryFrom<String> for Query {
    type Error = &'static str;

    fn try_from(input: String) -> Result<Self, Self::Error> {
        const RANK: &str =
            "Use a rank like Q or a card like Qs. Add a space between cards if you like.";
        if input.chars().count() > controls::SEARCH_LIMIT || input.contains(char::is_control) {
            return Err(RANK);
        }
        let text = card_tokens(&input);
        if !text.is_ascii() {
            return Err(RANK);
        }
        let mut tokens = text.chars().peekable();
        let mut out = Self::default();
        let mut count = 0;
        while let Some(next) = tokens.next() {
            if count == 5 {
                return Err("A board has at most five cards.");
            }
            let r = parse_rank(next).map_err(|_| RANK)?;
            let number = &mut out.needed[r as usize];
            if *number == 4 {
                return Err("Only four cards can share a rank.");
            }
            *number += 1;
            if count > 0 {
                out.text.push(' ');
            }
            out.text.push(next);
            if let Some(s) = tokens.next_if(|c| matches!(c, 's' | 'h' | 'd' | 'c')) {
                let card = r * 4 + parse_suit(s).map_err(|_| RANK)?;
                let bit = 1u64 << card;
                if out.exact & bit != 0 {
                    return Err("That exact card appears twice. To find any two queens, type QQ.");
                }
                out.exact |= bit;
                out.text.push(s);
            }
            count += 1;
        }
        Ok(out)
    }
}
