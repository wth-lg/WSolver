use super::*;
use chop_solver::tree::Kind;
use history::{
    analysis::{self, Analysis, Assumptions, Grade},
    review::Position,
};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use wsolver::Stop;

type Reply = Result<Analysis, String>;

#[derive(Default)]
pub(super) struct Grader {
    ranges: [String; 2],
    result: Option<Reply>,
    job: Option<Receiver<Reply>>,
    retired: bool,
    defaults: bool,
}

impl Grader {
    pub fn invalidate(&mut self) {
        self.result = None;
        self.retired = true;
    }

    pub fn reset(&mut self, demo: bool) {
        self.invalidate();
        self.defaults = demo;
        self.ranges = if demo {
            let a = &example().assumptions;
            [a.oop_range.clone(), a.ip_range.clone()]
        } else {
            Default::default()
        };
    }

    fn poll(&mut self) {
        let Some(rx) = &self.job else { return };
        let result = match rx.try_recv() {
            Ok(value) => value,
            Err(TryRecvError::Disconnected) => Err("Analysis stopped. Try smaller ranges.".into()),
            Err(TryRecvError::Empty) => return,
        };
        self.job = None;
        if !self.retired {
            self.result = Some(result);
        }
    }

    fn start(&mut self, ctx: &Context, d: &Decision) {
        self.result = None;
        if self.ranges.iter().any(|r| r.trim().is_empty()) {
            self.result=Some(Err("Enter both ranges at the start of this street. Include your exact cards in your own range.".into()));
            return;
        }
        let [oop_range, ip_range] = self.ranges.clone();
        let assumptions = Assumptions {
            oop_range,
            ip_range,
            target_exploitability: Some(0.1),
            threads: Some(1),
            max_iterations: Some(2000),
        };
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.retired = false;
        let ctx = ctx.clone();
        let snapshot = d.clone();
        thread::spawn(move || {
            let _ = tx.send(analysis::grade(&snapshot, &assumptions));
            ctx.request_repaint();
        });
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        hand: &Hand,
        review: &Review,
        cursor: Cursor,
        demo: bool,
    ) {
        self.poll();
        let x = r.left();
        let y = r.top();
        let w = r.width();
        heading(ui, pos2(x, y + 15.), "Decision analysis", 20., TEXT);
        let frame = &hand.streets[cursor.street];
        let Some(d) = review.decisions.iter().find(|d| Cursor::at(d) == cursor) else {
            let reason = if frame.actions.is_empty() {
                "Betting is complete. Step through the board or reveal the result."
            } else if hand.hero.is_none() {
                "No cards were dealt to a named hero in this history."
            } else if cursor.street == 0 {
                "Preflop actions are available for replay. Grading starts on the flop."
            } else if review.omissions.iter().any(|o| {
                o.street == frame.street
                    && o.reason == history::review::Reason::MultiwayAtStreetStart
            }) {
                "More than two players started this street. Only heads-up decisions can be graded."
            } else {
                "Choose one of your heads-up actions to analyze it."
            };
            paragraph(ui, r.with_min_y(y + 54.), reason, MUTED);
            return;
        };
        let action = &frame.actions[cursor.action];
        let name = replay::describe(action, hand.big_blind);
        fit(
            ui,
            rect(x, y + 38., w, 24.),
            &format!("Recorded  ·  {name}"),
            16.,
            MINT,
        );
        heading(
            ui,
            pos2(x, y + 88.),
            format!("{:?} starting ranges", d.street),
            15.,
            TEXT,
        );
        if self.defaults {
            right(ui, pos2(r.right(), y + 88.), "Sample", 13., GOLD);
        } else if demo
            && d.street == Street::River
            && editor_link(ui, pos2(r.right(), y + 88.), "Reset", "review ranges")
        {
            self.reset(true);
        }
        for (i, (title, seat, role)) in [
            ("OOP · first", &d.oop, Position::Oop),
            ("IP · second", &d.ip, Position::Ip),
        ]
        .into_iter()
        .enumerate()
        {
            let y = y + 117. + i as f32 * 69.;
            label(ui, pos2(x, y), title, 13., MUTED);
            let who = if d.hero == role {
                format!("You · {}", seat.name)
            } else {
                seat.name.clone()
            };
            fit(
                ui,
                rect(x + 99., y - 10., w - 99., 20.),
                &who,
                13.,
                if d.hero == role { MINT } else { TEXT },
            );
            let field = rect(x, y + 14., w, 35.);
            ui.painter().rect_filled(field, 7, WELL);
            let response = ui.put(
                field.shrink2(vec2(9., 4.)),
                TextEdit::singleline(&mut self.ranges[i])
                    .id(ui.make_persistent_id(("review range", i)))
                    .hint_text("Enter a range, e.g. AA,AKs,88")
                    .frame(Frame::NONE)
                    .margin(0)
                    .font(FontId::proportional(15.))
                    .desired_width(w - 18.)
                    .align(Align2::LEFT_CENTER),
            );
            outline(ui, field, 7, if response.has_focus() { MINT } else { LINE });
            if response.changed() {
                self.defaults = false;
                self.invalidate();
            }
        }
        let btn = rect(x, y + 251., w, 39.);
        if self.job.is_some() {
            ui.painter().rect_filled(btn, 8, WELL);
            ui.painter().text(
                btn.center(),
                Align2::CENTER_CENTER,
                if self.retired {
                    "Finishing previous solve…"
                } else {
                    "Solving on this Mac…"
                },
                bold(14.),
                MINT,
            );
        } else if button(ui, btn, "Grade decision", Some(MINT)) {
            self.start(ui.ctx(), d);
            ui.ctx().request_repaint();
        }
        let body = r.with_min_y(y + 308.);
        match &self.result {
            Some(Ok(result)) => report(ui, body, result),
            Some(Err(e)) => {
                heading(ui, body.min + vec2(0., 11.), "Check ranges", 17., CORAL);
                paragraph(ui, body.with_min_y(body.top() + 34.), e, MUTED);
            }
            None => {
                heading(ui, body.min + vec2(0., 11.), "How this works", 16., TEXT);
                paragraph(
                    ui,
                    body.with_min_y(body.top() + 32.),
                    "Set both players’ possible hands before this street. Include your cards. EV loss compares your choice to the highest expected payoff in this model.",
                    MUTED,
                );
                paragraph(
                    ui,
                    body.with_min_y(body.top() + 124.),
                    "No rake. Recorded sizes plus half-pot bets and raises. Up to two raises. Target gap 0.1% of pot, up to 2,000 iterations or 15 s.",
                    MUTED,
                );
            }
        }
    }
}

