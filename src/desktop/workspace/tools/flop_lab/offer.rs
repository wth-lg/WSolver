//! A user-confirmed way to keep the selected cards and betting tree.
//! Offer exact storage first. Never silently change precision or start a fit.
use super::*;
use wsolver::table::turn::flop::Budget;

pub(super) struct Offer {
    pub note: &'static str,
    pub button: String,
    shared: bool,
    precision: Precision,
    limit: usize,
}

impl Offer {
    pub fn for_game(d: &FlopStudy, b: Budget) -> Option<Self> {
        let mode = d.precision();
        if b.training_bytes(mode) <= d.memory_mib << 20 {
            return None;
        }
        // Prefer the current arithmetic. For each precision, first try
        // the existing limit and only then quote an increase up to 8 GiB.
        let choices = [Precision::Double, Precision::Compact, Precision::Small];
        for precision in choices.into_iter().skip_while(|&p| p != mode) {
            for cap in [d.memory_mib, wsolver::MAX_SOLVE_MIB] {
                for shared in [false, true] {
                    if shared && (b.indexed || b.folds == 0) {
                        continue;
                    }
                    let need = b
                        .storage_in(b.indexed || shared, precision)
                        .div_ceil(1 << 20);
                    if need > cap {
                        continue;
                    }
                    let (note, action) = if precision == mode && shared {
                        (
                            "These ranges fit with shared weights. Same probabilities, less memory. Solving can take longer.",
                            "Use shared weights",
                        )
                    } else if precision == mode {
                        (
                            "Keep the same cards, bets and precision. Leave extra room for the app and macOS.",
                            "Use",
                        )
                    } else if precision == Precision::Small {
                        (
                            "Small rounds history and later play. Prices stay in double precision. Solving can take longer.",
                            if shared {
                                "Small + shared weights"
                            } else {
                                "Use Small"
                            },
                        )
                    } else {
                        (
                            "Compact rounds training history. Current play and prices still use double precision.",
                            if shared {
                                "Compact + shared weights"
                            } else {
                                "Use Compact"
                            },
                        )
                    };
                    let button = if action == "Use" {
                        format!("Use {need} MiB")
                    } else if need > d.memory_mib {
                        format!("{action}  ·  Raise to {need} MiB")
                    } else {
                        format!("{action}  ·  {need} MiB")
                    };
                    return Some(Self {
                        note,
                        button,
                        precision,
                        shared,
                        limit: need.max(d.memory_mib),
                    });
                }
            }
        }
        None
    }

    pub fn apply(self, d: &mut FlopStudy, p: &mut Arc<Prepared>) {
        if self.shared {
            let Some(plan) = Arc::get_mut(p) else { return };
            plan.share_weights(true);
            d.shared_weights = Some(true);
        }
        d.set_precision(self.precision);
        d.memory_mib = self.limit;
    }
}
