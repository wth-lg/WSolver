mod status;
use super::super::{Answer, AtomicBool, Spot, measure, options::Choices, share};
use super::*;
use crate::desktop::fields::document;
use wsolver::table::external::board::BoardStudy;

type Restored = (Spot, Choices, Box<Answer>);

#[derive(Default)]
pub(in super::super) struct Open {
    text: String,
    shelf: saved::Shelf,
    progress: status::Tracker,
    review: Option<Result<Input, String>>,
    work: Option<pending::Work<Option<Restored>>>,
}

#[derive(Clone)]
pub(super) struct Input {
    pub(super) data: BoardStudy,
    spot: Spot,
    prefs: Choices,
    budgets: Vec<Budget>,
}

impl Input {
    pub(super) fn check(text: &str) -> Result<Self, String> {
        let data = BoardStudy::from_json(text.as_bytes()).map_err(|e| match e.as_str() {
            "action unavailable at this node" => {
                "A saved move is unavailable. Check the bet sizes and earlier actions.".to_owned()
            }
            _ => e,
        })?;
        let (spot, prefs) = share::unpack(data.preflop.clone())?;
        let mut live =
            spot.pos().live_mask().count_ones() as usize - usize::from(data.close == Move::Fold);
        let mut budgets = Vec::new();
        for r in &data.rounds {
            budgets.push(Budget::loaded(r, live)?);
            live -= r.moves.iter().filter(|&&m| m == Move::Fold).count();
        }
        Ok(Self {
            data,
            spot,
            prefs,
            budgets,
        })
    }

    fn rebuild(
        self,
        stop: &AtomicBool,
        progress: &status::Tracker,
    ) -> Result<Option<Restored>, String> {
        let Self {
            data,
            spot,
            prefs,
            budgets,
        } = self;
        let mut a = measure(spot.clone(), data.preflop.schedule, stop, |msg| {
            progress.preflop(msg)
        })?;
        progress.begin();
        let mut view = Preview::new(data.example, data.preflop.clone());
        view.selection = a
            .lines
            .iter()
            .position(|s| s.action == data.close)
            .ok_or("Check the closing move.")?;
        view.cards.copy_from_slice(&data.board[..3]);
        let streets = data
            .rebuild(&a.profile, stop, |street, p| {
                progress.street(&data, street, p.batches)
            })?
            .ok_or("Stopped.")?;
        let count = data.rounds.iter().map(|r| r.moves.len()).sum::<usize>() + 1;
        for (i, r) in streets.into_iter().enumerate() {
            view.budget = budgets[i];
            let live = r
                .fit
                .policy()
                .board()
                .tree()
                .root()
                .live_mask()
                .count_ones() as usize;
            let draws = view.budget.counts(live).1;
            let (&last, prior) = r.path.split_last().ok_or("Missing decision.")?;
            for &index in prior {
                progress.price(view.past.len() + 1, count);
                view.past
                    .push(Study::price(r.fit.clone(), index, draws, stop)?);
            }
            if let Some(&card) = data.board.get(i + 3) {
                view.streets.push(next::Deal {
                    depth: view.past.len(),
                    index: last,
                    card: Some(card),
                });
            } else {
                progress.price(count, count);
                view.page = Page::Review(Box::new(Study::price(r.fit, last, draws, stop)?));
            }
        }
        a.board = Some(view);
        Ok(Some((spot, prefs, Box::new(a))))
    }
}

