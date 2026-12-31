//! Reconstruct the chip ledger from public actions only. This drill
//! starts before the flop at equal stacks with a fixed button.
use super::{FULL, Practice, SHORT, bb, key};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::{
    Action::{self, *},
    sampled::six::flop::Flop,
};

const NAMES: [&str; 4] = ["Before flop", "Flop", "Turn", "River"];
const ROWS: usize = 9;

struct Entry {
    stage: usize,
    title: String,
    extra: u32,
    paid: [u32; 6],
    live: u16,
}
impl Entry {
    fn pot(&self) -> u32 {
        self.paid.iter().sum()
    }
}

pub(in super::super) struct Log {
    entries: Vec<Entry>,
    current: usize,
    hero: usize,
    pair: [u8; 2],
    board: Vec<u8>,
    stacks: [u32; 6],
}

impl Log {
    fn before(start: &Flop, hero: usize, pair: [u8; 2], board: Vec<u8>) -> Self {
        let g = start.game();
        let mut paid = [g.ante; 6];
        let mut blind = [0; 6];
        blind[(g.button + 1) % 6] = g.small_blind;
        blind[(g.button + 2) % 6] = g.big_blind;
        for (x, y) in paid.iter_mut().zip(blind) {
            *x += y;
        }
        let mut log = Self {
            entries: Vec::new(),
            current: 0,
            hero,
            pair,
            board,
            stacks: std::array::from_fn(|i| g.stacks[i]),
        };
        let mut rounds = start.completed_rounds();
        log.round(0, paid, 63, blind, rounds.next().unwrap());
        for (i, line) in rounds.enumerate() {
            let e = log.entries.last().unwrap();
            log.round(i + 1, e.paid, e.live, [0; 6], line);
        }
        debug_assert_eq!(log.entries.last().unwrap().paid, *start.committed());
        log
    }
    pub(in super::super) fn turn(start: &Flop, pair: [u8; 2], board: [u8; 4]) -> Self {
        let mut log = Self::before(start, start.first(), pair, board.to_vec());
        log.round(2, *start.committed(), start.live_mask(), [0; 6], &[]);
        log.current = log.entries.len() - 1;
        log
    }
    pub(in super::super) fn reopen(&mut self, pair: [u8; 2]) {
        self.pair = pair;
        self.current = self.entries.len() - 1;
    }
    pub(super) fn new(start: &Flop, h: &Practice, flop: [u8; 3]) -> Self {
        let board = [&flop[..], &h.board()[3..]].concat();
        let mut log = Self::before(start, h.hero(), h.cards(h.hero()).unwrap(), board);
        for (i, line) in h
            .past()
            .map(|(_, line)| line)
            .chain([h.history()])
            .enumerate()
        {
            let e = log.entries.last().unwrap();
            log.round(
                i + start.community().len() - 2,
                e.paid,
                e.live,
                [0; 6],
                line,
            );
        }
        log.current = log.entries.len() - 1;
        debug_assert_eq!(log.entries[log.current].paid, h.node().committed());
        log
    }

    fn round(
        &mut self,
        stage: usize,
        mut paid: [u32; 6],
        mut live: u16,
        mut bets: [u32; 6],
        line: &[(usize, Action)],
    ) {
        let title = if stage == 0 {
            "Blinds posted".into()
        } else {
            format!("{} dealt", NAMES[stage])
        };
        self.entries.push(Entry {
            stage,
            title,
            extra: 0,
            paid,
            live,
        });
        for &(seat, action) in line {
            let high = *bets.iter().max().unwrap();
            let (verb, to) = match action {
                Check => ("checks".into(), bets[seat]),
                Fold => {
                    live &= !(1 << seat);
                    ("folds".into(), bets[seat])
                }
                Call => ("calls".into(), high),
                RaiseTo(t) => {
                    let tag = if high > 0 { "raises to" } else { "bets" };
                    (format!("{tag} {} bb", bb(t)), t)
                }
            };
            let extra = (to - bets[seat]).min(self.stacks[seat] - paid[seat]);
            paid[seat] += extra;
            bets[seat] += extra;
            self.entries.push(Entry {
                stage,
                title: format!("{} {verb}", SHORT[seat]),
                extra,
                paid,
                live,
            });
        }
    }

