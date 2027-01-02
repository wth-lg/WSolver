mod earlier;
use super::report::number;
use super::{Options, Rule, Schedule, Spot, key};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::external::{Plan, Refit};

#[derive(Clone, Copy)]
pub(super) struct Choices {
    rule: Rule,
    batches: Option<u32>,
    threads: usize,
    memory: usize,
    start: earlier::Setup,
    editing: Option<earlier::Setup>,
}

impl Default for Choices {
    fn default() -> Self {
        Self {
            rule: Rule::Linear,
            batches: None,
            threads: 8,
            memory: 640,
            start: earlier::Setup::default(),
            editing: None,
        }
    }
}

pub(super) fn name(rule: Rule) -> &'static str {
    match rule {
        Rule::Linear => "Linear CFR",
        Rule::Discount => "DCFR",
        Rule::Classic => "Classic CFR",
        Rule::Plus => "CFR+",
        Rule::DiscountPlus => "DCFR+",
        Rule::LinearPlus => "Linear CFR+",
    }
}
pub(super) fn explanation(r: Rule) -> &'static str {
    match r {
        Rule::Linear => {
            "Later batches count more. This rule performed well in our local tests of replies to earlier bets."
        }
        Rule::Discount => {
            "Older regrets count less. Positive and negative regrets fade at different rates."
        }
        Rule::Classic => {
            "Every batch counts equally. Early decisions can affect the average for longer."
        }
        Rule::Plus => {
            "Set negative regrets to zero after each batch. Later strategies count more in the average."
        }
        Rule::DiscountPlus => {
            "Clip negative regrets, discount older positive regrets and put much more weight on recent strategies."
        }
        Rule::LinearPlus => {
            "Weight later batches more and clip negative regrets after each update."
        }
    }
}

fn select<T: Copy + PartialEq>(
    ui: &Ui,
    r: Rect,
    values: &[T],
    value: &mut T,
    cols: usize,
    display: impl Fn(T) -> String,
) {
    let w = (r.width() + 7.) / cols as f32;
    for (i, &v) in values.iter().enumerate() {
        let b = rect(
            r.left() + w * (i % cols) as f32,
            r.top() + 44. * (i / cols) as f32,
            w - 7.,
            36.,
        );
        if button(ui, b, &display(v), (*value == v).then_some(MINT)) {
            *value = v;
        }
    }
}

impl Choices {
    pub(super) fn loaded(s: Schedule) -> Result<Self, String> {
        let o = s.opening;
        if o.seed != Options::default().seed
            || o.start != 0
            || o.batch_size != 1024
            || !matches!(o.threads, 1 | 2 | 4 | 8 | 16)
            || !matches!(o.max_memory_mb, 256 | 640 | 1024 | 2048 | 4096 | 8192)
            || !matches!(o.batches, 16 | 64 | 256 | 1024)
            || !matches!(s.reply_batches, 64 | 256 | 1024 | 4096)
        {
            return Err(
                "Use a setup with the batch, memory and worker choices available in Solve options."
                    .into(),
            );
        }
        Ok(Self {
            rule: s.reply_rule,
            batches: Some(s.reply_batches),
            threads: o.threads,
            memory: o.max_memory_mb,
            start: earlier::Setup {
                rule: Some(o.rule),
                batches: o.batches,
                refit: s.refit,
            },
            editing: None,
        })
    }

    fn automatic(self, spot: &Spot) -> u32 {
        if !spot.line.is_empty() {
            return 256;
        }
        let seats = spot.game.stacks.len();
        let menus = &spot.game.raises;
        // Separate one round of raises from games with several sizes
        // at each level. This is a starting budget, never a precision test.
        if menus.len() <= 1 {
            return if seats <= 6 {
                4096
            } else if self.memory >= 640 {
                1024
            } else {
                256
            };
        }
        let simple = menus.len() <= 4
            && menus
                .iter()
                .all(|m| m.to.len() + usize::from(m.all_in) <= 1);
        if seats == 2 && menus.len() <= 4 {
            return 4096;
        }
        if simple {
            return if (seats <= 6 && self.memory >= 640) || self.memory >= 2048 {
                1024
            } else if seats <= 6 || self.memory >= 640 {
                256
            } else {
                64
            };
        }
        if seats <= 6 && self.memory >= 2048 && menus.len() <= 4 {
            return 1024;
        }
        if self.memory >= 640 && menus.len() <= 4 {
            256
        } else {
            64
        }
    }

    pub(super) fn schedule(self, spot: &Spot) -> Schedule {
        Schedule {
            opening: Options {
                rule: self.start.rule.unwrap_or(self.rule),
                threads: self.threads,
                max_memory_mb: self.memory,
                batches: self.start.batches,
                ..Options::default()
            },
            refit: self.start.refit,
            reply_rule: self.rule,
            reply_batches: self.batches.unwrap_or_else(|| self.automatic(spot)),
        }
    }

