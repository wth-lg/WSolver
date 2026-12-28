//! A preflop price from a recorded hand. Only a new hand or changed odds run ICM.
mod detail;

use super::*;
use icm::call::{BUBBLE, Report, Threshold, price};

pub(super) struct Panel {
    report: Report,
    win: String,
    tie: String,
    error: Option<String>,
    page: Page,
}

enum Page {
    Price,
    Stacks(bool),
    Edit { text: String, error: Option<String> },
}

fn odds(bp: u16) -> String {
    format!("{}.{:02}", bp / 100, bp % 100)
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_owned()
}

fn basis_points(s: &str) -> Option<u16> {
    if s.len() > 6 {
        return None;
    }
    let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
    if whole.is_empty()
        || frac.len() > 2
        || !whole
            .bytes()
            .chain(frac.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return None;
    }
    format!("{whole}{frac:0<2}")
        .parse()
        .ok()
        .filter(|&p| p <= 10_000)
}

fn signed(n: f64) -> String {
    let sign = if n > 0. {
        "+"
    } else if n < 0. {
        "−"
    } else {
        ""
    };
    format!("{sign}{}", number(n.abs(), 3))
}

fn color(n: f64) -> Color32 {
    if n > 0. {
        MINT
    } else if n < 0. {
        CORAL
    } else {
        TEXT
    }
}

fn needed(threshold: Threshold) -> String {
    match threshold {
        Threshold::BreakEven { win, .. } => percent(win),
        Threshold::Indifferent => "Equal value".into(),
        Threshold::AlwaysAhead => "Always ahead".into(),
        Threshold::AlwaysBehind => "Always behind".into(),
    }
}

fn line(ui: &Ui, p: Pos2, text: impl ToString, size: f32, color: Color32) {
    let text = text.to_string();
    let font = if size >= 17. {
        bold(size)
    } else {
        FontId::proportional(size)
    };
    let r = ui
        .painter()
        .text(p, Align2::LEFT_CENTER, &text, font, color);
    readout(ui, r, ("call", p.x as i32, p.y as i32), || text.clone());
}

pub(super) fn go(ui: &Ui, focus: &str) {
    // The destination may be drawn in this pass. Its first button must wait for a new press.
    ui.input_mut(|input| {
        input.consume_key(Modifiers::NONE, Key::Enter);
        input.consume_key(Modifiers::NONE, Key::Space);
    });
    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(focus)));
    ui.ctx().request_discard("Change preflop call view");
}

/// egui drops focus before dispatching even a repeated Escape.
pub(super) fn entry(ui: &Ui, area: Rect, name: &str, accent: Option<Color32>) -> bool {
    let id = ui.make_persistent_id(name);
    if ui.input(|i| i.key_pressed(Key::Escape)) && !fresh(ui) {
        ui.memory_mut(|m| {
            if m.had_focus_last_frame(id) && m.allows_interaction(ui.layer_id()) {
                m.request_focus(id);
            }
        });
    }
    button(ui, area, name, accent)
}

pub(super) fn fresh(ui: &Ui) -> bool {
    ui.is_enabled()
        && ui.input(|i| {
            i.focused
                && !i
                    .events
                    .iter()
                    .any(|event| matches!(event, Event::Key { repeat: true, .. }))
        })
}

fn field(ui: &mut Ui, r: Rect, name: &str, value: &mut String) -> bool {
    line(ui, r.left_top(), name, 14., MUTED);
    let r = r.with_min_y(r.top() + 14.);
    ui.painter().rect_filled(r, 7, WELL);
    let edit = TextEdit::singleline(value)
        .char_limit(7)
        .id(ui.make_persistent_id(name))
        .font(FontId::proportional(17.))
        .frame(Frame::NONE)
        .margin(0);
    let response = ui.put(r.shrink2(vec2(8., 5.)), edit);
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(name));
    outline(ui, r, 7, if response.has_focus() { MINT } else { LINE });
    response.changed()
}

