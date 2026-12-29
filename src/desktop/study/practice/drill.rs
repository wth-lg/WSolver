mod disk;
mod panel;
mod presets;
mod recap;

use super::*;

#[derive(Default)]
pub(super) struct Dialog {
    focus: Focus,
    presets: presets::Presets,
    browse: recap::Browse,
}

impl Dialog {
    pub(super) fn open() -> Self {
        let mut dialog = Self::default();
        dialog.presets.reload();
        dialog
    }
}

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Focus {
    current: bool,
    seat: Option<usize>,
    facing: Option<bool>,
    size: usize,
}

impl Default for Focus {
    fn default() -> Self {
        Self {
            current: false,
            seat: None,
            facing: None,
            size: 5,
        }
    }
}

impl Focus {
    fn lines(
        self,
        study: &Study,
        current: usize,
    ) -> impl Iterator<Item = (usize, &Decision)> + Clone {
        study
            .decisions
            .iter()
            .enumerate()
            .filter(move |&(i, node)| {
                let player = study.solved.tree().decisions()[i].player;
                let facing = node.actions.iter().any(|a| a.kind == Kind::Call);
                (!self.current || i == current)
                    && self.seat.is_none_or(|seat| seat == player)
                    && self.facing.is_none_or(|value| value == facing)
                    && node.line_probability > 0.
                    && !node.hands.is_empty()
            })
    }

    fn draw(self, study: &Study, current: usize, unit: f64) -> Option<(usize, usize)> {
        // Decision already omits unavailable EVs. Normalize once across all
        // visits so a partially available line keeps only its eligible mass.
        weighted(
            self.lines(study, current).flat_map(|(i, node)| {
                node.hands
                    .iter()
                    .enumerate()
                    .map(move |(h, hand)| ((i, h), node.line_probability * hand.deal_share))
            }),
            unit,
        )
    }
}

struct Paused {
    original: Deal,
    node: usize,
    number: usize,
    results: Option<Box<Dialog>>,
}

pub(super) struct Drill {
    focus: Focus,
    pub(super) node: usize,
    number: usize,
    picks: Vec<recap::Pick>,
    // Even a History retry before the answer must restore the original question.
    paused: Option<Paused>,
}

impl Session {
    pub(in crate::desktop) fn five_hands(&mut self, ui: &Ui) {
        if let Some((drill, deal)) = Drill::start(Focus::default(), &self.study, self.node) {
            self.practice.drill = Some(drill);
            self.practice.deal = Some(deal);
            self.practice.focus_question(ui);
        }
    }

    pub(in crate::desktop) fn saved_drill(study: Study) -> Result<Self, String> {
        let focus = Focus {
            current: true,
            ..Focus::default()
        };
        let (drill, deal) = Drill::start(focus, &study, study.entry).ok_or(
            "No playable hands reach this saved decision. Reopen and try an earlier step.",
        )?;
        let mut session = Self::new(study, None);
        session.practice.drill = Some(drill);
        session.practice.deal = Some(deal);
        Ok(session)
    }
}

impl Drill {
    fn start(focus: Focus, study: &Study, current: usize) -> Option<(Self, Deal)> {
        let (node, hand) = focus.draw(study, current, random_unit())?;
        let set = Self {
            focus,
            node,
            number: 1,
            picks: vec![],
            paused: None,
        };
        Some((set, Deal::new(hand)))
    }

    pub(super) fn record(&mut self, node: usize, hand: usize, action: usize, grade: Grade) {
        self.picks.push(recap::Pick {
            node,
            hand,
            action,
            grade,
        });
    }

    pub(super) fn position(&self) -> (usize, usize) {
        (self.number, self.focus.size)
    }

    pub(super) fn is_result_retry(&self) -> bool {
        self.paused.as_ref().is_some_and(|p| p.results.is_some())
    }

    pub(super) fn repeat_progress(&self) -> Option<(usize, usize)> {
        self.paused
            .as_ref()?
            .results
            .as_ref()?
            .browse
            .repeat_progress()
    }

    pub(super) fn progress(&self, ui: &Ui, at: Pos2) {
        let text = format!("Question {} of {}", self.number, self.focus.size);
        heading(ui, at, text, 16., TEXT);
        if let Some((n, total)) = self.repeat_progress() {
            let area = rect(at.x + 160., at.y - 13., 174., 26.);
            let step = format!("Retry {n} of {total}");
            heading(ui, area.left_center(), &step, 15., GOLD);
            readout(ui, area, "retry position", || step.clone());
        } else if self.is_result_retry() {
            heading(
                ui,
                at + vec2(160., 0.),
                "Retry  ·  original score kept",
                14.,
                GOLD,
            );
        } else if self.paused.is_some() {
            heading(ui, at + vec2(160., 0.), "Retry  ·  drill paused", 14., GOLD);
        } else {
            let step = (190. / self.focus.size as f32).min(30.);
            for i in 0..self.focus.size {
                let bar = rect(at.x + 160. + i as f32 * step, at.y - 3., step - 3., 6.);
                ui.painter()
                    .rect_filled(bar, 3, if i < self.picks.len() { MINT } else { LINE });
            }
        }
    }

