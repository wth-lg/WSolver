use super::*;
use wsolver::postflop::update::METHODS;
mod numbers;
use numbers::{IDS, SAMPLES};

#[derive(Default)]
pub(super) struct Study {
    sample: usize,
    river: usize,
}

fn choose(ui: &Ui, r: Rect, labels: &[&str], value: &mut usize) {
    let w = (r.width() + 7.) / labels.len() as f32;
    for (i, &name) in labels.iter().enumerate() {
        let f = rect(r.left() + w * i as f32, r.top(), w - 7., r.height());
        if button(ui, f, name, (*value == i).then_some(MINT)) {
            *value = i;
            ui.ctx().request_discard("Filter the turn results");
        }
    }
}

impl Study {
    pub(super) fn show(&mut self, ui: &Ui, head: Rect, area: Rect) -> bool {
        heading(
            ui,
            head.left_center(),
            "How the methods compared",
            20.,
            TEXT,
        );
        if button(
            ui,
            head.with_min_x(head.right() - 157.),
            "Back to lab",
            None,
        ) || key(ui, Key::Escape)
        {
            return true;
        }
        panel(ui, area);
        let b = area.shrink(19.);
        let samples = [
            "1–20   ·   64 rounds",
            "21–36   ·   64 rounds",
            "37–68   ·   256 rounds",
        ];
        let menus = ["All river bets", "Checkdown", "One bet", "Bet and raise"];
        let width = 128.;
        let top = b.with_min_x(b.left() + width).with_max_y(b.top() + 36.);
        heading(ui, b.left_top() + vec2(0., 18.), "Cases", 15., TEXT);
        choose(ui, top, &samples, &mut self.sample);
        heading(ui, b.left_top() + vec2(0., 62.), "River", 15., TEXT);
        choose(ui, top.translate(vec2(0., 44.)), &menus, &mut self.river);
        let count = [60, 48, 96][self.sample] / if self.river == 0 { 1 } else { 3 };
        let title = format!("{count} games    ·    Smaller gaps are better");
        let pos = b.min + vec2(0., 106.);
        heading(ui, pos, &title, 17., MINT);
        right(
            ui,
            pos2(b.right(), pos.y),
            "Local gap as a percentage of the starting pot",
            14.,
            MUTED,
        );
        let group = SAMPLES[self.sample][self.river];
        let mut order = std::array::from_fn::<_, 9, _>(|i| i);
        order.sort_by(|&a, &b| group[a].1.total_cmp(&group[b].1));
        let at = |x: f32, y: f32| pos2(b.left() + b.width() * x, b.top() + y);
        let cols = [0.36, 0.56, 0.77, 0.978];
        heading(ui, at(0.02, 137.), "Method", 14., MUTED);
        for (x, caption) in
            cols.into_iter()
                .zip(["Median gap", "Largest gap", "Lowest gap", "Within 0.01%"])
        {
            right(ui, at(x, 137.), caption, 14., MUTED);
        }
        let dy = (b.height() - 213.) / 9.;
        for (j, i) in order.into_iter().enumerate() {
            let r = rect(b.left(), b.top() + 154. + j as f32 * dy, b.width(), dy - 3.);
            let (wins, mid, max, small) = group[i];
            let name = METHODS
                .iter()
                .find(|m| m.2 == IDS[i])
                .map_or(IDS[i], |m| m.1);
            let color = if j == 0 { MINT } else { TEXT };
            ui.painter()
                .rect_filled(r, 6, if j == 0 { rgb(16, 51, 52) } else { WELL });
            let y = r.center().y - b.top();
            heading(ui, at(0.02, y), name, 15., color);
            let nums = [
                format!("{mid:.5}%"),
                format!("{max:.5}%"),
                format!("{wins} of {count}"),
                format!("{small} of {count}"),
            ];
            for (x, value) in cols.into_iter().zip(&nums) {
                right(ui, at(x, y), value, 15., color);
            }
            readout(ui, r, ("history row", i), || {
                format!(
                    "{name}. Median gap {}. Largest gap {}. Lowest gap {}. Within 0.01% {}.",
                    nums[0], nums[1], nums[2], nums[3]
                )
            });
        }
        let first = "Lowest gap counts the games a method won. Within 0.01% counts how often it met that accuracy goal.";
        let second = match (self.sample, self.river) {
            (2, 1) => {
                "HS-15 often led here. DCFR+ met the goal more often and had the smaller worst gap."
            }
            (2, _) => {
                "These are new boards. Comparing them with the earlier sets also changes the number of rounds."
            }
            _ => {
                "Start with DCFR+. To check your own board, solve it and choose Compare solves, then All methods."
            }
        };
        label(ui, pos2(b.left(), b.bottom() - 35.), first, 14., TEXT);
        label(ui, pos2(b.left(), b.bottom() - 10.), second, 14., MUTED);
        readout(ui, head, "study overview", || {
            format!(
                "Cases {}. {}. {title}. {first} {second}",
                samples[self.sample], menus[self.river]
            )
        });
        false
    }
}