    fn work(self, steps: usize, deals: u64, batch: usize) -> String {
        if steps == 0 {
            return format!("{} training deals", number(deals));
        }
        let per = u64::from(self.start.batches) * batch as u64;
        let least = deals + per;
        let most = deals + per * steps as u64;
        match self.start.refit {
            Refit::Never => format!("{} training deals in all", number(least)),
            Refit::Thin if least != most => {
                format!("{} to {} training deals", number(least), number(most))
            }
            _ => format!("{} training deals in all", number(most)),
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, head: Rect, b: Rect, spot: &Spot) -> Option<bool> {
        if let Some(page) = &mut self.editing {
            if let Some(keep) = page.show(ui, head, b, spot, self.rule) {
                if keep {
                    self.start = *page;
                }
                self.editing = None;
                ui.ctx().request_discard("Finish earlier play options");
            }
            return None;
        }
        if !spot.line.is_empty()
            && (button(
                ui,
                rect(head.right() - 634., head.top(), 155., 36.),
                "Earlier play",
                None,
            ) || key(ui, Key::E))
        {
            self.editing = Some(self.start);
            ui.ctx().request_discard("Change earlier play");
            return None;
        }
        heading(ui, head.left_center(), "Solve options", 20., TEXT);
        if button(
            ui,
            rect(head.right() - 470., head.top(), 148., 36.),
            "Reset defaults",
            None,
        ) {
            *self = Self::default();
        }
        if button(
            ui,
            rect(head.right() - 313., head.top(), 140., 36.),
            "Cancel",
            None,
        ) || key(ui, Key::Escape)
        {
            return Some(false);
        }
        let x = b.left() + b.width() * 0.545;
        let left = b.with_max_x(x - 6.);
        let side = b.with_min_x(x + 6.);
        panel(ui, left);
        panel(ui, side);
        let r = left.shrink(20.);
        let at = |y| r.min + vec2(0., y);
        let line = |y| r.with_min_y(r.top() + y);
        heading(ui, at(11.), "How to update the strategy", 18., TEXT);
        select(
            ui,
            line(38.),
            &[
                Rule::Linear,
                Rule::Discount,
                Rule::Classic,
                Rule::Plus,
                Rule::DiscountPlus,
                Rule::LinearPlus,
            ],
            &mut self.rule,
            3,
            |v| name(v).into(),
        );
        let help = explanation(self.rule);
        paragraph(ui, line(133.).with_max_y(r.top() + 205.), help, MUTED);
        heading(ui, at(222.), "Batches for this decision", 17., TEXT);
        select(
            ui,
            line(247.),
            &[None, Some(64), Some(256), Some(1024), Some(4096)],
            &mut self.batches,
            5,
            |x| x.map_or("Auto".into(), |x| x.to_string()),
        );
        heading(ui, at(321.), "Workers on this Mac", 17., TEXT);
        select(
            ui,
            line(345.),
            &[1, 2, 4, 8, 16],
            &mut self.threads,
            5,
            |n| format!("{n}×"),
        );
        let tip = "A batch samples 1,024 deals. Training uses up to eight lanes. Pricing can use all selected workers.";
        paragraph(ui, line(401.), tip, MUTED);
        readout(ui, r, "update rule", || {
            format!("{}. {help} {tip}", name(self.rule))
        });
        let r = side.shrink(20.);
        let at = |y| r.min + vec2(0., y);
        let line = |y| r.with_min_y(r.top() + y);
        heading(ui, at(11.), "Training memory limit", 18., TEXT);
        select(
            ui,
            line(38.),
            &[256, 640, 1024, 2048, 4096, 8192],
            &mut self.memory,
            3,
            |n| {
                if n >= 4096 {
                    format!("{} GiB", n / 1024)
                } else {
                    format!("{n} MiB")
                }
            },
        );
        let cap = "This covers training buffers and worker stacks. Leave room for the app. More raise sizes can fill the limit sooner.";
        paragraph(ui, line(131.).with_max_y(r.top() + 204.), cap, MUTED);
        let schedule = self.schedule(spot);
        let opts = Options {
            rule: schedule.reply_rule,
            batches: schedule.reply_batches,
            ..schedule.opening
        };
        let plan = Plan::new(&spot.game, opts);
        let summary = format!(
            "{}   ·   {} batches   ·   {} worker{}",
            name(opts.rule),
            opts.batches,
            opts.threads,
            if opts.threads == 1 { "" } else { "s" }
        );
        let span = plan.as_ref().map_or_else(
            |_| "Training budget".into(),
            |p| self.work(spot.line.len(), p.deals, opts.batch_size),
        );
        heading(ui, at(217.), &span, 17., TEXT);
        label(ui, at(251.), &summary, 15., MINT);
        let previous = if spot.line.is_empty() {
            if self.batches.is_none() {
                "This is the first move. Auto uses player count, raise sizes and memory. Use 64 for a fast preview.".into()
            } else if schedule.reply_batches == 64 {
                "This is the first move. A short preview can miss later replies. Try Auto before relying on these prices.".into()
            } else {
                "This is the first move. Each player starts with random hole cards.".into()
            }
        } else {
            self.start.summary()
        };
        let info = match &plan {
            Ok(p) => format!("{} sample deals at this decision. {previous}", p.deals),
            Err(e) => e.clone(),
        };
        paragraph(ui, line(278.).with_max_y(r.top() + 385.), &info, TEXT);
        let note = "Sampling cannot certify an equilibrium here. All players check to showdown after preflop.";
        paragraph(ui, line(398.), note, GOLD);
        readout(ui, r, "preflop budget", || {
            format!(
                "{} MiB. {cap} {span}. {summary}. {info} {note}",
                self.memory
            )
        });
        if plan.is_ok()
            && (button(
                ui,
                head.with_min_x(head.right() - 164.),
                "Apply options",
                Some(MINT),
            ) || key(ui, Key::Enter))
        {
            return Some(true);
        }
        None
    }
}
