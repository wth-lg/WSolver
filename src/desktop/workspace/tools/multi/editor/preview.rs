use super::*;
use wsolver::three::physical::{Estimate, Evaluator};

pub(super) struct Preview {
    pub study: Study,
    estimate: Estimate,
    deals: usize,
    rows: usize,
    evaluator: Evaluator,
    visits: u64,
    counts: [usize; 3],
}

pub(super) fn start(ui: &Ui, mut s: Study) -> Result<Job<Preview>, String> {
    Job::start(ui.ctx().clone(), move |stop, _| {
        if s.board.len() <= 64 {
            let n = parse_board(&s.board)?.len();
            if n > 3 {
                s.flop.clear();
            }
            if n > 4 {
                s.turn.clear();
            }
        }
        let p = s.prepare_auto(stop)?;
        fn bb(ticks: u32) -> String {
            (f64::from(ticks) / 100.).to_string()
        }
        s.pot_bb = bb(p.layout.tree().starting_pot());
        s.stacks_bb = p.layout.stacks().map(bb);
        Ok(Preview {
            counts: p.layout.cards().hands().each_ref().map(Vec::len),
            rows: p.layout.stats().rows,
            deals: p.layout.cards().triples(),
            estimate: p.selection.estimate,
            evaluator: p.selection.evaluator,
            visits: p.selection.visits_per_pass,
            study: s,
        })
    })
}

fn digits(n: impl ToString) -> String {
    let mut s = n.to_string();
    let mut i = s.len();
    while i > 3 {
        i -= 3;
        s.insert(i, ',');
    }
    s
}

impl Preview {
    pub fn help(&self) -> &'static str {
        if !self.study.locks.is_empty() {
            return "Fits your budget. Strategy locks fix action rates on selected hands. Best replies must respect those rates.";
        }
        if self.study.workers > self.estimate.solve.workers {
            return "Fits your solver budget with fewer workers. All hands and betting lines stay in the study. Leave extra memory for the app.";
        }
        match self.evaluator {
            Evaluator::Hands => {
                "Fits your solver budget. Each pass groups hands by rank to count compatible deals. Leave extra memory for the app."
            }
            Evaluator::Deals => {
                "Fits your solver budget. Each pass visits deals across different betting lines. Leave extra memory for the app."
            }
        }
    }

    pub fn check(&self) -> Result<(), String> {
        self.estimate.check(self.study.memory_mib).map_err(|e|{
            if self.estimate.game.ranks.final_boards==1 && self.estimate.solve.workers==1 && self.estimate.check(wsolver::MAX_SOLVE_MIB).is_ok(){
                let needed=digits(self.estimate.peak_bytes().div_ceil(1<<20));
                format!("With one worker this study needs {needed} MiB. Raise Memory in Solver or remove a bet size.")
            }else{e}
        })
    }

    pub fn show(&self, ui: &Ui, r: Rect) {
        let [a, b, c] = self.counts.map(digits);
        let work = match self.evaluator {
            Evaluator::Deals => "Deal visits per pass",
            Evaluator::Hands => "Hand visits per pass",
        };
        let workers = format!("{} of {}", self.estimate.solve.workers, self.study.workers);
        let rows = [
            ("Hands by seat", format!("{a}  /  {b}  /  {c}")),
            ("Legal deals", digits(self.deals)),
            ("Strategy rows", digits(self.rows)),
            (work, digits(self.visits)),
            ("Solve workers", workers),
            (
                "Solver memory",
                format!("{:.1} MiB", self.estimate.peak_bytes() as f64 / 1048576.),
            ),
        ];
        for (i, (name, value)) in rows.iter().enumerate() {
            let rr = rect(r.left(), r.top() + i as f32 * 32., r.width(), 30.);
            label(ui, rr.left_center(), name, 14., MUTED);
            right(ui, rr.right_center(), value, 15., TEXT);
            readout(ui, rr, ("stat", i), || format!("{name}   {value}"));
        }
    }
}

pub(super) fn board(ui: &Ui, field: Rect, s: &str) {
    ui.painter().rect_filled(field, 12, rgb(19, 63, 61));
    let cards = (s.len() <= 64)
        .then(|| parse_board(s).ok())
        .flatten()
        .filter(|c| (3..=5).contains(&c.len()));
    if let Some(board) = cards {
        let w = ((field.width() - 50.) / 5.).min(56.);
        for (i, &v) in board.iter().enumerate() {
            let x = field.center().x + (i as f32 - (board.len() - 1) as f32 / 2.) * (w + 6.);
            card(
                ui,
                Rect::from_center_size(pos2(x, field.center().y - 1.), vec2(w, w * 1.38)),
                v,
            );
        }
        readout(ui, field, "cards", || {
            format!("Board {}", card_names(&board))
        });
    } else {
        ui.painter().text(
            field.center(),
            Align2::CENTER_CENTER,
            "Enter 3 to 5 distinct cards",
            bold(15.),
            TEXT,
        );
        readout(ui, field, "cards", || "Enter 3 to 5 distinct cards".into());
    }
}
