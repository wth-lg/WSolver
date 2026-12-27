//! Controls for a reproducible estimate. Draft settings take effect only on Run.
use super::*;

#[derive(Default)]
pub(in super::super) struct Sampling {
    pub(super) enabled: bool,
    options: sample::Options,
    editor: Option<Fields>,
}

struct Fields {
    target: String,
    attempts: String,
    seed: String,
    workers: String,
}

impl From<sample::Options> for Fields {
    fn from(options: sample::Options) -> Self {
        Self {
            target: options.samples.to_string(),
            attempts: options.max_proposals.to_string(),
            seed: options.seed.to_string(),
            workers: options.threads.to_string(),
        }
    }
}

impl Sampling {
    pub(in super::super) fn options(&self) -> Option<sample::Options> {
        self.enabled.then_some(self.options)
    }

    pub(super) fn settings(&mut self, ui: &Ui, area: Rect) -> bool {
        if button(ui, area, "Sample settings", None) {
            self.editor = Some(self.options.into());
        }
        let Some(fields) = &mut self.editor else {
            return false;
        };
        let modal = Modal::new(Id::unique("equity sample settings"))
            .frame(
                Frame::new()
                    .inner_margin(24)
                    .corner_radius(18)
                    .fill(PANEL)
                    .stroke(Stroke::new(1., LINE)),
            )
            .show(ui.ctx(), |ui| fields.show(ui));
        if modal.should_close() {
            self.editor = None;
        } else if let Some(options) = modal.inner {
            self.editor = None;
            self.options = options;
            return true;
        }
        false
    }
}

impl Fields {
    fn parse(&self) -> Result<sample::Options, String> {
        if [&self.target, &self.attempts, &self.seed, &self.workers]
            .iter()
            .any(|s| s.len() > INLINE_BYTES)
        {
            return Err("Clear the oversized field and enter a whole number.".into());
        }
        let budget = |value: &str, name: &str| {
            value
                .trim()
                .parse()
                .ok()
                .filter(|v| (1..=sample::MAX_PROPOSALS).contains(v))
                .ok_or_else(|| {
                    format!(
                        "{name} must be a whole number from 1 to {}.",
                        count(sample::MAX_PROPOSALS as u128)
                    )
                })
        };
        Ok(sample::Options {
            samples: budget(&self.target, "Target")?,
            max_proposals: budget(&self.attempts, "Attempt limit")?,
            seed: self
                .seed
                .trim()
                .parse()
                .map_err(|_| "Use a whole seed from 0 to 18446744073709551615.")?,
            threads: self
                .workers
                .trim()
                .parse()
                .ok()
                .filter(|v| (1..=64).contains(v))
                .ok_or("Use 1 to 64 workers.")?,
        })
    }

    fn show(&mut self, ui: &mut Ui) -> Option<sample::Options> {
        let (_, r) = ui.allocate_space(vec2(585., 397.));
        let p = r.left_top();
        heading(ui, p + vec2(0., 15.), "Sample settings", 23., TEXT);
        label(
            ui,
            p + vec2(0., 52.),
            "Draw weighted hands and a board. Skip any deal where seats share a card.",
            15.,
            MUTED,
        );
        let fields = [
            (
                "Target deals",
                &mut self.target,
                "More accepted deals narrow the sampling bound.",
            ),
            (
                "Attempt limit",
                &mut self.attempts,
                "Stop here even if too few deals were accepted.",
            ),
            (
                "Seed",
                &mut self.seed,
                "The same seed repeats the draws. A new seed can shift the estimate.",
            ),
            (
                "Workers",
                &mut self.workers,
                "Use 1 to 64 local workers. Changing this keeps the same draws.",
            ),
        ];
        for (i, (title, text, tip)) in fields.into_iter().enumerate() {
            let y = p.y + 84. + i as f32 * 58.;
            heading(ui, pos2(p.x, y + 18.), title, 14., TEXT);
            input(ui, rect(p.x + 110., y, 195., 37.), title, text, false);
            paragraph(ui, rect(p.x + 320., y - 3., 265., 52.), tip, MUTED);
        }
        let options = self.parse();
        let note = match &options {
            Err(error) => (error.as_str(), CORAL),
            Ok(o) if o.max_proposals < o.samples => (
                "The attempt limit is below the target. Expect a short run.",
                GOLD,
            ),
            _ => (
                "The 95% bound assumes independent deals and applies to one seat at a time.",
                MUTED,
            ),
        };
        label(ui, pos2(p.x, p.y + 322.), note.0, 14., note.1);
        if button(ui, rect(p.x, r.bottom() - 37., 105., 37.), "Defaults", None) {
            *self = sample::Options::default().into();
        }
        if button(
            ui,
            rect(r.right() - 245., r.bottom() - 37., 95., 37.),
            "Cancel",
            None,
        ) {
            ui.close();
        }
        let run = rect(r.right() - 140., r.bottom() - 37., 140., 37.);
        if let Ok(o) = options {
            if button(ui, run, "Apply and run", Some(GOLD)) {
                return Some(o);
            }
        } else {
            right(ui, run.right_center(), "Fix settings to run", 14., MUTED);
        }
        None
    }
}

pub(super) fn stats(ui: &Ui, r: Rect, data: &sample::Report, threads: usize) -> (Rect, usize) {
    let p = r.left_top();
    let partial = data.stopped == sample::Stop::ProposalLimit;
    let title = if partial {
        "Partial estimate · Attempt limit reached"
    } else {
        "Estimate · Target reached"
    };
    heading(ui, p + vec2(0., 12.), title, 17., GOLD);
    let unit = if threads == 1 { "worker" } else { "workers" };
    right(
        ui,
        r.right_top() + vec2(0., 12.),
        format!("Seed {}   ·   {threads} {unit}", data.seed),
        13.,
        MUTED,
    );
    // Round the radius outwards, even for a short run or zero observed variation.
    let points = (data.margin_95() * 10_000.).ceil() / 100.;
    label(
        ui,
        p + vec2(0., 38.),
        format!("95% sampling bound for one seat’s equity   ±{points:.2} percentage points"),
        15.,
        TEXT,
    );
    let bottom = r.bottom() - 102.;
    ui.painter()
        .hline(r.x_range(), bottom, Stroke::new(1., LINE));
    let n = |v: usize| count(v as u128);
    for (offset, name, value) in [
        (
            0.,
            "Accepted / target",
            format!("{} / {}", n(data.accepted), n(data.requested)),
        ),
        (
            0.39,
            "Attempts / limit",
            format!("{} / {}", n(data.proposals()), n(data.max_proposals)),
        ),
        (0.79, "Collisions", n(data.collisions)),
    ] {
        let x = p.x + offset * r.width();
        label(ui, pos2(x, bottom + 18.), name, 13., MUTED);
        heading(ui, pos2(x, bottom + 39.), value, 16., TEXT);
    }
    label(
        ui,
        pos2(p.x, bottom + 66.),
        "Shared cards cause collisions. Fewer accepted deals widen the sampling bound.",
        14.,
        MUTED,
    );
    label(
        ui,
        pos2(p.x, bottom + 89.),
        "With independent draws, expect at least 95% of runs this close to exact for one seat.",
        14.,
        MUTED,
    );
    // Keep at most two decimal places and drop one for each tenfold rise
    // in sampling error. Rounding short runs to whole percents hides small shifts.
    let digits = if points >= 10. {
        0
    } else if points >= 1. {
        1
    } else {
        2
    };
    (r.with_min_y(p.y + 55.).with_max_y(bottom - 7.), digits)
}