impl Open {
    pub(in super::super) fn show(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        b: Rect,
    ) -> Option<Option<Restored>> {
        if let Some(Ok(line)) = &self.review
            && self.shelf.editing()
        {
            if self.shelf.manage(ui, head, b, &line.data) {
                self.review = None;
            }
            return None;
        }
        heading(ui, head.left_center(), "Open board", 20., TEXT);
        if let Some(work) = &mut self.work {
            if let pending::Work::Done(out) = work {
                return Some(out.take());
            }
            let (area, msg) = if matches!(work, pending::Work::Active(..))
                && let Some(Ok(line)) = &self.review
            {
                self.progress.show(ui, b, &line.data)
            } else {
                (b, String::new())
            };
            if work.update(ui, head, area, &msg, "Back to setup") {
                self.work = None;
                ui.ctx().request_discard("Review the setup");
            }
            return None;
        }
        if button(
            ui,
            head.with_min_x(head.right() - 165.),
            "Back to setups",
            None,
        ) || key(ui, Key::Escape)
        {
            return Some(None);
        }
        let x = b.left() + b.width() * 0.56;
        let left = b.with_max_x(x - 6.);
        let right = b.with_min_x(x + 6.);
        panel(ui, left);
        panel(ui, right);
        let r = right.shrink(22.);
        let l = left.shrink(22.);
        let input = r.with_min_y(r.top() + 46.).with_max_y(r.bottom() - 174.);
        if let Some(Ok(line)) = &self.review {
            heading(ui, r.min + vec2(0., 12.), "Ready to rebuild", 19., MINT);
            let s = &line.data.preflop.schedule;
            let count = line
                .data
                .rounds
                .iter()
                .map(|r| r.moves.len())
                .sum::<usize>();
            let pos = line.spot.pos();
            let actor = pos.actor().expect("checked open decision");
            let next = pos
                .play(actor, line.data.close)
                .expect("checked closing move");
            let close = title(line.data.close, next.bets()[actor] - pos.bets()[actor]);
            let who = seat(line.spot.game.stacks.len(), actor);
            let pot = amount(line.spot.pot(next));
            let moves = if count == 1 { "move" } else { "moves" };
            let workers = if s.opening.threads == 1 {
                "worker"
            } else {
                "workers"
            };
            let detail = format!(
                "{who}    ·    {close}\n{pot} bb on the flop    ·    {count} later {moves}\n\nPreflop reply    ·    {} batches\n{} {workers}    ·    {} MiB",
                s.reply_batches, s.opening.threads, s.opening.max_memory_mb
            );
            paragraph(ui, input.with_max_y(input.bottom() - 57.), &detail, TEXT);
            readout(ui, input, "loaded line", || detail.clone());
            let row = input.with_min_y(input.bottom() - 40.);
            let local = self.shelf.selection(ui, row);
            let back = if local {
                row.with_max_x(row.center().x - 5.)
            } else {
                row
            };
            if button(
                ui,
                back,
                if local {
                    "All boards"
                } else {
                    "Use different text"
                },
                None,
            ) {
                self.shelf.deselect();
                self.review = None;
                self.text.clear();
                ui.ctx().request_discard("Paste another study");
                return None;
            }
        } else {
            heading(ui, r.min + vec2(0., 12.), "Paste a board setup", 19., TEXT);
            if document(ui, input, "Board setup text", &mut self.text) {
                self.review = if self.text.len() > BoardStudy::MAX_BYTES {
                    self.text.clear();
                    Some(Err("Use a board setup no larger than 32 KiB.".into()))
                } else if self.text.trim().is_empty() {
                    None
                } else {
                    Some(Input::check(&self.text))
                };
                if self.text.len() > 512 || matches!(self.review, Some(Ok(_))) {
                    self.text.clear();
                    ui.ctx().request_discard("Show a readable preview");
                }
            }
        }
        let footer = r.with_min_y(r.bottom() - 150.);
        let note = "Check the cards and settings, then rebuild. The current study stays open until the new prices are ready.";
        paragraph(ui, footer, note, MUTED);
        readout(ui, footer, "rebuild", || note.into());
        if let Some(Ok(input)) = &self.review {
            transfer::summary(ui, l, &input.data);
            if button(
                ui,
                r.with_min_y(r.bottom() - 44.),
                "Rebuild line",
                Some(MINT),
            ) {
                let input = input.clone();
                self.progress = status::Tracker::default();
                let progress = self.progress.clone();
                self.work = Some(pending::Work::start(move |stop| {
                    input.rebuild(stop, &progress)
                }));
                ui.ctx().request_discard("Rebuild this study");
            }
        } else {
            if let Some(Err(e)) = &self.review {
                paragraph(ui, l, e, CORAL);
                readout(ui, l, "board preview", || e.clone());
                if button(ui, l.with_min_y(l.bottom() - 44.), "Clear text", None) {
                    self.text.clear();
                    self.review = None;
                    ui.ctx().request_discard("Clear the board setup");
                }
            } else if let Some(line) = self.shelf.show(ui, l) {
                self.text.clear();
                self.review = Some(Ok(line));
                ui.ctx().request_discard("Review the saved board");
            }
        }
        None
    }
}