impl Panel {
    pub(super) fn new() -> Self {
        Self::from_report(price(BUBBLE).expect("checked preflop example"))
    }

    fn from_report(report: Report) -> Self {
        Self {
            win: odds(report.spot.win_bp),
            tie: odds(report.spot.tie_bp),
            report,
            error: None,
            page: Page::Price,
        }
    }

    pub(super) fn back(&mut self, ui: &Ui, strip: Rect) -> bool {
        let (title, focus) = match self.page {
            Page::Price => ("Back to ICM", "Preflop call"),
            Page::Stacks(_) => ("Back to call", "Hand & stacks"),
            Page::Edit { .. } => ("Cancel edit", "Edit spot"),
        };
        let tab = strip.with_max_x(strip.left() + 118.);
        label(
            ui,
            tab.right_center() + vec2(10., 0.),
            "Esc  ·  Preflop call",
            14.,
            MUTED,
        );
        let click = button(ui, tab, title, None);
        if fresh(ui) && (click || holdem::key(ui, Key::Escape)) {
            go(ui, focus);
            let leave = matches!(self.page, Page::Price);
            self.page = Page::Price;
            return leave;
        }
        false
    }

    fn reprice(&mut self) -> Result<(), String> {
        let mut spot = self.report.spot.clone();
        let hint = "Enter 0 to 100 for each chance, with up to two decimal places.";
        spot.win_bp = basis_points(&self.win).ok_or(hint)?;
        spot.tie_bp = basis_points(&self.tie).ok_or(hint)?;
        spot.loss_bp = 10_000u16
            .checked_sub(spot.win_bp + spot.tie_bp)
            .ok_or("Win and tie together cannot exceed 100%.")?;
        self.report = spot.price()?;
        Ok(())
    }

    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        match &mut self.page {
            Page::Stacks(alt) => return detail::stacks(ui, body, &self.report, alt),
            Page::Edit { text, error } => {
                if let Some(report) = detail::edit(ui, body, text, error) {
                    *self = Self::from_report(report);
                    go(ui, "Edit spot");
                }
                return;
            }
            Page::Price => {}
        }
        let left = body.with_max_x(body.left() + (body.width() * 0.38).min(452.));
        let right = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let a = left.shrink(20.);
        let b = right.shrink(20.);
        let p = b.min + vec2(0., 12.);
        line(ui, p, "Your chances at showdown", 20., TEXT);
        let pad = (b.height() - 512.).clamp(0., 110.) * 0.15;
        let y = b.top() + 50. + pad;
        let mut changed = field(ui, rect(b.left(), y, 100., 46.), "Win (%)", &mut self.win);
        changed |= field(
            ui,
            rect(b.left() + 112., y, 100., 46.),
            "Tie (%)",
            &mut self.tie,
        );
        if button(
            ui,
            rect(b.right() - 236., y + 12., 115., 34.),
            "Try 50% wins",
            Some(MINT),
        ) && fresh(ui)
        {
            self.win = "50".into();
            changed = true;
        }
        if button(
            ui,
            rect(b.right() - 111., y + 12., 111., 34.),
            "Reset example",
            None,
        ) && fresh(ui)
        {
            *self = Self::new();
            ui.ctx().request_discard("Reset preflop example");
        } else if changed {
            self.error = self.reprice().err();
            ui.ctx().request_discard("Show the edited price");
        }
        ledger(ui, a, &self.report);
        if let Some(error) = &self.error {
            line(ui, pos2(b.left(), y + 82.), error, 15., CORAL);
            return;
        }
        line(
            ui,
            pos2(b.left() + 222., y + 28.),
            format!("Lose {}%", odds(self.report.spot.loss_bp)),
            14.,
            MUTED,
        );
        results(ui, b.with_min_y(y + 68. + pad), &self.report);
        let y = a.bottom() - 36.;
        if entry(
            ui,
            rect(a.left(), y, a.width() * 0.55, 36.),
            "Hand & stacks",
            None,
        ) && fresh(ui)
        {
            self.page = Page::Stacks(false);
            go(ui, "Back to call");
        }
        if entry(
            ui,
            rect(
                a.left() + a.width() * 0.55 + 10.,
                y,
                a.width() * 0.45 - 10.,
                36.,
            ),
            "Edit spot",
            None,
        ) && fresh(ui)
        {
            self.page = Page::Edit {
                text: serde_json::to_string_pretty(&self.report.spot).unwrap(),
                error: None,
            };
            go(ui, "Tournament JSON");
        }
    }
}

