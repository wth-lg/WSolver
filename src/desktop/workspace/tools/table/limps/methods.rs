//! Compare update rules with the same deals and retain the current line.
use super::{EXAMPLE, Opening, Profile, SHORT, Screen, game};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
};
use wsolver::table::sampled::{
    evaluate::{Options, Seat},
    six::Rule::{self, *},
};

const METHODS: [Rule; 6] = [Linear, Classic, Plus, LinearPlus, Discount, DiscountPlus];
const CHECK: Options = Options {
    fit: 524_288,
    test: 131_072,
    threads: 8,
    max_memory_mb: 128,
};

pub(super) fn name(rule: Rule) -> &'static str {
    match rule {
        Linear => "Linear CFR",
        Classic => "Classic CFR",
        Plus => "CFR+",
        LinearPlus => "Linear CFR+",
        Discount => "DCFR",
        DiscountPlus => "DCFR+",
    }
}

struct ResultRow {
    profile: Arc<Profile>,
    seats: [Seat; 6],
}

fn compare(
    current: Arc<Profile>,
    progress: Arc<AtomicUsize>,
    cancel: &AtomicBool,
) -> Result<Vec<ResultRow>, String> {
    let mut rows = Vec::new();
    for (i, rule) in METHODS.into_iter().enumerate() {
        progress.store(i, Ordering::Relaxed);
        let profile = if current.rule() == rule {
            current.clone()
        } else {
            Arc::new(
                Opening::new(&game())?
                    .train_rule(EXAMPLE, rule, cancel)?
                    .ok_or("Training stopped.")?,
            )
        };
        let seats = profile
            .evaluate(CHECK, cancel)?
            .ok_or("Comparison stopped.")?
            .seats;
        rows.push(ResultRow { profile, seats });
    }
    Ok(rows)
}

#[derive(Default)]
pub(super) struct Comparison {
    open: bool,
    selected: usize,
    progress: Arc<AtomicUsize>,
    screen: Screen<Vec<ResultRow>>,
}

impl Drop for Comparison {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

impl Comparison {
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        row: Rect,
        left: Rect,
        right: Rect,
        current: &mut Arc<Profile>,
    ) -> bool {
        if !self.open {
            if button(
                ui,
                rect(row.left() + 724., row.top(), 134., row.height()),
                "Compare CFR",
                None,
            ) {
                self.open = true;
                self.selected = METHODS.iter().position(|&x| x == current.rule()).unwrap();
                if !matches!(self.screen, Screen::Ready(_)) {
                    let p = current.clone();
                    self.progress.store(0, Ordering::Relaxed);
                    let next = self.progress.clone();
                    self.screen = Screen::launch(move |stop| compare(p, next, stop));
                }
                ui.ctx().request_discard("Compare six training rules");
                return true;
            }
            return false;
        }
        let i = self.progress.load(Ordering::Relaxed);
        if self.screen.running(
            ui,
            row,
            left.union(right),
            "Comparing six CFR methods…",
            &format!(
                "Comparing the same deals   ·   {}   ·   Method {} of 6",
                name(METHODS[i]),
                i + 1
            ),
        ) {
            pending(ui, left.union(right), i);
            return true;
        }
        heading(ui, row.left_center(), "Compare CFR", 21., TEXT);
        let setup = "Same 491,520 training deals   ·   120 updates   ·   Seed 42";
        let top = row
            .with_min_x(row.left() + 184.)
            .with_max_x(row.right() - 156.);
        label(ui, top.left_center(), setup, 15., MUTED);
        readout(ui, top, "setup", || setup.into());
        if button(ui, row.with_min_x(row.right() - 144.), "Back to pot", None)
            || (ui.is_enabled()
                && ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            self.open = false;
            ui.ctx().request_discard("Return to six-seat pot");
            return true;
        }
        match &self.screen {
            Screen::Ready(results) => {
                pick(ui, left, results, &mut self.selected);
                let selected = &results[self.selected];
                if details(ui, right, selected, current.rule()) {
                    *current = selected.profile.clone();
                    self.open = false;
                    ui.ctx().request_discard("Open selected strategy");
                }
            }
            Screen::Error(e) => {
                panel(ui, left.union(right));
                let msg = if e.starts_with("Stopped.") {
                    "Comparison stopped. Your original strategy is unchanged. Go back to the pot to try again.".to_owned()
                } else {
                    format!("{e} Your original strategy is unchanged.")
                };
                paragraph(ui, left.shrink(20.), &msg, GOLD);
                readout(ui, left, "methods stopped", || msg.clone());
            }
            _ => {}
        }
        true
    }
}

