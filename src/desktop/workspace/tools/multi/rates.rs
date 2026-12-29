use super::*;
use crate::desktop::fields;
use wsolver::three::physical::lock::Mix;

/// Blank fields let the solver allocate the remaining probability.
pub(super) struct Rates {
    text: Vec<String>,
    initial: Vec<String>,
    names: Vec<String>,
    first: bool,
}

pub(super) enum Finish {
    Cancel,
    Use(Vec<Option<u16>>),
}

fn percent(s: &str) -> Option<Option<u16>> {
    let s = s.trim();
    if s.is_empty() {
        return Some(None);
    }
    let n = s.strip_suffix('%').unwrap_or(s).trim_end();
    let (w, frac) = n.split_once('.').unwrap_or((n, ""));
    if w.is_empty() && frac.is_empty()
        || frac.len() > 2
        || !w.bytes().chain(frac.bytes()).all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let whole = if w.is_empty() {
        0
    } else {
        w.parse::<u16>().ok()?
    };
    let part = match frac.as_bytes() {
        [] => 0,
        [a] => u16::from(a - b'0') * 10,
        [a, b] => u16::from(a - b'0') * 10 + u16::from(b - b'0'),
        _ => return None,
    };
    let bp = whole.checked_mul(100)?.checked_add(part)?;
    (bp <= 10000).then_some(Some(bp))
}

impl Rates {
    pub fn new(names: Vec<String>, values: impl Iterator<Item = Option<u16>>) -> Self {
        let initial: Vec<_> = values
            .map(|bp| bp.map_or_else(String::new, |p| (f64::from(p) / 100.).to_string()))
            .collect();
        Self {
            text: initial.clone(),
            initial,
            names,
            first: true,
        }
    }

    fn shares(&self) -> Result<Vec<Option<u16>>, String> {
        let shares = self
            .text
            .iter()
            .enumerate()
            .map(|(i, s)| {
                percent(s).ok_or_else(|| {
                    format!(
                        "For {}, enter 0 to 100 with up to two decimal places, or choose Auto.",
                        self.names[i]
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        if shares.iter().all(Option::is_none) {
            return Err(
                "Set at least one percentage. Use 0 to rule out a move and 100 to always play it."
                    .into(),
            );
        }
        let sum = shares.iter().flatten().copied().map(u32::from).sum::<u32>();
        if sum > 10000 {
            return Err(format!(
                "These percentages add up to {}%. Reduce the total to 100% or less.",
                sum as f64 / 100.
            ));
        }
        if sum < 10000 && shares.iter().all(Option::is_some) {
            return Err(
                "Choose Auto for at least one move or set percentages that add up to 100%.".into(),
            );
        }
        Mix::new(&shares)?;
        Ok(shares)
    }

    fn note(&self, shares: &[Option<u16>]) -> String {
        let left = f64::from(10000 - shares.iter().flatten().sum::<u16>()) / 100.;
        let free = shares.iter().filter(|bp| bp.is_none()).count();
        if left == 0. {
            "All 100% is assigned. Every other move has a 0% chance.".into()
        } else if free == 1 {
            let i = shares.iter().position(Option::is_none).unwrap();
            format!(
                "{} gets the remaining {left}%. This fixes every rate for the selected hands.",
                self.names[i]
            )
        } else {
            format!(
                "The solver splits the remaining {left}% across {free} Auto moves for each selected hand."
            )
        }
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect, confirm: &str) -> Option<Finish> {
        let (x, y, right_x) = (r.left(), r.top(), r.right());
        heading(ui, pos2(x, y + 17.), "Set percentages", 21., TEXT);
        if button(ui, rect(right_x - 94., y, 94., 34.), "Reset", None) {
            self.text.clone_from(&self.initial);
            self.first = true;
            ui.ctx().request_discard("Reset action rates");
        }
        let help = "Auto lets the solver choose. Each hand follows its own mix.";
        label(ui, pos2(x, y + 54.), help, 14., MUTED);
        readout(ui, rect(x, y + 40., r.width(), 28.), "auto", || help.into());
        let step = ((r.height() - 190.) / self.text.len() as f32).min(66.);
        for (i, (name, text)) in self.names.iter().zip(&mut self.text).enumerate() {
            let mid = y + 77. + (i as f32 + 0.5) * step;
            let cell = |left, w| rect(left, mid - 17., w, 34.);
            crate::desktop::deal::fit(ui, cell(x, r.width() - 339.), name, 15., TEXT);
            let input = cell(right_x - 328., 88.);
            let field = format!("Action percent {i}");
            if self.first {
                let id = ui.make_persistent_id(&field);
                TextEdit::store_state(ui.ctx(), id, Default::default());
            }
            fields::named_input(ui, input, &field, &format!("{name} percent"), text, false);
            label(ui, pos2(input.right() + 5., mid), "%", 15., MUTED);
            for (j, (title, value)) in [("Auto", ""), ("0%", "0"), ("100%", "100")]
                .into_iter()
                .enumerate()
            {
                let b = cell(right_x - 208. + 72. * j as f32, 64.);
                let selected = percent(text) == percent(value);
                let pick = keyed_button(
                    ui,
                    b,
                    title,
                    selected.then_some(if j == 0 { MINT } else { GOLD }),
                    ("preset", i, j),
                );
                pick.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, format!("{name} {title}"))
                });
                if pick.clicked() {
                    *text = value.to_owned();
                    ui.ctx().request_discard("Set action probability");
                }
            }
        }
        self.first = false;
        let result = self.shares();
        let (msg, color) = match &result {
            Ok(values) => (self.note(values), MINT),
            Err(e) => (e.clone(), CORAL),
        };
        let info = r
            .with_min_y(y + 84. + self.text.len() as f32 * step)
            .with_max_y(r.bottom() - 48.);
        paragraph(ui, info, &msg, color);
        readout(ui, info, "mix help", || msg.clone());
        let row = |left, w| rect(left, r.bottom() - 40., w, 40.);
        if button(ui, row(right_x - 274., 110.), "Cancel", None)
            || ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            return Some(Finish::Cancel);
        }
        if let Ok(values) = result
            && button(ui, row(right_x - 151., 151.), confirm, Some(MINT))
        {
            return Some(Finish::Use(values));
        }
        None
    }
}