fn ledger(ui: &Ui, a: Rect, r: &Report) {
    let s = &r.spot;
    let o = &r.observed;
    let scale = ((a.height() - 60.) / 452.).clamp(0.97, 1.25);
    let at = |y| a.min + vec2(0., y * scale);
    let paid = s.payouts.iter().filter(|&&x| x > 0).count();
    let players = format!("{} players left   ·   {paid} paid", s.remaining);
    line(ui, at(10.), players, 15., GOLD);
    let unit = if r.cost == 1 { "chip" } else { "chips" };
    line(ui, at(48.), format!("Call {} {unit}?", r.cost), 26., TEXT);
    let bettor = &s.table[r.opponent].id;
    let size = if s.hero.len().max(bettor.len()) > 10 {
        13.
    } else {
        16.
    };
    let hero = format!("You ({}) paid {}.", s.hero, o.fold.committed[r.hero]);
    let shove = format!("{bettor} is all-in for {}.", o.fold.committed[r.opponent]);
    line(ui, at(85.), hero, size, TEXT);
    line(ui, at(110.), shove, size, TEXT);
    let blinds = format!(
        "Blinds {} / {}   ·   Ante {} each",
        s.blinds[0], s.blinds[1], s.uniform_ante
    );
    line(ui, at(139.), blinds, 14., MUTED);
    let refund = o.win.uncalled.map_or(0, |(_, n)| n);
    for (i, (label, amount)) in [
        ("Pot with the full bet", r.gross_pot.to_string()),
        ("Your call", format!("+{}", r.cost)),
        (
            "Unmatched bet returned",
            if refund == 0 {
                "0".into()
            } else {
                format!("−{refund}")
            },
        ),
        ("Contested pot", r.call_pot.to_string()),
    ]
    .into_iter()
    .enumerate()
    {
        let p = at(180. + i as f32 * 53.);
        if i == 3 {
            ui.painter().rect_filled(
                rect(a.left() - 7., p.y - 19., a.width() + 14., 38.),
                7,
                WELL,
            );
        }
        line(ui, p, label, if i == 3 { 17. } else { 15. }, TEXT);
        line(
            ui,
            pos2(a.right() - 125., p.y),
            amount,
            17.,
            if i == 3 { MINT } else { TEXT },
        );
    }
    let split = format!(
        "Tie   ·   You get {} chips, they get {}.",
        o.tie.received[r.hero],
        o.tie.received[r.opponent] - u64::from(refund)
    );
    line(
        ui,
        at(382.),
        &split,
        if split.len() > 45 { 13. } else { 15. },
        TEXT,
    );
    line(
        ui,
        at(406.),
        "Odd chips go clockwise after the button.",
        14.,
        MUTED,
    );
    let facing = if o.loss.stacks[r.hero] == 0 {
        "If you lose, you’re out."
    } else {
        "You cover the all-in."
    };
    line(ui, at(442.), facing, 16., GOLD);
}

