use super::announce;
use crate::desktop::{fields, paint::*};
use eframe::egui::*;

const FULL: u32 = 10_000;
pub(super) struct Editor {
    inputs: Vec<String>,
}

pub(super) enum Change {
    Apply(Vec<f64>),
    Cancel,
}

fn read(s: &str) -> Option<u32> {
    let s = s.trim();
    let s = s.strip_suffix('%').unwrap_or(s).trim_end();
    let (whole, part) = s.split_once('.').unwrap_or((s, ""));
    if whole.is_empty()
        || part.len() > 2
        || !whole
            .bytes()
            .chain(part.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let whole = whole.parse::<u32>().ok().filter(|&v| v <= 100)?;
    let fraction = match part.len() {
        0 => 0,
        1 => part.parse::<u32>().ok()? * 10,
        _ => part.parse::<u32>().ok()?,
    };
    let v = whole * 100 + fraction;
    (v <= FULL).then_some(v)
}

fn percent(n: u32) -> String {
    if n.is_multiple_of(100) {
        (n / 100).to_string()
    } else {
        format!("{}.{:02}", n / 100, n % 100)
    }
}

impl Editor {
    pub fn new(weights: &[f64]) -> Self {
        // Round cumulative boundaries so the displayed starting numbers
        // always add up to 100, even when the mix is three equal shares.
        let mut sum = 0.;
        let mut used = 0;
        let inputs = weights
            .iter()
            .map(|p| {
                sum += p;
                let to = (sum * f64::from(FULL)).round() as u32;
                let v = percent(to - used);
                used = to;
                v
            })
            .collect();
        Self { inputs }
    }

    fn controls(&mut self, ui: &mut Ui, names: &[String]) -> Option<Change> {
        let n = names.len();
        let (_, r) = ui.allocate_space(vec2(456., 217. + n as f32 * 54.));
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 14.), "Set percentages", 22., TEXT);
        let help = if n == 2 {
            "Change either percentage. The other will fill in."
        } else {
            "Enter all percentages. They must add up to 100%."
        };
        label(ui, pos2(x, y + 46.), help, 15., TEXT);
        label(
            ui,
            pos2(x, y + 68.),
            "Starting values are rounded to two decimal places.",
            14.,
            MUTED,
        );
        for (i, name) in names.iter().enumerate() {
            let at = rect(x, y + 92. + i as f32 * 54., r.width(), 38.);
            label(ui, at.left_center(), name, 16., TEXT);
            let input = rect(at.right() - 152., at.top(), 120., 38.);
            if fields::named_input(
                ui,
                input,
                &format!("omaha percent {i}"),
                &format!("{name} percent"),
                &mut self.inputs[i],
                false,
            ) && n == 2
                && let Some(v) = read(&self.inputs[i])
            {
                self.inputs[1 - i] = percent(FULL - v);
                ui.ctx().request_discard("Update complementary percentage");
            }
            right(ui, at.right_center(), "%", 16., MUTED);
        }
        let values: Option<Vec<u32>> = self.inputs.iter().map(|s| read(s)).collect();
        let total = values.as_ref().map(|v| v.iter().sum::<u32>());
        let message = match total {
            Some(FULL) => String::from("Total 100%"),
            Some(t) => format!("Total {}%. The moves must add up to 100%.", percent(t)),
            None => String::from("Enter 0 to 100 with up to two decimal places."),
        };
        let status = rect(x, r.bottom() - 114., r.width(), 32.);
        label(
            ui,
            status.left_center(),
            &message,
            15.,
            if total == Some(FULL) { MINT } else { GOLD },
        );
        announce(ui, status, || format!("{help} {message}"));
        let at = r.bottom() - 40.;
        if button(ui, rect(x, at, 124., 40.), "Split evenly", None) {
            *self = Self::new(&vec![1. / n as f64; n]);
            ui.ctx().request_discard("Set equal shares");
            return None;
        }
        if button(ui, rect(r.right() - 252., at, 111., 40.), "Discard", None) {
            return Some(Change::Cancel);
        }
        let apply = rect(r.right() - 129., at, 129., 40.);
        if total == Some(FULL)
            && let Some(values) = values
        {
            if button(ui, apply, "Solve mix", Some(MINT)) {
                return Some(Change::Apply(
                    values
                        .into_iter()
                        .map(|v| f64::from(v) / f64::from(FULL))
                        .collect(),
                ));
            }
        } else {
            ui.add_enabled_ui(false, |ui| button(ui, apply, "Solve mix", None));
        }
        None
    }

    pub fn show(&mut self, ctx: &Context, names: &[String]) -> Option<Change> {
        let modal = Modal::new(Id::unique("Omaha proportions"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
            .show(ctx, |ui| self.controls(ui, names));
        if modal.should_close() {
            Some(Change::Cancel)
        } else {
            modal.inner
        }
    }
}
