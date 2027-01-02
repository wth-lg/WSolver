use super::*;

use wsolver::{
    postflop::update::Predictive,
    table::external::{Rule, board::Algorithm},
};

#[derive(Default, Clone, Copy)]
pub(super) struct Budget {
    depth: Depth,
    pub method: Option<Algorithm>,
    pub choosing: bool,
    pub called_flop: bool,
    pub checked_four: bool,
    pub sizing: bool,
    pub sizes: sizes::Menu,
    pub resources: bool,
    pub limits: limits::Limits,
}

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Depth {
    Preview,
    #[default]
    Standard,
    Extended,
}

impl Budget {
    pub(super) fn loaded(
        r: &wsolver::table::external::board::RoundSetup,
        live: usize,
    ) -> Result<Self, String> {
        let c = r.config;
        let mut b = Self {
            sizes: sizes::Menu::loaded(&r.levels)?,
            method: Some(c.rule),
            limits: limits::Limits {
                threads: c.threads,
                mb: c.max_memory_mb,
            },
            ..Self::default()
        };
        if c.draws == 16
            && matches!(c.threads, 1 | 2 | 4 | 6 | 8 | 12 | 16)
            && matches!(
                c.max_memory_mb,
                8 | 32 | 64 | 128 | 256 | 512 | 1024 | 2048 | 4096 | 8192
            )
        {
            for depth in [Depth::Preview, Depth::Standard, Depth::Extended] {
                b.depth = depth;
                if b.counts(live).0 == c.batches {
                    return Ok(b);
                }
            }
        }
        Err("Use the batches and Mac limits available in Board options.".into())
    }

    pub(super) fn current(self, live: usize, stage: usize) -> Algorithm {
        self.method.unwrap_or_else(|| match (stage, live) {
            (4, 2) if self.counts(live).0 >= 1024 => {
                if self.called_flop {
                    Rule::Linear.into()
                } else {
                    Algorithm::Stock
                }
            }
            (4 | 5, 2) => Algorithm::Predictive(Predictive::Half),
            (4, 3) if self.counts(live).0 >= 256 => Rule::Linear.into(),
            (5, 3) if self.counts(live).0 >= 256 => Algorithm::Predictive(Predictive::Half),
            (4 | 5, 3) => Algorithm::Predictive(Predictive::PdcfrPlus),
            (5, 4) if self.checked_four && self.counts(live).0 == 128 => {
                Algorithm::Predictive(Predictive::Half)
            }
            _ => Rule::Linear.into(),
        })
    }