fn pending(ui: &Ui, area: Rect, i: usize) {
    let b = area.shrink(22.);
    let list = b.with_min_y(b.top() + 80.);
    let step = (list.height() / 6.).min(76.);
    let mut text = String::new();
    for (k, rule) in METHODS.into_iter().enumerate() {
        let r = rect(
            list.left(),
            list.top() + k as f32 * step,
            list.width(),
            step - 8.,
        );
        let (state, ink) = if k < i {
            ("Done", MINT)
        } else if k == i {
            ("Testing", GOLD)
        } else {
            ("Waiting", MUTED)
        };
        let tip = match rule {
            Linear => "Later deals count more.",
            Classic => "All batches have equal weight.",
            Plus => "Reset negative regrets after each batch.",
            LinearPlus => "Combine linear weighting with resets.",
            Discount => "Reduce the weight of earlier regrets.",
            DiscountPlus => "Discount, reset and favor recent strategies.",
        };
        ui.painter()
            .rect_filled(r, 9, if k == i { rgb(41, 40, 40) } else { WELL });
        ui.painter().rect_filled(
            rect(r.left() + 2., r.top() + 7., 4., r.height() - 14.),
            2,
            ink,
        );
        heading(ui, r.left_center() + vec2(22., 0.), name(rule), 16., TEXT);
        label(
            ui,
            r.left_center() + vec2(210., 0.),
            tip,
            15.,
            if k == i { TEXT } else { MUTED },
        );
        right(ui, r.right_center() - vec2(19., 0.), state, 15., ink);
        text += &format!("{} {state}. {tip} ", name(rule));
    }
    readout(ui, area, "comparison progress", || text.clone());
}

fn pick(ui: &Ui, r: Rect, rows: &[ResultRow], selected: &mut usize) {
    panel(ui, r);
    let b = r.shrink(19.);
    heading(
        ui,
        b.min + vec2(0., 14.),
        "How much can one seat gain?",
        20.,
        TEXT,
    );
    let purpose = "Fit an alternative on 524,288 deals. Test one seat at a time on 131,072 new deals. Others keep their strategies.";
    let lead = b.with_min_y(b.top() + 38.).with_max_y(b.top() + 91.);
    paragraph(ui, lead, purpose, MUTED);
    readout(ui, lead, "aim", || purpose.into());
    let point = |t: f32, y: f32| b.min + vec2(t * b.width() - 12., y);
    heading(ui, b.min + vec2(10., 108.), "Method", 14., MUTED);
    right(ui, point(0.70, 108.), "Mean gain", 14., MUTED);
    right(ui, point(1., 108.), "Largest", 14., MUTED);
    let step = ((b.height() - 183.) / 6.).min(73.);
    for (i, row) in rows.iter().enumerate() {
        let gains = row.seats.each_ref().map(|s| (s.change.ticks / 2.).max(0.));
        let mean = gains.iter().sum::<f64>() / 6.;
        let peak = gains.into_iter().fold(0., f64::max);
        let card = rect(
            b.left(),
            b.top() + 126. + step * i as f32,
            b.width(),
            step - 6.,
        );
        let response = hit(ui, card, ("rule", i));
        let active = *selected == i;
        let label = name(row.profile.rule());
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!(
                    "{label}   Mean gain {mean:.4} bb   Largest {peak:.4} bb{}",
                    if active { "   Selected" } else { "" }
                ),
            )
        });
        let bg = if active {
            rgb(21, 62, 63)
        } else if response.hovered() {
            LINE
        } else {
            WELL
        };
        ui.painter().rect_filled(card, 8, bg);
        outline(
            ui,
            card,
            8,
            if response.has_focus() {
                TEXT
            } else if active {
                MINT
            } else {
                LINE
            },
        );
        let y = card.center().y - b.top();
        heading(
            ui,
            card.left_center() + vec2(12., 0.),
            label,
            16.,
            if active { MINT } else { TEXT },
        );
        right(ui, point(0.70, y), format!("{mean:.4}"), 15., TEXT);
        right(ui, point(1., y), format!("{peak:.4}"), 15., TEXT);
        if response.clicked() {
            *selected = i;
            ui.ctx().request_discard("Inspect CFR method");
        }
    }
    let tip = "In bb per deal. Losses count as zero in this summary. Smaller gains mean the alternative found less room to improve.";
    let footer = b.with_min_y(b.bottom() - 48.);
    paragraph(ui, footer, tip, MUTED);
    readout(ui, footer, "summary", || tip.into());
}

