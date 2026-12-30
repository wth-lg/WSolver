use super::{Decision, Drill, FULL, Solution, hands, key, verb, wager};
use crate::desktop::paint::*;
use eframe::egui::*;

impl Drill {
    pub(super) fn summary(
        &mut self,
        ui: &mut Ui,
        [row, area]: [Rect; 2],
        x: &Solution,
        d: &Decision,
        board: &[u8],
    ) {
        let ids = self.set.as_ref().unwrap();
        let played = self.answers.len();
        let title = format!("Set results   ·   {played} of {} answered", ids.len());
        heading(ui, row.left_center(), &title, 19., TEXT);
        readout(ui, row.with_max_x(row.left() + 420.), "set status", || {
            title.clone()
        });
        if button(
            ui,
            row.with_min_x(row.right() - 161.),
            "Back to set",
            Some(MINT),
        ) || key(ui, Key::Escape)
            || key(ui, Key::S)
        {
            self.cursor = played - 1;
            self.results = false;
            ui.ctx().request_discard("Restore the last answer");
            return;
        }
        let mut costs = [0.; 5];
        let mut highest = 0;
        for (j, &choice) in self.answers.iter().enumerate() {
            let acts = &d.hand(ids[j]).unwrap().offers;
            costs[j] = ((acts[1 - choice].played - acts[choice].played) / 2.).max(0.);
            if costs[j] > costs[highest] {
                highest = j
            }
        }
        let avg = costs.iter().sum::<f64>() / played as f64;
        let cut = area.left() + 0.355 * area.width();
        let a = area.with_max_x(cut - 7.);
        let b = area.with_min_x(cut + 7.);
        panel(ui, a);
        panel(ui, b);
        let a = a.shrink(20.);
        let b = b.shrink(20.);
        let at = |y| a.min + vec2(0., y);
        let who = FULL[d.seat];
        heading(ui, at(17.), who, 18., TEXT);
        for (j, &c) in board.iter().enumerate() {
            card(ui, rect(a.left() + j as f32 * 53., at(49.).y, 46., 63.), c);
        }
        let value = format!("{avg:.4} bb");
        heading(ui, at(167.), &value, 29., MINT);
        let unit = "Estimated cost per decision";
        label(ui, at(200.), unit, 16., TEXT);
        let lead = if costs[highest] < 0.00005 {
            "No measurable cost".into()
        } else {
            format!("Review hand {} first", highest + 1)
        };
        heading(ui, at(255.), &lead, 18., TEXT);
        let why = "Cost compares your choice with the higher estimate. These hands are a small practice sample. The average can change with more training.";
        paragraph(ui, a.with_min_y(at(284.).y), why, MUTED);
        readout(ui, a, "set average", || {
            format!(
                "{who}. Board {}. {value}. {unit}. {lead}. {why}",
                card_names(board)
            )
        });
        let node = x.plan().tree().node(d.node).unwrap();
        let h = ((b.height() - 69.) / 5.).min(103.);
        let x1 = b.left() + 0.235 * b.width();
        let x2 = b.right() - 0.27 * b.width();
        let x3 = b.left() + b.width() * 0.77;
        let y = b.top() + 15.;
        for (x, l) in [(b.left(), "Cards"), (x1, "Your move"), (x3, "See prices")] {
            label(ui, pos2(x, y), l, 15., MUTED)
        }
        right(ui, pos2(x2, y), "Est. cost", 15., MUTED);
        let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
        for (j, &pick) in self.answers.iter().enumerate() {
            let r = rect(b.left(), b.top() + 37. + j as f32 * h, b.width(), h);
            let y = r.center().y;
            let pair = hands::cards(ids[j]);
            let acts = &d.hand(ids[j]).unwrap().offers;
            let name = verb(acts[pick].action, wager(node));
            let cost = format!("{:.4} bb", costs[j]);
            ui.painter()
                .hline(r.x_range(), r.top(), Stroke::new(1., LINE));
            for (k, c) in pair.into_iter().enumerate() {
                card(ui, rect(r.left() + 42. * k as f32, y - 24., 34., 48.), c)
            }
            heading(ui, pos2(x1, y), &name, 16., TEXT);
            let tint = if costs[j] < 0.00005 {
                MINT
            } else if j == highest {
                GOLD
            } else {
                TEXT
            };
            right(ui, pos2(x2, y), &cost, 16., tint);
            let btn = format!("Hand {}", j + 1);
            readout(ui, r.with_max_x(x3 - 4.), ("set result", j), || {
                format!(
                    "{btn}. {}. You chose {name}. Estimated cost {cost}.",
                    card_names(&pair)
                )
            });
            if button(ui, rect(x3, y - 20., b.right() - x3, 40.), &btn, None) || key(ui, keys[j]) {
                self.cursor = j;
                self.estimate = Some(true);
                ui.ctx().request_discard("Compare the prices for this hand");
                return;
            }
        }
        if played < ids.len() {
            let left = ids.len() - played;
            let hint = if left == 1 {
                "One hand left".to_owned()
            } else {
                format!("{left} hands left")
            };
            let r = rect(
                b.left(),
                b.top() + 40. + played as f32 * h,
                b.width(),
                h - 8.,
            );
            ui.painter().rect_filled(r, 9, WELL);
            label(ui, r.left_center() + vec2(15., 0.), &hint, 16., TEXT);
            let note = "Play the next hand to add it here.";
            right(ui, r.right_center() - vec2(15., 0.), note, 15., MUTED);
            readout(ui, r, "set remaining", || format!("{hint}. {note}"));
        }
        let note = "Pick a hand or press its number to see the two estimates.";
        label(ui, b.left_bottom() - vec2(0., 12.), note, 15., MUTED);
        readout(ui, b.with_min_y(b.bottom() - 27.), "set tip", || {
            note.into()
        });
    }
}
