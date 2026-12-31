use super::*;
use wsolver::table::{external::Position, streets::Street};

const PAGE: usize = 8;
const NAMES: [&str; 4] = ["Preflop", "Flop", "Turn", "River"];

struct Entry {
    player: &'static str,
    action: String,
    added: u32,
    pot: u64,
    behind: u32,
}

struct Round {
    initial: u64,
    moves: Vec<Entry>,
    cards: Vec<Card>,
}

pub(super) enum Choice {
    Export,
    Practice,
    Back,
    Replay(usize),
}

pub(super) struct Path {
    selected: Option<usize>,
    rounds: Vec<Round>,
    current: usize,
    offset: usize,
    next: &'static str,
}

fn pot(chips: &[u32]) -> u64 {
    chips.iter().map(|&x| u64::from(x)).sum()
}

impl Path {
    pub(super) fn new(study: &Study, past: &[Study]) -> Self {
        let policy = study.fit.policy();
        let board = policy.board();
        let line = board.line();
        let game = line.game();
        let n = game.stacks.len();
        let antes = u64::from(game.ante) * n as u64;
        let mut pre = Position::new(game).unwrap();
        let mut rounds = Vec::new();
        let initial = pot(pre.bets()) + antes;
        let mut moves = Vec::new();
        for &(s, a) in line.earlier(Street::Preflop).unwrap() {
            let child = pre.play(s, a).unwrap();
            let added = child.bets()[s] - pre.bets()[s];
            moves.push(Entry {
                player: seat(n, s),
                action: title(a, added),
                added,
                pot: pot(child.bets()) + antes,
                behind: game.stacks[s] - child.bets()[s] - game.ante,
            });
            pre = child;
        }
        rounds.push(Round {
            initial,
            moves,
            cards: Vec::new(),
        });
        let actions = policy.actions(study.prices.index).unwrap();
        for (i, street) in [Street::Flop, Street::Turn, Street::River]
            .into_iter()
            .enumerate()
        {
            let len = i + 3;
            if len > board.cards().len() {
                break;
            }
            let source = past
                .iter()
                .find(|s| s.fit.policy().board().cards().len() == len)
                .unwrap_or(study);
            let mut node = source.fit.policy().board().tree().root();
            let initial = pot(node.committed());
            let mut moves = Vec::new();
            for &(s, a) in line.earlier(street).unwrap_or(&actions) {
                let child = node.play(s, a).unwrap();
                moves.push(Entry {
                    player: seat(n, s),
                    action: prices::name(node, a),
                    added: child.committed()[s] - node.committed()[s],
                    pot: pot(child.committed()),
                    behind: game.stacks[s] - child.committed()[s],
                });
                node = child;
            }
            rounds.push(Round {
                initial,
                moves,
                cards: board.cards()[..len].to_vec(),
            });
        }
        let current = rounds.len() - 1;
        let offset = rounds[current].moves.len().saturating_sub(1) / PAGE * PAGE;
        Self {
            rounds,
            current,
            offset,
            selected: None,
            next: seat(n, study.prices.seat),
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, head: Rect, area: Rect) -> Option<Choice> {
        heading(ui, head.left_center(), "Betting history", 20., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 169.),
            "Back to prices",
            None,
        ) || key(ui, Key::Escape)
        {
            return Some(Choice::Back);
        }
        if button(
            ui,
            rect(head.right() - 336., head.top(), 157., head.height()),
            "Board setup",
            Some(BLUE),
        ) || key(ui, Key::S)
        {
            return Some(Choice::Export);
        }
        if self.current == 1
            && self.rounds.len() == 2
            && self.selected.is_none()
            && (button(
                ui,
                rect(head.right() - 521., head.top(), 175., head.height()),
                "Five new flops",
                None,
            ) || key(ui, Key::J))
        {
            return Some(Choice::Practice);
        }
        let split = area.left() + area.width() * 0.255;
        let left = area.with_max_x(split - 6.);
        let right_box = area.with_min_x(split + 6.);
        panel(ui, left);
        panel(ui, right_box);
        let nav = left.shrink(18.);
        heading(ui, nav.min + vec2(0., 12.), "Jump to a street", 17., TEXT);
        for (i, name) in NAMES.iter().take(self.rounds.len()).enumerate() {
            let row = rect(
                nav.left(),
                nav.top() + 46. + i as f32 * 51.,
                nav.width(),
                42.,
            );
            let shortcut = [Key::Num1, Key::Num2, Key::Num3, Key::Num4][i];
            if button(ui, row, name, (i == self.current).then_some(BLUE)) || key(ui, shortcut) {
                self.current = i;
                self.offset = 0;
                self.selected = None;
                ui.ctx().request_discard("Open betting round");
            }
        }
        let mut replay = None;
        let on_board = self.current > 0;
        let info = if let Some(i) = self.selected {
            let entry = &self.rounds[self.current].moves[i];
            let index = self.rounds[1..self.current]
                .iter()
                .map(|r| r.moves.len())
                .sum::<usize>()
                + i;
            let replay_here = button(
                ui,
                nav.with_min_y(nav.bottom() - 43.),
                "Replay from here",
                Some(MINT),
            );
            if replay_here {
                replay = Some(Choice::Replay(index));
            }
            format!(
                "Before {} · {}. Replaying replaces this move and everything after it, including later cards.",
                entry.player, entry.action
            )
        } else if on_board {
            "Added is the amount paid. Behind is the stack left. Choose a move to replay it. All amounts are in big blinds.".into()
        } else {
            "Added is the amount paid. Behind is the stack left. All amounts are in big blinds. Preflop moves stay fixed here.".into()
        };
        paragraph(ui, nav.with_min_y(nav.top() + 266.), &info, MUTED);
        readout(
            ui,
            nav.with_max_y(nav.bottom() - 48.),
            "history guide",
            || info.clone(),
        );
        let r = right_box.shrink(20.);
        let round = &self.rounds[self.current];
        let street = NAMES[self.current];
        let first = format!("{street}   ·   {} bb to start", amount(round.initial));
        heading(ui, r.min + vec2(0., 15.), &first, 19., TEXT);
        let last = round.moves.last().map_or(round.initial, |x| x.pot);
        let now = if self.current + 1 == self.rounds.len() {
            format!("{} bb in play   ·   {} to act", amount(last), self.next)
        } else {
            format!("{} bb at the end", amount(last))
        };
        label(ui, r.min + vec2(0., 44.), &now, 15., MINT);
        for (i, &c) in round.cards.iter().enumerate() {
            card(
                ui,
                rect(
                    r.right() - 48. * (round.cards.len() - i) as f32,
                    r.top(),
                    41.,
                    58.,
                ),
                c,
            );
        }
        readout(ui, r.with_max_y(r.top() + 65.), "history pot", || {
            format!("{first}. {now}. {}", card_names(&round.cards))
        });
        let column = |x: f32, y: f32| pos2(r.left() + r.width() * x, r.top() + y);
        for (x, title) in [(0.02, "Player"), (0.29, "Move")] {
            label(ui, column(x, 88.), title, 14., MUTED);
        }
        for (x, title) in [(0.66, "Added"), (0.82, "Pot"), (0.98, "Behind")] {
            right(ui, column(x, 88.), title, 14., MUTED);
        }
        if round.moves.is_empty() {
            let empty = "No moves yet on this street.";
            paragraph(ui, r.with_min_y(r.top() + 128.), empty, TEXT);
            readout(ui, r, "no history", || empty.into());
        }
        let h = ((r.height() - 166.) / PAGE as f32).min(57.);
        for (i, e) in round.moves.iter().enumerate().skip(self.offset).take(PAGE) {
            let line = rect(
                r.left(),
                r.top() + 107. + (i - self.offset) as f32 * h,
                r.width(),
                h - 3.,
            );
            let y = line.center().y - r.top();
            ui.painter().rect_filled(line, 7, WELL);
            if on_board {
                let target = hit(ui, line, ("review a move", self.current, i));
                let title = format!("Revisit {} · {} · move {}", e.player, e.action, i + 1);
                target.widget_info(|| WidgetInfo::labeled(Role::Button, true, &title));
                if target.clicked() {
                    self.selected = Some(i);
                    ui.ctx().request_discard("Confirm replay");
                }
                if self.selected == Some(i) {
                    outline(ui, line, 7, MINT);
                } else if target.hovered() || target.has_focus() {
                    outline(ui, line, 7, BLUE);
                }
            }
            heading(ui, column(0.02, y), e.player, 15., TEXT);
            label(ui, column(0.29, y), &e.action, 15., TEXT);
            right(ui, column(0.66, y), amount(e.added), 15., MUTED);
            right(ui, column(0.82, y), amount(e.pot), 15., MINT);
            right(ui, column(0.98, y), amount(e.behind), 15., TEXT);
            readout(ui, line, ("move", i), || {
                format!(
                    "{}. {}. Added {} bb. Pot {} bb. Behind {} bb.",
                    e.player,
                    e.action,
                    amount(e.added),
                    amount(e.pot),
                    amount(e.behind)
                )
            });
        }
        let bar = r.with_min_y(r.bottom() - 39.);
        if self.offset > 0
            && (button(ui, bar.with_max_x(bar.left() + 142.), "Earlier moves", None)
                || key(ui, Key::ArrowLeft))
        {
            self.selected = None;
            self.offset -= PAGE;
            ui.ctx().request_discard("Previous moves");
        }
        if self.offset + PAGE < round.moves.len()
            && (button(ui, bar.with_min_x(bar.right() - 142.), "More moves", None)
                || key(ui, Key::ArrowRight))
        {
            self.selected = None;
            self.offset += PAGE;
            ui.ctx().request_discard("Later moves");
        }
        replay
    }
}
