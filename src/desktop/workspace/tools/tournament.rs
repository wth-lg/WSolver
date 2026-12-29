//! The exact engine is called on input and seat changes only. A rejected edit replaces
//! the previous table, including its comparison.
mod bounty;
mod call;
mod holdem;
mod import;
mod large;

use super::*;
use wsolver::icm;

use icm::sheet::LIST_BYTES;

#[derive(Default)]
pub(super) struct Tournament {
    exact: Exact,
    call: Option<Box<call::Panel>>,
    large: Option<large::Field>,
    bounty: Option<bounty::Panel>,
    holdem: holdem::Panel,
    view: View,
    focus_import: bool,
}

#[derive(Default)]
enum View {
    #[default]
    Exact,
    Import(Box<import::Panel>),
    Call,
    Large,
    Bounties,
    Holdem,
}

struct Exact {
    stacks: String,
    prizes: String,
    seats: [usize; 2],
    table: Result<Table, String>,
}

struct Table {
    field: icm::Tournament,
    prizes: Vec<f64>,
    risk: Result<icm::AllIn, String>,
}

impl Default for Exact {
    fn default() -> Self {
        let stacks = "50,30,20".to_owned();
        let prizes = "60,40".to_owned();
        let mut seats = [0, 1];
        let table = calculate(&stacks, &prizes, &mut seats);
        Self {
            stacks,
            prizes,
            seats,
            table,
        }
    }
}

fn amounts(text: &str, name: &str) -> Result<Vec<f64>, String> {
    text.split(',')
        .map(|s| {
            s.trim()
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .ok_or_else(|| {
                    format!("Enter {name} as numbers separated by commas. Use a dot for decimals.")
                })
        })
        .collect()
}

fn calculate(stacks: &str, prizes: &str, seats: &mut [usize; 2]) -> Result<Table, String> {
    let stacks = amounts(stacks, "all stacks")?;
    let prizes = amounts(prizes, "prizes")?;
    let field = icm::calculate(&stacks, &prizes)?;
    if seats.iter().any(|&seat| seat >= stacks.len()) {
        *seats = [0, 1];
    }
    let risk = field.all_in(seats[0], seats[1]);
    Ok(Table {
        field,
        prizes,
        risk,
    })
}

impl Tournament {
    pub(super) fn open_import(&mut self) {
        if !matches!(self.view, View::Import(_)) {
            self.view = View::Import(Box::default());
            self.focus_import = true;
        }
    }

    fn call(&mut self) -> &mut call::Panel {
        self.call
            .get_or_insert_with(|| Box::new(call::Panel::new()))
    }

    pub(super) fn modes(&mut self, ui: &Ui, strip: Rect) -> &'static str {
        let (text, hint, accent, next, key) = match self.view {
            View::Exact => {
                let entry = rect(strip.left() + 143., strip.top(), 130., strip.height());
                label(ui, entry.right_center() + vec2(8., 0.), "C", 14., MUTED);
                let click = call::entry(ui, entry, "Preflop call", Some(GOLD));
                if call::fresh(ui) && (click || holdem::key(ui, Key::C)) {
                    self.view = View::Call;
                    call::go(ui, "Try 50% wins");
                    return "";
                }
                ("Hold’em", "H", Some(MINT), View::Holdem, Key::H)
            }
            View::Holdem => (
                "Back to ICM",
                "Esc · Arrow keys",
                None,
                View::Exact,
                Key::Escape,
            ),
            View::Call => {
                if self.call().back(ui, strip) {
                    self.view = View::Exact;
                }
                return "";
            }
            View::Import(_) => return "",
            View::Large | View::Bounties => return "All-in risk is limited to the smaller stack.",
        };
        let tab = strip.with_max_x(strip.left() + 106.);
        let at = tab.right_center() + vec2(10., 0.);
        label(ui, at, hint, 14., MUTED);
        if button(ui, tab, text, accent) || holdem::key(ui, key) {
            self.view = next;
            ui.ctx().request_discard("Switch ICM view");
        }
        ""
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, study: &Setup) {
        // Find closes in a disabled pass. Wait until the editor can take focus.
        if self.focus_import
            && ui.is_enabled()
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        {
            self.focus_import = false;
            call::go(ui, import::INPUT);
        }
        let open = match self.view {
            View::Import(ref mut panel) => panel.show(ui, body, gap, &mut self.exact),
            View::Call => return self.call().show(ui, body, gap),
            View::Holdem => return self.holdem.show(ui, body, gap, study),
            View::Exact => return self.exact.show(ui, body, gap, &mut self.view),
            View::Large => self
                .large
                .get_or_insert_with(large::Field::new)
                .show(ui, body, gap),
            View::Bounties => self.bounty.get_or_insert_default().show(ui, body, gap),
        };
        if !open {
            self.view = View::Exact;
        }
    }
}