fn results(ui: &Ui, b: Rect, r: &Report) {
    let o = &r.observed;
    let scale = ((b.height() - 72.) / 322.).clamp(0.97, 1.25);
    let at = |y| b.min + vec2(0., y * scale);
    line(ui, at(10.), "Calling compared with folding", 18., TEXT);
    let w = (b.width() - 12.) / 2.;
    for (i, (name, fold, c)) in [
        ("Expected chips", o.fold.stacks[r.hero] as f64, &o.chips),
        ("Expected prize units", o.fold.gross[r.hero], &o.prizes),
    ]
    .into_iter()
    .enumerate()
    {
        let area = rect(b.left() + i as f32 * (w + 12.), at(32.).y, w, 124. * scale);
        ui.painter().rect_filled(area, 10, WELL);
        let p = |y| area.min + vec2(14., y * scale);
        line(ui, p(20.), name, 15., MUTED);
        line(ui, p(51.), signed(c.delta), 26., color(c.delta));
        let values = format!("Fold {}   ·   Call {}", number(fold, 3), number(c.call, 3));
        line(ui, p(81.), values, 15., TEXT);
        let threshold = match c.threshold {
            Threshold::BreakEven { win, .. } => format!("Win needed   {}", percent(win)),
            Threshold::Indifferent => "Calling and folding are equal".into(),
            Threshold::AlwaysAhead => "Calling always gains".into(),
            Threshold::AlwaysBehind => "Calling always loses value".into(),
        };
        line(ui, p(106.), threshold, 14., MUTED);
    }
    let rule = format!(
        "Win needed means outright wins to break even with ties fixed at {}%.",
        odds(r.spot.tie_bp)
    );
    line(ui, at(177.), rule, 14., MUTED);
    if let (Some(alt), Some(other)) = (&r.alternative, &r.spot.alternate_outside)
        && !other.is_empty()
    {
        let total = other.iter().copied().map(u64::from).sum::<u64>();
        let title = format!("Prize units with the same {total} chips at other tables");
        line(ui, at(215.), title, 18., TEXT);
        let col = |i: usize, y| {
            pos2(
                b.left() + b.width() * [0., 0.29, 0.45, 0.61, 0.8][i],
                at(y).y,
            )
        };
        for (i, title) in ["Outside stacks", "Fold", "Call", "Change", "Win needed"]
            .into_iter()
            .enumerate()
        {
            line(ui, col(i, 245.), title, 14., MUTED);
        }
        let original: Vec<_> = r.spot.outside.iter().map(|s| s.stack).collect();
        for (i, (seats, row)) in [(&original, o), (other, alt)].into_iter().enumerate() {
            let y = 272. + i as f32 * 27.;
            let mut name = seats
                .iter()
                .map(u32::to_string)
                .collect::<Vec<_>>()
                .join(" / ");
            if name.len() > 18 {
                name = if i == 0 { "Original" } else { "Alternative" }.into();
            }
            line(ui, col(0, y), name, 15., TEXT);
            line(ui, col(1, y), number(row.fold.gross[r.hero], 3), 15., TEXT);
            line(ui, col(2, y), number(row.prizes.call, 3), 15., TEXT);
            line(
                ui,
                col(3, y),
                signed(row.prizes.delta),
                17.,
                color(row.prizes.delta),
            );
            line(ui, col(4, y), needed(row.prizes.threshold), 14., TEXT);
        }
    }
    let msg = if r
        .alternative
        .as_ref()
        .is_some_and(|alt| alt.prizes.delta * o.prizes.delta < 0.)
    {
        "Changing the outside stacks flips the prize decision. The chip value stays the same."
    } else if o.chips.delta > 0. && o.prizes.delta < 0. {
        "You gain chips on average, but losing can cost more in prizes than winning adds."
    } else if matches!(o.prizes.threshold, Threshold::Indifferent) {
        "At these odds, calling and folding have the same expected prize."
    } else {
        "Prize value depends on everyone’s stack and how many places pay."
    };
    line(
        ui,
        at(if r.alternative.is_some() && !r.spot.outside.is_empty() {
            331.
        } else {
            215.
        }),
        msg,
        14.,
        TEXT,
    );
    let model =
        "ICM assumes equal skill. You supply the odds. No cards or future play are inferred.";
    line(ui, b.left_bottom() - vec2(0., 27.), model, 14., MUTED);
}