    pub(super) fn describe(self, live: usize, stage: usize) -> String {
        let title = method::name(self.current(live, stage));
        if self.method.is_some() {
            title.to_string()
        } else {
            format!("Auto · {title}")
        }
    }
    pub(super) fn counts(self, live: usize) -> (u32, u32) {
        let base = match live {
            0..=2 => 1024,
            3 => 256,
            4 => 128,
            5 => 64,
            _ => 32,
        };
        let batches = match self.depth {
            Depth::Preview => base / 8,
            Depth::Standard => base,
            Depth::Extended => base * 8,
        };
        (batches, (batches * 4).max(128))
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        head: Rect,
        area: Rect,
        live: usize,
        stage: usize,
        dealt: usize,
    ) -> Option<bool> {
        let full = stage == 5 && dealt == 2;
        let endings = if stage == 3 { 1176 } else { 48 };
        if self.choosing {
            self.select(ui, head, area, live, stage);
            return None;
        }
        if button(
            ui,
            rect(head.right() - 743., head.top(), 131., head.height()),
            "Bet sizes",
            None,
        ) {
            self.sizing = true;
            ui.ctx().request_discard("Choose board sizes");
        }
        if button(
            ui,
            rect(head.right() - 602., head.top(), 140., head.height()),
            "Mac limits",
            None,
        ) {
            self.resources = true;
            ui.ctx().request_discard("Plan board resources");
        }
        if button(
            ui,
            rect(head.right() - 452., head.top(), 152., head.height()),
            "CFR method",
            None,
        ) {
            self.choosing = true;
            ui.ctx().request_discard("Select method");
        }
        heading(ui, head.left_center(), "Board options", 19., TEXT);
        if button(
            ui,
            rect(head.right() - 291., head.top(), 118., head.height()),
            "Cancel",
            None,
        ) || key(ui, Key::Escape)
        {
            return Some(false);
        }
        if button(
            ui,
            head.with_min_x(head.right() - 162.),
            "Apply options",
            Some(MINT),
        ) {
            return Some(true);
        }
        let panel_box = area.with_max_y(area.top() + 220.);
        panel(ui, panel_box);
        let b = panel_box.shrink(21.);
        heading(
            ui,
            b.min + vec2(0., 10.),
            "How much work should this Mac do?",
            18.,
            TEXT,
        );
        let w = (b.width() + 10.) / 3.;
        for (i, (value, title, description)) in [
            (Depth::Preview, "Quick preview", "Try out a board"),
            (Depth::Standard, "Standard", "Study one decision"),
            (Depth::Extended, "Extended", "Revisit a close result"),
        ]
        .into_iter()
        .enumerate()
        {
            let x = b.left() + w * i as f32;
            let center = rect(x, b.top() + 44., w - 10., 44.);
            let (n, price) = Self {
                depth: value,
                ..*self
            }
            .counts(live);
            if button(ui, center, title, (self.depth == value).then_some(MINT)) {
                self.depth = value;
                ui.ctx().request_discard("Update counts");
            }
            let text = if full {
                format!("{n} batches    ·    Full river")
            } else if dealt == 2 {
                format!("{n} batches    ·    Full pricing")
            } else {
                format!("{n} batches    ·    {price} pricing draws")
            };
            label(
                ui,
                center.left_bottom() + vec2(1., 27.),
                description,
                15.,
                TEXT,
            );
            label(ui, center.left_bottom() + vec2(1., 56.), &text, 14., MUTED);
            readout(
                ui,
                center.translate(vec2(0., 44.)),
                ("study depth", i),
                || {
                    format!(
                        "{title}. {description}. {text}. Selected {}.",
                        self.depth == value
                    )
                },
            );
        }
        let bottom = area.with_min_y(panel_box.bottom() + 12.);
        panel(ui, bottom);
        let b = bottom.shrink(22.);
        let (n, price) = self.counts(live);
        let detail = if full {
            format!("{n} batches    ·    All legal hand pairs in each batch")
        } else if dealt == 2 {
            format!("{n} batches of 16    ·    Prices cover all {endings} finishes")
        } else {
            format!("{live} live    ·    {n} batches of 16    ·    {price} new pricing draws")
        };
        heading(ui, b.min + vec2(0., 10.), &detail, 17., MINT);
        let train = format!(
            "{}. Training changes how each player responds. Bigger tables start with a smaller workload.",
            self.sizes.summary(live)
        );
        let eval = if full {
            "Only two players were dealt in. Once you choose the river, every move can be priced against the full opposing range. More batches can still change the strategy."
        } else if dealt == 2 {
            "Training uses a sample of possible cards. Pricing then covers every legal hand and board finish for the trained strategy. A longer study can still change the result."
        } else {
            "After training, the solver holds those responses fixed and prices each move on new deals. A preview can put close moves in the wrong order."
        };
        let unit = if self.limits.threads == 1 {
            "worker"
        } else {
            "workers"
        };
        let workers = if full {
            "1 training worker".into()
        } else {
            format!("Up to {} {unit}", self.limits.threads)
        };
        let footer = format!(
            "{}    ·    {workers}    ·    {} MiB training limit",
            self.describe(live, stage),
            self.limits.mb
        );
        paragraph(ui, b.with_min_y(b.top() + 44.), &train, TEXT);
        paragraph(ui, b.with_min_y(b.top() + 100.), eval, TEXT);
        label(ui, b.left_bottom() - vec2(0., 16.), &footer, 14., MUTED);
        readout(ui, b, "study depth", || {
            format!("{detail}. {train} {eval} {footer}.")
        });
        None
    }
}