impl Exact {
    fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, view: &mut View) {
        let setup = body.with_max_y(body.top() + 74. + gap);
        panel(ui, setup);
        let area = setup.shrink(14.);
        let w = (area.width() - 214. - 2. * gap) / 2.;
        let x = area.left();
        let y = area.top();
        let tools = area.right() - 214.;
        let h = (area.height() - 5.) / 2.;
        if button(ui, rect(tools, y, 98., h), "Bounties", Some(GOLD)) {
            *view = View::Bounties;
            ui.ctx().request_discard("Open bounties");
        }
        if button(
            ui,
            rect(tools + 104., y, 110., h),
            "Large field",
            Some(MINT),
        ) {
            *view = View::Large;
            ui.ctx().request_discard("Open large field");
        }
        if button(
            ui,
            rect(tools, area.bottom() - h, 98., h),
            "Import list",
            None,
        ) && call::fresh(ui)
        {
            *view = View::Import(Box::default());
            call::go(ui, import::INPUT);
        }
        if button(
            ui,
            rect(tools + 104., area.bottom() - h, 110., h),
            "Reset example",
            None,
        ) {
            *self = Self::default();
        }
        let stacks = edit(
            ui,
            rect(x, y, w, area.height()),
            "Stacks",
            "2–10 seats · Use commas",
            &mut self.stacks,
        );
        let prizes = edit(
            ui,
            rect(x + w + gap, y, w, area.height()),
            "Prizes",
            "Highest first · Rest pay zero",
            &mut self.prizes,
        );
        if stacks.is_err() || prizes.is_err() {
            self.table = Err(format!(
                "Input cleared. Use one line of up to {LIST_BYTES} bytes per list, with commas between values."
            ));
        } else if stacks == Ok(true) || prizes == Ok(true) {
            self.table = calculate(&self.stacks, &self.prizes, &mut self.seats);
        }
        let body = body.with_min_y(setup.bottom() + gap);
        let table = match &mut self.table {
            Ok(table) => table,
            Err(message) => {
                panel(ui, body);
                let r = body.shrink(24.);
                heading(
                    ui,
                    r.min + vec2(0., 15.),
                    "Check the tournament",
                    20.,
                    CORAL,
                );
                paragraph(ui, r.with_min_y(r.top() + 48.), message, TEXT);
                paragraph(
                    ui,
                    r.with_min_y(r.top() + 93.),
                    "Use a positive stack for every remaining seat. Prizes must start with the largest amount and cannot be negative.",
                    MUTED,
                );
                return;
            }
        };
        let w = body.width() - 2. * gap;
        let left = body.with_max_x(body.left() + w * 0.37);
        let side = body.with_min_x(body.right() - w * 0.38);
        let mid = body
            .with_min_x(left.right() + gap)
            .with_max_x(side.left() - gap);
        for panel_rect in [left, mid, side] {
            panel(ui, panel_rect);
        }
        let inset = gap + 2.;
        let side = side.shrink(inset);
        let players = table.field.players();
        let mut next = self.seats;
        if button(
            ui,
            rect(side.right() - 68., side.top(), 68., 30.),
            "Swap",
            None,
        ) {
            next.swap(0, 1);
        }
        standings(ui, left.shrink(inset), players, &mut next);
        if self.seats != next {
            self.seats = next;
            table.risk = table.field.all_in(next[0], next[1]);
            ui.ctx().request_repaint();
        }
        finishes(ui, mid.shrink(inset), table, next[0]);
        heading(
            ui,
            side.min + vec2(0., 15.),
            format!("Seat {} vs Seat {}", next[0] + 1, next[1] + 1),
            19.,
            TEXT,
        );
        match &table.risk {
            Ok(risk) => comparison(ui, side, risk),
            Err(error) => {
                heading(
                    ui,
                    side.min + vec2(0., 64.),
                    "Comparison unavailable",
                    17.,
                    GOLD,
                );
                paragraph(ui, side.with_min_y(side.top() + 92.), error, TEXT);
                paragraph(
                    ui,
                    side.with_min_y(side.top() + 165.),
                    "Check the prize amounts and stack sizes. The table still shows the values before the all-in.",
                    MUTED,
                );
            }
        }
    }
}

