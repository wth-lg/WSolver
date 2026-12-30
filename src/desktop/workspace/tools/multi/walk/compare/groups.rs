use super::{CardBreakdown, Group, Order};
use wsolver::three::physical::{Distribution, StreetReport};

pub enum Display<'a> {
    Net(&'a CardBreakdown, usize),
    Action(&'a StreetReport, usize, &'a str),
}

pub(super) struct Row {
    pub key: u8,
    pub count: usize,
    pub probability: Option<f64>,
    // Net ticks for the three players, or the prior, reach and action rate.
    pub values: [Option<f64>; 3],
}

impl Group {
    pub(super) fn key(self, c: u8) -> u8 {
        match self {
            Self::Card => c,
            Self::Rank => c / 4,
            Self::Suit => c % 4,
        }
    }
}
impl Row {
    fn net(key: u8, count: usize, value: Distribution) -> Self {
        Self {
            key,
            count,
            probability: value.probability,
            values: std::array::from_fn(|i| value.net.map(|v| v[i])),
        }
    }
}

impl Display<'_> {
    pub(super) fn rows(&self, group: Group, order: Order) -> Vec<Row> {
        let mut rows: Vec<Row> = if group == Group::Card {
            match self {
                Self::Net(data, _) => data
                    .rows
                    .iter()
                    .map(|r| Row::net(r.card, 1, r.value))
                    .collect(),
                Self::Action(data, i, _) => data
                    .rows
                    .iter()
                    .map(|r| Row {
                        key: r.card,
                        count: 1,
                        probability: r.probability,
                        values: [
                            Some(r.prior_probability),
                            Some(r.reach),
                            r.rates.as_ref().map(|v| v[*i]),
                        ],
                    })
                    .collect(),
            }
        } else {
            let rank = group == Group::Rank;
            (0..if rank { 13 } else { 4 })
                .filter_map(|key| {
                    let include = |c: u8| group.key(c) == key;
                    match self {
                        Self::Net(data, _) => {
                            let count = data.rows.iter().filter(|v| include(v.card)).count();
                            Some(Row::net(key, count, data.group(include)?))
                        }
                        Self::Action(data, i, _) => {
                            let g = data.group(include)?;
                            Some(Row {
                                key,
                                count: g.count,
                                probability: g.probability,
                                values: [
                                    Some(g.prior_probability),
                                    Some(g.reach),
                                    g.rates.map(|v| v[*i]),
                                ],
                            })
                        }
                    }
                })
                .collect()
        };
        let k = self.column();
        let score = |row: &Row| {
            match order {
                Order::Best => row.values[k],
                Order::Worst => row.values[k].map(|v| -v),
                Order::Chance => row.probability,
            }
            .unwrap_or(f64::NEG_INFINITY)
        };
        rows.sort_by(|a, b| score(b).total_cmp(&score(a)).then(a.key.cmp(&b.key)));
        rows
    }
    pub(super) fn column(&self) -> usize {
        match self {
            Self::Net(_, s) => *s,
            Self::Action(..) => 2,
        }
    }
    pub(super) fn baseline(&self) -> f64 {
        match self {
            Self::Net(v, s) => v.net.unwrap()[*s],
            Self::Action(data, i, _) => data.rates.as_ref().unwrap()[*i],
        }
    }
}
