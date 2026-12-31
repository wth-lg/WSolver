mod answer;
mod summary;
use super::pending::Work;
use super::*;
use chop_solver::equity::combo_cards;
use wsolver::table::{
    external::{
        Signal,
        board::{Exercise, Question},
    },
    streets::Node,
};

#[derive(Clone)]
pub(super) struct Group {
    name: &'static str,
    allowed: std::sync::Arc<[bool; 1326]>,
}

impl Group {
    pub(super) fn new(name: &'static str, ids: &[usize]) -> Self {
        let mut allowed = [false; 1326];
        for &id in ids {
            allowed[id] = true;
        }
        Self {
            name,
            allowed: allowed.into(),
        }
    }
}

pub(super) struct Round {
    group: Option<Group>,
    work: Work<Exercise>,
    answers: [Option<usize>; 5],
    current: usize,
    reviewing: Option<usize>,
}

impl Round {
    pub(super) fn ready(set: Exercise) -> Self {
        Self {
            group: None,
            work: Work::Done(Box::new(set)),
            answers: [None; 5],
            current: 0,
            reviewing: None,
        }
    }
}

impl Study {
    pub(super) fn open_drill(&mut self, ui: &Ui, head: Rect) -> bool {
        let go = rect(head.right() - 812., head.top(), 148., head.height());
        if !button(ui, go, "Practice here", None) && !key(ui, Key::P) {
            return false;
        }
        self.new_set(None);
        ui.ctx().request_discard("Prepare board practice");
        true
    }

    pub(super) fn new_set(&mut self, group: Option<Group>) {
        let f = self.fit.clone();
        let index = self.prices.index;
        let draws = self.prices.draws.clamp(1024, 8192);
        let set = self.set;
        let selected = group.clone();
        let work = Work::start(move |stop| {
            let filter = |h| selected.as_ref().is_none_or(|g| g.allowed[h]);
            f.practice_matching(index, set, draws, stop, filter)?
                .ok_or_else(|| "Practice stopped.".into())
        });
        self.drill = Some(Round {
            group,
            work,
            answers: [None; 5],
            current: 0,
            reviewing: None,
        });
    }

