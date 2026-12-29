use super::solve::{Example, Game, Hand, amount};
use crate::desktop::{fields, paint::*};
use chop_solver::cards::{Card, card_name};
use eframe::egui::*;
use wsolver::{
    Stop,
    equity::omaha::{
        self, Category,
        river::{Action, Node},
    },
};

const SEAT: [&str; 2] = ["OOP", "IP"];

pub(super) struct Report {
    game: Game,
    node: usize,
    search: String,
    matches: Vec<usize>,
    selected: Option<usize>,
}

pub(super) fn category(category: Category) -> &'static str {
    use Category::*;
    match category {
        HighCard => "High card",
        OnePair => "One pair",
        TwoPair => "Two pair",
        ThreeOfAKind => "Three of a kind",
        Straight => "Straight",
        Flush => "Flush",
        FullHouse => "Full house",
        FourOfAKind => "Four of a kind",
        StraightFlush => "Straight flush",
    }
}

pub(super) fn grouped(n: usize) -> String {
    let mut text = n.to_string();
    for i in (1..text.len()).rev().skip(2).step_by(3) {
        text.insert(i, ',');
    }
    text
}

pub(super) fn decimal(value: f64, places: usize) -> String {
    if value != 0. && (value.abs() < 10f64.powi(-(places as i32)) || value.abs() >= 10000.) {
        format!("{value:.3e}")
    } else {
        format!("{value:.places$}")
    }
}

pub(super) fn pct(p: f64) -> String {
    if p > 0. && p < 0.00005 {
        "<0.01%".into()
    } else if p < 1. && p > 0.99995 {
        ">99.99%".into()
    } else {
        format!("{:.2}%", 100. * p)
    }
}

pub(super) fn cards(ui: &Ui, at: Pos2, w: f32, hand: &[Card], used: &[Card]) {
    for (i, &c) in hand.iter().enumerate() {
        let tile = rect(at.x + i as f32 * (w + 7.), at.y, w, w * 1.36);
        card(ui, tile, c);
        if used.contains(&c) {
            ui.painter().rect_stroke(
                tile.expand(2.5),
                9,
                Stroke::new(2., MINT),
                StrokeKind::Inside,
            );
        }
    }
}

impl Report {
    pub fn new(game: Game) -> Self {
        // Skip the forced check on entry. Start still exposes its report.
        let node = if game.result.nodes[0].actions == [Action::Check] {
            game.decision(&[Action::Check]).unwrap_or(0)
        } else {
            0
        };
        let mut view = Self {
            game,
            node,
            search: String::new(),
            matches: Vec::new(),
            selected: None,
        };
        view.filter();
        view
    }

    fn filter(&mut self) {
        let node = &self.game.result.nodes[self.node];
        let hands = &self.game.hands[node.player];
        let query = self.search.trim().to_ascii_lowercase();
        let exact = omaha::parse_hand(&query).ok().map(|mut h| {
            h.sort_unstable_by(|a, b| b.cmp(a));
            h
        });
        self.matches.clear();
        self.matches
            .extend(hands.iter().enumerate().filter_map(|(i, h)| {
                (query.is_empty()
                    || exact == Some(h.combo.cards)
                    || h.name.to_ascii_lowercase().contains(&query))
                .then_some(i)
            }));
        self.selected = self
            .matches
            .iter()
            .copied()
            .find(|&i| hands[i].at(node).is_some())
            .or_else(|| self.matches.first().copied());
    }

    pub fn show(&mut self, ui: &mut Ui, desk: Rect, gap: f32) {
        let summary = desk.with_max_y(desk.top() + (desk.height() * 0.31).clamp(170., 206.));
        let detail = desk.with_min_y(summary.bottom() + gap);
        panel(ui, detail);
        let inner = detail.shrink(14.);
        let trail = inner.with_max_y(inner.top() + 31.);
        let body = inner.with_min_y(trail.bottom() + 13.);
        let list = body.with_max_x(body.left() + body.width() * 0.245);
        ui.painter()
            .vline(list.right() + 12., body.y_range(), Stroke::new(1., LINE));
        self.list(ui, list);
        let node = &self.game.result.nodes[self.node];
        let hand = self.selected.map(|i| &self.game.hands[node.player][i]);
        self.summary(ui, summary, gap, node, hand);
        let to = self.line(ui, trail, node).or_else(|| {
            let r = body.with_min_x(list.right() + 24.);
            if let Some(hand) = hand {
                self.actions(ui, r, node, hand)
            } else {
                heading(ui, r.min + vec2(0., 16.), "No matching hand", 18., TEXT);
                paragraph(
                    ui,
                    r.with_min_y(r.top() + 44.),
                    "Clear the search to see the range. Hands sharing a board card are removed.",
                    MUTED,
                );
                None
            }
        });
        if let Some(to) = to {
            self.node = to;
            self.search.clear();
            self.filter();
            ui.ctx().request_discard("Follow Omaha action");
        }
    }

