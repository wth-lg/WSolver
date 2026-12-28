use super::prizes::Settings;
use crate::desktop::paint::*;
use chop_solver::{
    cards::card_name,
    equity::{combo_cards, combo_index},
    range::parse_range,
};
use eframe::egui::*;
use wsolver::table::{
    Action, Game, MAX_SEATS, Node, Tree, deals,
    train::{Report, Stop, Unavailable},
};

struct Holding {
    id: u16,
    name: String,
}

struct Choice {
    action: Action,
    name: String,
    probability: f32,
    frequency: String,
    ev: String,
    full: Option<String>,
}

pub(super) struct Position {
    line: Vec<(usize, Action)>,
    selected: [usize; MAX_SEATS],
    details: bool,
}

pub(super) struct Study {
    game: Game,
    tree: Tree,
    report: Report,
    hands: Vec<Vec<Holding>>,
    selected: [usize; MAX_SEATS],
    line: Vec<(usize, Action)>,
    current: usize,
    history: String,
    reach: Result<String, &'static str>,
    choices: Vec<Choice>,
    counts: String,
    rounds: String,
    details: bool,
    comparison: String,
    figures: [Figures; 2],
    seat_info: Vec<String>,
    prizes: Option<String>,
}

struct Figures {
    mean: String,
    values: Vec<[String; 2]>,
    before: Vec<String>,
}