    pub(in super::super) fn show(&mut self, ui: &Ui, row: Rect, left: Rect, side: Rect) -> bool {
        let old = self.current;
        if button(ui, row.with_min_x(row.right() - 151.), "Back to hand", None)
            || key(ui, Key::Escape)
            || key(ui, Key::H)
        {
            return true;
        }
        heading(ui, row.left_center(), "Action history", 19., TEXT);
        for (stage, &title) in NAMES.iter().enumerate() {
            let Some(first) = self.entries.iter().position(|e| e.stage == stage) else {
                break;
            };
            let tile = rect(
                row.left() + 173. + stage as f32 * 115.,
                row.top(),
                108.,
                row.height(),
            );
            if button(
                ui,
                tile,
                title,
                (self.entries[old].stage == stage).then_some(MINT),
            ) {
                self.current = first;
            }
        }
        panel(ui, left);
        let b = left.shrink(19.);
        let x = |t: f32, y: f32| b.min + vec2(b.width() * t, y);
        let first = ((self.current / ROWS) * ROWS).min(self.entries.len().saturating_sub(ROWS));
        let pitch = ((b.height() - 101.) / ROWS as f32).min(55.);
        label(ui, x(0., 14.), "Action", 14., MUTED);
        for (i, caption) in [(0.78, "Added"), (0.98, "Pot")] {
            right(ui, x(i, 14.), caption, 14., MUTED);
        }
        for (i, e) in self.entries.iter().enumerate().skip(first).take(ROWS) {
            let y = 35. + (i - first) as f32 * pitch;
            let tile = rect(b.left(), b.top() + y, b.width() * 0.55, pitch - 4.);
            let title = format!("{}.  {}", i + 1, e.title);
            if button(ui, tile, &title, (self.current == i).then_some(BLUE)) {
                self.current = i;
            }
            let added = if e.extra == 0 {
                "—".into()
            } else {
                format!("+{} bb", bb(e.extra))
            };
            let pot = format!("{} bb", bb(e.pot()));
            right(
                ui,
                x(0.78, y + tile.height() / 2.),
                &added,
                14.,
                if e.extra > 0 { MINT } else { MUTED },
            );
            right(ui, x(0.98, y + tile.height() / 2.), &pot, 15., TEXT);
            readout(
                ui,
                tile.with_min_x(tile.right()).with_max_x(b.right()),
                ("history total", i),
                || format!("{title}. Added {added}. Pot {pot}."),
            );
        }
        let foot = b.with_min_y(b.bottom() - 44.);
        if self.current > 0
            && (button(ui, foot.with_max_x(foot.left() + 124.), "Previous", None)
                || key(ui, Key::ArrowLeft))
        {
            self.current -= 1;
        }
        if self.current + 1 < self.entries.len()
            && (button(
                ui,
                foot.with_min_x(foot.right() - 124.),
                "Next move",
                Some(BLUE),
            ) || key(ui, Key::ArrowRight))
        {
            self.current += 1;
        }
        ui.painter().text(
            foot.center(),
            Align2::CENTER_CENTER,
            format!("{} / {}", self.current + 1, self.entries.len()),
            bold(15.),
            MUTED,
        );
        self.detail(ui, side);
        if old != self.current {
            ui.ctx().request_discard("Recount contributions");
        }
        false
    }

    fn detail(&self, ui: &Ui, r: Rect) {
        panel(ui, r);
        let b = r.shrink(20.);
        let at = |x: f32, y: f32| b.min + vec2(b.width() * x, y);
        let e = &self.entries[self.current];
        let known = if e.stage == 0 { 0 } else { e.stage + 2 };
        let title = format!("{}   ·   Pot {} bb", NAMES[e.stage], bb(e.pot()));
        heading(ui, at(0., 14.), &title, 19., TEXT);
        let width = ((b.width() - 47.) / 7.).min(53.);
        for (i, &c) in self.pair.iter().chain(&self.board[..known]).enumerate() {
            card(
                ui,
                rect(
                    b.left() + i as f32 * (width + 4.) + if i < 2 { 0. } else { 19. },
                    b.top() + 42.,
                    width,
                    width * 1.4,
                ),
                c,
            );
        }
        let mut spoken = format!("{title}. Your cards {}.", card_names(&self.pair));
        if known != 0 {
            spoken.push_str(&format!(" Board {}.", card_names(&self.board[..known])));
        }
        let y = 42. + width * 1.4 + 28.;
        label(ui, at(0., y), "Player", 14., MUTED);
        right(ui, at(0.72, y), "Paid in", 14., MUTED);
        right(ui, at(1., y), "Left", 14., MUTED);
        let pitch = ((b.height() - y - 82.) / 6.).min(65.);
        for (s, name) in FULL.iter().enumerate() {
            let row = y + 14. + (s as f32 + 0.5) * pitch;
            let folded = e.live & (1 << s) == 0;
            let tag = if folded {
                "Out"
            } else if s == self.hero {
                "You"
            } else {
                SHORT[s]
            };
            let color = if folded {
                MUTED
            } else if s == self.hero {
                GOLD
            } else {
                TEXT
            };
            label(ui, at(0., row), tag, 14., color);
            label(ui, at(0.125, row), name, 14., color);
            let paid = bb(e.paid[s]);
            let left = bb(self.stacks[s] - e.paid[s]);
            right(ui, at(0.72, row), format!("{paid} bb"), 14., color);
            right(ui, at(1., row), format!("{left} bb"), 14., color);
            spoken.push_str(&format!(" {name} {tag}. Paid {paid} bb. Left {left} bb."));
        }
        let note = "Use the arrow keys to step through. Folded chips stay in the pot. Amounts are before any returns.";
        paragraph(ui, b.with_min_y(b.bottom() - 57.), note, MUTED);
        readout(ui, b, ("public history", self.current), || {
            format!("{spoken} {note}")
        });
    }
}
