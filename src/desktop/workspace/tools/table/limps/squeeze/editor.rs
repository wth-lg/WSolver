//! Draft sizes stay separate until the updated game finishes training.
use super::super::{FULL, Lesson, Rule, Screen, bb, class, methods, train};
use crate::desktop::{fields::named_input, paint::*};
use eframe::egui::*;
use wsolver::table::{
    Action,
    sampled::six::{ThreeBet, raise_to_ticks},
};

type Study = Lesson<ThreeBet>;

pub(super) struct Editor {
    fields: [String; 4],
    pub pending: Screen<Study>,
}
impl Drop for Editor {
    fn drop(&mut self) {
        self.pending.stop();
    }
}

fn parse(fields: &[String]) -> Result<Vec<u32>, String> {
    let a = raise_to_ticks(&fields[0])?;
    if fields[1].trim().is_empty() {
        return Ok(vec![a]);
    }
    let b = raise_to_ticks(&fields[1])?;
    if b <= a {
        return Err("Put the smaller amount first. Leave the second blank to use one size.".into());
    }
    Ok(vec![a, b])
}

impl Editor {
    pub fn new(t: ThreeBet) -> Self {
        let mut opens = t.opens().map(bb);
        let mut overs = t.reraises().map(bb);
        Self {
            fields: [
                opens.next().unwrap(),
                opens.next().unwrap_or_default(),
                overs.next().unwrap(),
                overs.next().unwrap_or_default(),
            ],
            pending: Screen::First,
        }
    }

    fn game(&self) -> Result<ThreeBet, String> {
        let opens = parse(&self.fields[..2]).map_err(|e| format!("Check opening sizes. {e}"))?;
        let overs = parse(&self.fields[2..]).map_err(|e| format!("Check the 3-bets. {e}"))?;
        ThreeBet::new(&opens, &overs)
    }

    fn edit(&mut self, ui: &mut Ui, b: Rect, replacing: bool) {
        let at = |y| b.min + vec2(0., y);
        heading(ui, at(9.), "SIX SEATS   ·   100 BB EACH", 13., MINT);
        heading(ui, at(44.), "Build a 3-bet pot", 23., TEXT);
        let help = "Enter totals in big blinds, including chips already in. Use steps of 0.5. The second size in each row is optional.";
        paragraph(ui, b.with_min_y(at(75.).y), help, MUTED);
        readout(ui, b.with_max_y(at(127.).y), "totals", || {
            format!("Build a 3-bet pot with six seats and 100 big blinds each. {help}")
        });
        let w = (b.width() - 16.) / 3.;
        for (i, (name, values)) in [
            ("2.5 to 10", ["2.5", "", "10", ""]),
            ("9 or 12 bb", ["2.5", "", "9", "12"]),
            ("Two of each", ["2.5", "5", "9", "12"]),
        ]
        .into_iter()
        .enumerate()
        {
            let r = rect(b.left() + i as f32 * (w + 8.), at(139.).y, w, 38.);
            if button(ui, r, name, (self.fields == values).then_some(BLUE)) {
                self.fields = values.map(str::to_owned);
                ui.ctx().request_discard("Apply preset totals");
            }
        }
        let w = (b.width() - 12.) / 2.;
        for (i, title) in [
            "Open (bb)",
            "Second open (bb)",
            "3-bet (bb)",
            "Second 3-bet (bb)",
        ]
        .into_iter()
        .enumerate()
        {
            let r = rect(
                b.left() + (i % 2) as f32 * (w + 12.),
                at(221. + (i / 2) as f32 * 86.).y,
                w,
                40.,
            );
            heading(ui, r.min - vec2(0., 16.), title, 15., TEXT);
            let value = &mut self.fields[i];
            let clear = i % 2 == 1 && !value.is_empty();
            let input = if i % 2 == 1 {
                r.with_max_x(r.right() - 70.)
            } else {
                r
            };
            if named_input(ui, input, title, title, value, false) {
                ui.ctx().request_discard("Refresh 3-bet prices");
            }
            if clear {
                let click = keyed_button(
                    ui,
                    r.with_min_x(r.right() - 64.),
                    "Clear",
                    None,
                    ("clear", i),
                );
                click.widget_info(|| {
                    WidgetInfo::labeled(
                        Role::Button,
                        true,
                        if i == 1 {
                            "Clear second open"
                        } else {
                            "Clear second 3-bet"
                        },
                    )
                });
                if click.clicked() {
                    value.clear();
                    ui.ctx().request_discard("Clear second amount");
                }
            }
        }
        let hint = match &self.pending {
            Screen::Error(e) => e.as_str(),
            _ if !replacing => {
                "After an opening raise, players can call, fold or 3-bet. No limps, 4-bets, rake or postflop bets."
            }
            _ => {
                "Training replaces this 3-bet study and its extra training. Go back to keep it. No limps, 4-bets, rake or postflop bets."
            }
        };
        let area = b.with_min_y(b.bottom() - 72.);
        paragraph(
            ui,
            area,
            hint,
            if matches!(self.pending, Screen::Error(_)) {
                GOLD
            } else {
                MUTED
            },
        );
        readout(ui, area, "study changes", || hint.into());
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        area: Rect,
        gap: f32,
        old: Option<&Study>,
    ) -> bool {
        heading(ui, row.left_center(), "Opening and 3-bet sizes", 20., TEXT);
        if button(ui, row.with_min_x(row.right() - 144.), "Go back", None)
            || ui.is_enabled()
                && ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            return true;
        }
        let left = area.with_max_x(area.center().x - gap * 0.5);
        let right = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        self.edit(ui, left.shrink(22.), old.is_some());
        let b = right.shrink(22.);
        match self.game() {
            Err(e) => {
                heading(ui, b.min + vec2(0., 12.), "CHECK YOUR SIZES", 13., GOLD);
                paragraph(ui, b.with_min_y(b.top() + 46.), &e, TEXT);
                let help = "The 3-bet must cover the last increase. A raise from 1 to 5 bb adds 4 bb, so the minimum is 9 bb. If there is too little left, you can still go all-in for 100 bb.";
                paragraph(ui, b.with_min_y(b.top() + 151.), help, MUTED);
                readout(ui, b, "correction", || format!("{e} {help}"));
            }
            Ok(t) => {
                preview(ui, b, t, old);
                if button(
                    ui,
                    b.with_min_y(b.bottom() - 46.),
                    "Train with sizes",
                    Some(MINT),
                ) {
                    self.pending = train(t, old);
                    ui.ctx().request_discard("Train with new 3-bet sizes");
                }
            }
        }
        false
    }
}

