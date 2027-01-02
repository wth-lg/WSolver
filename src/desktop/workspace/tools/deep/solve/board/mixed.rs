//! Hold the public decision fixed. Neither the selected example
//! hand nor the board used to preview settings blocks any cards.
use super::pending::Work;
use super::*;
use std::sync::{Arc, Mutex, atomic::Ordering};
use wsolver::table::external::board::{FlopDrill, Mixed, Question};

#[derive(Clone)]
enum Source {
    Picker(Arc<Board>),
    Line(Arc<wsolver::table::external::board::Fit>),
}

impl Source {
    fn board(&self) -> &Board {
        match self {
            Self::Picker(b) => b,
            Self::Line(f) => f.policy().board(),
        }
    }
}

#[derive(Default)]
struct Ready {
    cards: Vec<[Card; 3]>,
    questions: Vec<Question>,
}

pub(super) struct Session {
    source: Source,
    job: FlopDrill,
    work: Option<Work<Mixed>>,
    status: Arc<Mutex<String>>,
    ready: Arc<Mutex<Ready>>,
    attempt: drill::Attempt,
}

impl Session {
    pub(super) fn new(board: Board, budget: Budget) -> Box<Self> {
        let (config, n) = budget.settings(&board);
        let job = FlopDrill {
            set: 0,
            index: 0,
            config,
            draws: n.clamp(1024, 8192),
        };
        Self::open(Source::Picker(Arc::new(board)), job)
    }

    pub(super) fn replay(study: &Study) -> Box<Self> {
        let fit = Arc::clone(&study.fit);
        let job = FlopDrill {
            set: 0,
            index: study.prices.index,
            config: fit.plan().config(),
            draws: study.prices.draws.clamp(1024, 8192),
        };
        Self::open(Source::Line(fit), job)
    }

    fn open(source: Source, job: FlopDrill) -> Box<Self> {
        Box::new(Self {
            source,
            job,
            work: None,
            status: Arc::default(),
            ready: Arc::default(),
            attempt: drill::Attempt::default(),
        })
    }

    fn start(&mut self) {
        self.attempt = drill::Attempt::default();
        self.ready = Arc::default();
        let ready = Arc::clone(&self.ready);
        let status = Arc::clone(&self.status);
        *status.lock().unwrap() = "Dealing five flops from the preflop ranges…".to_string();
        let source = self.source.clone();
        let job = self.job;
        self.work = Some(Work::start(move |stop| {
            let total = job.config.batches;
            job.stream(
                source.board(),
                stop,
                |i, p| {
                    let step = if p.batches == total {
                        "Checking prices twice".to_string()
                    } else {
                        format!("Training batch {} of {total}", p.batches)
                    };
                    *status.lock().unwrap() = format!("Flop {} of 5    ·    {step}", i + 1);
                },
                |_, flop, q| {
                    let mut cache = ready.lock().unwrap();
                    cache.cards.push(flop);
                    cache.questions.push(q.clone());
                },
            )?
            .ok_or_else(|| "Practice stopped.".to_string())
        }));
    }