// Reject oversized paste events before egui lays out the field. A character
// limit on TextEdit could turn a partial paste into another valid tournament.
fn edit(ui: &mut Ui, r: Rect, title: &str, hint: &str, text: &mut String) -> Result<bool, ()> {
    heading(ui, r.left_top() + vec2(0., 9.), title, 15., TEXT);
    right(ui, r.right_top() + vec2(0., 9.), hint, 14., MUTED);
    let id = ui.make_persistent_id(("tournament", title));
    let rejected = ui.memory(|m| m.has_focus(id))
        && ui.input_mut(|input| {
            let n = input.events.len();
            input.events.retain_mut(|event| {
                let (Event::Paste(value) | Event::Text(value)) = event else {
                    return true;
                };
                if value.len() > LIST_BYTES {
                    return false;
                }
                // Copying a whole line from a text editor can include its line ending.
                value.truncate(value.trim_end_matches(['\r', '\n']).len());
                !value.contains(['\r', '\n'])
            });
            n != input.events.len()
        });
    let field = r.with_min_y(r.top() + 24.);
    ui.painter().rect_filled(field, 7, WELL);
    let font = FontId::proportional(if text.len() > 38 { 12.5 } else { 16. });
    let width = field.width() - 16.;
    // Unusually long numbers can wrap to an extra row. Scroll those lists
    // horizontally so the editor never obscures the next control.
    let scroll = text.len() > 32
        && ui
            .painter()
            .layout(text.clone(), font.clone(), TEXT, width)
            .size()
            .y
            > field.height() - 2.;
    let editor = if scroll {
        TextEdit::singleline(text)
    } else {
        TextEdit::multiline(text).desired_rows(1).return_key(None)
    };
    let response = ui.put(
        field.shrink2(vec2(8., 1.)),
        editor
            .id(id)
            .font(font)
            .frame(Frame::NONE)
            .margin(0)
            .align(Align2::LEFT_CENTER)
            .desired_width(width),
    );
    outline(ui, field, 7, if response.has_focus() { MINT } else { LINE });
    if rejected || text.len() > LIST_BYTES {
        text.clear();
        return Err(());
    }
    if response.changed() {
        ui.ctx().request_discard("Fit tournament lists");
    }
    Ok(response.changed())
}

