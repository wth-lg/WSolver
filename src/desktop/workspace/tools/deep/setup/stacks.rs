use super::super::{Position, amount, seat};
use super::{Edit, Spot, chips, felt, key};
use crate::desktop::{fields::named_input, paint::*};
use eframe::egui::*;

pub(super) struct Draft {
    stacks: Vec<String>,
    ante: String,
}
impl Draft {
    pub(super) fn new(spot: &Spot) -> Self {
        Self {
            stacks: spot.game.stacks.iter().copied().map(amount).collect(),
            ante: amount(spot.game.ante),
        }
    }
    fn read(&self, spot: &Spot, start: Option<usize>) -> Result<Spot, String> {
        let get = |s: &str, who: &str| {
            chips(s)
                .ok_or_else(|| format!("{who} needs a number from 0 to 9999.5 in steps of 0.5 bb."))
        };
        let mut game = spot.game.clone();
        let n = self.stacks.len();
        game.ante = get(&self.ante, "Ante")?;
        for (i, s) in self.stacks.iter().enumerate() {
            let name = seat(n, i);
            let value = get(s, name)?;
            let blind = match n - i {
                1 => game.big_blind,
                2 => game.small_blind,
                _ => 0,
            };
            let min = 1.max(game.ante + blind);
            if value < min {
                return Err(format!(
                    "{name} needs at least {} bb to play and cover forced bets.",
                    amount(min)
                ));
            }
            game.stacks[i] = value;
        }
        Position::new(&game)?;
        let line = if game.stacks == spot.game.stacks && game.ante == spot.game.ante {
            spot.line.clone()
        } else {
            Spot::shortcut(&game, start.unwrap_or_default()).unwrap_or_default()
        };
        Ok(Spot { game, line })
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        area: Rect,
        gap: f32,
        spot: &Spot,
        start: Option<usize>,
    ) -> Option<Edit> {
        heading(ui, head.left_center(), "Stacks & ante", 20., TEXT);
        if button(
            ui,
            rect(head.right() - 322., head.top(), 146., 36.),
            "Cancel",
            None,
        ) || key(ui, Key::Escape)
        {
            return Some(Edit::Cancel);
        }
        let x = area.left() + area.width() * 0.57;
        let left = area.with_max_x(x - gap / 2.);
        let right = area.with_min_x(x + gap / 2.);
        panel(ui, right);
        let r = right.shrink(20.);
        let at = |y| r.min + vec2(0., y);
        let slot = |y: f32, i: usize, n: usize| {
            let w = (r.width() + 8.) / n as f32;
            rect(r.left() + w * i as f32, r.top() + y, w - 8., 35.)
        };
        heading(ui, at(9.), "Set everyone’s stack", 17., TEXT);
        for (i, k) in [20, 50, 100, 200].into_iter().enumerate() {
            let all = self.stacks.iter().all(|s| chips(s) == Some(k * 2));
            if button(ui, slot(30., i, 4), &format!("{k} bb"), all.then_some(BLUE)) {
                self.stacks.fill(k.to_string());
            }
        }
        let n = self.stacks.len();
        for (i, s) in self.stacks.iter_mut().enumerate() {
            let name = seat(n, i);
            let a = slot(100. + 66. * (i / 3) as f32, i % 3, 3);
            label(ui, a.left_top() - vec2(0., 13.), name, 13., TEXT);
            named_input(
                ui,
                a,
                &format!("stack {i}"),
                &format!("{name} starting stack in bb"),
                s,
                false,
            );
        }
        let y = 104. + 66. * n.div_ceil(3) as f32;
        label(ui, at(y + 18.), "Ante per player", 15., TEXT);
        named_input(
            ui,
            slot(y, 2, 3),
            "ante",
            "Ante per player in bb",
            &mut self.ante,
            false,
        );
        let parsed = self.read(spot, start);
        let msg=parsed.as_ref().err().map_or("Enter stacks before blinds and antes. Use big blinds in steps of 0.5. The ante goes into the pot and never counts toward a call.",String::as_str);
        let b = Rect::from_min_max(at(y + 51.), r.max);
        paragraph(ui, b, msg, if parsed.is_ok() { MUTED } else { CORAL });
        readout(ui, b, "stack rules", || msg.into());
        let preview = parsed.as_ref().unwrap_or(spot);
        felt::show(ui, left, preview, preview.pos());
        if let Ok(next) = parsed
            && (button(
                ui,
                head.with_min_x(head.right() - 166.),
                "Keep stacks",
                Some(MINT),
            ) || key(ui, Key::Enter))
        {
            return Some(Edit::Use(next));
        }
        None
    }
}
