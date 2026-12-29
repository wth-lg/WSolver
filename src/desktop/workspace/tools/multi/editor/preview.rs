use super::*;
use wsolver::three::physical::Estimate;

pub(super) struct Preview {
    pub study: Study,
    estimate: Estimate,
    deals: usize,
    rows: usize,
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
            study: s,
        })
    })
}

impl Preview {
    pub fn check(&self) -> Result<(), String> {
        self.estimate.check(self.study.memory_mib)
    }

    pub fn show(&self, ui: &Ui, r: Rect) {
        let [a, b, c] = self.counts;
        let rows = [
            ("Hands by seat", format!("{a}  /  {b}  /  {c}")),
            ("Legal deals", self.deals.to_string()),
            ("Strategy rows", self.rows.to_string()),
            (
                "Solver memory",
                format!("{:.1} MiB", self.estimate.peak_bytes() as f64 / 1048576.),
            ),
        ];
        for (i, (name, value)) in rows.iter().enumerate() {
            let rr = rect(r.left(), r.top() + i as f32 * 37., r.width(), 34.);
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
