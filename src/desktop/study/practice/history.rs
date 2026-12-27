use super::*;
use chop_solver::cards::Card;
use std::sync::Arc;

const LIMIT: usize = 200;

#[derive(Clone, Copy)]
pub(super) enum Grade {
    Best,
    Close(f32),
    Lower(f32),
    Missed,
}

impl Grade {
    pub(super) fn new(hand: &Hand, choice: usize, graded: bool) -> Self {
        if !graded {
            return Self::Missed;
        }
        let loss = hand.loss(choice);
        let best = hand.best_ev();
        if loss <= CLOSE
            && hand
                .ev
                .iter()
                .enumerate()
                .any(|(i, &ev)| i != choice && best - ev <= CLOSE)
        {
            Self::Close(loss)
        } else if loss == 0. {
            Self::Best
        } else {
            Self::Lower(loss)
        }
    }

    pub(super) fn loss(self) -> Option<f32> {
        match self {
            Self::Best => Some(0.),
            Self::Close(loss) | Self::Lower(loss) => Some(loss),
            Self::Missed => None,
        }
    }
}

#[derive(Clone)]
struct Answer {
    board: Vec<Card>,
    hand: [Card; 2],
    ip: bool,
    choice: String,
    grade: Grade,
    live: Option<(Arc<()>, usize)>,
}

#[derive(Clone, Default)]
pub(super) struct Journal {
    answers: Vec<Answer>,
}

#[derive(Default)]
pub(super) struct History {
    pub(super) open: bool,
    study: Arc<()>,
}

impl History {
    pub(super) fn record(
        &self,
        journal: &mut Journal,
        study: &Study,
        index: usize,
        hand: &Hand,
        choice: usize,
        grade: Grade,
    ) {
        let node = &study.decisions[index];
        journal.answers.insert(
            0,
            Answer {
                board: study.board.clone(),
                hand: hand.cards,
                ip: study.solved.tree().decisions()[index].player == 1,
                choice: move_label(&node.actions[choice], choice).0,
                grade,
                live: Some((self.study.clone(), index)),
            },
        );
        journal.answers.truncate(LIMIT);
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        journal: &mut Journal,
        node: &Decision,
        index: usize,
    ) -> Option<usize> {
        let modal = Modal::new(Id::unique("practice history"))
            .frame(Frame::new().inner_margin(24).corner_radius(16).fill(PANEL).stroke(Stroke::new(1., LINE)))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ui.ctx(), |ui| {
                let size = (ui.ctx().content_rect().size() - Vec2::splat(100.)).min(vec2(1000., 710.));
                let (_, r) = ui.allocate_space(size);
                heading(ui, r.min + vec2(0.,17.), "Practice history", 23., TEXT);
                if button(ui, rect(r.right()-80.,r.top(),80.,34.), "Done", None) {
                    self.open = false;
                }
                let info = format!("In memory   ·   Last {LIMIT} answers across studies. Reset session keeps this history.");
                label(ui, r.min + vec2(0., 49.), info, 14., MUTED);
                summary(ui, r, &journal.answers);
                label(
                    ui, r.left_bottom() - vec2(0., 10.),
                    "Retry deals the same cards on this line. Other lines and earlier solves are review only.",
                    14., MUTED,
                );
                self.rows(ui,r.with_min_y(r.top()+208.).with_max_y(r.bottom()-37.),journal,node,index)
            });
        if modal.should_close() || modal.inner.is_some() {
            self.open = false;
        }
        if !self.open {
            ui.ctx().request_discard("Return to practice");
        }
        modal.inner
    }

    fn rows(
        &self,
        ui: &mut Ui,
        r: Rect,
        journal: &Journal,
        node: &Decision,
        index: usize,
    ) -> Option<usize> {
        let x = r.left() + 12.;
        let y = r.top() + 12.;
        let end = r.right() - 22.;
        for (offset, title) in [
            (0., "Street"),
            (104., "Board"),
            (285., "Your hand"),
            (388., "Choice · bb"),
            (550., "Grade"),
        ] {
            label(ui, pos2(x + offset, y), title, 13., MUTED);
        }
        right(ui, pos2(end - 129., y), "EV loss · bb", 13., MUTED);
        let list = r.with_min_y(y + 20.);
        if journal.answers.is_empty() {
            heading(
                ui,
                list.left_center() + vec2(4., -14.),
                "Play a hand to start your history",
                19.,
                TEXT,
            );
            label(
                ui,
                list.left_center() + vec2(4., 15.),
                "Answers appear here after you choose an action.",
                15.,
                MUTED,
            );
            return None;
        }
        let mut child = ui.new_child(UiBuilder::new().id_salt("answers").max_rect(list));
        child.shrink_clip_rect(list);
        let mut retry = None;
        ScrollArea::vertical().show_rows(&mut child, 56., journal.answers.len(), |ui, visible| {
            for i in visible {
                let a = &journal.answers[i];
                let (_, row) = ui.allocate_space(vec2(list.width() - 10., 56.));
                let y = row.center().y;
                ui.painter().rect_filled(row, 8, WELL);
                let street = ["Flop", "Turn", "River"][a.board.len() - 3];
                heading(ui, pos2(x, y - 10.), street, 15., TEXT);
                label(
                    ui,
                    pos2(x, y + 10.),
                    if a.ip {
                        "In position"
                    } else {
                        "Out of position"
                    },
                    13.,
                    MUTED,
                );
                for (j, c) in a.board.iter().enumerate() {
                    card(ui, rect(x + 104. + j as f32 * 29., y - 18., 25., 35.), *c);
                }
                combo(ui, rect(x + 285., y - 16., 64., 32.), a.hand);
                ui.painter().text(
                    pos2(x + 388., y),
                    Align2::LEFT_CENTER,
                    &a.choice,
                    fit(ui, &a.choice, 15., 150.),
                    TEXT,
                );
                let (title, col) = match a.grade {
                    Grade::Best => ("Best EV", MINT),
                    Grade::Close(_) => ("Close", MINT),
                    Grade::Lower(_) => ("Lower EV", GOLD),
                    Grade::Missed => ("Ungraded", MUTED),
                };
                heading(ui, pos2(x + 550., y), title, 14., col);
                right(
                    ui,
                    pos2(end - 129., y),
                    a.grade.loss().map_or_else(|| "—".into(), |v| bb(v.into())),
                    15.,
                    TEXT,
                );
                // Only the original session can own this token. Resolve the cards
                // afresh so a row never supplies a hand index to another solve.
                if let Some((study, n)) = &a.live
                    && Arc::ptr_eq(study, &self.study)
                    && *n == index
                    && let Some(hand) = node.hands.iter().position(|h| h.cards == a.hand)
                {
                    let child = ui.new_child(UiBuilder::new().id_salt(i).max_rect(row));
                    if button(&child, rect(end - 92., y - 16., 92., 32.), "Retry", None)
                        && !repeating(ui)
                    {
                        retry = Some(hand);
                    }
                } else {
                    right(ui, pos2(end, y), "Review only", 14., MUTED);
                }
            }
        });
        retry
    }
}

