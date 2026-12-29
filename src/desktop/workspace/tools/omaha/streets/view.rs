use super::{
    super::report::{cards, decimal, pct},
    Solved, Spot,
    breakdown::{Mix, RANGE},
    comparison::{COMPARE, Comparison},
    locks::{self, LOCK},
    play::{PLAY, Play},
    practice::Practice,
};
use crate::desktop::paint::*;
use chop_solver::cards::{Card, card_name, parse_card, rank, suit};
use eframe::egui::*;
use wsolver::{
    equity::omaha::postflop::{
        Hand, Method, PrizeHand,
        navigation::{Explorer, Holding, Next, Position, PrizeExplorer, PrizeNext, Step},
    },
    pot_limit::Action,
};

const LAUNCH: &str = "Practice this decision";
pub(super) const SEAT: [&str; 2] = ["OOP", "IP"];

#[derive(Clone, Copy)]
pub(super) enum Policy<'a> {
    Chips(&'a Explorer),
    Prizes(&'a PrizeExplorer<Method>),
}

pub(super) trait Values {
    const PRIZES: bool;
    fn values(&self) -> Option<&[f64]>;
}
impl Values for Hand<'_> {
    const PRIZES: bool = false;
    fn values(&self) -> Option<&[f64]> {
        self.action_ev
    }
}
impl Values for PrizeHand<'_> {
    const PRIZES: bool = true;
    fn values(&self) -> Option<&[f64]> {
        self.action_change
    }
}

enum Drill {
    Decision(Box<Practice>),
    Hand(Box<Play>),
    Calls(Box<Comparison>),
    Lock(Box<locks::Sheet>),
    Range(Result<Box<Mix>, String>),
}

#[derive(Default)]
pub(super) struct View {
    line: Vec<Step>,
    drill: Option<Drill>,
    selected: usize,
    pub chips: bool,
    pub bluffs: Option<[f64; 2]>,
}

pub(super) fn shortcut(ui: &Ui, key: Key) -> bool {
    ui.is_enabled()
        && !ui.ctx().text_edit_focused()
        && !Popup::is_any_open(ui.ctx())
        && ui.memory(|m| m.top_modal_layer().is_none())
        && ui.input_mut(|i| {
            i.focused
                && i.events.iter().any(|e| {
                    matches!(e,
                        Event::Key { key: k, pressed: true, repeat: false, .. } if *k == key
                    )
                })
                && i.consume_key(Modifiers::NONE, key)
        })
}

pub(super) fn action_name(action: Action) -> String {
    match action {
        Action::Fold => "Fold".into(),
        Action::Check => "Check".into(),
        Action::Bet(n) => format!("Bet {n}"),
        Action::Call(n) => format!("Call {n}"),
        Action::RaiseTo(n) => format!("Raise to {n}"),
    }
}

pub(super) fn line_text(line: &[Step]) -> String {
    line.iter()
        .map(|step| match *step {
            Step::Deal(c) => card_name(c),
            Step::Play(i, a) => format!("{} {}", SEAT[i], action_name(a).to_lowercase()),
        })
        .collect::<Vec<_>>()
        .join(" · ")
}

pub(super) fn move_name<N>(action: Action, seat: usize, pos: &Position<'_, N>) -> String {
    let all_in = match action {
        Action::Call(n) | Action::Bet(n) => n == pos.behind[seat],
        Action::RaiseTo(n) => n == pos.bets[seat] + pos.behind[seat],
        _ => false,
    };
    let mut name = action_name(action);
    if all_in {
        name.push_str("  ·  all-in");
    }
    name
}

fn action_header(r: Rect) -> (f32, f32, f32) {
    let extra = (r.height() - 364.).clamp(0., 155.);
    let height = 78. + extra * 0.18;
    (r.top() + height + 96. + extra * 0.14, height, extra)
}

impl View {
    pub fn location(&self) -> (&[Step], usize) {
        (&self.line, self.selected)
    }

