//! One private drill item, either an unanswered Study hand or a saved miss.
//! Only [Drill::question] is for display before a choice. A saved record
//! checks internal consistency. It cannot authenticate a solve or its origin.

use super::*;
mod study;

const VERSION: &[u8; 8] = b"WSDrill1";

/// Freeze a Study selection with [Self::study] or keep a prior miss with
/// `Drill::from(retry)`. Neither path stores a solver or opponent hands.
pub struct Drill {
    entry: Entry,
    question: Question,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Entry {
    Study(Study),
    Miss(Record),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Study {
    deal: Deal,
    prices: Vec<Price>,
    method: Method,
    #[serde(with = "codec::exact")]
    gap_pct: f64,
    target_pct: f32,
    support: StudySupport,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StudySupport {
    /// Probability of the public path given a legal starting deal.
    #[serde(with = "codec::exact")]
    pub line_probability: f64,
    /// Own starting weight times earlier own action frequencies.
    #[serde(with = "codec::exact")]
    pub hand_reach: f64,
    /// Conditional probability of this hand including card removal.
    #[serde(with = "codec::exact")]
    pub deal_share: f64,
    pub native_i16: bool,
    // Local change detector for the full setup. Keep the ranges out of the record.
    setup: u64,
}

/// Older misses retain only the evidence available in their source.
#[derive(Debug, PartialEq)]
pub enum Support {
    Study(StudySupport),
    Practice { line_probability: f64 },
    Review { blind_cents: i64, hero_reach: f32 },
}

#[derive(Debug, PartialEq)]
pub struct Model<'a> {
    pub prices: &'a [Price],
    pub method: Method,
    pub gap_pct: f64,
    pub target_pct: f64,
    pub support: Support,
}

pub struct Feedback<'a> {
    pub selected: Grade,
    /// Original column and grade only for a saved mistake.
    pub original: Option<(usize, Grade)>,
    pub model: Model<'a>,
}

impl From<Retry> for Drill {
    fn from(retry: Retry) -> Self {
        Self {
            entry: Entry::Miss(retry.record),
            question: retry.question,
        }
    }
}

impl Drill {
    fn admit(study: Study) -> Result<Self, &'static str> {
        let support = study.support;
        validate::practice_line(&study.deal.line, support.line_probability)?;
        if ![support.hand_reach, support.deal_share]
            .into_iter()
            .all(|p| p > 0. && p <= 1.)
        {
            return Err("The selected hand needs positive reach and a legal deal.");
        }
        if support.native_i16 && study.method != Method::Native {
            return Err("Compact requires f32 storage.");
        }
        let question =
            study
                .deal
                .question(&study.prices, study.gap_pct, study.target_pct.into())?;
        Ok(Self {
            entry: Entry::Study(study),
            question,
        })
    }

    pub fn question(&self) -> &Question {
        &self.question
    }

    fn model(&self) -> Model<'_> {
        match &self.entry {
            Entry::Study(s) => Model {
                prices: &s.prices,
                method: s.method,
                gap_pct: s.gap_pct,
                target_pct: s.target_pct.into(),
                support: Support::Study(s.support),
            },
            Entry::Miss(r) => {
                let d = &r.decision;
                let (method, support) = match &r.source {
                    Source::Practice {
                        method,
                        line_probability,
                        ..
                    } => (
                        *method,
                        Support::Practice {
                            line_probability: *line_probability,
                        },
                    ),
                    Source::Review(r) => (
                        Method::Native,
                        Support::Review {
                            blind_cents: r.blind_cents,
                            hero_reach: r.hero_reach,
                        },
                    ),
                };
                Model {
                    prices: &d.prices,
                    method,
                    gap_pct: d.gap_pct,
                    target_pct: d.target_pct,
                    support,
                }
            }
        }
    }

    /// Score a column from the blind question without changing the baseline.
    pub fn score(&self, column: usize) -> Result<Feedback<'_>, &'static str> {
        let model = self.model();
        let selected = grade(model.prices, column)?;
        let original = match &self.entry {
            Entry::Study(_) => None,
            Entry::Miss(r) => {
                let i = r.decision.original;
                Some((i, grade(model.prices, i)?))
            }
        };
        Ok(Feedback {
            selected,
            original,
            model,
        })
    }

    /// Ignore hole order and original choice. Treat different source evidence,
    /// quality or Study setup as changed prices, even with identical visible EVs.
    /// Matching retained terms cannot prove two older misses came from one solve.
    pub fn compare(&self, other: &Self) -> Comparison {
        if !self.question.same_spot(&other.question) {
            Comparison::Different
        } else if self.model() == other.model() {
            Comparison::Duplicate
        } else {
            Comparison::ChangedPrices
        }
    }

    pub const MAX_BYTES: usize = Retry::MAX_BYTES;

    pub fn encode(&self) -> Vec<u8> {
        codec::encode(VERSION, &self.entry)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let item = match codec::decode(VERSION, bytes)? {
            Entry::Study(s) => Self::admit(s)?,
            Entry::Miss(r) => Retry::admit(r)?.into(),
        };
        if item.encode() != bytes {
            return Err("Noncanonical drill record.");
        }
        Ok(item)
    }
}