    fn list(&mut self, ui: &mut Ui, r: Rect) {
        let node = &self.game.result.nodes[self.node];
        label(
            ui,
            r.min + vec2(0., 9.),
            format!("Find {} hand", SEAT[node.player]),
            13.,
            MUTED,
        );
        let search = rect(r.left(), r.top() + 23., r.width(), 30.);
        let changed = fields::input(ui, search, "Omaha hand", &mut self.search, false);
        ui.ctx()
            .accesskit_node_builder(ui.make_persistent_id("Omaha hand"), |node| {
                node.set_label("Omaha hand")
            });
        if changed {
            if self.search.len() > 24 {
                self.search = "Too long".into();
                ui.ctx().request_discard("Limit search");
            }
            self.filter();
        }
        let rows = r.with_min_y(search.bottom() + 8.);
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("omaha hands", self.node, &self.search))
                .max_rect(rows),
        );
        child.shrink_clip_rect(rows);
        let node = &self.game.result.nodes[self.node];
        ScrollArea::vertical().show_rows(&mut child, 32., self.matches.len(), |ui, visible| {
            for j in visible {
                let i = self.matches[j];
                let h = &self.game.hands[node.player][i];
                let (_, tile) = ui.allocate_space(vec2(rows.width() - 7., 32.));
                let response = hit(ui, tile, ("hand", i));
                if response.clicked() {
                    self.selected = Some(i);
                }
                let selected = self.selected == Some(i);
                response.widget_info(|| {
                    WidgetInfo::selected(Role::RadioButton, true, selected, &h.name)
                });
                if selected || response.hovered() || response.has_focus() {
                    ui.painter().rect_filled(
                        tile,
                        6,
                        if selected { rgb(33, 69, 74) } else { LINE },
                    );
                }
                let live = h.at(node).is_some();
                heading(
                    ui,
                    tile.left_center() + vec2(8., 0.),
                    &h.name,
                    14.,
                    if live { TEXT } else { MUTED },
                );
                if !live {
                    right(ui, tile.right_center() - vec2(8., 0.), "—", 14., GOLD);
                }
                response.on_hover_text(format!("Input weight {}", h.combo.weight));
            }
        });
    }

    fn summary(&self, ui: &Ui, r: Rect, gap: f32, node: &Node, hand: Option<&Hand>) {
        let g = &self.game;
        let s = &g.result;
        let board = r.with_max_x(r.left() + r.width() * 0.375);
        panel(ui, board);
        let b = board.shrink(14.);
        let price = match node.line.last() {
            Some(Action::Bet(n)) => *n,
            _ => 0.,
        };
        heading(ui, b.min + vec2(0., 11.), "River", 18., TEXT);
        right(
            ui,
            b.right_top() + vec2(0., 11.),
            format!("Pot {} chips", amount(g.pot + price)),
            15.,
            MINT,
        );
        let w = ((b.width() - 28.) / 5.).min(49.);
        let selection = hand.map(|h| h.best.board);
        cards(
            ui,
            b.min + vec2(0., 34.),
            w,
            &g.board,
            selection.as_slice().as_flattened(),
        );
        label(
            ui,
            pos2(b.left(), b.bottom() - 30.),
            if s.matchups + g.overlaps >= 100000 {
                format!("{} legal deals", grouped(s.matchups))
            } else {
                format!(
                    "{} legal {}  ·  {} {}",
                    s.matchups,
                    if s.matchups == 1 { "pair" } else { "pairs" },
                    g.overlaps,
                    if g.overlaps == 1 {
                        "overlap"
                    } else {
                        "overlaps"
                    }
                )
            },
            13.,
            TEXT,
        );
        let removal = match g.blocked.as_slice() {
            [] if s.matchups + g.overlaps >= 100000 => {
                format!(
                    "{} vs {} hands",
                    grouped(s.hands[0].len()),
                    grouped(s.hands[1].len())
                )
            }
            [] => "No hands blocked by board".into(),
            [hand] => format!("Board blocks {hand}"),
            many => format!("Board blocks {} hands", many.len()),
        };
        label(ui, pos2(b.left(), b.bottom() - 9.), removal, 13., MUTED);

        readout(ui, board, "Omaha board", || {
            format!(
                "River {}. Pot {}. {} legal pairs, {} overlaps. OOP {} hands. IP {} hands.",
                card_names(&g.board),
                amount(g.pot + price),
                s.matchups,
                g.overlaps,
                s.hands[0].len(),
                s.hands[1].len()
            )
        });
        let stats = r.with_min_x(board.right() + gap);
        panel(ui, stats);
        let t = stats.shrink(14.);
        let (x, y, end) = (t.left(), t.top() + 11., t.right());
        let (status, col) = if s.stopped == Stop::Target {
            ("Target met", MINT)
        } else if s.stopped == Stop::Deadline {
            ("Provisional · time limit", GOLD)
        } else {
            ("Provisional · round limit", GOLD)
        };
        heading(ui, pos2(x, y), status, 14., col);
        readout(ui, stats, "Omaha outcome", || {
            format!(
                "{status}. {} rounds. Gap {} percent of pot. OOP EV {}, IP EV {}.",
                s.iterations,
                decimal(s.exploitability_pct, 6),
                decimal(s.ev[0], 6),
                decimal(s.ev[1], 6)
            )
        });
        let unit = if s.iterations == 1 { "round" } else { "rounds" };
        right(
            ui,
            pos2(end, y),
            if g.elapsed.as_secs_f64() >= 1. {
                format!(
                    "{} {unit}  ·  {:.2} s",
                    s.iterations,
                    g.elapsed.as_secs_f64()
                )
            } else {
                format!(
                    "{} {unit}  ·  {:.2} ms",
                    s.iterations,
                    g.elapsed.as_secs_f64() * 1000.
                )
            },
            14.,
            TEXT,
        );
        let ev = x + t.width() * 0.40;
        let best = x + t.width() * 0.71;
        let row = (t.height() - 60.) / 3.;
        let header = y + 13. + row / 2.;
        label(ui, pos2(x, header), "Seat", 13., MUTED);
        for (at, title) in [
            (ev, "Spot EV (chips)"),
            (best, "Best reply"),
            (end, "Gain (% pot)"),
        ] {
            right(ui, pos2(at, header), title, 13., MUTED);
        }
        for (i, name) in SEAT.iter().enumerate() {
            let at = header + row * (i + 1) as f32;
            let color = if i == node.player { MINT } else { TEXT };
            if i == node.player {
                ui.painter().rect_filled(
                    rect(x - 6., at - row / 2., t.width() + 12., row),
                    5,
                    rgb(25, 55, 62),
                );
            }
            heading(ui, pos2(x, at), name, 14., color);
            for (col, value) in [
                (ev, s.ev[i]),
                (best, s.best_response_ev[i]),
                (end, s.gain_pct[i]),
            ] {
                right(ui, pos2(col, at), decimal(value, 6), 14., color);
            }
        }
        label(
            ui,
            pos2(x, t.bottom() - 11.),
            format!(
                "Gap {}% of starting pot  ·  mean gain",
                decimal(s.exploitability_pct, 6)
            ),
            14.,
            TEXT,
        );
    }

    fn line(&self, ui: &Ui, r: Rect, node: &Node) -> Option<usize> {
        let mut x = r.left();
        if node.line.is_empty() {
            heading(ui, r.left_center(), "OOP starts", 17., TEXT);
            x += 105.;
        } else {
            if button(ui, rect(x, r.top(), 74., r.height()), "Start", None) {
                return Some(0);
            }
            x += 82.;
            for (i, step) in node.line.iter().enumerate() {
                let name = match step {
                    Action::Check => "OOP checks".into(),
                    Action::Bet(n) => format!("{} bets {}", SEAT[i], self.game.price(*n)),
                    _ => unreachable!("only checks and bets lead to another decision"),
                };
                let w = if *step == Action::Check { 113. } else { 158. };
                let tile = rect(x, r.top(), w, r.height());
                if i + 1 < node.line.len() {
                    if button(ui, tile, &name, None) {
                        return self.game.decision(&node.line[..=i]);
                    }
                } else {
                    ui.painter().rect_filled(tile, 7, WELL);
                    ui.painter()
                        .text(tile.center(), Align2::CENTER_CENTER, name, bold(14.), MINT);
                }
                x += w + 8.;
            }
        }
        let note = self
            .game
            .cap
            .as_deref()
            .unwrap_or(match node.actions.as_slice() {
                [Action::Fold, ..] => "Fold or call ends the hand",
                [Action::Check] => "Check to see IP’s options",
                _ if node.player == 1 => "Choose a bet to see OOP’s reply",
                _ => "Check or bet to see IP’s reply",
            });
        let text = ui
            .painter()
            .layout_no_wrap(note.into(), FontId::proportional(14.), MUTED);
        if text.size().x < r.right() - x {
            right(ui, r.right_center(), note, 14., MUTED);
        }
        None
    }

    fn actions(&self, ui: &Ui, r: Rect, node: &Node, hand: &Hand) -> Option<usize> {
        let row = hand.at(node);
        let x = r.left();
        let w = (r.height() * 0.137).min(49.);
        cards(ui, r.min, w, &hand.combo.cards, &hand.best.hole);
        let at = x + 4. * (w + 7.) + 9.;
        heading(
            ui,
            pos2(at, r.top() + 10.),
            format!("{}  ·  {}", SEAT[node.player], category(hand.best.category)),
            17.,
            TEXT,
        );
        let two = hand.best.hole.map(card_name).join(" ");
        let three = hand.best.board.map(card_name).join(" ");
        label(
            ui,
            pos2(at, r.top() + 32.),
            format!("Uses {two}  +  {three}"),
            14.,
            MINT,
        );
        let (info, color) = match row {
            None => ("Unavailable on this line", GOLD),
            Some(h) if h.reach < 0.0001 / self.game.hands[node.player].len() as f64 => {
                ("Very rare hand and line", GOLD)
            }
            Some(_) => ("Exactly 2 private + 3 board cards", MUTED),
        };
        label(ui, pos2(at, r.top() + 52.), info, 13., color);

        let y = r.top() + w * 1.36 + 23.;
        let start = x + 0.28 * r.width();
        let freq = x + 0.53 * r.width();
        let ev = x + 0.785 * r.width();
        label(ui, pos2(x, y), "Action (chips)", 13., MUTED);
        for (col, title) in [(freq, "Frequency"), (ev, "EV (chips)"), (r.right(), "Next")] {
            right(ui, pos2(col, y), title, 13., MUTED);
        }
        let step = ((r.bottom() - y - 56.) / node.actions.len() as f32).min(62.);
        for (i, &a) in node.actions.iter().enumerate() {
            let (title, col) = match a {
                Action::Check => ("Check".into(), MINT),
                Action::Bet(n) => (
                    format!("Bet {}", self.game.price(n)),
                    [GOLD, CORAL, BLUE][i - 1],
                ),
                Action::Call(n) => (format!("Call {}", self.game.price(n)), MINT),
                Action::Fold => ("Fold".into(), BLUE),
            };
            let center = y + 14. + step * (i as f32 + 0.5);
            let tile = rect(x, center - step / 2. + 3., start - x - 12., step - 6.);
            let mut path = node.line.clone();
            path.push(a);
            if let Some(to) = self.game.decision(&path) {
                if button(ui, tile, &title, Some(col)) {
                    return Some(to);
                }
                right(
                    ui,
                    pos2(r.right(), center),
                    format!("{}  ›", SEAT[self.game.result.nodes[to].player]),
                    14.,
                    TEXT,
                );
            } else {
                heading(ui, tile.left_center(), title, 14., col);
                right(
                    ui,
                    pos2(r.right(), center),
                    if a == Action::Fold {
                        "Hand ends"
                    } else {
                        "Showdown"
                    },
                    13.,
                    MUTED,
                );
            }
            if let Some(h) = row {
                let p = h.strategy[i];
                right(ui, pos2(freq, center - 5.), pct(p), 15., TEXT);
                let bar = rect(start, center + 8., freq - start, 4.);
                ui.painter().rect_filled(bar, 2, WELL);
                ui.painter()
                    .rect_filled(bar.with_max_x(start + p as f32 * bar.width()), 2, col);
                right(ui, pos2(ev, center), decimal(h.ev[i], 4), 15., TEXT);
            } else {
                for at in [freq, ev] {
                    right(ui, pos2(at, center), "—", 14., MUTED);
                }
            }
        }
        let tip = match (row, self.game.example, node.line.as_slice()) {
            (None, _, _) => {
                "This hand has no live matchup on this line. Check for shared cards or try another hand."
            }
            (_, Some(Example::Bluff), [Action::Check])
                if hand.best.category == Category::HighCard =>
            {
                "High card loses to queens. A pot-sized bluff risks 100 to win 100, so it breaks even if queens fold half the time."
            }
            (_, Some(Example::Bluff), [Action::Check]) => {
                "Three kings beat queens. Betting for value here lets the same bet size represent a bluff with high card."
            }
            (_, Some(Example::Bluff), [_, Action::Bet(_)]) => {
                "Queens beat the bluff but lose to three kings. Calling 100 for a final pot of 300 needs one win in three to break even."
            }
            (_, Some(Example::Full), _) => {
                "Both players start with every legal hand. Search for Tc8cAcAd, then try Tc8cQhQd. Both make a straight but block different cards."
            }
            (_, Some(Example::Capped), _) => {
                "Kc is already on the board. Two other pairings share Kh or 6d, so those hands cannot be dealt together."
            }
            _ => {
                "Each action’s EV counts the pot you can win minus chips you put in from the start of the river."
            }
        };
        paragraph(ui, r.with_min_y(r.bottom() - 37.), tip, MUTED);
        None
    }
}