    pub(super) fn practice(&mut self, ui: &Ui, head: Rect, area: Rect) {
        let round = self.drill.as_mut().unwrap();
        let title = round.group.as_ref().map_or_else(
            || "Board practice".into(),
            |g| format!("Practice   ·   {}", g.name),
        );
        heading(ui, head.left_center(), &title, 20., TEXT);
        readout(
            ui,
            head.with_max_x(head.left() + 314.),
            "practice group",
            || title.clone(),
        );
        let msg = "Drawing five hands from this player’s range and checking each move on two sets of deals…";
        if round.reviewing.is_some() && key(ui, Key::Escape) {
            round.reviewing = None;
            ui.ctx().request_discard("Return to board summary");
            return;
        }
        if round.work.update(ui, head, area, msg, "Back to prices") {
            self.drill = None;
            ui.ctx().request_discard("Leave board practice");
            return;
        }
        let Work::Done(set) = &round.work else {
            return;
        };
        if round.current == 5 && round.reviewing.is_none() {
            let board = self.fit.policy().board();
            let node = board.tree().node(self.prices.index).unwrap();
            match summary::show(
                ui,
                area,
                set,
                &round.answers,
                node,
                &self.prices.actions,
                board.cards(),
            ) {
                Some(summary::Pick::Hand(j)) => round.reviewing = Some(j),
                Some(summary::Pick::Retry) => {
                    round.current = 0;
                    round.answers = [None; 5];
                }
                Some(summary::Pick::New) => {
                    self.set += 1;
                    let group = round.group.clone();
                    self.new_set(group);
                }
                None => return,
            }
            ui.ctx().request_discard("Review this board exercise");
            return;
        }
        let i = round.reviewing.unwrap_or(round.current);
        let question = &set.questions[i];
        let chosen = round.answers[i];
        let info = format!("Hand {} of 5", i + 1);
        let start = head.center() - vec2(109., 0.);
        label(ui, start, &info, 15., TEXT);
        for j in 0..5 {
            let color = if round.answers[j].is_some() {
                MINT
            } else if i == j {
                TEXT
            } else {
                rgb(53, 67, 86)
            };
            ui.painter().rect_filled(
                Rect::from_center_size(start + vec2(108. + 23. * j as f32, 0.), vec2(17., 6.)),
                3,
                color,
            );
        }
        let p = &self.prices;
        let board = self.fit.policy().board();
        let node = board.tree().node(p.index).unwrap();
        let seat = seat(board.line().game().stacks.len(), p.seat);
        let who = format!("Your seat    ·    {seat}");
        let pot = amount(node.committed().iter().copied().map(u64::from).sum::<u64>());
        let left = area.with_max_x(area.left() + area.width() * 0.46);
        let right_box = area.with_min_x(left.right() + 12.);
        panel(ui, left);
        panel(ui, right_box);
        let b = left.shrink(21.);
        heading(ui, b.min + vec2(0., 12.), &who, 18., TEXT);
        let stakes = format!("Pot {pot} bb");
        right(ui, b.right_top() + vec2(0., 12.), &stakes, 16., MINT);
        let table = b.with_min_y(b.top() + 48.).with_max_y(b.bottom() - 100.);
        ui.painter().rect_filled(table, 18, rgb(16, 51, 52));
        let w = ((table.width() - 65.) / 5.)
            .min((table.height() - 86.) / 2.8)
            .min(106.);
        let center = table.center();
        let deal = |cards: &[Card], off: f32| {
            for (j, &c) in cards.iter().enumerate() {
                let pos =
                    center + vec2((j as f32 - 0.5 * (cards.len() as f32 - 1.)) * (w + 8.), off);
                card(ui, Rect::from_center_size(pos, vec2(w, w * 1.4)), c);
            }
        };
        let cards = combo_cards(question.hand);
        deal(board.cards(), -w * 0.7 - 22.);
        deal(&cards, w * 0.7 + 22.);
        ui.painter()
            .text(center, Align2::CENTER_CENTER, "Your hand", bold(14.), MINT);
        let paid = amount(node.committed()[p.seat]);
        let behind = amount(board.line().game().stacks[p.seat] - node.committed()[p.seat]);
        let chips = format!("{paid} bb invested    ·    {behind} bb behind");
        label(ui, b.left_bottom() - vec2(0., 66.), &chips, 15., TEXT);
        let scope = if board.cards().len() == 5 {
            "River bets only. No rake."
        } else {
            "Bets this round, then check to showdown. No rake."
        };
        label(ui, b.left_bottom() - vec2(0., 26.), scope, 14., MUTED);
        readout(ui, b, "practice subject", || {
            format!(
                "{info}. {who}. {stakes}. Board {}. Your hand {}. {chips}. {scope}",
                card_names(board.cards()),
                card_names(&cards)
            )
        });
        let b = right_box.shrink(22.);
        if let Some(m) = chosen {
            answer::show(ui, b, question, m, node, &p.actions, set.draws);
            let next = if round.reviewing.is_some() {
                "Back to results"
            } else if i == 4 {
                "See results"
            } else {
                "Next hand"
            };
            if button(ui, b.with_min_y(b.bottom() - 46.), next, Some(MINT)) || key(ui, Key::N) {
                if round.reviewing.take().is_none() {
                    round.current += 1;
                }
                ui.ctx().request_discard("Advance board exercise");
            }
        } else if let Some(m) = choose(ui, b, node, &p.actions) {
            round.answers[i] = Some(m);
            ui.ctx().request_discard("Show first response");
        }
    }
}

fn choose(ui: &Ui, b: Rect, node: Node<'_>, actions: &[Move]) -> Option<usize> {
    let title = "What would you do?";
    heading(ui, b.min + vec2(0., 14.), title, 21., TEXT);
    let prompt = "Choose a move or press its number. Your first choice counts.";
    paragraph(ui, b.with_min_y(b.top() + 51.), prompt, MUTED);
    readout(ui, b.with_max_y(b.top() + 110.), "board exercise", || {
        format!("{title} {prompt}")
    });
    let keys = [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
        Key::Num8,
        Key::Num9,
    ];
    let h = ((b.height() - 98.) / actions.len() as f32).min(75.);
    let first = b.top() + 106. + (b.height() - 106. - h * actions.len() as f32).max(0.) * 0.25;
    for (i, &action) in actions.iter().enumerate() {
        let row = rect(b.left(), first + h * i as f32, b.width(), h - 7.);
        let text = format!("{}    {}", i + 1, prices::name(node, action));
        if button(ui, row, &text, None) || keys.get(i).is_some_and(|&k| key(ui, k)) {
            return Some(i);
        }
    }
    None
}