fn report(ui: &mut Ui, r: Rect, result: &Analysis) {
    let x = r.left();
    let y = r.top();
    let w = r.width();
    if let Some(c) = &result.convergence {
        let stop = match c.stopped {
            Stop::Target => "Target met",
            Stop::Iterations => "Iteration limit",
            Stop::Deadline => "Time limit",
        };
        label(
            ui,
            pos2(x, r.bottom() - 32.),
            format!(
                "{stop}  ·  Gap {:.3}%  ·  {} iterations",
                c.exploitability_pct, c.iterations
            ),
            13.,
            MUTED,
        );
    }
    label(
        ui,
        pos2(x, r.bottom() - 10.),
        format!(
            "No rake  ·  Target 0.1%  ·  Raise cap {}",
            result.spot["raise_cap"]
        ),
        13.,
        MUTED,
    );
    match &result.grade {
        Grade::NoGrade { reason } => {
            heading(ui, pos2(x, y + 10.), "No grade", 17., GOLD);
            paragraph(
                ui,
                r.with_min_y(y + 34.).with_max_y(r.bottom() - 52.),
                reason,
                MUTED,
            );
        }
        Grade::Graded {
            actions,
            observed_index,
            ev_loss_bb,
            ..
        } => {
            heading(ui, pos2(x, y + 12.), "EV loss", 17., TEXT);
            let loss = if *ev_loss_bb > 0. && *ev_loss_bb < 0.001 {
                "<0.001".to_owned()
            } else {
                format!("{ev_loss_bb:.3}")
            };
            right(
                ui,
                pos2(r.right(), y + 12.),
                format!("{loss} bb"),
                22.,
                if *ev_loss_bb > 0.001 { GOLD } else { MINT },
            );
            label(ui, pos2(x, y + 46.), "Action", 13., MUTED);
            right(ui, pos2(r.right() - 88., y + 46.), "Frequency", 13., MUTED);
            right(ui, pos2(r.right(), y + 46.), "EV · bb", 13., MUTED);
            let list = r.with_min_y(y + 63.).with_max_y(r.bottom() - 53.);
            let mut child = ui.new_child(UiBuilder::new().id_salt("grade mix").max_rect(list));
            child.shrink_clip_rect(list);
            ScrollArea::vertical().show(&mut child, |ui| {
                for (i, a) in actions.iter().enumerate() {
                    let (_, row) = ui.allocate_space(vec2(w - 8., 30.));
                    let col = match a.kind {
                        Kind::Call | Kind::Check => MINT,
                        Kind::Fold => BLUE,
                        _ => GOLD,
                    };
                    let name = match a.kind {
                        Kind::AllIn => "All-in".into(),
                        Kind::Raise => format!("Raise to {}", chips(a.to_bb)),
                        Kind::Bet => format!("Bet {}", chips(a.to_bb)),
                        _ => format!("{:?}", a.kind),
                    };
                    let y = row.center().y;
                    if i == *observed_index {
                        ui.painter().rect_filled(row, 6, rgb(33, 46, 65));
                    }
                    ui.painter().rect_filled(
                        rect(x, row.bottom() - 3., (w - 8.) * a.probability, 3.),
                        1,
                        col,
                    );
                    label(ui, pos2(x + 5., y - 2.), name, 14., col);
                    right(
                        ui,
                        pos2(r.right() - 88., y - 2.),
                        format!("{:.2}%", 100. * a.probability),
                        14.,
                        TEXT,
                    );
                    right(
                        ui,
                        pos2(r.right() - 8., y - 2.),
                        format!("{:.3}", a.ev_bb + 0.),
                        14.,
                        TEXT,
                    );
                }
            });
        }
    }
}
