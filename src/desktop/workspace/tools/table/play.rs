use crate::desktop::paint::*;
use chop_solver::{
    cards::card_name,
    equity::{combo_cards, combo_index},
    range::parse_range,
};
use eframe::egui::*;
use wsolver::table::{
    Action, Game, MAX_SEATS, Node, Tree, deals,
    train::{Options, Report, Stop, Unavailable},
};

struct Holding {
    id: u16,
    name: String,
}

pub(super) struct Study {
    game: Game,
    tree: Tree,
    report: Report,
    hands: Vec<Vec<Holding>>,
    selected: [usize; MAX_SEATS],
    line: Vec<(usize, Action)>,
    counts: String,
    rounds: String,
    mean: String,
    values: Vec<[String; 2]>,
}

fn chips(n: f64) -> String {
    if n != 0. && n.abs() < 0.000001 {
        format!("{n:.2e}")
    } else if n.abs() >= 10_000_000. {
        format!("{n:.0}")
    } else if n.abs() >= 1000. {
        format!("{n:.2}")
    } else {
        format!("{n:.6}")
    }
}

fn percent(p: f64) -> String {
    if p > 0. && p < 0.000001 {
        format!("{:.2e}%", 100. * p)
    } else {
        format!("{:.4}%", 100. * p)
    }
}

