use super::*;
use std::collections::BTreeMap;
use std::sync::atomic::Ordering;
use std::time::Instant;
use wsolver::{
    Stop,
    navigation::restrict::Restricted,
    postflop::{CompactEstimate, Progress, sharing::Mode},
};

pub(super) struct Mix {
    pub reach: f64,
    pub frequencies: BTreeMap<String, f64>,
}

pub(super) struct Summary {
    pub quote: CompactEstimate,
    pub progress: Progress,
    pub stop: Stop,
    // Use public keys. Removing a branch can renumber both nodes and columns.
    pub lines: BTreeMap<Vec<String>, Mix>,
}

impl Summary {
    pub fn bounds(&self, pot: f64) -> [f64; 2] {
        let [oop, ip] = self.progress.best_response_ev;
        [(pot - ip).min(oop), (pot - ip).max(oop)]
    }
}

impl Game {
    pub(super) fn compare(&self, ctx: Context) -> Result<Job<Reply>, String> {
        if self.cuts.is_empty() {
            return Err("Remove a bet or raise first.".into());
        }
        let spot = self.draft.configured()?;
        let cuts = self.cuts.clone();
        let method = self.methods.0[0];
        let mode = if self.share {
            Mode::Suits
        } else {
            Mode::Physical
        };
        Job::start(ctx, move |cancel, trace| {
            let tree = Tree::new(spot)?;
            let mut edits = Vec::new();
            for path in &cuts {
                let (key, parent) = path.split_last().ok_or("Missing action.")?;
                let player = tree.decision(parent)?.player;
                let line = parent.iter().map(String::as_str).collect::<Vec<_>>();
                edits.push(tree.removal(&line, player, key)?);
            }

            let wide = tree.restrict(&[])?;
            let edited = tree.restrict(&edits)?;
            let a = wide.estimate_compact(method, mode, cancel)?;
            let b = edited.estimate_compact(method, mode, cancel)?;
            if !a.fits_with_reports() || !b.fits_with_reports() {
                return Err(format!(
                    "Over budget with reports. Wide {} bytes · Edited {} bytes · Limit {} bytes per solve. Raise the limit or try a smaller setup.",
                    bytes(a.with_reports_bytes),
                    bytes(b.with_reports_bytes),
                    bytes(a.limit_bytes)
                ));
            }

            // Release one trainer and its reports before starting the other.
            let run = |i: usize, game: Restricted<'_>, quote| {
                trace.lock().unwrap().runs[i].started = Some(Instant::now());
                let solved = game.solve_compact(method, mode, cancel, |p| {
                    let mut trace = trace.lock().unwrap();
                    let points = &mut trace.runs[i].points;
                    points.clear();
                    points.push(p);
                })?;
                let mut lines = BTreeMap::new();
                for d in solved.decisions() {
                    if cancel.load(Ordering::Relaxed) {
                        return Err("Cancelled.".to_string());
                    }
                    if let Some(dist) = solved.distribution(d.index)? {
                        let frequencies = dist
                            .actions
                            .iter()
                            .map(|f| (f.choice.key.clone(), f.probability))
                            .collect();
                        lines.insert(
                            d.line.clone(),
                            Mix {
                                reach: dist.probability,
                                frequencies,
                            },
                        );
                    }
                }
                Ok(Summary {
                    quote,
                    progress: solved.info().progress,
                    stop: solved.stopped(),
                    lines,
                })
            };
            let wide = run(0, wide, a).map_err(|e| format!("Wide solve · {e}"))?;
            let edited = run(1, edited, b).map_err(|e| format!("Edited solve · {e}"))?;
            Ok(Reply::Compared(Box::new([wide, edited])))
        })
    }
}
