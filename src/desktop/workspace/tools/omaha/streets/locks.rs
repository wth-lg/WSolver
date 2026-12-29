use super::{
    super::report::pct,
    Job, Solved, Spot, announce, cards, decimal,
    view::{Policy, SEAT, Values, line_text, move_name, shortcut, signed},
};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::{sync::atomic::Ordering, time::Duration};
use wsolver::{
    equity::omaha::postflop::{
        Lock,
        navigation::{Holding, Position, Step},
    },
    pot_limit::Action,
};

pub(super) const LOCK: &str = "Lock hand";

pub(super) struct Sheet {
    seat: usize,
    target: Lock,
    history: String,
    original: Option<Vec<f64>>,
    names: Vec<String>,
    prizes: bool,
    selected: Option<usize>,
    job: Option<Job<Solved>>,
    result: Option<Solved>,
    error: Option<String>,
}

fn returns(policy: Policy<'_>) -> [f64; 2] {
    match policy {
        Policy::Chips(x) => x.solution().report.seats.each_ref().map(|s| s.ev),
        Policy::Prizes(x) => x.solution().report.seats.each_ref().map(|s| s.change),
    }
}

impl Sheet {
    pub fn new<M: Values, N>(
        line: &[Step],
        seat: usize,
        actions: &[(Action, f64)],
        hand: &Holding<'_, M>,
        pos: &Position<'_, N>,
    ) -> Self {
        let target = Lock {
            line: line
                .iter()
                .filter_map(|&s| match s {
                    Step::Play(i, a) => Some((i, a)),
                    Step::Deal(_) => None,
                })
                .collect(),
            hand: hand.combo.cards,
            board: pos.board.to_vec(),
            strategy: actions.iter().map(|&(a, _)| (a, 0.)).collect(),
        };
        Self {
            seat,
            target,
            history: if line.is_empty() {
                "First action".into()
            } else {
                line_text(line)
            },
            original: (pos.reach > 0. && hand.share > 0.).then(|| hand.policy.to_vec()),
            names: actions
                .iter()
                .map(|&(a, _)| move_name(a, seat, pos))
                .collect(),
            prizes: M::PRIZES,
            selected: None,
            job: None,
            result: None,
            error: None,
        }
    }

