//! Pick a public board after one of the closing moves. Hand cards
//! are a study selection and never narrow either player's range.

mod bands;
mod budget;
mod hands;
pub(in crate::desktop::workspace::tools) use drill::Group as PracticeGroup;
pub(in crate::desktop::workspace::tools) use hands::{Change as GridChange, Chart as JointGrid};
mod job;
mod joint;
pub(in crate::desktop::workspace::tools) use joint::Lesson;
mod limits;
mod method;
mod next;
mod picker;
mod play;
mod sizes;
use budget::Budget;
mod explain;
mod history;
mod open;
mod prices;
mod saved;
mod transfer;
pub(super) use open::Open;
mod compare;
mod drill;
mod mixed;
mod pending;
mod report;
mod reprice;
use super::{Card, Decision, Profile, amount, key, seat, title};
use crate::desktop::paint::*;
use eframe::egui::*;
use job::{Page, Study};
use wsolver::table::external::board::Board;
use wsolver::table::{Action as Move, external::board::Line, streets::Level};

pub(super) struct Start {
    pub action: Move,
    line: Line,
    live: usize,
    name: String,
}

pub(super) fn starts(profile: &Profile, decision: &Decision) -> Vec<Start> {
    let mut out = Vec::new();
    let start = profile.start();
    for &a in &decision.actions {
        if let Ok(line) = profile.to_flop(&[a]) {
            let s = decision.actor;
            let next = start.play(s, a).unwrap();
            let paid = next.bets()[s] - start.bets()[s];
            let live = next.live_mask().count_ones() as usize;
            let name = title(a, paid);
            let entry = Start {
                line,
                name,
                live,
                action: a,
            };
            if a == Move::Fold {
                out.push(entry)
            } else {
                out.insert(0, entry)
            }
        }
    }
    out
}

pub(super) struct Preview {
    source: wsolver::table::external::Study,
    file: Option<transfer::Export>,
    series: Option<Box<mixed::Session>>,
    joint: Option<Box<joint::Session>>,
    pub(super) selection: usize,
    hand: [Card; 2],
    cards: [Card; 3],
    slot: usize,
    page: Page,
    past: Vec<Study>,
    streets: Vec<next::Deal>,
    budget: Budget,
    edit: Option<Budget>,
    plan: Option<Result<Board, &'static str>>,
}