    pub(super) fn show(&mut self, ui: &Ui, head: Rect, area: Rect) -> bool {
        let title = format!("Five flops   ·   Set {}", self.job.set + 1);
        heading(ui, head.left_center(), &title, 19., TEXT);
        readout(
            ui,
            head.with_max_x(head.left() + 245.),
            "mixed drill",
            || title.clone(),
        );
        let back = match self.source {
            Source::Picker(_) => "Back to flop",
            Source::Line(_) => "Back to history",
        };
        let Some(work) = &mut self.work else {
            if button(ui, head.with_min_x(head.right() - 196.), back, None) || key(ui, Key::Escape)
            {
                return true;
            }
            if self.intro(ui, area) {
                self.start();
                ui.ctx().request_discard("Start five flops");
            }
            return false;
        };
        if self.attempt.leave_review(ui) {
            return false;
        }
        // The finished set takes over with the same attempt, even
        // if the player has already answered one or more questions.
        if let Work::Active(stop, handle) = work
            && !stop.load(Ordering::Relaxed)
            && !handle.as_ref().unwrap().is_finished()
        {
            let cache = self.ready.lock().unwrap();
            let count = cache.questions.len();
            if self.attempt.available(count) {
                if button(ui, head.with_min_x(head.right() - 196.), back, None)
                    || key(ui, Key::Escape)
                {
                    stop.store(true, Ordering::Relaxed);
                    ui.ctx().request_discard("Stop remaining flops");
                    return false;
                }
                let label_text = format!("{count} of 5 ready");
                let bounds = head
                    .with_min_x(head.right() - 350.)
                    .with_max_x(head.right() - 215.);
                right(ui, bounds.right_center(), &label_text, 14., MINT);
                readout(ui, bounds, "received boards", || label_text.clone());
                let board = self.source.board();
                let node = board.tree().node(self.job.index).unwrap();
                let actions = node.choices().map(|(a, _)| a).collect::<Vec<_>>();
                let view = drill::View {
                    board,
                    index: self.job.index,
                    actions: &actions,
                    questions: &cache.questions,
                    draws: self.job.draws,
                    flops: Some(&cache.cards),
                };
                self.attempt.show(ui, head, area, view);
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(100));
                return false;
            }
        }
        let message = self.status.lock().unwrap().clone();
        if work.update(ui, head, area, &message, back) {
            return true;
        }
        if let Work::Done(set) = work {
            let view = drill::View {
                board: self.source.board(),
                index: self.job.index,
                actions: &set.actions,
                questions: &set.questions,
                draws: self.job.draws,
                flops: Some(&set.cards),
            };
            if self.attempt.show(ui, head, area, view) {
                self.job.set += 1;
                self.start();
                ui.ctx().request_discard("Deal the next five flops");
            }
        }
        false
    }

    fn intro(&self, ui: &Ui, area: Rect) -> bool {
        let board = self.source.board();
        let node = board.tree().node(self.job.index).unwrap();
        let n = board.line().game().stacks.len();
        let player = seat(n, node.actor().unwrap());
        let pot = amount(node.committed().iter().copied().map(u64::from).sum::<u64>());
        let count = node.live_mask().count_ones();
        let cfg = self.job.config;
        let title = "One decision, five flops";
        let who = format!("{player}    ·    Pot {pot} bb    ·    {count} live");
        let first = if self.job.index == 0 {
            (
                "Keep the preflop line",
                format!(
                    "All {n} seats count, including folds. The cards on the previous screen do not carry over."
                ),
            )
        } else {
            let step = if let Ok(call) = node.play(node.actor().unwrap(), Move::Call) {
                let s = node.actor().unwrap();
                format!(
                    "{} bb to call",
                    amount(call.committed()[s] - node.committed()[s])
                )
            } else {
                "Checking is free".to_string()
            };
            (
                "Repeat this decision",
                format!(
                    "{step}. Deal from the preflop ranges, including folds. Replay the same flop moves on every board."
                ),
            )
        };
        let prices = if n == 2 {
            format!(
                "{} batches per flop with {}. Prices include all 1176 board finishes before removing private cards. Gaps within 0.01 bb stay ungraded.",
                cfg.batches,
                method::name(cfg.rule)
            )
        } else {
            format!(
                "{} batches per flop with {}. Compare each choice on two sets of {} deals. Close calls stay ungraded.",
                cfg.batches,
                method::name(cfg.rule),
                self.job.draws
            )
        };
        let notes=[
            first,
            ("Choose one move per flop","Get a fresh board and a hand from your range each time. Only the flop allows bets. No rake.".into()),
            ("Check the difference",prices),
        ];
        panel(ui, area);
        let b = area.shrink(26.);
        heading(ui, b.min + vec2(0., 17.), title, 25., TEXT);
        right(ui, b.right_top() + vec2(0., 17.), &who, 16., MINT);
        let h = ((b.height() - 122.) / 3.).min(137.);
        for (i, (topic, text)) in notes.iter().enumerate() {
            let r = rect(b.left(), b.top() + 54. + h * i as f32, b.width(), h - 8.);
            ui.painter().rect_filled(r, 12, WELL);
            let pos = r.left_center() + vec2(32., 0.);
            ui.painter().circle_filled(pos, 15., rgb(22, 64, 62));
            ui.painter().text(
                pos,
                Align2::CENTER_CENTER,
                (i + 1).to_string(),
                bold(15.),
                MINT,
            );
            heading(ui, r.min + vec2(65., 24.), topic, 17., TEXT);
            paragraph(
                ui,
                r.shrink2(vec2(65., 0.)).with_min_y(r.top() + 46.),
                text,
                MUTED,
            );
            readout(ui, r, ("practice step", i), || format!("{topic}. {text}"));
        }
        readout(ui, b.with_max_y(b.top() + 48.), "exercise plan", || {
            format!("{title}. {who}.")
        });
        let bar = b.with_min_y(b.bottom() - 45.);
        label(
            ui,
            bar.left_center(),
            "Runs on this Mac. You can cancel at any time.",
            15.,
            MUTED,
        );
        button(
            ui,
            bar.with_min_x(bar.right() - 205.),
            "Start practice",
            Some(MINT),
        ) || key(ui, Key::Enter)
    }
}
