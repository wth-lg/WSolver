use super::*;
use wsolver::table::{
    Action,
    turn::{Breakdown, flop::CardReport},
};

pub(super) enum Pick {
    Back,
    Stay,
    Deal(u8),
}

pub(super) struct Cards {
    job: Job<CardReport>,
    stop: Arc<AtomicBool>,
    result: Option<Result<CardReport, String>>,
    hand: Option<[u8; 2]>,
    exact: bool,
    metric: usize,
}
impl Drop for Cards {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
impl Cards {
    pub(super) fn start(ctx: &Context, w: &Walk, line: &Line, hand: Option<[u8; 2]>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let quit = stop.clone();
        let node = line.node().index();
        let side = line.node().actor().unwrap();
        let later = line.later().to_vec();
        let fit = w.fit.clone();
        let workers = w.workers;
        let job = Job::start(ctx, move || {
            let pool = ThreadPoolBuilder::new()
                .num_threads(workers)
                .build()
                .map_err(|e| e.to_string())?;
            let id = hand.map(|[x, y]| combo_index(x, y) as u16);
            let id = id.filter(|&h| {
                fit.game()
                    .given(side, h)
                    .is_some_and(|p| later.first().is_none_or(|&t| p[t as usize] > 0.))
            });
            let report = fit.next_cards(node, &later, id, &pool, &quit)?;
            Ok(report.ok_or("Stopped.")?)
        });
        Self {
            job,
            stop,
            result: None,
            hand,
            exact: false,
            metric: 0,
        }
    }
    pub(super) fn show(&mut self, ui: &Ui, head: Rect, area: Rect, line: &Line) -> Pick {
        if self.result.is_none() {
            self.result = self.job.poll(ui.ctx());
        }
        let turn = line.stage() == Stage::Turn;
        let label_top = if turn {
            "Compare turns"
        } else {
            "Compare rivers"
        };
        heading(ui, head.left_center(), label_top, 21., TEXT);
        for (i, &c) in line.board().iter().enumerate() {
            card_badge(
                ui,
                rect(
                    head.left() + 200. + i as f32 * 48.,
                    head.center().y - 13.,
                    44.,
                    26.,
                ),
                c,
            );
        }
        if self.stop.load(Ordering::Relaxed) && self.result.is_some() {
            return Pick::Back;
        }
        if button(
            ui,
            head.with_min_x(head.right() - 162.),
            "Back to deck",
            None,
        ) || key(ui, Key::Escape)
        {
            if self.result.is_some() {
                return Pick::Back;
            }
            self.stop.store(true, Ordering::Relaxed);
        }
        panel(ui, area);
        let a = area.shrink(19.);
        let r = match &self.result {
            Some(Ok(r)) => r,
            other => {
                let text = other.as_ref().and_then(|v| v.as_ref().err()).map_or(
                    "Calculating card chances after these moves…",
                    String::as_str,
                );
                paragraph(ui, a, text, MUTED);
                readout(ui, a, "card status", || text.into());
                return Pick::Stay;
            }
        };
        let b = |x: f32, w: f32| rect(a.left() + x, a.top(), w, 38.);
        if button(
            ui,
            b(0., 143.),
            "Whole range",
            (!self.exact).then_some(MINT),
        ) || key(ui, Key::R)
        {
            self.exact = false;
            ui.ctx().request_discard("Use the range");
        }
        if let Some(hand) = self.hand {
            if r.hand.is_some() {
                if button(ui, b(151., 134.), "This hand", self.exact.then_some(MINT))
                    || key(ui, Key::H)
                {
                    self.exact = true;
                    ui.ctx().request_discard("Use the private hand");
                }
                combo(ui, b(296., 82.), hand);
            } else {
                label(
                    ui,
                    b(154., 250.).left_center(),
                    "No weight for this hand",
                    15.,
                    MUTED,
                );
            }
        }
        for (i, name) in ["Chance", "Bet rate", "Net bb"].iter().enumerate() {
            let place = b(a.width() - 356. + 121. * i as f32, 114.);
            if button(ui, place, name, (i == self.metric).then_some(MINT))
                || key(ui, [Key::Num1, Key::Num2, Key::Num3][i])
            {
                self.metric = i;
                ui.ctx().request_discard("Choose a card metric");
            }
        }
        let overall = if self.exact {
            r.hand.as_ref().unwrap()
        } else {
            &r.range
        };
        let rows = r
            .cards
            .iter()
            .filter_map(|v| {
                let h = if self.exact { &v.hand } else { &v.range };
                h.as_ref().map(|h| (v.card, h))
            })
            .collect::<Vec<_>>();
        let bet = |v: &Breakdown| {
            r.actions
                .iter()
                .zip(&v.mix)
                .filter(|(a, _)| matches!(a, Action::RaiseTo(_)))
                .map(|(_, w)| w)
                .sum::<f64>()
        };
        let title = format!(
            "{} {}    ·    Bet {:.2}%    ·    Net {:+.4} bb",
            rows.len(),
            if turn { "turns" } else { "rivers" },
            100. * bet(overall),
            overall.net_bb
        );
        heading(ui, a.left_top() + vec2(0., 72.), &title, 17., TEXT);
        let name = if self.exact {
            card_names(&self.hand.unwrap())
        } else {
            "All reached hands".to_owned()
        };
        right(ui, a.right_top() + vec2(0., 72.), &name, 15., MUTED);
        let grid = a.with_min_y(a.top() + 100.).with_max_y(a.bottom() - 73.);
        let few = r.cards.len() <= 2;
        let mut help=match self.metric{
            0=>"Card chances reflect earlier folds and actions. Pick a card to see the next decision.",
            1=>"Bet rate combines every opening size for the first player on the next street.",
            _=>"Net includes the preflop payments. It averages each hand’s result under the solved strategy."
        }.to_string();
        let mut answer = Pick::Stay;
        for (j, (c, v)) in rows.iter().copied().enumerate() {
            let p = v.reach / overall.reach;
            let freq = bet(v);
            let f = match self.metric {
                0 => p * rows.len() as f64 / 2.,
                1 => freq,
                _ => {
                    0.5 + 0.5 * ((v.net_bb - overall.net_bb) / overall.net_bb.abs().max(1.)).tanh()
                }
            }
            .clamp(0., 1.) as f32;
            let detail = format!(
                "{}    ·    Chance {:.3}%    ·    Bet {:.2}%    ·    Net {:+.4} bb",
                card_names(&[c]),
                100. * p,
                100. * freq,
                v.net_bb
            );
            let b = if few {
                let w = grid.width() / rows.len() as f32;
                rect(
                    grid.left() + j as f32 * w,
                    grid.top(),
                    w - 8.,
                    grid.height(),
                )
            } else {
                let w = grid.width() / 13.;
                let h = grid.height() / 4.;
                rect(
                    grid.left() + f32::from(12 - c / 4) * w,
                    grid.top() + f32::from(3 - c % 4) * h,
                    w - 4.,
                    h - 4.,
                )
            };
            let item = hit(ui, b, ("compare card", c));
            item.widget_info(|| WidgetInfo::labeled(Role::Button, true, &detail));
            ui.painter()
                .rect_filled(b, 8, WELL.lerp_to_gamma(rgb(15, 121, 104), 0.23 + 0.77 * f));
            if item.has_focus() || item.hovered() {
                outline(ui, b, 8, MINT);
                help = detail.clone();
            }
            if few {
                let center = b.center();
                card(
                    ui,
                    Rect::from_center_size(center - vec2(0., 55.), vec2(73., 100.)),
                    c,
                );
                for (i, label) in [
                    format!("Chance   {:.3}%", p * 100.),
                    format!("Bet   {:.2}%", freq * 100.),
                    format!("Net   {:+.4} bb", v.net_bb),
                ]
                .iter()
                .enumerate()
                {
                    ui.painter().text(
                        center + vec2(0., 26. + 30. * i as f32),
                        Align2::CENTER_CENTER,
                        label,
                        bold(17.),
                        TEXT,
                    );
                }
            } else {
                let v = match self.metric {
                    0 => format!("{:.2}%", p * 100.),
                    1 => format!("{:.1}%", freq * 100.),
                    _ => format!("{:+.2}", v.net_bb),
                };
                card_badge(
                    ui,
                    Rect::from_center_size(b.center() - vec2(0., 12.), vec2(42., 23.)),
                    c,
                );
                ui.painter().text(
                    b.center() + vec2(0., 15.),
                    Align2::CENTER_CENTER,
                    v,
                    bold(14.),
                    TEXT,
                );
            }
            if item.clicked() {
                answer = Pick::Deal(c);
            }
        }
        label(ui, a.left_bottom() - vec2(0., 29.), &help, 15., MUTED);
        readout(ui, a, "card report", || format!("{title}. {name}. {help}"));
        answer
    }
}