    fn choose(&mut self, ui: &Ui, source: &Spot, index: usize) {
        self.selected = Some(index);
        self.result = None;
        self.error = None;
        let mut lock = self.target.clone();
        lock.strategy[index].1 = 1.;
        let spot = source.clone();
        match Job::spawn(ui.ctx().clone(), move |cancel| {
            spot.solve_locked(&[lock], cancel, &Default::default())
        }) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.error = Some(e),
        }
        ui.ctx().request_discard("Try this Omaha lock");
    }

    fn choices(&mut self, ui: &Ui, r: Rect, source: &Spot) {
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 12.), "Lock one hand", 22., TEXT);
        let unit = if self.prizes {
            "Prize game"
        } else {
            "Chip game"
        };
        right(ui, pos2(r.right(), y + 12.), unit, 14., MINT);
        let cards_x = x + r.width() * 0.47;
        let target = &self.target;
        let w = ((r.width() - 70.) / 9.).min(36.);
        for (start, name, c) in [
            (x, SEAT[self.seat], &target.hand[..]),
            (cards_x, "Board", &target.board[..]),
        ] {
            label(ui, pos2(start, y + 50.), name, 14., MUTED);
            cards(ui, pos2(start, y + 64.), w, c, &[]);
        }
        let line = rect(x, y + 125., r.width(), 42.);
        let mut last = self.history.as_str();
        let mut short = last.to_owned();
        while ui
            .painter()
            .layout(short.clone(), FontId::proportional(14.), TEXT, line.width())
            .size()
            .y
            > line.height()
        {
            let Some((_, tail)) = last.split_once(" · ") else {
                break;
            };
            last = tail;
            short = format!("… {tail}");
        }
        paragraph(ui, line, short, TEXT);
        readout(ui, r.with_max_y(line.bottom()), "Lock position", || {
            format!(
                "Lock one hand. {unit}. {} holds {}. Board {}. {}.",
                SEAT[self.seat],
                card_names(&target.hand),
                card_names(&target.board),
                self.history
            )
        });
        label(ui, pos2(x, y + 184.), "Always play", 14., MUTED);
        let old = x + r.width() * 0.73;
        right(ui, pos2(old, y + 184.), "Original", 14., MUTED);
        right(ui, pos2(r.right() - 13., y + 184.), "Locked", 14., MUTED);
        for (i, name) in self.names.iter().enumerate() {
            let at = rect(x, y + 201. + i as f32 * 48., r.width(), 41.);
            let freq = self
                .original
                .as_ref()
                .map_or_else(|| "No reach".into(), |m| pct(m[i]));
            let active = self.selected == Some(i);
            let fixed = if active {
                "100%"
            } else if self.selected.is_some() {
                "0%"
            } else {
                "—"
            };
            let response = hit(ui, at, ("Always", i));
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::Button,
                    response.enabled(),
                    active,
                    format!("Always {name}"),
                )
            });
            ui.ctx().accesskit_node_builder(response.id, |n| {
                n.set_description(format!(
                    "Original frequency {freq}. Locked {fixed}. Solve with this action fixed."
                ))
            });
            let color = if active { MINT } else { TEXT };
            ui.painter()
                .rect_filled(at, 9, if active { rgb(23, 57, 61) } else { WELL });
            outline(
                ui,
                at,
                9,
                if response.has_focus() || response.hovered() {
                    TEXT
                } else if active {
                    MINT
                } else {
                    LINE
                },
            );
            label(ui, at.left_center() + vec2(13., 0.), name, 15., color);
            right(ui, pos2(old, at.center().y), freq, 15., MUTED);
            right(ui, at.right_center() - vec2(13., 0.), fixed, 15., color);
            if response.clicked() && !super::practice::repeated(ui) {
                self.choose(ui, source, i);
                return;
            }
        }
        let hint = "Only this hand on this line is fixed. Both players can adjust everywhere else.";
        let area = r.with_min_y(r.bottom() - 56.);
        paragraph(ui, area, hint, MUTED);
        readout(ui, area, "Lock help", || hint.to_owned());
    }

    fn effect(&self, ui: &Ui, r: Rect, spot: &Spot, game: &Solved) {
        let first = game.policy(!self.prizes);
        let changed = self.result.as_ref().map(|g| g.policy(!self.prizes));
        let before = returns(first);
        let after = changed.map(returns);
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 12.), "From the start", 22., TEXT);
        right(
            ui,
            pos2(r.right(), y + 12.),
            spot.training.summary(),
            14.,
            MUTED,
        );
        let units = if self.prizes {
            "Average prize change across all starting hands"
        } else {
            "Average net chips across all starting hands"
        };
        label(ui, pos2(x, y + 46.), units, 14., MUTED);
        let columns = [x + r.width() * 0.45, x + r.width() * 0.72, r.right()];
        for (end, name) in columns.into_iter().zip(["Original", "Locked", "Change"]) {
            right(ui, pos2(end, y + 86.), name, 14., MUTED);
        }
        for (i, seat) in SEAT.into_iter().enumerate() {
            let at = rect(x, y + 105. + 50. * i as f32, r.width(), 43.);
            if i == self.seat {
                ui.painter().rect_filled(at, 8, WELL);
            }
            let cy = at.center().y;
            heading(ui, pos2(x + 9., cy), seat, 16., TEXT);
            let numbers = [
                decimal(before[i], 5),
                after.map_or_else(|| "—".into(), |a| decimal(a[i], 5)),
                after.map_or_else(|| "—".into(), |a| signed(a[i] - before[i])),
            ];
            for (j, value) in numbers.iter().enumerate() {
                right(
                    ui,
                    pos2(columns[j], cy),
                    value,
                    15.,
                    match after {
                        Some(a) if j == 2 && (a[i] - before[i]).abs() < 1e-5 => MUTED,
                        Some(a) if j == 2 && a[i] < before[i] => CORAL,
                        Some(_) if j == 2 => MINT,
                        _ => TEXT,
                    },
                );
            }
            readout(ui, at, ("Lock returns", i), || {
                format!(
                    "{seat}. {units}. Original {}. Locked {}. Change {}.",
                    numbers[0], numbers[1], numbers[2]
                )
            });
        }
        for (i, (name, policy)) in [("Original", Some(first)), ("Locked", changed)]
            .into_iter()
            .enumerate()
        {
            let Some(policy) = policy else {
                continue;
            };
            let m = policy.measure(spot);
            let area = rect(x, y + 227. + 72. * i as f32, r.width(), 65.);
            let detail = format!("{}  ·  {} rounds", m.status, m.rounds);
            label(ui, area.min + vec2(0., 8.), name, 14., TEXT);
            right(ui, area.right_top() + vec2(0., 8.), &detail, 14., m.color);
            label(ui, area.min + vec2(0., 29.), &m.score, 14., MUTED);
            let gains = format!(
                "Gains in {}   OOP {}   IP {}",
                m.unit,
                decimal(m.gains[0], 6),
                decimal(m.gains[1], 6)
            );
            label(ui, area.min + vec2(0., 49.), &gains, 13., MUTED);
            readout(ui, area, ("Lock score", i), || {
                format!("{name}. {detail}. {}. {gains}.", m.score)
            });
        }
        let (tip, color) = if let Some(e) = &self.error {
            (e.as_str(), CORAL)
        } else if after.is_some() {
            (
                "Locked gains allow both players to adjust everywhere else. Tiny changes can come from stopping the solver early.",
                MUTED,
            )
        } else if self.job.is_some() {
            ("Re-solving from the start with this hand fixed…", GOLD)
        } else {
            (
                "Choose a move on the left to see how much each player gains or loses across the whole game.",
                MUTED,
            )
        };
        let area = r.with_min_y(r.bottom() - 113.).with_max_y(r.bottom() - 51.);
        paragraph(ui, area, tip, color);
        announce(ui, area, || tip.to_owned());
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, spot: &Spot, game: &Solved) -> bool {
        if let Some(result) = self.job.as_ref().and_then(Job::poll) {
            if self
                .job
                .take()
                .is_some_and(|j| j.cancel.load(Ordering::Relaxed))
            {
                return false;
            }
            match result {
                Ok(solve) => self.result = Some(solve),
                Err(e) => self.error = Some(e),
            }
        }
        let left = body.with_max_x(body.left() + body.width() * 0.46);
        let right = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let r = right.shrink(20.);
        ui.add_enabled_ui(self.job.is_none(), |ui| {
            self.choices(ui, left.shrink(20.), spot)
        });
        self.effect(ui, r, spot, game);
        let footer = r.with_min_y(r.bottom() - 40.);
        if let Some(job) = &self.job {
            ui.ctx().request_repaint_after(Duration::from_millis(60));
            if job.cancel.load(Ordering::Relaxed) {
                label(ui, footer.left_center(), "Stopping…", 15., GOLD);
            } else if button(ui, footer, "Stop solve", None) || shortcut(ui, Key::Escape) {
                job.cancel.store(true, Ordering::Relaxed);
            }
        } else if button(ui, footer, "Back to hand", None) || shortcut(ui, Key::Escape) {
            return false;
        }
        true
    }
}