fn number(x: f64, precision: usize) -> String {
    if x == 0. {
        return "0".into();
    }
    if !(0.01..1_000_000.).contains(&x.abs()) {
        return format!("{x:.precision$e}");
    }
    format!("{x:.precision$}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

fn percent(p: f64) -> String {
    if p > 0. && p < 0.00005 {
        return "<0.01%".into();
    }
    if p < 1. && p > 0.99995 {
        return ">99.99%".into();
    }
    format!("{:.2}%", p * 100.)
}

fn meter(ui: &Ui, r: Rect, p: f64, color: Color32) {
    ui.painter().rect_filled(r, 3, LINE);
    if p > 0. {
        ui.painter()
            .rect_filled(r.with_max_x(r.left() + r.width() * p as f32), 3, color);
    }
}

fn standings(ui: &Ui, r: Rect, players: &[icm::Player], seats: &mut [usize; 2]) {
    let x = r.left();
    let y = r.top();
    let w = r.width();
    let n = players.len();
    heading(ui, pos2(x, y + 13.), "Prize equity", 19., TEXT);
    right(
        ui,
        pos2(r.right(), y + 13.),
        format!("{n} seats"),
        14.,
        MUTED,
    );
    label(
        ui,
        pos2(x, y + 41.),
        "Select a seat or use VS to set its opponent.",
        14.,
        MUTED,
    );
    let columns = [x + w * 0.39, x + w * 0.62, r.right() - 56.];
    label(ui, pos2(x + 7., y + 72.), "Seat", 13., MUTED);
    for (end, title) in columns.into_iter().zip(["Chips", "Prize EV", "Pool share"]) {
        right(ui, pos2(end, y + 72.), title, 13., MUTED);
    }
    let total: f64 = players.iter().map(|p| p.stack).sum();
    let step = ((r.height() - 142.) / n as f32).min(60.);
    for (i, player) in players.iter().enumerate() {
        let row = rect(x, y + 87. + i as f32 * step, w, step - 2.);
        let seat = format!("Seat {}", i + 1);
        let current = i == seats[0];
        let rival = i == seats[1];
        let b = hit(ui, row.with_max_x(r.right() - 48.), ("icm seat", i));
        b.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, current, seat.clone()));
        if b.clicked() {
            if rival {
                seats.swap(0, 1);
            } else {
                seats[0] = i;
            }
        }
        let col = if current {
            MINT
        } else if rival {
            GOLD
        } else {
            TEXT
        };
        if current || b.hovered() || b.has_focus() {
            ui.painter()
                .rect_filled(row, 7, if current { rgb(25, 60, 62) } else { WELL });
        }
        if b.has_focus() {
            outline(ui, row, 7, MINT);
        }
        let cy = row.center().y - if step >= 40. { 4. } else { 1. };
        label(ui, pos2(x + 7., cy), &seat, 14., col);
        let stack = number(player.stack, 2);
        right(
            ui,
            pos2(columns[0], cy),
            &stack,
            if stack.len() > 8 { 13. } else { 14. },
            col,
        );
        right(
            ui,
            pos2(columns[1], cy),
            number(player.expected_prize, 2),
            14.,
            TEXT,
        );
        right(
            ui,
            pos2(columns[2], cy),
            player.prize_share.map_or("—".into(), percent),
            14.,
            TEXT,
        );
        meter(
            ui,
            rect(x + 7., row.bottom() - 4., columns[0] - x - 7., 3.),
            player.stack / total,
            col,
        );
        let v = Rect::from_center_size(
            pos2(r.right() - 21., row.center().y),
            vec2(40., row.height().min(28.)),
        );
        if current {
            ui.painter()
                .text(v.center(), Align2::CENTER_CENTER, "You", bold(12.), MINT);
        } else {
            let vs = hit(ui, v, ("icm opponent", i));
            vs.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, true, rival, format!("Opponent {seat}"))
            });
            if vs.clicked() {
                seats[1] = i;
            }
            ui.painter()
                .rect_filled(v, 6, if rival { GOLD } else { WELL });
            if vs.hovered() || vs.has_focus() {
                outline(ui, v, 6, GOLD);
            }
            ui.painter().text(
                v.center(),
                Align2::CENTER_CENTER,
                "VS",
                bold(12.),
                if rival { INK } else { MUTED },
            );
        }
    }
    let top = y + 87. + n as f32 * step;
    let player = &players[seats[0]];
    if r.bottom() - top >= 142. {
        let y = top + 22.;
        for (j, (name, value, color)) in [
            ("Your chips", Some(player.stack / total), BLUE),
            ("Your prize share", player.prize_share, MINT),
        ]
        .into_iter()
        .enumerate()
        {
            let p = pos2(x, y + j as f32 * 39.);
            label(ui, p, name, 14., TEXT);
            right(
                ui,
                pos2(r.right(), p.y),
                value.map_or("—".into(), percent),
                14.,
                color,
            );
            meter(
                ui,
                rect(x, p.y + 13., w, 5.),
                value.unwrap_or_default(),
                color,
            );
        }
    }
    let note = if player.prize_share.is_none() {
        "The prize pool is zero, so each seat earns zero and its pool share is undefined."
    } else {
        "Prize EV is your average payout. A chip can be worth more to a short stack than to the chip leader."
    };
    paragraph(ui, r.with_min_y(r.bottom() - 53.), note, MUTED);
}

fn finishes(ui: &Ui, r: Rect, table: &Table, seat: usize) {
    let p = &table.field.players()[seat];
    let x = r.left();
    let y = r.top();
    heading(ui, pos2(x, y + 13.), "Finish odds", 19., TEXT);
    right(
        ui,
        pos2(r.right(), y + 13.),
        format!("Seat {}", seat + 1),
        14.,
        MINT,
    );
    label(ui, pos2(x, y + 41.), "Before the all-in", 14., MUTED);
    let center = x + r.width() * 0.58;
    label(ui, pos2(x, y + 72.), "Place", 13., MUTED);
    right(ui, pos2(center, y + 72.), "Chance", 13., MUTED);
    right(ui, pos2(r.right(), y + 72.), "Prize", 13., MUTED);
    let step = ((r.height() - 163.) / p.finish.len() as f32).min(67.);
    for (i, &prob) in p.finish.iter().enumerate() {
        let prize = table.prizes.get(i).copied().unwrap_or_default();
        let top = y + 87. + i as f32 * step;
        let cy = top + step * 0.40;
        label(ui, pos2(x, cy), format!("#{}", i + 1), 14., MUTED);
        right(ui, pos2(center, cy), percent(prob), 15., TEXT);
        let color = if prize > 0. { MINT } else { MUTED };
        right(ui, pos2(r.right(), cy), number(prize, 2), 15., color);
        meter(
            ui,
            rect(
                x,
                top + step * 0.82,
                r.width(),
                if step > 36. { 5. } else { 3. },
            ),
            prob,
            color,
        );
    }
    let top = y + 87. + step * p.finish.len() as f32;
    if r.bottom() - top >= 138. {
        let paid_places = table.prizes.partition_point(|&prize| prize > 0.);
        let paid = if paid_places == p.finish.len() {
            1.
        } else {
            p.finish[..paid_places].iter().sum()
        };
        label(ui, pos2(x, top + 33.), "Paid finish", 15., TEXT);
        right(ui, pos2(r.right(), top + 33.), percent(paid), 16., MINT);
    }
    paragraph(
        ui,
        r.with_min_y(r.bottom() - 71.),
        "ICM assumes equal skill. Each place goes to a player in proportion to their share of the remaining chips.",
        MUTED,
    );
}