fn amount(n: f64, details: bool) -> String {
    if !details {
        if n == 0. {
            return "0".into();
        }
        if n.abs() < 0.001 {
            return if n < 0. { ">-0.001" } else { "<0.001" }.into();
        }
        if n.abs() > 1e10 {
            return if n < 0. { "<-10B" } else { ">10B" }.into();
        }
        if n.abs() >= 1e6 {
            return format!("{:.2}M", n / 1e6);
        }
        let digits = if n.abs() >= 1000. { 1 } else { 3 };
        return format!("{n:.digits$}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into();
    }
    if n != 0. && (n.abs() < 0.000001 || n.abs() >= 1e10) {
        format!("{n:.2e}")
    } else if n.abs() >= 10_000_000. {
        format!("{n:.0}")
    } else if n.abs() >= 1000. {
        format!("{n:.2}")
    } else {
        format!("{n:.6}")
    }
}

pub(super) fn percent(p: f64, details: bool) -> String {
    if p <= 0. {
        "0%".into()
    } else if p >= 1. {
        "100%".into()
    } else if !details && p < 0.0001 {
        "<0.01%".into()
    } else if !details && p > 0.9999 {
        ">99.99%".into()
    } else if !details {
        format!("{:.2}%", 100. * p)
    } else if p > 0.999999 {
        ">99.9999%".into()
    } else if p < 0.000001 {
        format!("{:.2e}%", 100. * p)
    } else {
        format!("{:.4}%", 100. * p)
    }
}

pub(super) fn describe(a: Action, bet: u32, stack: u32, price: u32) -> String {
    match a {
        Action::Fold => "Fold".into(),
        Action::Check => "Check".into(),
        Action::RaiseTo(to) if to == stack => format!("Shove to {to}"),
        Action::RaiseTo(to) => format!("Raise to {to}"),
        Action::Call if price >= stack => format!("Call {} all-in", stack - bet),
        Action::Call => format!("Call {}", price - bet),
    }
}

impl Study {
    pub fn new(
        game: Game,
        tree: Tree,
        report: Report,
        ranges: &[&str],
        table: &deals::Table,
        settings: Settings,
        baseline: Vec<f64>,
    ) -> Result<Self, String> {
        let mut hands = Vec::new();
        for (seat, range) in ranges.iter().enumerate() {
            let mut list = Vec::new();
            for combo in parse_range(range, &[]).map_err(|e| e.to_string())? {
                let [a, b] = combo.cards;
                let id = combo_index(a, b) as u16;
                let [a, b] = combo_cards(id as usize).map(card_name);
                list.push(Holding {
                    id,
                    name: format!("{a}{b}"),
                });
            }
            // Keep blocked hands inspectable, after the live choices.
            let decision = report.decisions.iter().find(|d| d.actor == seat);
            list.sort_unstable_by_key(|h| {
                (
                    decision
                        .is_some_and(|d| d.hands.binary_search_by_key(&h.id, |x| x.combo).is_err()),
                    h.id,
                )
            });
            hands.push(list);
        }
        let deals = table.deals().len();
        let nodes = tree.node_count();
        let counts = format!(
            "{deals} deal{}   ·   {} boards per deal   ·   {nodes} node{}",
            if deals == 1 { "" } else { "s" },
            table.boards_per_deal,
            if nodes == 1 { "" } else { "s" }
        );
        let rounds = format!("{} / {} rounds", report.iterations, settings.rounds);
        let prizes = settings.payouts.map(|payouts| {
            let places = payouts
                .iter()
                .map(|v| {
                    let decimal = v.to_string();
                    if decimal.len() > 13 {
                        format!("{v:?}")
                    } else {
                        decimal
                    }
                })
                .collect::<Vec<_>>();
            format!("Prizes   {}", places.join("  /  "))
        });
        let unit = if prizes.is_some() {
            "prize units"
        } else {
            "chips"
        };
        let deep = prizes.is_some() && game.stacks.iter().any(|&s| s >= 100_000);
        let seat_info = report.seats.iter().enumerate().map(|(i, seat)| {
            let before = baseline.get(i).map_or(String::new(), |b| format!("Before posting   {b:?}\n"));
            format!("Seat {} · {unit}\n{before}Net EV   {:?}\nGain   {:?}\nMean gain   {:?}\nTarget   {:?}",
                i + 1, seat.ev, seat.gain, report.mean_gain, settings.target)
        }).collect();
        let figures = [false, true].map(|details| {
            let n = settings.target;
            let mut target = if details {
                format!("{n:?}")
            } else {
                n.to_string()
            };
            if target.len() > 13 {
                target = if details {
                    format!("{n:.3e}")
                } else {
                    amount(n, false)
                };
                if !target.starts_with(['<', '>']) {
                    target.insert(0, '≈');
                }
            }
            let mean = format!(
                "Avg. gain / target ({unit})     {}  /  {target}",
                amount(report.mean_gain, details)
            );
            let cell = |n: f64| {
                let value = amount(n, details);
                if deep && value.len() > 9 {
                    format!("{n:.2e}")
                } else {
                    value
                }
            };
            let values = report
                .seats
                .iter()
                .map(|v| [cell(v.ev), cell(v.gain)])
                .collect();
            Figures {
                mean,
                values,
                before: baseline.iter().copied().map(cell).collect(),
            }
        });
        let mut study = Self {
            game,
            tree,
            report,
            hands,
            selected: [0; MAX_SEATS],
            line: Vec::new(),
            counts,
            rounds,
            figures,
            seat_info,
            details: false,
            comparison: String::new(),
            prizes,
            current: 0,
            history: String::new(),
            reach: Ok(String::new()),
            choices: Vec::new(),
        };
        study.refresh();
        Ok(study)
    }

    // Repricing changes the utility only. Hand ordering and public actions
    // come from the same ranges and tree, independently of the new policy.
    pub fn position(&self) -> Position {
        Position {
            line: self.line.clone(),
            selected: self.selected,
            details: self.details,
        }
    }

    pub fn resume(&mut self, position: Position) -> Result<(), String> {
        self.tree.replay(&position.line)?;
        self.line = position.line;
        self.selected = position.selected;
        self.details = position.details;
        self.refresh();
        Ok(())
    }

    // Only the active holding needs formatted action rows. A hand change
    // never modifies the public history or conditions another seat's policy.
    pub(super) fn history(tree: &Tree, game: &Game, line: &[(usize, Action)]) -> String {
        if let Some(&(seat, a)) = line.last() {
            let prev = tree.replay(&line[..line.len() - 1]).unwrap();
            let last = describe(
                a,
                prev.bets()[seat],
                game.stacks[seat] - game.ante,
                *prev.bets().iter().max().unwrap(),
            );
            format!("Step {}   ·   Seat {}   ·   {last}", line.len(), seat + 1)
        } else {
            "Start of hand   ·   Blinds and antes posted".into()
        }
    }

    fn refresh(&mut self) {
        let node = self
            .tree
            .replay(&self.line)
            .expect("only legal actions enter the line");
        self.current = node.index();
        self.history = Self::history(&self.tree, &self.game, &self.line);

        self.choices.clear();
        let Some(seat) = node.actor() else {
            return;
        };
        let id = self.hands[seat][self.selected[seat]].id;
        let hand = match self.report.hand(self.current, id) {
            Ok(h) => h,
            Err(why) => {
                self.reach = Err(if why == Unavailable::NoCompatibleDeal {
                    "This hand blocks every compatible deal."
                } else {
                    "This hand has no reach on this line."
                });
                return;
            }
        };
        let Some(values) = &hand.action_ev else {
            self.reach = Err("No conditional values for this hand.");
            return;
        };
        self.reach = Ok(format!(
            "Hand + line   {}     ·     Own reach   {}",
            percent(hand.reach(), self.details),
            percent(hand.own_reach, self.details)
        ));
        let price = *node.bets().iter().max().unwrap();
        let unit = self.prizes.as_ref().map_or("chips", |_| "prize units");
        for ((action, _), (&p, &value)) in node.choices().zip(hand.strategy.iter().zip(values)) {
            let name = describe(
                action,
                node.bets()[seat],
                self.game.stacks[seat] - self.game.ante,
                price,
            );
            self.choices.push(Choice {
                action,
                name,
                probability: p as f32,
                frequency: percent(p, self.details),
                ev: amount(value, self.details),
                full: self.details.then(|| format!(
                    "Net EV   {value:?} {unit}\nFrequency   {:?}%\nHand + line   {:?}%\nOwn reach   {:?}%",
                    100. * p, 100. * hand.reach(), 100. * hand.own_reach)),
            });
        }
        let best = (0..values.len())
            .max_by(|&a, &b| values[a].total_cmp(&values[b]))
            .unwrap();
        let next = (0..values.len())
            .filter(|&i| i != best)
            .map(|i| values[i])
            .reduce(f64::max);
        self.comparison = match next {
            None => "Only one action".into(),
            Some(v) if v == values[best] => "Tied for highest value".into(),
            Some(v) => format!(
                "{} leads by {} {unit}",
                self.choices[best].name,
                amount(values[best] - v, self.details)
            ),
        };
    }

    pub(super) fn at_start(&self) -> bool {
        self.line.is_empty()
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, preset: Option<usize>) {
        let left = body.with_max_x(body.left() + body.width() * 0.462);
        let right_panel = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right_panel);
        let node = self.tree.node(self.current).unwrap();
        self.seats(ui, left.shrink(16.), node, preset);
        let r = right_panel.shrink(16.);
        let top = r.top();
        for (details, text, offset) in [(false, "Simple", 320.), (true, "Details", 242.)] {
            let selected = details == self.details;
            if button(
                ui,
                rect(r.right() - offset, top, 74., 32.),
                text,
                selected.then_some(BLUE),
            ) && !selected
            {
                self.details = details;
                self.refresh();
                ui.ctx().request_discard("Change number format");
                return;
            }
        }
        if !self.line.is_empty() {
            if button(ui, rect(r.right() - 160., top, 74., 32.), "Back", None) {
                self.line.pop();
                self.refresh();
                ui.ctx().request_discard("Step back");
                return;
            }
            if button(ui, rect(r.right() - 78., top, 78., 32.), "Start", None) {
                self.line.clear();
                self.refresh();
                ui.ctx().request_discard("Restart line");
                return;
            }
        }
        label(ui, pos2(r.left(), top + 48.), &self.history, 14., MUTED);
        let Some(seat) = node.actor() else {
            terminal(ui, r, node, self.game.ante);
            return;
        };
        heading(
            ui,
            pos2(r.left(), top + 16.),
            format_args!("Seat {} to act", seat + 1),
            22.,
            TEXT,
        );
        let old = self.selected[seat];
        picker(
            ui,
            r.with_min_y(top + 70.),
            seat,
            &self.hands[seat],
            &mut self.selected[seat],
        );
        if old != self.selected[seat] {
            self.refresh();
            ui.ctx().request_discard("Inspect holding");
            return;
        }
        match &self.reach {
            Err(reason) => {
                heading(ui, pos2(r.left(), top + 167.), reason, 16., GOLD);
                label(
                    ui,
                    pos2(r.left(), top + 198.),
                    "Choose another hand to see actions and values.",
                    14.,
                    MUTED,
                );
                return;
            }
            Ok(reach) => label(ui, pos2(r.left(), top + 138.), reach, 14., MUTED),
        }
        let provisional = self.report.stopped == Stop::Iterations;
        let scope = if provisional {
            "Provisional EV"
        } else {
            "Model EV"
        };
        heading(
            ui,
            pos2(r.left(), top + 166.),
            format_args!("{scope}   ·   {}", self.comparison),
            14.,
            if provisional { GOLD } else { BLUE },
        );
        let y = top + 195.;
        let prize_mode = self.prizes.is_some();
        label(
            ui,
            pos2(r.left() + 10., y),
            "Play an action (chips)",
            14.,
            MUTED,
        );
        right(ui, pos2(r.right() - 139., y), "Frequency", 14., MUTED);
        let unit = if prize_mode { "prizes" } else { "chips" };
        right(
            ui,
            pos2(r.right() - 11., y),
            format_args!("Net EV ({unit})"),
            14.,
            MUTED,
        );
        let h = ((r.height() - 259.) / self.choices.len() as f32).min(58.);
        for (i, row) in self.choices.iter().enumerate() {
            let area = rect(r.left(), y + 15. + h * i as f32, r.width(), h - 4.);
            if choice(ui, area, row, unit) {
                self.line.push((seat, row.action));
                self.refresh();
                ui.ctx().request_discard("Play public action");
                return;
            }
        }
        let info = y + 15. + h * self.choices.len() as f32 + 14.;
        if r.bottom() - info >= 116. {
            heading(
                ui,
                pos2(r.left(), info + 8.),
                if prize_mode {
                    "How ICM works"
                } else {
                    "How to read this hand"
                },
                15.,
                TEXT,
            );
            paragraph(
                ui,
                r.with_min_y(info + 26.),
                if prize_mode {
                    "ICM assumes equal skill. Your chip share is your chance of first place. If players bust together, larger starting stacks finish higher. Tied stacks share prizes."
                } else {
                    "Hand + line counts the deal and earlier actions. Own reach counts just this seat’s moves. EV averages outcomes after each choice."
                },
                MUTED,
            );
        }
        paragraph(
            ui,
            r.with_min_y(r.bottom() - 42.),
            "Only the action passes to the next seat. The mix uses all compatible deals. Small EV differences can shift with more rounds.",
            MUTED,
        );
    }

    pub(super) fn seat_table(
        ui: &Ui,
        r: Rect,
        node: Node<'_>,
        g: &Game,
        exact: Option<&Self>,
    ) -> f32 {
        let count = g.stacks.len();
        let prizes = exact.is_some_and(|s| s.prizes.is_some());
        let pot: u64 = node.bets().iter().map(|&b| u64::from(b + g.ante)).sum();
        let x = r.left();
        let top = r.top();
        let title = if node.actor().is_some() {
            "Pot"
        } else {
            "Posted"
        };
        heading(
            ui,
            pos2(x, top + 15.),
            format_args!("{title}  {pot} chips"),
            if g.big_blind >= 1_000_000 { 16. } else { 21. },
            TEXT,
        );
        right(
            ui,
            pos2(r.right(), top + 6.),
            format_args!("Blinds {} / {}", g.small_blind, g.big_blind),
            14.,
            MUTED,
        );
        right(
            ui,
            pos2(r.right(), top + 25.),
            format_args!("Ante {}", g.ante),
            14.,
            MUTED,
        );
        let at = |part: f32, y: f32| pos2(x + part * (r.width() - 6.), y);
        label(ui, pos2(x + 6., top + 55.), "Seat", 14., MUTED);
        let [bet_col, left_col, start_col, ev_col] = if exact.is_none() {
            [0.76, 1., 0.52, 0.]
        } else if !prizes {
            [0.38, 0.56, 0., 0.78]
        } else if g.stacks.iter().any(|&s| s >= 100_000) {
            [0.34, 0.52, 0.68, 0.84]
        } else {
            [0.28, 0.41, 0.59, 0.78]
        };
        let title = |name: &str, f| right(ui, at(f, top + 55.), name, 14., MUTED);
        title("Bet", bet_col);
        title("Left", left_col);
        if exact.is_none() {
            title("Stack", start_col);
        } else {
            if prizes {
                title("Before", start_col);
            }
            title("Net EV", ev_col);
            title("Gain", 1.);
        }
        let reserved = if prizes { 270. } else { 257. };
        let step = ((r.height() - reserved) / count as f32).min(48.);
        let sb = (g.button + usize::from(count > 2)) % count;
        for (i, &stack) in g.stacks.iter().enumerate() {
            let bet = node.bets()[i];
            let left = g.stacks[i] - bet - g.ante;
            let active = node.actor() == Some(i);
            let folded = node.live_mask() & (1 << i) == 0;
            let role = if folded {
                "Folded"
            } else if left == 0 {
                "All-in"
            } else if i == g.button {
                if count == 2 { "BTN/SB" } else { "BTN" }
            } else if i == sb {
                "SB"
            } else if i == (sb + 1) % count {
                "BB"
            } else {
                ""
            };
            let y = top + 70. + (i as f32 + 0.5) * step;
            let band = rect(x, y - step / 2., r.width(), step - 2.);
            if let Some(study) = exact.filter(|s| s.details) {
                ui.interact(band, ui.scope_id().with(("seat values", i)), Sense::hover())
                    .on_hover_text(&study.seat_info[i]);
            }
            ui.painter()
                .rect_filled(band, 6, if active { rgb(23, 61, 63) } else { WELL });
            let col = if active {
                MINT
            } else if folded {
                MUTED
            } else {
                TEXT
            };
            heading(
                ui,
                pos2(x + 6., y),
                format_args!("{}   {role}", i + 1),
                13.,
                col,
            );
            right(ui, at(bet_col, y), bet, 13., col);
            right(ui, at(left_col, y), left, 13., col);
            let Some(study) = exact else {
                right(ui, at(start_col, y), stack, 13., col);
                continue;
            };
            let figures = &study.figures[study.details as usize];
            let [ev, gain] = &figures.values[i];
            if let Some(before) = figures.before.get(i) {
                right(ui, at(start_col, y), before, 13., TEXT);
            }
            right(ui, at(ev_col, y), ev, 13., TEXT);
            right(ui, at(1., y), gain, 13., GOLD);
        }
        top + 80. + count as f32 * step
    }

    fn seats(&self, ui: &mut Ui, r: Rect, node: Node<'_>, preset: Option<usize>) {
        let y = Self::seat_table(ui, r, node, &self.game, Some(self));
        let figures = &self.figures[self.details as usize];
        let count = self.game.stacks.len();
        let x = r.left();
        let y = if let Some(prizes) = &self.prizes {
            let area = rect(x, y, r.width(), 21.);
            ui.new_child(UiBuilder::new().max_rect(area))
                .add(Label::new(RichText::new(prizes).font(bold(14.)).color(MINT)).truncate());
            paragraph(
                ui,
                r.with_min_y(y + 24.),
                "Before is expected prize before posting. Net EV is the change in prize units. Gain is the extra prize a best response could earn.",
                MUTED,
            );
            y + 88.
        } else {
            paragraph(
                ui,
                r.with_min_y(y),
                "Bets exclude antes. Net EV is the average chip change from the start. Gain is how much a seat could add by playing its best response to everyone else’s average strategy.",
                MUTED,
            );
            y + 68.
        };
        if let Some(i) = preset
            && self.line.is_empty()
        {
            let tip = match i {
                0 => {
                    "Try shoving with each hand. The big blind sees the same bet and responds to the full range of shoves."
                }
                1 => {
                    "Try Shove to 5, Call 4, then Shove to 15. Call all-in to see how the main pot and side pot split."
                }
                _ => {
                    "Try Shove to 10, then Fold. Switch between Chips and Prizes to compare the big blind’s decision."
                }
            };
            paragraph(ui, r.with_min_y(y), tip, BLUE);
        } else if preset == Some(2) && self.line == [(0, Action::RaiseTo(10)), (1, Action::Fold)] {
            let tip = if self.prizes.is_some() {
                "Choose Chips above to compare this 8-chip call in chip EV."
            } else {
                "Choose Prizes above to compare this call on the bubble."
            };
            paragraph(ui, r.with_min_y(y), tip, BLUE);
        }
        let report = &self.report;
        let (status, color) = match report.stopped {
            Stop::Target => ("Mean target met", MINT),
            Stop::Iterations => ("Round limit · target missed", GOLD),
            Stop::Terminal => ("Forced finish", TEXT),
        };
        let y = r.bottom() - 98.;
        heading(ui, pos2(x, y), status, 16., color);
        right(ui, pos2(r.right(), y), &self.rounds, 14., TEXT);
        label(ui, pos2(x, y + 29.), &figures.mean, 15., TEXT);
        label(
            ui,
            pos2(x, y + 54.),
            if self.details {
                "Hover over a seat or action for full values."
            } else if count > 2 {
                "Multi-seat gains measure possible improvement only."
            } else if self.prizes.is_some() {
                "Average strategy   ·   Single-table ICM"
            } else {
                "Average strategy   ·   Bets and values in chips"
            },
            14.,
            MUTED,
        );
        label(ui, pos2(x, y + 87.), &self.counts, 13., MUTED);
    }
}
fn picker(ui: &mut Ui, r: Rect, seat: usize, hands: &[Holding], selected: &mut usize) {
    let x = r.left() + 103.;
    label(ui, pos2(x, r.top() + 6.), "Acting hand", 14., MUTED);
    if hands.len() == 1 {
        heading(ui, pos2(x, r.top() + 36.), &hands[0].name, 18., BLUE);
    } else if hands.len() <= 4 {
        for (i, hand) in hands.iter().enumerate() {
            let tile = rect(x + i as f32 * 84., r.top() + 21., 78., 32.);
            if button(ui, tile, &hand.name, (i == *selected).then_some(BLUE)) {
                *selected = i;
            }
        }
    } else {
        let mut row = ui.new_child(UiBuilder::new().max_rect(rect(x, r.top() + 22., 170., 32.)));
        ComboBox::from_id_salt(("table holding", seat))
            .width(150.)
            .height(240.)
            .show_index(&mut row, selected, hands.len(), |i| &hands[i].name);
    }
    let id = hands[*selected].id;
    for (i, c) in combo_cards(id as usize).into_iter().enumerate() {
        card(ui, rect(r.left() + 45. * i as f32, r.top(), 39., 53.), c);
    }
}

