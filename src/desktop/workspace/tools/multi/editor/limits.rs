use super::*;
use wsolver::postflop::update::{METHODS, Method, Predictive, Schedule};

pub(super) struct Limits {
    rounds: String,
    every: String,
    goal: String,
    time: String,
    memory: String,
    workers: String,
}

impl Limits {
    pub fn new(s: &Study) -> Self {
        Self {
            rounds: s.rounds.to_string(),
            every: s.check_every.to_string(),
            goal: s.target_pct.to_string(),
            time: s
                .time_ms
                .map_or_else(String::new, |v| (v as f64 / 1000.).to_string()),
            memory: s.memory_mib.to_string(),
            workers: s.workers.to_string(),
        }
    }

    pub fn apply(&self, s: &Study) -> Result<Study, String> {
        let mut d = s.clone();
        d.rounds = self
            .rounds
            .trim()
            .parse()
            .map_err(|_| "Enter a whole number of rounds from 1 to 100000.")?;
        d.check_every = self
            .every
            .trim()
            .parse()
            .map_err(|_| "Choose how often to check, in whole rounds.")?;
        d.target_pct = self
            .goal
            .trim()
            .parse()
            .map_err(|_| "Enter the goal as a percentage, like 0.5.")?;
        if !d.target_pct.is_finite() || d.target_pct < 0. {
            return Err(
                "Use a goal of 0 or more, in percent of the pot. Use 0 to run without a goal."
                    .into(),
            );
        }
        d.workers = self
            .workers
            .trim()
            .parse()
            .map_err(|_| "Use 1 to 32 workers.")?;
        d.memory_mib = self
            .memory
            .trim()
            .parse()
            .ok()
            .filter(|v| (1..=wsolver::MAX_SOLVE_MIB).contains(v))
            .ok_or_else(|| format!("Allow 1 to {} MiB of memory.", wsolver::MAX_SOLVE_MIB))?;
        d.time_ms = if self.time.trim().is_empty() {
            None
        } else {
            let msg = "Leave time blank, or enter at least 0.001 seconds.";
            let seconds = self.time.trim().parse::<f64>().map_err(|_| msg)?;
            if !seconds.is_finite() || seconds < 0.001 || seconds * 1000. >= u64::MAX as f64 {
                return Err(msg.into());
            }
            Some((seconds * 1000.).round() as u64)
        };
        Ok(d)
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect, s: &mut Study) -> bool {
        let x = r.left();
        let y = r.top();
        let mut changed = false;
        let w = (r.width() - 14.) / 3.;
        for (i, &(_, label, key)) in METHODS.iter().enumerate() {
            let b = rect(
                x + (w + 7.) * (i % 3) as f32,
                y + (i / 3) as f32 * 38.,
                w,
                32.,
            );
            let active = s.method == key;
            let pick = button_response(ui, b, label, active.then_some(MINT));
            pick.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, true, active, format!("Method {label}"))
            });
            ui.ctx()
                .accesskit_node_builder(pick.id, |node| node.set_selected(active));
            if pick.clicked() && !active {
                s.method = key.into();
                changed = true;
            }
        }
        let method = METHODS.iter().find(|m| m.2 == s.method).unwrap().0;
        let explanation = match method {
            Method::Standard(Schedule::Stock) => {
                "Discounts earlier rounds. Uses two training numbers per choice. The saved strategy uses a separate copy."
            }
            Method::Standard(Schedule::Hs15 | Schedule::Hs30) => {
                "Gives later rounds more influence early in the run. The schedule follows the round limit you choose."
            }
            Method::Standard(Schedule::CfrPlus) => {
                "Resets negative regrets to zero, giving each move a fresh chance. Later rounds weigh more in the average."
            }
            Method::Standard(Schedule::DcfrPlus) => {
                "Discounts older evidence and clears negative regrets. Weights recent strategies more strongly."
            }
            Method::Standard(Schedule::Dcfr) => {
                "Discounts earlier mistakes to learn from newer rounds. Uses a smaller training buffer than predictive methods."
            }
            Method::Predictive(Predictive::PdcfrPlus) => {
                "Our starting choice. Met a 0.5% goal in 6 of 9 local studies. Uses extra memory to forecast the next update."
            }
            Method::Predictive(Predictive::PcfrPlus) => {
                "Forecasts the next change from the most recent round. Uses an extra number per choice while training."
            }
            Method::Predictive(Predictive::Half) => {
                "Experimental. Halves the prediction used in PCFR+ while keeping the same averaging rule."
            }
        };
        let help = rect(x, y + 120., r.width(), 55.);
        paragraph(ui, help, explanation, MUTED);
        readout(ui, help, "method info", || explanation.into());
        let a = (r.width() - 24.) / 3.;
        let mut box_at = |col: usize, row: usize, name: &str, value: &mut String| {
            let b = rect(
                x + col as f32 * (a + 12.),
                y + 198. + row as f32 * 73.,
                a,
                36.,
            );
            changed |= input(ui, b, name, value, false);
        };
        box_at(0, 0, "Round limit", &mut self.rounds);
        box_at(1, 0, "Check every (rounds)", &mut self.every);
        box_at(2, 0, "Goal (% of pot)", &mut self.goal);
        box_at(0, 1, "Time (seconds)", &mut self.time);
        box_at(1, 1, "Workers", &mut self.workers);
        box_at(2, 1, "Memory (MiB)", &mut self.memory);
        let note = "The goal limits any one player’s gain against the other two. Use 0 for no goal. Leave time blank for no deadline. A round and its check can run past the time limit. Workers split future cards or river actions. Allow up to 8192 MiB. Broad rivers may use fewer workers to fit.";
        let hint = r.with_min_y(y + 333.);
        paragraph(ui, hint, note, MUTED);
        readout(ui, hint, "limit info", || note.into());
        changed
    }
}
