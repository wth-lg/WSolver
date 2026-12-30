//! Compare the update rules on matched draws. Keep one working tree at
//! a time and copy out only the fitted test and the small frequency table.
use super::super::super::SHORT;
use super::{FULL, Sampling, Screen, Study, bb, combo_index, grouped, name, rate};
use crate::desktop::paint::*;
use chop_solver::equity::COMBOS;
use eframe::egui::*;
use std::sync::{Arc, atomic::AtomicBool};
use wsolver::table::sampled::six::{
    Rule::{self, *},
    flop::Test,
};

const METHODS: [Rule; 6] = [Linear, Classic, Plus, LinearPlus, Discount, DiscountPlus];

struct Row {
    rule: Rule,
    mix: Vec<Option<f64>>,
    test: Test,
    seat: usize,
}

fn compare(study: &Study, bet: u32, stop: &AtomicBool) -> Result<Vec<Row>, String> {
    let f = study.plan().start();
    let plan = Arc::new(f.plan(&[bet], &[])?);
    let mut rows = Vec::with_capacity(METHODS.len());
    for rule in METHODS {
        let other;
        let x = if rule == study.rule() {
            study
        } else {
            other = plan
                .clone()
                .train(study.options(), rule, Sampling::Balanced, stop)?
                .ok_or("Comparison stopped.")?;
            &other
        };
        let test = x.test_replies(stop)?.ok_or("Comparison stopped.")?;
        let seat = (0..6)
            .filter(|&s| f.live_mask() & (1 << s) != 0)
            .max_by(|&a, &b| {
                test.seats[a]
                    .gain
                    .ticks
                    .total_cmp(&test.seats[b].gain.ticks)
            })
            .unwrap();
        let mix = (0..COMBOS)
            .map(|id| {
                x.hand(0, id as u16)
                    .filter(|r| r.coverage.counterfactual > 0)
                    .map(|r| r.strategy()[1])
            })
            .collect();
        rows.push(Row {
            rule,
            mix,
            test,
            seat,
        });
    }
    Ok(rows)
}