#[derive(Default)]
struct Stats {
    graded: usize,
    total: f64,
}
impl Stats {
    fn avg(&self) -> String {
        if self.graded == 0 {
            "—".into()
        } else {
            format!("{} bb", bb(self.total / self.graded as f64))
        }
    }
}
fn summary(ui: &Ui, r: Rect, answers: &[Answer]) {
    let mut seats = [Stats::default(), Stats::default()];
    let mut all = Stats::default();
    for a in answers {
        if let Some(loss) = a.grade.loss() {
            for stat in [&mut all, &mut seats[usize::from(a.ip)]] {
                stat.graded += 1;
                stat.total += f64::from(loss);
            }
        }
    }
    let total = if all.graded == 0 {
        "—".into()
    } else {
        format!("{} bb", bb(all.total))
    };
    let items = [
        (
            "Graded",
            format!("{} of {}", all.graded, answers.len()),
            MINT,
        ),
        (
            "Missed target",
            (answers.len() - all.graded).to_string(),
            if answers.len() > all.graded {
                GOLD
            } else {
                TEXT
            },
        ),
        ("Total EV loss", total, TEXT),
        ("Per graded answer", all.avg(), TEXT),
    ];
    let w = (r.width() + 10.) / 4.;
    for (i, (title, value, col)) in items.into_iter().enumerate() {
        let p = r.min + vec2(i as f32 * w, 74.);
        ui.painter()
            .rect_filled(Rect::from_min_size(p, vec2(w - 10., 73.)), 9, WELL);
        label(ui, p + vec2(14., 19.), title, 14., MUTED);
        ui.painter().text(
            p + vec2(14., 47.),
            Align2::LEFT_CENTER,
            &value,
            fit(ui, &value, 22., w - 36.),
            col,
        );
    }
    for (i, s) in seats.iter().enumerate() {
        let p = r.min + vec2(i as f32 * 2. * w + 12., 174.);
        heading(
            ui,
            p,
            ["Out of position", "In position"][i],
            15.,
            [BLUE, MINT][i],
        );
        label(
            ui,
            p + vec2(124., 0.),
            format!("{} graded    ·    Avg loss  {}", s.graded, s.avg()),
            14.,
            TEXT,
        );
    }
    ui.painter()
        .hline(r.x_range(), r.top() + 198., Stroke::new(1., LINE));
}