fn signed(t: f64) -> String {
    if t.abs() < 0.0001 {
        "0.0000".to_owned()
    } else {
        format!("{:+.4}", t / 2.)
    }
}

fn details(ui: &Ui, r: Rect, row: &ResultRow, current: Rule) -> bool {
    panel(ui, r);
    let b = r.shrink(19.);
    let rule = row.profile.rule();
    let active = rule == current;
    let title = name(rule);
    heading(ui, b.min + vec2(0., 14.), title, 20., TEXT);
    right(
        ui,
        b.right_top() + vec2(0., 14.),
        if active { "In use" } else { "Preview" },
        14.,
        MINT,
    );
    let step = ((b.height() - 210.) / 6.).min(65.);
    let cell =
        |col: usize, y: f32| b.min + vec2([0., 0.343, 0.57, 0.79, 1.][col] * b.width() - 5., y);
    heading(ui, b.min + vec2(5., 58.), "Seat", 14., MUTED);
    for (i, label) in ["Original", "Changed", "Gain", "SE"]
        .into_iter()
        .enumerate()
    {
        right(ui, cell(i + 1, 58.), label, 14., MUTED);
    }
    let mut text = format!("{title} in big blinds per deal. ");
    for (i, s) in row.seats.iter().enumerate() {
        let y = 76. + step * (i as f32 + 0.5);
        let seat = SHORT[i];
        if i % 2 == 0 {
            ui.painter().rect_filled(
                rect(b.left(), b.top() + y - step * 0.5, b.width(), step),
                7,
                WELL,
            );
        }
        heading(ui, b.min + vec2(5., y), seat, 14., TEXT);
        let a = signed(s.baseline.ticks);
        let z = signed(s.deviation.ticks);
        let change = signed(s.change.ticks);
        let se = s
            .change
            .standard_error
            .map_or_else(|| "n/a".into(), |s| format!("{:.4}", s / 2.));
        text += &format!("{seat} original {a}, changed {z}, gain {change}, standard error {se}. ");
        for (j, v) in [&a, &z, &change, &se].into_iter().enumerate() {
            right(ui, cell(j + 1, y), v, 14., if j == 2 { MINT } else { TEXT });
        }
    }
    let note = "SE measures test noise in the gain. Training and fitting add uncertainty. This check can miss better moves and cannot prove equilibrium.";
    paragraph(ui, b.with_min_y(b.top() + 88. + step * 6.), note, MUTED);
    readout(ui, b.with_max_y(b.bottom() - 54.), "seats", || {
        format!("{text}{note}")
    });
    let use_it = if active {
        "Continue with this method".to_owned()
    } else {
        format!("Use {title} in this pot")
    };
    button(ui, b.with_min_y(b.bottom() - 44.), &use_it, Some(MINT))
}