#[derive(Default)]
pub(super) struct Panel {
    runs: Screen<Vec<Row>>,
    pub(super) active: bool,
    pub(super) apply: Option<Rule>,
    pub(super) failure: Option<String>,
    selected: usize,
    bet: u32,
}
impl Drop for Panel {
    fn drop(&mut self) {
        self.runs.stop();
    }
}
impl Panel {
    pub(super) fn open(&mut self, study: &Arc<Study>, bet: u32) {
        self.active = true;
        self.failure = None;
        self.bet = bet;
        if !matches!(self.runs, Screen::Ready(_)) {
            self.selected = METHODS.iter().position(|r| *r == study.rule()).unwrap();
            let model = study.clone();
            self.runs = Screen::launch(move |stop| compare(&model, bet, stop));
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        row: Rect,
        area: Rect,
        board: &[u8],
        hand: [u8; 2],
        study: &Study,
    ) -> bool {
        if !self.active {
            return false;
        }
        if self.runs.running(
            ui,
            row,
            area,
            "Comparing six methods…",
            "Training and testing each rule using the same deals",
        ) {
            return true;
        }
        if button(ui, row.with_min_x(row.right() - 136.), "Back to hand", None) {
            self.active = false;
            ui.ctx().request_discard("Back to the original method");
            return true;
        }
        let title = format!(
            "Compare six   ·   {} bb pot   ·   Bet {} bb",
            bb(study.plan().start().pot() as u32),
            bb(self.bet)
        );
        heading(ui, row.left_center(), &title, 18., TEXT);
        readout(ui, row.with_max_x(row.left() + 462.), "six methods", || {
            title.clone()
        });
        match &self.runs {
            Screen::Ready(rows) => {
                let a = area.with_max_x(area.left() + area.width() * 0.585);
                let b = area.with_min_x(a.right() + 12.);
                list(ui, a, rows, &mut self.selected, hand);
                let pick = &rows[self.selected];
                let scope = "A smaller gain means the fitted change helped less on this test. The replies can miss better moves. SE measures test noise only.";
                detail(
                    ui,
                    b,
                    pick,
                    board,
                    hand,
                    self.failure.as_deref().unwrap_or(scope),
                );
                let same = pick.rule == study.rule();
                let label = if same {
                    "View current hand".into()
                } else {
                    format!("Use {}", name(pick.rule))
                };
                if button(
                    ui,
                    b.shrink(19.).with_min_y(b.bottom() - 63.),
                    &label,
                    Some(MINT),
                ) {
                    self.failure = None;
                    if same {
                        self.active = false;
                        ui.ctx().request_discard("View current training");
                    } else {
                        self.apply = Some(pick.rule);
                    }
                }
            }
            Screen::Error(error) => {
                panel(ui, area);
                paragraph(ui, area.shrink(23.), error, CORAL);
                readout(ui, area, "comparison failed", || error.clone());
            }
            _ => {}
        }
        true
    }
}

fn list(ui: &Ui, r: Rect, rows: &[Row], selected: &mut usize, hand: [u8; 2]) {
    panel(ui, r);
    let b = r.shrink(18.);
    let id = combo_index(hand[0], hand[1]);
    let at = |x: f32, y: f32| b.min + vec2(x * b.width(), y);
    let pitch = ((b.height() - 142.) / 6.).min(81.);
    let cols = [0.44, 0.61, 0.805, 0.97];
    let title = "How much can one player gain?";
    heading(ui, at(0., 13.), title, 20., TEXT);
    label(ui, at(0.02, 54.), "Method", 14., MUTED);
    for (x, k) in cols.into_iter().zip(["Bet", "Seat", "Gain (bb)", "± SE"]) {
        right(ui, at(x, 54.), k, 14., MUTED);
    }
    readout(ui, b.with_max_y(b.top() + 67.), "six header", || {
        title.into()
    });
    for (i, row) in rows.iter().enumerate() {
        let y = 70. + (i as f32 + 0.5) * pitch;
        let box_ = rect(
            b.left(),
            b.top() + y - pitch / 2. + 3.,
            b.width(),
            pitch - 6.,
        );
        let active = *selected == i;
        let resp = keyed_button(ui, box_, "", active.then_some(BLUE), ("see method", i));
        let change = &row.test.seats[row.seat].gain;
        let freq = row.mix[id].map_or("—".into(), rate);
        let seat = SHORT[row.seat];
        let gain = format!("{:+.3}", change.ticks / 2.);
        let error = change
            .standard_error
            .map_or("—".into(), |v| format!("{:.3}", v / 2.));
        let method = name(row.rule);
        let ink = if active { INK } else { TEXT };
        heading(ui, at(0.02, y), method, 15., ink);
        for (x, value) in cols.into_iter().zip([&freq, seat, &gain, &error]) {
            right(ui, at(x, y), value, 15., ink);
        }
        resp.widget_info(|| {
            WidgetInfo::selected(
                Role::RadioButton,
                true,
                active,
                format!("{method}. Bet {freq}. {seat} gain {gain} bb. Standard error {error}."),
            )
        });
        ui.ctx()
            .accesskit_node_builder(resp.id, |a| a.set_selected(active));
        if resp.clicked() {
            *selected = i;
            ui.ctx().request_discard("Read the selected method");
        }
    }
    let hint = "Bet is for the two cards shown. Gain is the largest measured change across active seats, over their full ranges.";
    let below = b.with_min_y(at(0., 6. * pitch + 78.).y);
    paragraph(ui, below, hint, MUTED);
    readout(ui, below, "what to compare", || hint.into());
}

fn detail(ui: &Ui, r: Rect, data: &Row, board: &[u8], hand: [u8; 2], scope: &str) {
    panel(ui, r);
    let b = r.shrink(19.);
    let at = |y| b.min + vec2(0., y);
    for (i, c) in hand.into_iter().chain(board.iter().copied()).enumerate() {
        let x = b.left() + i as f32 * 50. + if i > 1 { 19. } else { 0. };
        card(ui, rect(x, b.top(), 45., 63.), c);
    }
    let rule = name(data.rule);
    let t = &data.test;
    let seat = &t.seats[data.seat];
    let title = format!("{}   ·   {:+.3} bb", FULL[data.seat], seat.gain.ticks / 2.);
    heading(ui, at(98.), rule, 21., TEXT);
    label(ui, at(130.), &title, 17., MINT);
    let note = format!(
        "{} fresh deals. On {} of them this player could need the original move because a reply was missing.",
        grouped(u64::from(t.test.accepted)),
        grouped(u64::from(seat.kept))
    );
    paragraph(ui, b.with_min_y(at(157.).y), &note, TEXT);
    let warning = if t.fallback > 0 {
        format!(
            "{} deals used a fallback in the original play.",
            grouped(u64::from(t.fallback))
        )
    } else {
        "Every original move had training data on these deals.".into()
    };
    paragraph(
        ui,
        b.with_min_y(at(241.).y),
        &warning,
        if t.fallback > 0 { GOLD } else { MUTED },
    );
    paragraph(ui, b.with_min_y(at(307.).y), scope, MUTED);
    readout(ui, b, "compared method", || {
        format!(
            "{} on {}. {rule}. {title}. {note} {warning} {scope}",
            card_names(&hand),
            card_names(board)
        )
    });
}