fn comparison(ui: &Ui, r: Rect, risk: &icm::AllIn) {
    let x = r.left();
    let y = r.top();
    let w = r.width();
    let end = r.right();
    let p = ui.painter();
    label(
        ui,
        pos2(x, y + 45.),
        format!(
            "All-in · {} chips each · No ties or dead chips",
            number(risk.effective_stack, 2)
        ),
        14.,
        MUTED,
    );
    let now = rect(x, y + 64., w, 41.);
    p.rect_filled(now, 7, WELL);
    heading(
        ui,
        now.left_center() + vec2(11., 0.),
        "Prize EV now",
        15.,
        TEXT,
    );
    right(
        ui,
        now.right_center() - vec2(11., 0.),
        number(risk.before, 6),
        19.,
        TEXT,
    );
    for (i, (title, after, delta, color)) in [
        ("Win", risk.after_win, risk.gain, MINT),
        ("Lose", risk.after_loss, -risk.loss, CORAL),
    ]
    .into_iter()
    .enumerate()
    {
        let cy = y + 129. + i as f32 * 43.;
        label(ui, pos2(x, cy), title, 15., color);
        right(ui, pos2(x + w * 0.53, cy), number(after, 6), 15., TEXT);
        let sign = if delta > 0. { "+" } else { "" };
        right(
            ui,
            pos2(end, cy),
            format!("{sign}{}", number(delta, 6)),
            15.,
            color,
        );
        let scale = risk.loss.max(risk.gain);
        if scale > 0. {
            meter(ui, rect(x, cy + 15., w, 4.), delta.abs() / scale, color);
        }
    }
    let Some(t) = &risk.threshold else {
        heading(ui, pos2(x, y + 230.), "Equal payouts", 19., GOLD);
        paragraph(
            ui,
            r.with_min_y(y + 258.),
            "Every seat earns the same prize, win or lose. Any win rate keeps that value. Break-even, risk premium and bubble factor are undefined. This model uses no cards or ranges.",
            TEXT,
        );
        return;
    };
    let y = y + 225. + (r.height() - 426.).max(0.) * 0.20;
    heading(ui, pos2(x, y), "Break-even", 17., TEXT);
    right(
        ui,
        pos2(end, y),
        format!("{:.6}%", 100. * t.break_even),
        23.,
        GOLD,
    );
    let bar = rect(x, y + 26., w, 8.);
    meter(ui, bar, 0.5, BLUE);
    let mark = x + w * t.break_even as f32;
    p.rect_filled(bar.with_min_x(bar.center().x).with_max_x(mark), 2, GOLD);
    p.vline(bar.center().x, y + 22. ..=y + 38., Stroke::new(2., TEXT));
    p.circle_filled(pos2(mark, bar.center().y), 5., GOLD);
    label(ui, pos2(x, y + 54.), "50% in chips", 13., BLUE);
    right(ui, pos2(end, y + 54.), "Prize break-even", 13., GOLD);
    let premium = t.risk_premium_pp();
    label(ui, pos2(x, y + 87.), "Risk premium", 15., TEXT);
    right(
        ui,
        pos2(end, y + 87.),
        format!("{premium:+.4} pp"),
        16.,
        GOLD,
    );
    label(
        ui,
        pos2(x, y + 113.),
        "Bubble factor · loss / gain",
        14.,
        TEXT,
    );
    right(
        ui,
        pos2(end, y + 113.),
        format!("{}×", number(t.bubble_factor, 6)),
        15.,
        TEXT,
    );
    let text = if premium == 0. {
        "Equal gains and losses mean no premium. A 50% flip preserves prize value. No cards or ranges enter this model."
    } else {
        "The premium is the extra win rate above a 50% flip, in percentage points. ICM uses no cards or ranges and cannot predict your win rate."
    };
    paragraph(ui, r.with_min_y(y + 135.), text, MUTED);
}