fn describe(a: Action, bet: u32, stack: u32, price: u32) -> String {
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
        options: Options,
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
        let counts = format!(
            "{} deals   ·   {} boards per deal   ·   {} nodes",
            table.deals().len(),
            table.boards_per_deal,
            tree.node_count()
        );
        let rounds = format!("{} / {} rounds", report.iterations, options.max_iterations);
        let target = options.target_ticks.unwrap();
        let mean = format!(
            "Mean gain   {} chips     ·     Target  {target:?}",
            chips(report.mean_gain)
        );
        let values = report
            .seats
            .iter()
            .map(|v| [chips(v.ev), chips(v.gain)])
            .collect();
        Ok(Self {
            game,
            tree,
            report,
            hands,
            selected: [0; MAX_SEATS],
            line: Vec::new(),
            counts,
            rounds,
            mean,
            values,
        })
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let left = body.with_max_x(body.left() + body.width() * 0.462);
        let right_panel = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right_panel);
        let node = self
            .tree
            .replay(&self.line)
            .expect("only legal actions enter the line");
        self.seats(ui, left.shrink(16.), node);
        let r = right_panel.shrink(16.);
        let top = r.top();
        if !self.line.is_empty() {
            if button(ui, rect(r.right() - 160., top, 74., 32.), "Back", None) {
                self.line.pop();
                ui.ctx().request_discard("Step back");
                return;
            }
            if button(ui, rect(r.right() - 78., top, 78., 32.), "Start", None) {
                self.line.clear();
                ui.ctx().request_discard("Restart line");
                return;
            }
        }
        let history = if let Some(&(seat, a)) = self.line.last() {
            let prev = self.tree.replay(&self.line[..self.line.len() - 1]).unwrap();
            let last = describe(
                a,
                prev.bets()[seat],
                self.game.stacks[seat] - self.game.ante,
                *prev.bets().iter().max().unwrap(),
            );
            format!(
                "Step {}   ·   Seat {}   ·   {last}",
                self.line.len(),
                seat + 1
            )
        } else {
            "Start of hand   ·   Blinds and antes posted".into()
        };
        label(ui, pos2(r.left(), top + 48.), history, 14., MUTED);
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
        let id = picker(
            ui,
            r.with_min_y(top + 70.),
            seat,
            &self.hands[seat],
            &mut self.selected[seat],
        );
        let hand = match self.report.hand(node.index(), id) {
            Ok(h) if h.action_ev.is_some() => h,
            other => {
                let reason = if matches!(other, Err(Unavailable::NoCompatibleDeal)) {
                    "This hand blocks every compatible deal."
                } else {
                    "This hand has no reach on this line."
                };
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
        };
        let reach = format!(
            "Hand + line   {}     ·     Own actions   {}",
            percent(hand.reach()),
            percent(hand.own_reach)
        );
        label(ui, pos2(r.left(), top + 148.), reach, 14., MUTED);
        let y = top + 185.;
        label(ui, pos2(r.left() + 10., y), "Play an action", 14., MUTED);
        right(ui, pos2(r.right() - 139., y), "Frequency", 14., MUTED);
        right(ui, pos2(r.right() - 11., y), "Net EV", 14., MUTED);
        let price = *node.bets().iter().max().unwrap();
        let h = ((r.height() - 249.) / node.choices().len() as f32).min(58.);
        for (i, ((action, _), (&prob, &ev))) in node
            .choices()
            .zip(hand.strategy.iter().zip(hand.action_ev.as_ref().unwrap()))
            .enumerate()
        {
            let name = describe(
                action,
                node.bets()[seat],
                self.game.stacks[seat] - self.game.ante,
                price,
            );
            let area = rect(r.left(), y + 15. + h * i as f32, r.width(), h - 4.);
            if choice(ui, area, &name, prob, ev, action) {
                self.line.push((seat, action));
                ui.ctx().request_discard("Play public action");
                return;
            }
        }
        let info = y + 15. + h * node.choices().len() as f32 + 14.;
        if r.bottom() - info >= 116. {
            heading(
                ui,
                pos2(r.left(), info + 8.),
                "How to read this hand",
                15.,
                TEXT,
            );
            paragraph(
                ui,
                r.with_min_y(info + 26.),
                "Hand + line is the chance of reaching this decision with these cards. Own actions counts only this seat’s earlier choices. Each EV assumes average play after that action.",
                MUTED,
            );
        }
        paragraph(
            ui,
            r.with_min_y(r.bottom() - 42.),
            "Only the action passes to the next seat. Frequencies use the acting hand against all compatible deals on this line.",
            MUTED,
        );
    }

    fn seats(&self, ui: &Ui, r: Rect, node: Node<'_>) {
        let g = &self.game;
        let count = g.stacks.len();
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
            format_args!("{title}  {pot}"),
            21.,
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
        for (name, f) in [
            ("Bet", 0.38),
            ("Left", 0.56),
            ("Net EV", 0.78),
            ("Gain", 1.),
        ] {
            right(ui, at(f, top + 55.), name, 14., MUTED);
        }
        let sb = (g.button + usize::from(count > 2)) % count;
        let step = ((r.height() - 257.) / count as f32).min(48.);
        for (i, [ev, gain]) in self.values.iter().enumerate() {
            let bet = node.bets()[i];
            let left = g.stacks[i] - bet - g.ante;
            let active = node.actor() == Some(i);
            let folded = node.live_mask() & (1 << i) == 0;
            let role = if folded {
                "Folded"
            } else if left == 0 {
                "All-in"
            } else if i == g.button {
                if count == 2 { "BTN / SB" } else { "BTN" }
            } else if i == sb {
                "SB"
            } else if i == (sb + 1) % count {
                "BB"
            } else {
                ""
            };
            let y = top + 70. + (i as f32 + 0.5) * step;
            let band = rect(x, y - step / 2., r.width(), step - 2.);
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
            right(ui, at(0.38, y), bet, 13., col);
            right(ui, at(0.56, y), left, 13., col);
            right(ui, at(0.78, y), ev, 13., TEXT);
            right(ui, at(1., y), gain, 13., GOLD);
        }
        let y = top + 80. + count as f32 * step;
        paragraph(
            ui,
            r.with_min_y(y),
            "Bets exclude antes. Net EV is the average chip change from the start. Gain is how much a seat could add by playing its best response to everyone else’s average strategy.",
            MUTED,
        );
        let report = &self.report;
        let (status, color) = match report.stopped {
            Stop::Target => ("Mean target met", MINT),
            Stop::Iterations => ("Round limit · target missed", GOLD),
            Stop::Terminal => ("Forced finish", TEXT),
        };
        let y = r.bottom() - 98.;
        heading(ui, pos2(x, y), status, 16., color);
        right(ui, pos2(r.right(), y), &self.rounds, 14., TEXT);
        label(ui, pos2(x, y + 29.), &self.mean, 15., TEXT);
        label(
            ui,
            pos2(x, y + 54.),
            if count > 2 {
                "Multi-seat gains are diagnostics only."
            } else {
                "Average policy   ·   One chip per tick"
            },
            14.,
            MUTED,
        );
        label(ui, pos2(x, y + 87.), &self.counts, 13., MUTED);
    }
}
fn picker(ui: &mut Ui, r: Rect, seat: usize, hands: &[Holding], selected: &mut usize) -> u16 {
    let x = r.left() + 103.;
    label(ui, pos2(x, r.top() + 6.), "Acting hand", 14., MUTED);
    if hands.len() == 1 {
        heading(ui, pos2(x, r.top() + 36.), &hands[0].name, 18., BLUE);
    } else if hands.len() <= 4 {
        for (i, hand) in hands.iter().enumerate() {
            let tile = rect(x + i as f32 * 84., r.top() + 21., 78., 32.);
            if button(ui, tile, &hand.name, (i == *selected).then_some(BLUE)) {
                *selected = i;
                ui.ctx().request_discard("Inspect holding");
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
    id
}

fn choice(ui: &Ui, r: Rect, name: &str, p: f64, ev: f64, action: Action) -> bool {
    let response = hit(ui, r, ("table action", name));
    let freq = percent(p);
    let value = chips(ev);
    response.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            true,
            format!("{name}, {freq}, net EV {value}"),
        )
    });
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
    let bar = rect(r.left() + 176., y - 4., r.width() - 405., 8.);
    ui.painter().rect_filled(bar, 4, LINE);
    ui.painter()
        .rect_filled(bar.with_max_x(bar.left() + p as f32 * bar.width()), 4, col);
    right(ui, pos2(r.right() - 139., y), freq, 14., TEXT);
    right(ui, pos2(r.right() - 11., y), value, 14., TEXT);
    response.clicked()
}

fn terminal(ui: &Ui, r: Rect, node: Node<'_>, ante: u32) {
    let live = node.live_mask();
    let folded = live.count_ones() == 1;
    let title = if folded {
        format!("Seat {} wins", live.trailing_zeros() + 1)
    } else {
        "Showdown".into()
    };
    heading(ui, r.min + vec2(0., 16.), title, 21., TEXT);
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
        right(ui, pos2(r.right(), y), format!("{sum} chips"), 16., MINT);
        y += 30.;
        floor = level;
    }
    if excess > 0 {
        label(
            ui,
            pos2(r.left(), y),
            format!("{excess} uncalled chips returned to seat {}", high + 1),
            15.,
            GOLD,
        );
    }
}