    pub fn in_drill(&self) -> bool {
        self.drill.is_some()
    }

    pub fn groups(&mut self, solved: &Solved, example: bool) {
        // Only the lesson skips an opening check. For a custom game prefer
        // the current decision, then the latest reachable one on its line.
        let mut line = if example {
            vec![Step::Play(0, Action::Check)]
        } else {
            self.line.clone()
        };
        loop {
            let mut board = [0; 5];
            let book = match solved.policy(self.chips) {
                Policy::Chips(game) => game.replay(&line).ok().and_then(|p| {
                    let p = Position {
                        board: solved.visible(p.board, &mut board),
                        ..p
                    };
                    if let Next::Act {
                        seat,
                        actions,
                        hands,
                    } = &p.next
                        && p.reach > 0.
                    {
                        Some(Mix::open(&line, *seat, actions, hands, &p))
                    } else {
                        None
                    }
                }),
                Policy::Prizes(game) => game.replay(&line).ok().and_then(|p| {
                    let p = Position {
                        board: solved.visible(p.board, &mut board),
                        ..p
                    };
                    if let PrizeNext::Act {
                        seat,
                        actions,
                        hands,
                    } = &p.next
                        && p.reach > 0.
                    {
                        Some(Mix::open(&line, *seat, actions, hands, &p))
                    } else {
                        None
                    }
                }),
            };
            if let Some(book) = book {
                if self.line.len() != line.len() {
                    self.selected = 0;
                }
                self.line = line;
                self.drill = Some(Drill::Range(book));
                return;
            }
            if line.pop().is_none() {
                return;
            }
        }
    }
    pub fn aces(ui: &Ui, solved: &Solved) -> Self {
        let game = &solved.chips;
        let line = vec![Step::Play(0, Action::Check), Step::Play(1, Action::Bet(50))];
        let mut view = Self {
            line,
            ..Default::default()
        };
        if let Ok(pos) = game.replay(&view.line)
            && let Next::Act { hands, .. } = &pos.next
        {
            let ace = parse_card("As").expect("valid lesson card");
            view.selected = hands
                .iter()
                .position(|h| h.combo.cards.contains(&ace))
                .unwrap_or(0);
            let mut board = [0; 5];
            let pos = Position {
                board: solved.visible(pos.board, &mut board),
                ..pos
            };
            view.compare(ui, game, &pos);
        }
        view
    }

    fn compare(&mut self, ui: &Ui, game: &Explorer, pos: &Position<'_>) {
        if let Some(compare) = Comparison::start(ui, game, &self.line, pos, self.selected) {
            self.drill = Some(Drill::Calls(compare));
            ui.ctx().request_discard("Compare Omaha river calls");
        }
    }

