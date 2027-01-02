mod gap;
use super::*;
use chop_solver::equity::combo_index;
use wsolver::{
    postflop::update::METHODS,
    table::turn::{Options, Price, Reading, Solution},
};

pub(super) struct Answer {
    pub(super) explaining: bool,
    info: Info,
    solution: Arc<Solution>,
    reading: Reading,
}

fn name(m: &Price) -> String {
    match m.action {
        Move::RaiseTo(t) => format!("Bet {} bb", amount(t)),
        Move::Call => format!("Call {} bb", m.add),
        Move::Fold => "Fold".into(),
        Move::Check => "Check".into(),
    }
}

fn rate(x: f64) -> String {
    if x > 0. && x < 0.00005 {
        "<0.01%".into()
    } else if x < 1. && x > 0.99995 {
        ">99.99%".into()
    } else {
        format!("{:.2}%", x * 100.)
    }
}

impl Answer {
    pub(super) fn solve(
        game: Game,
        tuning: Tuning,
        progress: &AtomicU32,
        stop: &AtomicBool,
    ) -> Result<Self, String> {
        let pool = ThreadPoolBuilder::new()
            .num_threads(tuning.workers)
            .build()
            .map_err(|e| e.to_string())?;
        let p = Arc::new(
            game.prepared
                .build(tuning.bytes(), &pool, stop)?
                .ok_or("Stopped.")?,
        );
        let opts = Options {
            method: METHODS[tuning.index].0,
            rounds: tuning.rounds,
            check_every: 0,
            target: None,
            bytes: tuning.bytes(),
        };
        let fit = p
            .train(opts, &pool, stop, |s| {
                progress.store(s.round + 1, Ordering::Relaxed)
            })?
            .ok_or("Stopped.")?;
        let reading = fit.read(0, None, &pool, stop)?.ok_or("Stopped.")?;
        Ok(Self {
            explaining: false,
            info: game.info,
            solution: Arc::new(fit),
            reading,
        })
    }

    pub(super) fn show(&mut self, ui: &Ui, area: Rect) {
        let top = area.with_max_y(area.top() + (area.height() * 0.32).clamp(142., 192.));
        self.info.top(ui, top);
        let field = area.with_min_y(top.bottom() + 14.);
        panel(ui, field);
        let b = field.shrink(20.);
        let r = &self.reading;
        let [a, z] = self.info.hand;
        let hand = r.hand(combo_index(a, z) as u16);
        let range = r.range().unwrap_or_default();
        let prices = hand.as_deref().unwrap_or(&range);
        let actor = self.info.seats[0];
        let title = format!("{actor} to act    ·    {} bb already paid", r.paid());
        let gap = 100. * self.solution.evaluation().gap() / f64::from(self.info.chips.pot);
        let quality = format!("Local gap {gap:.5}% of pot");
        heading(ui, b.left_top() + vec2(0., 10.), &title, 18., TEXT);
        if button(
            ui,
            rect(b.right() - 249., b.top() - 5., 249., 35.),
            &quality,
            None,
        ) || key(ui, Key::I)
        {
            self.explaining = true;
            ui.ctx().request_discard("Read both best responses");
        }
        let kind = if hand.is_some() {
            "Your hand"
        } else {
            "No hand"
        };
        let mut read = format!("{title}. {quality}. ");
        let x = |frac| b.left() + frac * b.width();
        let start = b.top() + 53.;
        heading(ui, pos2(x(0.014), start), "Move", 14., MUTED);
        for (frac, name) in [
            (0.32, kind),
            (0.47, "Range"),
            (0.65, "Net bb"),
            (0.82, "From here bb"),
            (0.985, "Loss bb"),
        ] {
            right(ui, pos2(x(frac), start), name, 14., MUTED);
        }
        let height = ((b.height() - 127.) / prices.len().max(1) as f32).min(65.);
        for (i, m) in prices.iter().enumerate() {
            let slot = rect(
                b.left(),
                start + 21. + i as f32 * height,
                b.width(),
                height - 4.,
            );
            let y = slot.center().y;
            let best = m.loss < 1e-8;
            ui.painter().rect_filled(
                slot,
                8,
                if best {
                    rgb(17, 56, 54)
                } else {
                    rgb(15, 23, 34)
                },
            );
            let move_name = name(m);
            let exact = if hand.is_some() {
                rate(m.frequency)
            } else {
                "—".into()
            };
            let overall = rate(range[i].frequency);
            heading(
                ui,
                pos2(x(0.014), y),
                &move_name,
                16.,
                if best { MINT } else { TEXT },
            );
            let net = format!("{:+.4}", m.net);
            let now = format!("{:+.4}", m.from_here);
            let loss = format!("{:.4}", m.loss);
            for (frac, value) in [
                (0.32, &exact),
                (0.47, &overall),
                (0.65, &net),
                (0.82, &now),
                (0.985, &loss),
            ] {
                right(ui, pos2(x(frac), y), value, 16., TEXT);
            }
            read += &format!(
                "{move_name}. {kind} {exact}. Range {overall}. Net {net} bb. From here {now} bb. Loss {loss} bb. "
            );
        }
        let note = if hand.is_some() {
            "Net includes earlier payments. From here counts only future chips. Loss compares moves with the same later strategy."
        } else {
            "This hand has no matching opponents. Prices apply to the reached range."
        };
        paragraph(ui, b.with_min_y(b.bottom() - 42.), note, MUTED);
        readout(ui, field, "joint answer", || format!("{read}{note}"));
    }
}
