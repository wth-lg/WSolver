mod summary;
use super::super::result::rate;
use super::{Decision, FULL, Solution, Step, bb, hands, key, prices, table, verb, wager};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::Action;

pub(super) struct Drill {
    round: u32,
    set: Result<Vec<u16>, &'static str>,
    cursor: usize,
    answers: Vec<usize>,
    estimate: Option<bool>,
    results: bool,
}
impl Drill {
    pub(super) fn new(d: &Decision, round: u32) -> Self {
        Self {
            round,
            set: d.practice_hands(round),
            cursor: 0,
            answers: Vec::new(),
            estimate: None,
            results: false,
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        [row, area]: [Rect; 2],
        x: &Solution,
        d: &Decision,
        board: &[u8],
        path: &[Step],
    ) -> bool {
        if let (Some(now), Ok(ids)) = (&mut self.estimate, &self.set) {
            if prices::show(
                ui,
                [row, area],
                x,
                d,
                hands::cards(ids[self.cursor]),
                board,
                (
                    now,
                    if self.results {
                        "Back to results"
                    } else {
                        "Back to answer"
                    },
                ),
            ) {
                self.estimate = None;
                ui.ctx().request_discard("Review this answer");
            }
            return false;
        }
        if self.results {
            self.summary(ui, [row, area], x, d, board);
            return false;
        }
        if button(
            ui,
            row.with_min_x(row.right() - 170.),
            "Return to bets",
            None,
        ) || key(ui, Key::Escape)
        {
            return true;
        }
        let Ok(ids) = &self.set else {
            let msg = self.set.as_ref().unwrap_err();
            panel(ui, area);
            paragraph(ui, area.shrink(24.), msg, TEXT);
            readout(ui, area, "empty practice", || msg.to_string());
            return false;
        };
        let n = ids.len();
        let i = self.cursor;
        let street = if d.card.is_some() { "River" } else { "Turn" };
        let title = format!("{street} practice   ·   Hand {} of {n}", i + 1);
        heading(ui, row.left_center(), &title, 19., TEXT);
        readout(
            ui,
            row.with_max_x(row.left() + 320.),
            "practice progress",
            || title.clone(),
        );
        let b = table::public(
            ui,
            area,
            x.plan(),
            path,
            board,
            "Practise the same decision with different hands. More common hands are more likely to appear. Each appears at most once per set.",
        );
        let node = x.plan().tree().node(d.node).unwrap();
        let side = node.actor().unwrap();
        let h = d.hand(ids[i]).unwrap();
        let pair = hands::cards(h.combo);
        let pt = |y| b.min + vec2(0., y);
        let answer = self.answers.get(i).copied();
        let cost = wager(node);
        let actor = format!("Play as {}", FULL[d.seat]);
        let info = if h.offers[0].action == Action::Fold {
            let pot = x.plan().chips().pot + node.committed().iter().sum::<u32>();
            format!(
                "{} bb to call   ·   {} bb after calling",
                bb(cost),
                bb(pot + cost)
            )
        } else {
            "Nobody has bet on this street.".into()
        };
        let tabs = (b.width() + 6.) / n as f32;
        for j in 0..n {
            let color = if j < self.answers.len() {
                MINT
            } else if j == i {
                BLUE
            } else {
                LINE
            };
            ui.painter().rect_filled(
                rect(b.left() + j as f32 * tabs, b.top(), tabs - 6., 5.),
                3,
                color,
            );
        }
        for (j, &c) in pair.iter().enumerate() {
            card(
                ui,
                rect(b.left() + 65. * j as f32, b.top() + 27., 57., 79.),
                c,
            )
        }
        heading(ui, pt(46.) + vec2(146., 0.), &actor, 20., TEXT);
        label(ui, pt(84.) + vec2(146., 0.), &info, 16., MUTED);
        readout(ui, b.with_max_y(pt(110.).y), "practice seat", || {
            format!("{actor}. Your cards are {}. {info}", card_names(&pair))
        });
        let actions = [&h.offers[0], &h.offers[1]];
        let names = actions.map(|a| verb(a.action, cost));
        let Some(pick) = answer else {
            let question = "How would you play this hand?";
            heading(ui, pt(161.), question, 21., TEXT);
            let help = "Choose 1 or 2. Then compare the two moves and see how often the solver plays each one.";
            paragraph(ui, b.with_min_y(pt(193.).y), help, MUTED);
            readout(
                ui,
                b.with_min_y(pt(126.).y).with_max_y(pt(260.).y),
                "practice choice",
                || format!("{question} {help}"),
            );
            let w = (b.width() + 12.) / 2.;
            for j in 0..2 {
                let name = format!("{}    {}", j + 1, names[j]);
                let r = rect(b.left() + j as f32 * w, b.bottom() - 92., w - 12., 72.);
                if button(ui, r, &name, Some([BLUE, MINT][j])) || key(ui, [Key::Num1, Key::Num2][j])
                {
                    self.answers.push(j);
                    ui.ctx().request_discard("Reveal both moves");
                    break;
                }
            }
            return false;
        };
        if button(
            ui,
            rect(row.right() - 463., row.top(), 141., row.height()),
            "Set results",
            Some(BLUE),
        ) || key(ui, Key::S)
        {
            self.results = true;
            ui.ctx().request_discard("Compare the choices so far");
            return false;
        }
        if button(
            ui,
            rect(row.right() - 312., row.top(), 132., row.height()),
            "Read prices",
            None,
        ) || key(ui, Key::E)
        {
            self.estimate = Some(true);
            ui.ctx().request_discard("Show this hand’s prices");
            return false;
        }
        let values = actions.map(|a| (a.played + f64::from(node.committed()[side])) / 2.);
        let lost = (values[1 - pick] - values[pick]).max(0.);
        let choice = format!("You chose {}", names[pick]);
        heading(ui, pt(144.), &choice, 19., TEXT);
        let estimate = format!("Est. cost   {lost:.4} bb");
        right(
            ui,
            pos2(b.right(), pt(144.).y),
            &estimate,
            16.,
            if lost < 0.01 { MINT } else { GOLD },
        );
        readout(
            ui,
            b.with_min_y(pt(125.).y).with_max_y(pt(164.).y),
            "practice cost",
            || format!("{choice}. {estimate}"),
        );
        let x1 = b.left() + b.width() * 0.605;
        label(ui, pt(188.), "Move", 15., MUTED);
        right(ui, pos2(x1, pt(188.).y), "Frequency", 15., MUTED);
        right(ui, pos2(b.right(), pt(188.).y), "From now", 15., MUTED);
        for j in 0..2 {
            let r = rect(b.left(), pt(205. + j as f32 * 38.).y, b.width(), 38.);
            let value = if values[j].abs() < 0.00005 {
                "0.0000 bb".to_owned()
            } else {
                format!("{:+.4} bb", values[j])
            };
            let pct = rate(actions[j].frequency);
            let color = if j == pick { MINT } else { TEXT };
            label(ui, r.left_center(), &names[j], 16., color);
            right(ui, pos2(x1, r.center().y), &pct, 16., color);
            right(ui, r.right_center(), &value, 16., color);
            readout(ui, r, ("practice move", j), || {
                format!("{}. Frequency {pct}. From now {value}.", names[j])
            });
        }
        let tip = "Cost is the difference from the higher estimate. The solver can mix both moves. Small differences may change with more training.";
        let r = b.with_min_y(pt(293.).y).with_max_y(b.bottom() - 59.);
        paragraph(ui, r, tip, MUTED);
        readout(ui, r, "practice tip", || tip.into());
        let next = b.with_min_y(b.bottom() - 48.);
        if i + 1 < n {
            if button(ui, next, "Next hand", Some(MINT)) || key(ui, Key::N) {
                self.cursor += 1;
                ui.ctx().request_discard("Deal the next hand");
            }
        } else {
            if button(
                ui,
                next.with_max_x(next.center().x - 6.),
                "Repeat this set",
                Some(BLUE),
            ) || key(ui, Key::R)
            {
                *self = Self::new(d, self.round);
                ui.ctx().request_discard("Repeat the same set");
            }
            if button(
                ui,
                next.with_min_x(next.center().x + 6.),
                "New hands",
                Some(MINT),
            ) || key(ui, Key::N)
            {
                *self = Self::new(d, self.round.wrapping_add(1));
                ui.ctx().request_discard("Deal another set");
            }
        }
        false
    }
}