    // Replace both explorer panes, including the ranges in the accessibility tree.
    pub fn show_drill(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        gap: f32,
        source: &Spot,
        game: &Solved,
    ) -> bool {
        let (open, launch) = match &mut self.drill {
            Some(Drill::Decision(d)) => (
                d.show(ui, body, gap, &game.policy(self.chips).measure(source)),
                LAUNCH,
            ),
            Some(Drill::Lock(sheet)) => (sheet.show(ui, body, gap, source, game), LOCK),
            Some(Drill::Hand(d)) => (d.show(ui, body, gap, game, source, &self.line), PLAY),
            Some(Drill::Calls(c)) => (
                c.show(ui, body, gap, &game.chips, &self.line, source),
                COMPARE,
            ),
            Some(Drill::Range(book)) => (
                Mix::show(
                    book,
                    ui,
                    body,
                    gap,
                    game.policy(self.chips).measure(source),
                    &mut self.selected,
                ),
                RANGE,
            ),
            None => return false,
        };
        if !open {
            self.drill = None;
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(launch)));
            ui.ctx().request_discard("Return to Omaha explorer");
        }
        true
    }

    pub fn show(&mut self, ui: &Ui, desk: Rect, gap: f32, solved: &Solved) {
        let game = solved.policy(self.chips);
        let top = desk.with_max_y(desk.top() + (desk.height() * 0.24).min(176.));
        let main = desk.with_min_y(top.bottom() + gap);
        panel(ui, top);
        panel(ui, main);
        let r = main.shrink(16.);
        let p = r.min;
        if !self.line.is_empty() {
            let y = p.y;
            let back = rect(r.right() - 180., y, 76., 32.);
            let reset = rect(r.right() - 96., y, 96., 32.);
            if button(ui, back, "Back", None) || shortcut(ui, Key::ArrowLeft) {
                self.line.pop();
                self.selected = 0;
                ui.ctx().request_discard("Previous Omaha step");
                return;
            }
            if button(ui, reset, "Start over", None) || shortcut(ui, Key::Home) {
                self.line.clear();
                self.selected = 0;
                ui.ctx().request_discard("Restart Omaha line");
                return;
            }
        }
        let step = match game {
            Policy::Chips(game) => game.replay(&self.line).map(|pos| {
                let mut board = [0; 5];
                let pos = Position {
                    board: solved.visible(pos.board, &mut board),
                    ..pos
                };
                let deal = matches!(pos.next, Next::Deal(_));
                let end = matches!(pos.next, Next::Fold { .. } | Next::Showdown { .. });
                self.board(ui, top.shrink(16.), &pos, deal, end);
                match &pos.next {
                    Next::Act {
                        seat,
                        actions,
                        hands,
                    } => {
                        if solved.prizes.is_none() && pos.reach > 0. {
                            let launch = rect(r.right() - 487., r.top(), 124., 32.);
                            let b = button_response(ui, launch, PLAY, None);
                            b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), PLAY));
                            if b.clicked() && !super::practice::repeated(ui) {
                                self.drill = Some(Drill::Hand(Box::new(Play::start(
                                    ui,
                                    &solved.chips,
                                    &self.line,
                                ))));
                                ui.ctx().request_discard("Play one Omaha hand");
                                return None;
                            }
                            if Comparison::available(&pos, self.selected)
                                && button(
                                    ui,
                                    rect(r.left() + 85., action_header(r).0 - 14., 116., 28.),
                                    COMPARE,
                                    Some(BLUE),
                                )
                                && !super::practice::repeated(ui)
                            {
                                self.compare(ui, game, &pos);
                                return None;
                            }
                            b.on_hover_text(
                                "Draw a new hand from this line and play it to the end.",
                            );
                        }
                        self.play(ui, r, *seat, actions, hands, &pos)
                    }
                    Next::Deal(cards) => draw(ui, r, pos.board.len(), cards),
                    Next::Fold { folder, net } => finish(ui, r, &pos, Some(*folder), *net, None),
                    Next::Showdown { net } => finish(ui, r, &pos, None, *net, None),
                }
            }),
            Policy::Prizes(game) => game.replay(&self.line).map(|pos| {
                let mut board = [0; 5];
                let pos = Position {
                    board: solved.visible(pos.board, &mut board),
                    ..pos
                };
                let deal = matches!(pos.next, PrizeNext::Deal(_));
                let end = matches!(
                    pos.next,
                    PrizeNext::Fold { .. } | PrizeNext::Showdown { .. }
                );
                self.board(ui, top.shrink(16.), &pos, deal, end);
                match &pos.next {
                    PrizeNext::Act {
                        seat,
                        actions,
                        hands,
                    } => self.play(ui, r, *seat, actions, hands, &pos),
                    PrizeNext::Deal(cards) => draw(ui, r, pos.board.len(), cards),
                    PrizeNext::Fold {
                        folder,
                        net,
                        change,
                    } => finish(ui, r, &pos, Some(*folder), *net, Some(*change)),
                    PrizeNext::Showdown { net, change } => {
                        finish(ui, r, &pos, None, *net, Some(*change))
                    }
                }
            }),
        };
        let step = match step {
            Ok(step) => step,
            Err(e) => {
                heading(ui, top.min + vec2(18., 30.), "Unavailable line", 20., GOLD);
                paragraph(ui, top.shrink(18.).with_min_y(top.top() + 56.), e, TEXT);
                readout(ui, top, "unsupported", || format!("Unavailable line. {e}"));
                return;
            }
        };
        if let Some(step) = step {
            self.line.push(step);
            self.selected = 0;
            ui.ctx().request_discard("Follow Omaha line");
        }
    }

    fn board<N>(&self, ui: &Ui, r: Rect, pos: &Position<'_, N>, deal: bool, end: bool) {
        let line = line_text(&self.line);
        let street = match pos.board.len() {
            3 => "Flop",
            4 => "Turn",
            _ => "River",
        };
        let text = if line.is_empty() {
            if deal {
                "No bets on this street. Pick a card to continue."
            } else if end {
                "No bets enabled. Choose Edit game to add an opening size."
            } else {
                "OOP acts first   ·   IP acts second   ·   Bets and stacks in chips"
            }
        } else {
            &line
        };
        let line = ui.painter().layout(
            text.into(),
            FontId::proportional(14.),
            TEXT,
            r.width() - 52.,
        );
        let w = ((r.height() - (line.size().y + 5.).max(39.)) / 1.36).min(60.);
        let y = r.top() + (w * 0.68).max(32.);
        let x = r.left();
        cards(ui, r.min, w, pos.board, &[]);
        for i in pos.board.len()..5 {
            let slot = rect(x + i as f32 * (w + 7.), r.top(), w, w * 1.36);
            ui.painter().rect_filled(slot, 7, WELL);
            outline(ui, slot, 7, LINE);
        }
        let rest = r.with_min_x(x + 5. * (w + 7.) + 14.);
        let label_pot = if end { "Gross pot" } else { "Pot" };
        for (i, (name, n)) in [
            (label_pot, pos.pot),
            ("OOP behind", pos.behind[0]),
            ("IP behind", pos.behind[1]),
        ]
        .into_iter()
        .enumerate()
        {
            let c = pos2(rest.left() + rest.width() * (i as f32 + 0.5) / 3., y);
            ui.painter().text(
                c - vec2(0., 23.),
                Align2::CENTER_CENTER,
                name,
                FontId::proportional(14.),
                MUTED,
            );
            ui.painter().text(
                c,
                Align2::CENTER_CENTER,
                n,
                bold(23.),
                if i == 0 { GOLD } else { TEXT },
            );
            if i > 0 {
                ui.painter().text(
                    c + vec2(0., 23.),
                    Align2::CENTER_CENTER,
                    format!("{} paid", pos.committed[i - 1]),
                    FontId::proportional(14.),
                    MUTED,
                );
            }
        }
        readout(ui, r, "explorer board", || {
            format!(
                "{street}. Board, {}. {label_pot} {} chips. OOP paid {} with {} left. IP paid {} with {} left. {text}",
                card_names(pos.board),
                pos.pot,
                pos.committed[0],
                pos.behind[0],
                pos.committed[1],
                pos.behind[1]
            )
        });
        let y = r.bottom() - line.size().y;
        heading(ui, pos2(x, y + 9.), format!("{street}  ·"), 14., MINT);
        ui.painter().galley(pos2(x + 52., y), line, TEXT);
    }

    fn hand_page<M>(&mut self, ui: &Ui, r: Rect, hands: &[Holding<'_, M>]) -> usize {
        let (x, y) = (r.left(), r.top());
        let pages = hands.len().div_ceil(4);
        let mut page = self.selected / 4;
        if page > 0
            && button(
                ui,
                rect(r.right() - 202., y + 34., 93., 28.),
                "Prev hands",
                None,
            )
        {
            page -= 1;
            self.selected = page * 4;
        }
        if page + 1 < pages
            && button(
                ui,
                rect(r.right() - 100., y + 34., 100., 28.),
                "Next hands",
                None,
            )
        {
            page += 1;
            self.selected = page * 4;
        }
        let first = page * 4;
        label(
            ui,
            pos2(x, y + 49.),
            format!(
                "Hand {} of {}   ·   {} reached   ·   Weight {:?}   ·   Line share",
                self.selected + 1,
                hands.len(),
                hands.iter().filter(|h| h.share > 0.).count(),
                hands[self.selected].combo.weight
            ),
            14.,
            MUTED,
        );
        first
    }

    fn play<M: Values, N>(
        &mut self,
        ui: &Ui,
        r: Rect,
        seat: usize,
        actions: &[(Action, f64)],
        hands: &[Holding<'_, M>],
        pos: &Position<'_, N>,
    ) -> Option<Step> {
        let (x, y, width) = (r.left(), r.top(), r.width());
        heading(
            ui,
            pos2(x, y + 7.),
            format!("{} to act", SEAT[seat]),
            18.,
            TEXT,
        );
        label(
            ui,
            pos2(x, y + 27.),
            format!("Line reach {}", pct(pos.reach)),
            13.,
            MUTED,
        );
        let launch = rect(r.right() - 355., y, 167., 32.);
        if actions.len() > 1 {
            if button(ui, launch, LAUNCH, Some(MINT)) {
                self.drill =
                    Practice::start(ui, &self.line, seat, actions, hands, pos).map(Drill::Decision);
                ui.ctx().request_discard("Practice Omaha decision");
                return None;
            }
        } else {
            let hint = "Practice needs a choice";
            label(ui, launch.left_center(), hint, 13., MUTED);
            readout(ui, launch, "forced", || hint.into());
        }
        let wide = hands.len() > 2;
        let first = if wide {
            self.hand_page(ui, r, hands)
        } else {
            let feedback;
            let guide = if let Some(bluffs) = self.bluffs {
                if seat == 1 {
                    "IP can bet a flush for value or bluff with eights. Switch units to compare betting rates."
                } else if self.line.is_empty() {
                    "You have three aces. Check to see which two hands IP can hold."
                } else {
                    feedback = format!(
                        "Eights make up {} of IP’s bets here. Switch units to see how often IP bluffs.",
                        pct(bluffs[usize::from(self.chips)])
                    );
                    &feedback
                }
            } else {
                match (actions.len(), seat, hands.len()) {
                    (1, 0, _) => "Check to pass the action to IP.",
                    (1, _, _) => "Check to close the betting on this street.",
                    (_, _, 1) => {
                        "Only one hand fits this line. Its frequencies match the entire range."
                    }
                    _ => "Choose a hand to compare actions. The range still plays as a whole.",
                }
            };
            label(ui, pos2(x, y + 50.), guide, 14., MUTED);
            0
        };
        let (header, height, extra) = action_header(r);
        let columns = hands.len().min(4) as f32;
        let panel_width = (width + 10.) / columns - 10.;
        for (i, h) in hands.iter().enumerate().skip(first).take(4) {
            let tile = rect(
                x + (i - first) as f32 * (panel_width + 10.),
                y + 69.,
                panel_width,
                height,
            );
            let response = hit(ui, tile, ("holding", i));
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::Button,
                    true,
                    i == self.selected,
                    h.combo.cards.map(card_name).concat(),
                )
            });
            ui.ctx().accesskit_node_builder(response.id, |node| {
                node.set_description(format!(
                    "{}. {} of the range on this line.",
                    card_names(&h.combo.cards),
                    pct(h.share)
                ));
            });
            if response.clicked() {
                self.selected = i;
                ui.ctx().request_discard("Inspect Omaha hand");
            }
            let active = i == self.selected;
            ui.painter()
                .rect_filled(tile, 10, if active { rgb(23, 57, 61) } else { WELL });
            outline(
                ui,
                tile,
                10,
                if active {
                    MINT
                } else if response.hovered() || response.has_focus() {
                    TEXT
                } else {
                    LINE
                },
            );
            if wide {
                let w = ((height - 35.) / 1.36).min((panel_width - 37.) / 4.);
                cards(
                    ui,
                    pos2(tile.center().x - 2. * w - 10.5, tile.top() + 7.),
                    w,
                    &h.combo.cards,
                    &[],
                );
                ui.painter().text(
                    tile.center_bottom() - vec2(0., 15.),
                    Align2::CENTER_CENTER,
                    pct(h.share),
                    bold(14.),
                    if active { MINT } else { TEXT },
                );
                continue;
            }
            let w = ((height - 20.) / 1.36).min((panel_width - 132.) / 4.);
            cards(
                ui,
                pos2(tile.left() + 11., tile.center().y - w * 0.68),
                w,
                &h.combo.cards,
                &[],
            );
            let at = tile.right_center() - vec2(13., 0.);
            right(
                ui,
                at - vec2(0., 10.),
                pct(h.share),
                15.,
                if active { MINT } else { TEXT },
            );
            right(ui, at + vec2(0., 11.), "of range", 13., MUTED);
        }
        let hand = &hands[self.selected];
        readout(
            ui,
            rect(x, y, width - 363., 37.),
            "decision summary",
            || {
                format!(
                    "{} to act. Line reach {}. Selected hand {} of {}. {}. {} of the range on this line.",
                    SEAT[seat],
                    pct(pos.reach),
                    self.selected + 1,
                    hands.len(),
                    card_names(&hand.combo.cards),
                    pct(hand.share)
                )
            },
        );
        let y = header;
        let hand_x = x + width * 0.60;
        let mix = x + width * 0.78;
        label(
            ui,
            pos2(x, y),
            if actions.len() == 1 {
                "Play · 1".into()
            } else {
                format!("Play · 1–{}", actions.len())
            },
            14.,
            MUTED,
        );
        if actions.len() > 1 {
            let lock = button_response(ui, rect(x + 209., y - 14., 89., 28.), LOCK, None);
            lock.widget_info(|| WidgetInfo::labeled(Role::Button, lock.enabled(), LOCK));
            if (lock.clicked() || shortcut(ui, Key::L)) && !super::practice::repeated(ui) {
                self.drill = Some(Drill::Lock(Box::new(locks::Sheet::new(
                    &self.line,
                    seat,
                    actions,
                    hands,
                    self.selected,
                    pos,
                ))));
                ui.ctx().request_discard("Try fixed Omaha play");
                return None;
            }
            lock.on_hover_text("L · Change how this exact hand plays and solve again.");
        }
        let unit = if M::PRIZES { "Prize change" } else { "Net EV" };
        for (end, name) in [(hand_x, "This hand"), (r.right(), unit)] {
            right(ui, pos2(end, y), name, 14., MUTED);
        }
        if pos.reach > 0. {
            let open = button_response(ui, rect(mix - 89., y - 13., 99., 26.), RANGE, Some(BLUE));
            open.widget_info(|| WidgetInfo::labeled(Role::Button, open.enabled(), RANGE));
            if (open.clicked() || shortcut(ui, Key::G)) && !super::practice::repeated(ui) {
                self.drill = Some(Drill::Range(Mix::open(
                    &self.line, seat, actions, hands, pos,
                )));
                ui.ctx().request_discard("See Omaha hand groups");
                return None;
            }
            open.on_hover_text("G · See which hands take each action and how often.");
        } else {
            right(ui, pos2(mix, y), "Range", 14., MUTED);
        }
        let stride = ((r.bottom() - y - 46.) / actions.len() as f32).min(64. + extra * 0.15);
        for (i, &(action, range)) in actions.iter().enumerate() {
            let cy = y + 15. + stride * (i as f32 + 0.5);
            let color = match action {
                Action::Check | Action::Call(_) => MINT,
                Action::Fold => BLUE,
                Action::Bet(_) => GOLD,
                Action::RaiseTo(_) => CORAL,
            };
            let name = move_name(action, seat, pos);
            let b = rect(x + 24., cy - stride * 0.39, 155., stride * 0.78);
            label(ui, pos2(x, cy), i + 1, 15., MUTED);
            let control = button_response(ui, b, &name, Some(color));
            control.widget_info(|| WidgetInfo::labeled(Role::Button, control.enabled(), &name));
            if control.clicked() || super::practice::number(ui, i) {
                return Some(Step::Play(seat, action));
            }
            let prob = hand.policy[i];
            let bar = rect(b.right() + 16., cy - 3., hand_x - b.right() - 97., 6.);
            ui.painter().rect_filled(bar, 3, WELL);
            ui.painter().rect_filled(
                bar.with_max_x(bar.left() + bar.width() * prob as f32),
                3,
                color,
            );
            let frequency = pct(prob);
            let across = pct(range);
            right(ui, pos2(hand_x, cy), &frequency, 16., TEXT);
            right(ui, pos2(mix, cy), &across, 15., MUTED);
            let value = hand.metrics.values().map_or_else(
                || "Unavailable".into(),
                |ev| {
                    if M::PRIZES {
                        signed(ev[i])
                    } else {
                        decimal(ev[i], 4)
                    }
                },
            );
            right(ui, pos2(r.right(), cy), &value, 16., TEXT);
            let metrics = || {
                let measure = if M::PRIZES {
                    "Expected prize change"
                } else {
                    "Net EV in chips"
                };
                let fact = format!("This hand {frequency}. Range {across}. {measure} {value}.");
                if let Action::RaiseTo(total) = action {
                    format!(
                        "{} chips to add for this raise. {fact}",
                        total - pos.bets[seat]
                    )
                } else {
                    fact
                }
            };
            ui.ctx().accesskit_node_builder(control.id, |node| {
                node.set_description(format!("Key {}. {}", i + 1, metrics()));
            });
            readout(
                ui,
                rect(
                    b.right() + 1.,
                    b.top(),
                    r.right() - b.right() - 1.,
                    b.height(),
                ),
                ("move values", i),
                || format!("{name}. {}", metrics()),
            );
        }
        let note = if M::PRIZES {
            "Expected prize change for this hand, measured from before the pot was funded."
                .to_owned()
        } else {
            let price = super::practice::price(seat, actions, pos.bets, pos.behind, pos.pot);
            format!("{price}   ·   Net EV in chips from the start")
        };
        label(ui, pos2(x, r.bottom() - 9.), &note, 14., MUTED);
        readout(ui, r.with_min_y(r.bottom() - 18.), "price", || note.clone());
        None
    }
}