fn choice(ui: &Ui, r: Rect, row: &Choice, unit: &str) -> bool {
    let Choice {
        action,
        name,
        probability,
        frequency,
        ev,
        full,
    } = row;
    let response = hit(ui, r, ("table action", name));
    if let Some(text) = full {
        response.clone().on_hover_text(text);
    }
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            true,
            format!("{name}, {frequency}, net EV {ev} {unit}"),
        )
    });
    action_bar(ui, &response, *action, name, *probability, 128.);
    let y = r.center().y;
    right(ui, pos2(r.right() - 139., y), frequency, 14., TEXT);
    right(ui, pos2(r.right() - 11., y), ev, 14., TEXT);
    response.clicked()
}

pub(super) fn action_bar(
    ui: &Ui,
    response: &Response,
    action: Action,
    name: &str,
    probability: f32,
    extra: f32,
) {
    let r = response.rect;
    ui.painter().rect_filled(r, 7, WELL);
    let col = match action {
        Action::Fold => CORAL,
        Action::RaiseTo(_) => GOLD,
        _ => MINT,
    };
    if response.hovered() || response.has_focus() {
        outline(ui, r, 7, col);
    }
    let y = r.center().y;
    heading(ui, pos2(r.left() + 10., y), name, 14., col);
    let bar = rect(r.left() + 176., y - 4., r.width() - 277. - extra, 8.);
    ui.painter().rect_filled(bar, 4, LINE);
    ui.painter().rect_filled(
        bar.with_max_x(bar.left() + probability * bar.width()),
        4,
        col,
    );
}