fn preview(ui: &Ui, b: Rect, t: ThreeBet, old: Option<&Study>) {
    let at = |y| b.min + vec2(0., y);
    let o = t.options();
    let rule = old.map_or(Rule::Linear, |p| p.profile.rule());
    let count = methods::grouped(u64::from(o.batches) * o.batch_size as u64);
    let plan = format!("{}   ·   {count} training deals", methods::name(rule));
    heading(ui, at(9.), "BLIND CREDIT   /   BB", 13., MINT);
    heading(ui, at(44.), "What do you add?", 23., TEXT);
    let mut speech = String::new();
    for (i, open) in t.opens().enumerate() {
        let tile = Rect::from_min_size(at(76. + i as f32 * 107.), vec2(b.width(), 99.));
        ui.painter().rect_filled(tile, 10, WELL);
        let call = format!(
            "Open to {}   ·   Big blind calls {} more",
            bb(open),
            bb(open - 2)
        );
        heading(ui, tile.min + vec2(14., 19.), &call, 16., MINT);
        speech.push_str(&format!("{call}. "));
        for (j, raise) in t.reraises().enumerate() {
            let cost = format!(
                "3-bet to {}   ·   BB adds {}   ·   Opener calls {}",
                bb(raise),
                bb(raise - 2),
                bb(raise - open)
            );
            label(
                ui,
                tile.min + vec2(14., 50. + j as f32 * 27.),
                &cost,
                15.,
                TEXT,
            );
            speech.push_str(&format!("{cost}. "));
        }
    }
    let msg = if let Some(p) = old {
        let h = class(p.hand);
        if let Some(i) = t.removed(&p.line) {
            let (seat, Action::RaiseTo(amount)) = p.line[i] else {
                unreachable!()
            };
            format!(
                "Keep {h}. {} acts again because the raise to {} bb is gone.",
                FULL[seat],
                bb(amount)
            )
        } else {
            format!("Keep {h} and every move so far.")
        }
    } else {
        "Start in the big blind with KQo. Shortcuts use the first size in each row.".into()
    };
    heading(ui, at(308.), &plan, 16., TEXT);
    paragraph(ui, b.with_min_y(at(334.).y), &msg, MUTED);
    readout(
        ui,
        b.with_max_y(b.bottom() - 48.),
        "incremental cost",
        || format!("Big blinds. {speech}{plan}. {msg}"),
    );
}
