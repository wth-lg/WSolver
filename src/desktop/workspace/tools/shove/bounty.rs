use super::*;
use wsolver::icm::{
    bounty::{Future, Kind},
    shove::Report,
};

#[derive(Clone)]
pub(super) struct Options {
    pub enabled: bool,
    pub heads: String,
    kind: Kind,
    future: Future,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            enabled: false,
            heads: "30,20,50".into(),
            kind: Kind::Progressive,
            future: Future::ImmediateOnly,
        }
    }
}

impl Options {
    pub fn controls(&mut self, ui: &Ui, bar: Rect) -> bool {
        let mut x = bar.left();
        let choose = |x, name: &str, w, selected: bool| {
            let r = rect(x, bar.top(), w, bar.height());

            button(ui, r, name, selected.then_some(GOLD)) && !selected
        };
        let old = (self.kind, self.future);
        for (kind, name, w) in [
            (Kind::Fixed, "Fixed KO", 90.),
            (Kind::Progressive, "50/50 PKO", 104.),
        ] {
            if choose(x, name, w, self.kind == kind) {
                self.kind = kind;
            }
            x += w + 5.;
        }
        x += 14.;
        for (future, name, w) in [
            (Future::ImmediateOnly, "Cash only", 96.),
            (Future::Proportional, "Proportional", 120.),
        ] {
            if choose(x, name, w, self.future == future) {
                self.future = future;
            }
            x += w + 5.;
        }
        old != (self.kind, self.future)
    }

    pub fn solve(
        &self,
        spot: Spot<'_>,
        heads: &[f64],
        limits: Limits,
        cancel: &AtomicBool,
    ) -> Result<([Report; 2], Outcomes), String> {
        let Utility::Icm(prizes) = spot.utility else {
            return Err("Choose tournament prizes for knockout play.".into());
        };
        if heads.len() != spot.stacks.len() || heads.iter().any(|x| !x.is_finite() || *x < 0.) {
            return Err(format!(
                "Enter {} whole bounties in seat order. Use zero for a seat with no bounty.",
                spot.stacks.len()
            ));
        }
        // A zero-head quote runs ordinary ICM and exposes the same four branch prices.
        let run = |amounts: &[f64]| {
            spot.solve_with_bounties(amounts, self.kind, self.future, limits, cancel)
        };
        let chosen = run(heads)?;
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let regular = run(&vec![0.; heads.len()])?;
        let [a, b] = spot.active;
        let quote = icm::bounty::calculate(spot.stacks, prizes, heads, chosen.kind, chosen.future)?
            .all_in(a, b)?;
        let row = |icm: [f64; 2], ko: [f64; 2], cash| [icm[0], ko[0], icm[1], ko[1], cash];
        let outcomes = Outcomes {
            kind: chosen.kind,
            future: chosen.future,
            no_heads: heads.iter().all(|&h| h == 0.),
            rows: [
                row(regular.fold, chosen.fold, 0.),
                row(regular.steal, chosen.steal, 0.),
                row(regular.win, chosen.win, quote.after_win[a].cash),
                row(regular.loss, chosen.loss, quote.after_loss[b].cash),
                [0.; 5],
            ],
            open: false,
        };
        Ok(([regular.report, chosen.report], outcomes))
    }
}

pub(super) struct Outcomes {
    kind: Kind,
    future: Future,
    no_heads: bool,
    rows: [[f64; 5]; 5],
    pub open: bool,
}

impl Outcomes {
    pub fn name(&self) -> &'static str {
        match self.kind {
            Kind::Fixed => "KO",
            Kind::Progressive => "PKO",
        }
    }

    pub fn title(&self, seats: [usize; 2]) -> String {
        if self.no_heads {
            return "Both use regular ICM".into();
        }
        let cash = [self.rows[2][4], self.rows[3][4]];
        match cash.map(|v| v > 0.) {
            [false, false] => "No cash on this hand".into(),
            [true, true] => "Either seat can win cash".into(),
            [_, second] => {
                let i = usize::from(second);
                format!(
                    "Seat {} can win {} cash",
                    seats[i],
                    comparison::number(cash[i])
                )
            }
        }
    }

    pub fn profile(&self) -> String {
        let label = match self.future {
            Future::ImmediateOnly => "cash",
            Future::Proportional => "share",
        };
        format!("{} · {label}", self.name())
    }

    pub fn note(&self, flat: bool) -> &'static str {
        if flat {
            "Flat prizes give ICM no preference. A bounty matters only if the seat’s payout can change. Other seats sit out. Small gains do not prove equilibrium."
        } else {
            "Gain is the extra prize value per deal a seat could earn by changing strategy alone. Other seats sit out. Small gains do not prove equilibrium."
        }
    }

    pub fn show(&self, ui: &Ui, body: Rect, seats: [usize; 2]) {
        panel(ui, body);
        let r = body.shrink(16.);
        let x = r.left();
        let y = r.top();
        heading(
            ui,
            pos2(x, y + 11.),
            "Net change from before posts",
            18.,
            TEXT,
        );
        right(
            ui,
            pos2(r.right(), y + 11.),
            "Prize units  ·  cash included",
            14.,
            MUTED,
        );
        let cols = [0.40, 0.55, 0.70, 0.85, 1.].map(|f| x + r.width() * f);
        label(ui, pos2(x, y + 45.), "Outcome", 14., MUTED);
        for (i, cx) in cols.into_iter().enumerate() {
            let (title, ink) = if i == 4 {
                ("Cash now".into(), TEXT)
            } else {
                (
                    format!("Seat {} · {}", seats[i / 2], ["ICM", self.name()][i % 2]),
                    [MINT, GOLD][i % 2],
                )
            };
            right(ui, pos2(cx, y + 45.), title, 14., ink);
        }
        let [a, b] = seats;
        let dy = ((r.height() - 123.) / 5.).min(44.);
        for (j, title) in [
            format!("Seat {a} folds · walk"),
            format!("Seat {b} folds · steal"),
            format!("Seat {a} wins all-in"),
            format!("Seat {b} wins all-in"),
            "Tie · posts returned".into(),
        ]
        .into_iter()
        .enumerate()
        {
            let cy = y + 61. + (j as f32 + 0.5) * dy;
            ui.painter()
                .hline(r.x_range(), cy - dy / 2., Stroke::new(1., LINE));
            label(ui, pos2(x, cy), title, 14., TEXT);
            for (i, (cx, v)) in cols.into_iter().zip(self.rows[j]).enumerate() {
                right(
                    ui,
                    pos2(cx, cy),
                    comparison::number(v),
                    14.,
                    if i == 4 && v > 0. { GOLD } else { TEXT },
                );
            }
        }
        let award = match self.kind {
            Kind::Fixed => "Fixed KO pays the whole bounty on elimination.",
            Kind::Progressive => {
                "PKO pays half on elimination and adds half to the winner’s bounty."
            }
        };
        let future = match self.future {
            Future::ImmediateOnly => "Cash only excludes future bounties.",
            Future::Proportional => "Proportional estimates later awards by chip share.",
        };
        paragraph(
            ui,
            r.with_min_y(y + 70. + 5. * dy),
            format!("{award} The champion also collects their own bounty. {future}"),
            MUTED,
        );
    }
}