fn draw(ui: &Ui, r: Rect, visible: usize, choices: &[(Card, f64)]) -> Option<Step> {
    let title = if visible == 3 {
        "Deal the turn"
    } else {
        "Deal the river"
    };
    heading(ui, r.min + vec2(0., 15.), title, 22., TEXT);
    label(
        ui,
        r.min + vec2(0., 49.),
        format!(
            "{} possible cards  ·  Odds use both ranges after this line, regardless of the hand inspected.",
            choices.len()
        ),
        14.,
        MUTED,
    );
    let dx = r.width() / 13.;
    let dy = (r.height() - 68.) / 4.;
    let w = (dx - 10.).min((dy - 26.) / 1.36).min(52.);
    for &(c, p) in choices {
        let tile = rect(
            r.left() + (12 - rank(c)) as f32 * dx,
            r.top() + 68. + (3 - suit(c)) as f32 * dy,
            dx,
            dy,
        );
        let response = hit(ui, tile, ("deal", c));
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!("Deal {}, {}", card_name(c), pct(p)),
            )
        });
        if response.hovered() || response.has_focus() {
            outline(ui, tile.shrink(1.), 8, MINT);
        }
        let cy = tile.center().y - 10.;
        card(
            ui,
            rect(tile.center().x - w / 2., cy - 0.68 * w, w, 1.36 * w),
            c,
        );
        ui.painter().text(
            pos2(tile.center().x, cy + 0.68 * w + 12.),
            Align2::CENTER_CENTER,
            pct(p),
            FontId::proportional(13.),
            TEXT,
        );
        if response.clicked() {
            return Some(Step::Deal(c));
        }
    }
    None
}