pub(super) fn terminal(ui: &Ui, r: Rect, node: Node<'_>, ante: u32) {
    let live = node.live_mask();
    let folded = live.count_ones() == 1;
    let origin = r.min + vec2(0., 16.);
    if folded {
        heading(
            ui,
            origin,
            format_args!("Seat {} wins", live.trailing_zeros() + 1),
            21.,
            TEXT,
        );
    } else {
        heading(ui, origin, "Showdown", 21., TEXT);
    }
    let note = if folded {
        "Everyone else folded. The winner takes the pot."
    } else {
        "Betting ends here. The live hands run out all five cards, even with chips left. No single board is assumed."
    };
    paragraph(ui, r.with_min_y(r.top() + 80.), note, MUTED);

    // Folded chips contribute, but only live stacks split the pot into layers.
    let mut amounts = [0; MAX_SEATS];
    let paid = &mut amounts[..node.bets().len()];
    let (mut high, mut second) = (0, 0);
    for (i, &bet) in node.bets().iter().enumerate() {
        paid[i] = bet + ante;
        if paid[i] > paid[high] {
            second = paid[high];
            high = i;
        } else if i != high {
            second = second.max(paid[i]);
        }
    }
    let excess = paid[high] - second;
    paid[high] = second;
    let mut floor = 0;
    let mut y = r.top() + 147.;
    while let Some(level) = paid
        .iter()
        .enumerate()
        .filter(|(i, b)| live & (1 << i) != 0 && **b > floor)
        .map(|(_, b)| *b)
        .min()
    {
        let sum: u64 = paid
            .iter()
            .map(|&b| u64::from(b.min(level).saturating_sub(floor)))
            .sum();
        let name = if floor == 0 { "Main pot" } else { "Side pot" };
        heading(ui, pos2(r.left(), y), name, 16., TEXT);
        right(
            ui,
            pos2(r.right(), y),
            format_args!("{sum} chips"),
            16.,
            MINT,
        );
        y += 30.;
        floor = level;
    }
    if excess > 0 {
        label(
            ui,
            pos2(r.left(), y),
            format_args!("{excess} uncalled chips returned to seat {}", high + 1),
            15.,
            GOLD,
        );
    }
}