    pub(super) fn next_label(&self) -> &'static str {
        if let Some((n, total)) = self.repeat_progress() {
            if n < total {
                "Next retry"
            } else {
                "Retry results"
            }
        } else if self.is_result_retry() {
            "Back to results"
        } else if self.paused.is_some() {
            "Back to drill"
        } else if self.number == self.focus.size {
            "See results"
        } else {
            "Next question"
        }
    }
}

impl Practice {
    pub(super) fn retry(&mut self, hand: usize) {
        if let Some(drill) = &mut self.drill
            && drill.paused.is_none()
        {
            drill.paused = self.deal.take().map(|original| Paused {
                original,
                node: drill.node,
                number: drill.number,
                results: self.dialog.take().map(Box::new),
            });
        }
        self.deal = Some(Deal {
            retry: true,
            ..Deal::new(hand)
        });
    }

    pub(super) fn advance(&mut self, study: &Study, current: usize) {
        let Some(drill) = &mut self.drill else {
            return self.next(&study.decisions[current]);
        };
        if let Some(dialog) = drill.paused.as_mut().and_then(|p| p.results.as_mut()) {
            let loss = self
                .deal
                .as_ref()
                .and_then(|d| d.answer.as_ref())
                .and_then(|(answer, _)| answer.loss());
            if let Some(row) = dialog.browse.advance_repeat(loss) {
                let pick = drill.picks[row];
                drill.node = pick.node;
                drill.number = row + 1;
                self.deal = Some(Deal {
                    retry: true,
                    ..Deal::new(pick.hand)
                });
                return;
            }
        }
        if let Some(saved) = drill.paused.take() {
            self.deal = Some(saved.original);
            drill.node = saved.node;
            drill.number = saved.number;
            self.dialog = saved.results.map(|results| *results);
        } else if drill.number == drill.focus.size {
            self.dialog = Some(Dialog {
                focus: drill.focus,
                ..Default::default()
            });
        } else if let Some((node, hand)) = drill.focus.draw(study, current, random_unit()) {
            drill.number += 1;
            drill.node = node;
            self.deal = Some(Deal::new(hand));
        }
    }

    // The dialog edits the next set's focus, or offers the same focus again.
    pub(super) fn show_dialog(&mut self, ui: &Ui, study: &Study, current: usize) {
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        if dialog.browse.review(ui) {
            return;
        }
        let modal = panel::show(ui, study, current, dialog, self.drill.as_ref());
        if let Some(row) = dialog.browse.take_retry()
            && let Some(pick) = self
                .drill
                .as_ref()
                .and_then(|set| set.picks.get(row))
                .copied()
        {
            self.retry(pick.hand);
            if let Some(set) = &mut self.drill {
                set.node = pick.node;
                set.number = row + 1;
            }
            self.focus_question(ui);
            ui.ctx().request_discard("Retry the selected hand");
            return;
        }
        let focus = dialog.focus;
        if modal.inner
            && let Some((drill, deal)) = Drill::start(focus, study, current)
        {
            self.drill = Some(drill);
            self.deal = Some(deal);
        } else if modal.should_close() {
            if dialog.presets.back() {
                return;
            }
            if self.drill.take().is_some() {
                self.next(&study.decisions[current]);
            }
        } else {
            return;
        }
        self.dialog = None;
        ui.ctx().request_discard("Return to practice");
    }
}

#[test]
fn free_checks_follow_legal_pair_weights_even_with_missing_evs() {
    let mut study = crate::desktop::model::Setup {
        board: "Qs 9h 4d 2c 6s".into(),
        oop: "AsAd,KhKc:0.5".into(),
        ip: "AsAh,TsTd:0.5".into(),
        ..Default::default()
    }
    .solve()
    .unwrap();

    // OOP AA vs IP AA is blocked. The three legal pairs are AA/TT (2),
    // KK/AA (2), KK/TT (1). IP gets a free check only after OOP checks.
    let root = &mut study.decisions[0];
    let check = root
        .actions
        .iter()
        .position(|a| a.kind == Kind::Check)
        .unwrap();
    let check_rate = |name| {
        let hand = root.hands.iter().find(|h| class(h.cell()) == name).unwrap();
        f64::from(hand.frequency[check])
    };
    let (aces, kings) = (check_rate("AA"), check_rate("KK"));
    // Simulate unavailable action EVs for OOP kings at the root only.
    root.hands.retain(|h| class(h.cell()) == "AA");
    let expected = [2., 2. * kings, 2. * aces + kings];
    let total: f64 = expected.iter().sum();
    let focus = Focus {
        facing: Some(false),
        ..Default::default()
    };
    let mut draws = [0; 3];
    for i in 0..10000 {
        let (line, h) = focus
            .draw(&study, 0, (f64::from(i) + 0.5) / 10000.)
            .unwrap();
        let bucket = match (line, class(study.decisions[line].hands[h].cell()).as_str()) {
            (0, "AA") => 0,
            (_, "AA") => 1,
            (_, "TT") => 2,
            _ => panic!("unexpected hand"),
        };
        draws[bucket] += 1;
    }
    eprintln!(
        "weighted draws {draws:?}, expected {:?}",
        expected.map(|mass| mass * 10000. / total)
    );
    for (count, mass) in draws.into_iter().zip(expected) {
        assert!((f64::from(count) - mass * 10000. / total).abs() <= 1.);
    }
}