pub(super) fn signed(n: f64) -> String {
    let amount = decimal(n, 5);
    if n > 0. { format!("+{amount}") } else { amount }
}

fn finish<N>(
    ui: &Ui,
    r: Rect,
    pos: &Position<'_, N>,
    folder: Option<usize>,
    net: [f64; 2],
    change: Option<[f64; 2]>,
) -> Option<Step> {
    let title = folder.map_or_else(
        || "Showdown".into(),
        |seat| format!("{} wins by fold", SEAT[1 - seat]),
    );
    let note = if folder.is_some() {
        "The fold settles the chips. No more board cards are needed."
    } else if pos.board.len() < 5 {
        "Betting is over. The result averages both remaining ranges and every legal runout, weighted by this line."
    } else {
        "These are averages over both ranges after this line. Inspecting a hand leaves both ranges in play."
    };
    heading(ui, r.min + vec2(0., 15.), title, 22., MINT);
    paragraph(ui, r.with_min_y(r.top() + 52.), note, TEXT);
    let [a, b] = pos.committed;
    let refund = a.abs_diff(b);
    if refund > 0 {
        let who = SEAT[usize::from(a < b)];
        label(
            ui,
            r.min + vec2(0., 102.),
            format!(
                "{who} gets {refund} unmatched chips back. That leaves {} in the pot.",
                pos.pot - refund
            ),
            15.,
            GOLD,
        );
    }
    for (i, n) in net.iter().enumerate() {
        let b = rect(
            r.left() + i as f32 * (r.width() + 12.) / 2.,
            r.center().y - 46.,
            (r.width() - 12.) / 2.,
            116.,
        );
        ui.painter().rect_filled(b, 10, WELL);
        label(
            ui,
            b.min + vec2(16., 21.),
            format!(
                "{}  ·  {}",
                SEAT[i],
                if change.is_some() {
                    "Expected prize change"
                } else if folder.is_some() {
                    "Net chips"
                } else {
                    "Expected net chips"
                }
            ),
            14.,
            MUTED,
        );
        heading(
            ui,
            b.min + vec2(16., 57.),
            change.map_or_else(|| format!("{n:+.4}"), |v| signed(v[i])),
            24.,
            TEXT,
        );
        let stack = f64::from(pos.behind[i] + pos.committed[i]) + n;
        label(
            ui,
            b.min + vec2(16., 91.),
            if change.is_some() {
                if folder.is_some() {
                    format!("Net chips {n:+.0}   ·   Final stack {stack:.0}")
                } else {
                    format!("Net chips {n:+.4}  ·  Stack {stack:.4}")
                }
            } else if folder.is_some() {
                format!("Final stack  {stack:.4}")
            } else {
                format!("Expected stack  {stack:.4}")
            },
            if change.is_some() { 14. } else { 15. },
            TEXT,
        );
    }
    let note = if let Some([oop, ip]) = change {
        format!(
            "Net chips start at this spot. Prize changes start before the hand. Idle seats keep their chips. Their combined prize change is {}.",
            signed(-oop - ip)
        )
    } else if pos.committed == [0, 0] {
        "Neither player put in more chips. Expected net is each player’s share of the starting pot."
            .into()
    } else {
        "Net chips include winnings from the starting pot and deduct bets after refunds. Choose Back to try another action or Start over to replay.".into()
    };
    paragraph(ui, r.with_min_y(r.bottom() - 67.), note, MUTED);
    None
}