impl Preview {
    pub(super) fn new(hand: [Card; 2], source: wsolver::table::external::Study) -> Self {
        let mut cards = [43, 26, 4];
        for c in &mut cards {
            while hand.contains(c) {
                *c = (*c & !3) | ((*c + 1) % 4);
            }
        }
        Self {
            source,
            file: None,
            series: None,
            joint: None,
            selection: 0,
            hand,
            cards,
            slot: 0,
            page: Page::Pick,
            past: Vec::new(),
            streets: Vec::new(),
            budget: Budget::default(),
            edit: None,
            plan: None,
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, head: Rect, area: Rect, lines: &[Start]) -> bool {
        if let Some(joint) = &mut self.joint {
            if joint.show(ui, head, area) {
                self.joint = None;
                ui.ctx().request_discard("Keep the selected turn card");
            }
            return true;
        }
        if let Some(series) = &mut self.series {
            if series.show(ui, head, area) {
                self.series = None;
                ui.ctx().request_discard("Return from five flops");
            }
            return true;
        }
        if let Some(file) = &mut self.file {
            if file.show(ui, head, area) {
                self.file = None;
                ui.ctx().request_discard("Return to history");
            }
            return true;
        }
        let line = &lines[self.selection].line;
        let (live, stage) = match &self.page {
            Page::Deal(d) => {
                let board = self.past.last().unwrap().fit.policy().board();
                (
                    board.tree().node(d.index).unwrap().live_mask().count_ones() as usize,
                    board.cards().len() + 1,
                )
            }
            Page::Pick => (lines[self.selection].live, 3),
            _ => {
                self.review(ui, head, area);
                return true;
            }
        };
        self.budget.called_flop = if let Page::Deal(d) = &self.page
            && stage == 4
            && live == 2
        {
            let policy = self.past.last().unwrap().fit.policy();
            matches!(
                policy.actions(d.index).as_deref(),
                Ok([(_, Move::Check), (_, Move::RaiseTo(_)), (_, Move::Call)])
            )
        } else {
            false
        };
        self.budget.checked_four = if let Page::Deal(d) = &self.page
            && stage == 5
            && live == 4
            && matches!(line.game().stacks.len(), 4 | 6)
        {
            let policy = self.past.last().unwrap().fit.policy();
            let checked = |actions: &[(usize, Move)]| {
                actions.len() == 4 && actions.iter().all(|&(_, a)| a == Move::Check)
            };
            policy
                .board()
                .line()
                .earlier(wsolver::table::streets::Street::Flop)
                .is_some_and(checked)
                && policy.actions(d.index).as_deref().is_ok_and(checked)
        } else {
            false
        };
        if self.edit.as_ref().is_some_and(|opt| opt.resources) {
            let request = self.edit.unwrap();
            if self.plan.is_none() {
                self.plan = Some(self.trial(line, live, request));
            }
            let mut update = request;
            update.machine(
                ui,
                head,
                area,
                self.plan.as_ref().unwrap().as_ref().map_err(|&e| e),
            );
            self.edit = Some(update);
            return true;
        }
        if let Some(settings) = &mut self.edit
            && settings.sizing
        {
            self.plan = None;
            settings.edit_sizes(ui, head, area, live);
            return true;
        }
        if let Some(change) = &mut self.edit {
            if let Some(keep) = change.show(ui, head, area, live, stage, line.game().stacks.len()) {
                if keep {
                    self.budget = *change;
                }
                self.edit = None;
                self.plan = None;
                ui.ctx().request_discard("Review board settings");
            }
            return true;
        }
        let offset = if matches!(self.page, Page::Pick) {
            337.
        } else {
            504.
        };
        if button(
            ui,
            rect(head.right() - offset, head.top(), 170., head.height()),
            "Board options",
            None,
        ) || key(ui, Key::O)
        {
            self.edit = Some(self.budget);
            ui.ctx().request_discard("Choose a board budget");
        }
        if !matches!(self.page, Page::Pick) {
            self.review(ui, head, area);
            return true;
        }
        heading(ui, head.left_center(), "Choose a flop", 20., TEXT);
        if button(
            ui,
            rect(head.right() - 522., head.top(), 175., head.height()),
            "Five new flops",
            None,
        ) || key(ui, Key::J)
        {
            match line.flop(self.cards, self.budget.sizes.levels(live), 20000) {
                Ok(board) => self.series = Some(mixed::Session::new(board, self.budget)),
                Err(e) => self.page = Page::Error(e.into()),
            }
            ui.ctx()
                .request_discard("Try the same line on five new flops");
            return true;
        }
        if button(
            ui,
            head.with_min_x(head.right() - 157.),
            "Preflop prices",
            None,
        ) || key(ui, Key::Escape)
        {
            return false;
        }
        let mid = area.left() + area.width() * 0.635;
        let deck = area.with_max_x(mid - 7.);
        let right = area.with_min_x(mid + 7.);
        self.pick(ui, deck);
        panel(ui, right);
        let b = right.shrink(20.);
        heading(ui, b.min + vec2(0., 12.), "Closing move", 17., TEXT);
        let w = (b.width() + 7.) / lines.len() as f32;
        for (i, start) in lines.iter().enumerate() {
            if button(
                ui,
                rect(b.left() + w * i as f32, b.top() + 36., w - 7., 38.),
                &start.name,
                (i == self.selection).then_some(BLUE),
            ) {
                self.selection = i;
                ui.ctx().request_discard("Use another preflop choice");
                return true;
            }
        }
        let Ok(p) = line.flop(self.cards, vec![Level::default()], 12) else {
            paragraph(
                ui,
                b.with_min_y(b.top() + 99.),
                "This choice did not leave a flop decision.",
                CORAL,
            );
            return true;
        };
        let root = p.tree().root();
        let pot = root.committed().iter().map(|&x| u64::from(x)).sum::<u64>();
        let n = line.game().stacks.len();
        let masks = root.live_mask().count_ones() as usize;
        let first = root.actor().unwrap();
        let chips = line.game().stacks[first] - root.committed()[first];
        let info = b.with_min_y(b.top() + 96.).with_max_y(b.top() + 244.);
        ui.painter().rect_filled(info, 12, rgb(20, 50, 52));
        let at = |y| info.min + vec2(16., y);
        let count = format!(
            "{n} dealt    ·    {masks} live    ·    {} folded",
            n - masks
        );
        label(ui, at(21.), &count, 14., MINT);
        let value = format!("{} bb in play", amount(pot));
        heading(ui, at(57.), &value, 25., TEXT);
        let actor = format!("{} acts first", seat(n, first));
        heading(ui, at(99.), &actor, 16., TEXT);
        let left = format!("{} bb behind", amount(chips));
        label(ui, at(123.), &left, 14., MUTED);
        readout(ui, info, "new flop", || {
            format!("{count}. {value}. {actor}. {left}.")
        });
        let desc = b.with_min_y(b.top() + 275.);
        heading(ui, desc.min, "What carries over?", 16., TEXT);
        let sizes = self.budget.sizes.summary(masks);
        let note = format!(
            "{sizes}. Flop bets only. Earlier moves narrow ranges, including folds. No rake."
        );
        paragraph(ui, desc.with_min_y(desc.top() + 22.), &note, MUTED);
        readout(ui, desc, "linked ranges", || {
            format!("What carries over? {note}")
        });
        let go = b.with_min_y(b.bottom() - 43.);
        let (batches, _) = self.budget.counts(masks);
        let method = self.budget.describe(masks, 3);
        let about = format!("{method}   ·   {batches} batches");
        label(ui, go.min - vec2(0., 21.), &about, 14., MUTED);
        readout(ui, go.translate(vec2(0., -35.)), "flop model", || {
            about.clone()
        });
        let practice =
            button(ui, go.with_max_x(go.center().x - 4.), "Practice flop", None) || key(ui, Key::P);
        if button(
            ui,
            go.with_min_x(go.center().x + 4.),
            "Solve flop",
            Some(MINT),
        ) || key(ui, Key::S)
            || practice
        {
            self.page = Page::start(line, self.cards, masks, self.budget, practice);
            ui.ctx().request_discard("Train flop actions");
        }
        true
    }
}
