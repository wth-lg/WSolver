//! Look at the same decision over every compatible next card.
mod grid;
use super::*;
use wsolver::three::physical::StreetReport;

pub(super) fn name(visible: usize) -> &'static str {
    if visible == 3 {
        "Compare turns"
    } else {
        "Compare rivers"
    }
}

pub(super) enum Exit {
    Stay,
    Close,
    Deal(Card),
}

pub(super) struct Report {
    pub(super) before: Step,
    pub(super) dealt: Option<Card>,
    job: Option<Job<StreetReport>>,
    error: Option<String>,
    data: Option<StreetReport>,
    moves: Vec<String>,
    action: usize,
    selected: Option<Card>,
}

impl Report {
    pub(super) fn new(
        ui: &Ui,
        result: &Arc<Solution>,
        step: &Step,
        budget: usize,
        selected: Option<Card>,
    ) -> Self {
        let (id, mut board) = (step.id, step.board.clone());
        let node = result.profile.game().tree().node(id).unwrap();
        let dealt = if node.board_len() == board.len() {
            board.pop()
        } else {
            None
        };
        let before = Step {
            id,
            board: board.clone(),
            label: step.label.clone(),
        };
        let moves = node
            .choices()
            .map(|(a, c)| decision::name(a, node, c))
            .collect::<Vec<_>>();
        let action = usize::from(moves.len() > 1);
        let solved = Arc::clone(result);
        let job = Job::start(ui.ctx().clone(), move |cancel, _| {
            solved
                .profile
                .next_actions(id, &board, solved.workers, budget, cancel)
        });
        let (job, error) = match job {
            Ok(j) => (Some(j), None),
            Err(e) => (None, Some(e)),
        };
        Self {
            before,
            dealt,
            job,
            error,
            data: None,
            moves,
            action,
            selected: dealt.or(selected),
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, r: Rect) -> Exit {
        let step = &self.before;
        let back = if self.dealt.is_some() {
            "Back to hand"
        } else {
            "Back to deck"
        };
        if let Some(done) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(back)));
            match done {
                Ok(data) => {
                    if !data.rows.iter().any(|row| Some(row.card) == self.selected) {
                        self.selected = data
                            .rows
                            .iter()
                            .filter(|v| v.rates.is_some())
                            .max_by(|a, b| {
                                let p = |row: &wsolver::three::physical::StreetCard| {
                                    row.rates.as_ref().unwrap()[self.action]
                                };
                                p(a).total_cmp(&p(b))
                            })
                            .or_else(|| data.rows.first())
                            .map(|v| v.card);
                    }
                    self.data = Some(data)
                }
                Err(e) => self.error = Some(e),
            }
        }
        panel(ui, r);
        let r = r.shrink(20.);
        let x = r.left();
        let y = r.top();
        let title = if step.board.len() == 3 {
            "Turn strategy"
        } else {
            "River strategy"
        };
        heading(ui, pos2(x, y + 18.), title, 24., TEXT);
        for (i, &c) in step.board.iter().enumerate() {
            card(
                ui,
                rect(
                    r.center().x + 44. * (i as f32 - step.board.len() as f32 / 2.),
                    y,
                    39.,
                    54.,
                ),
                c,
            );
        }
        if button(ui, rect(r.right() - 140., y + 2., 140., 39.), back, None) {
            if let Some(job) = &self.job {
                job.stop();
            }
            return Exit::Close;
        }
        let Some(data) = &self.data else {
            let text = self
                .error
                .as_deref()
                .unwrap_or("Checking each card… Go back to stop.");
            paragraph(ui, rect(x, y + 92., r.width(), 84.), text, MUTED);
            readout(ui, r, "collecting cards", || text.to_string());
            return Exit::Stay;
        };
        let subtitle = format!(
            "Seat {} to act  ·  {} possible cards",
            data.seat + 1,
            data.rows.len()
        );
        label(ui, pos2(x, y + 48.), &subtitle, 15., MUTED);
        readout(ui, rect(x, y, r.width() - 180., 60.), "street", || {
            format!("{title}. {subtitle}. Board {}", card_names(&step.board))
        });
        moves(
            ui,
            rect(x, y + 70., r.width(), 40.),
            &self.moves,
            &mut self.action,
            data,
        );
        let action = &self.moves[self.action];
        let avg = grid::rate(data.rates.as_ref().map(|v| v[self.action]));
        let note = if data.rates.is_some() {
            format!(
                "Seat {}  ·  {action}   {avg} on average. Brighter tiles mean this move is more frequent.",
                data.seat + 1
            )
        } else {
            "This line is never played. You can still deal a card to inspect the next decision."
                .into()
        };
        label(ui, pos2(x, y + 131.), &note, 15., MUTED);
        readout(
            ui,
            rect(x, y + 116., r.width(), 30.),
            "average action",
            || note.clone(),
        );
        grid::show(
            ui,
            r.with_min_y(y + 154.).with_max_y(r.bottom() - 71.),
            data,
            self.action,
            action,
            &mut self.selected,
        );
        if let Some(row) = data.rows.iter().find(|v| Some(v.card) == self.selected) {
            let p = grid::rate(row.rates.as_ref().map(|v| v[self.action]));
            let odds = grid::rate(row.probability);
            let detail = format!("{action}   {p}     ·     Card chance   {odds}");
            let bottom = r.bottom() - 26.;
            card(ui, rect(x, bottom - 26., 37., 52.), row.card);
            let line = format!(
                "Before any bets   {}     ·     Chance of this line on this card   {}",
                frequency(row.prior_probability),
                crate::desktop::deal::frequency(row.reach)
            );
            heading(ui, pos2(x + 52., bottom - 13.), &detail, 18., TEXT);
            label(ui, pos2(x + 52., bottom + 14.), &line, 14., MUTED);
            readout(
                ui,
                rect(x, bottom - 27., r.width() - 170., 54.),
                "strategy here",
                || format!("{}. {detail}. {line}", card_names(&[row.card])),
            );
            let choose = if self.dealt.is_some() {
                "Use this card"
            } else {
                "Deal this card"
            };
            if self.dealt != Some(row.card)
                && button(
                    ui,
                    rect(r.right() - 152., bottom - 20., 152., 40.),
                    choose,
                    Some(MINT),
                )
            {
                return Exit::Deal(row.card);
            }
        }
        Exit::Stay
    }
}

fn moves(ui: &Ui, r: Rect, names: &[String], action: &mut usize, data: &StreetReport) {
    let count = ((r.width() / 202.) as usize).max(1);
    let many = names.len() > count;
    let row = if many { r.shrink2(vec2(91., 0.)) } else { r };
    let count = if many {
        count.saturating_sub(1).max(1)
    } else {
        names.len()
    };
    if many {
        if *action >= count && button(ui, r.with_max_x(r.left() + 83.), "Earlier", None) {
            *action = (*action / count - 1) * count;
            ui.ctx().request_discard("Earlier moves");
        }
        let next = (*action / count + 1) * count;
        if next < names.len() && button(ui, r.with_min_x(r.right() - 83.), "Later", None) {
            *action = next;
            ui.ctx().request_discard("Later moves");
        }
    }
    let start = *action / count * count;
    let w = (row.width() + 6.) / count as f32;
    for (i, name) in names.iter().enumerate().skip(start).take(count) {
        let box_ = rect(
            row.left() + w * (i - start) as f32,
            row.top(),
            w - 6.,
            row.height(),
        );
        let text = format!(
            "{}   {}",
            name,
            grid::rate(data.rates.as_ref().map(|v| v[i]))
        );
        let response = hit(ui, box_, ("compare action", i));
        if response.clicked() {
            *action = i;
            ui.ctx().request_discard("Change the action on all cards");
        }
        let tint = nav_tab(ui, &response, &text, i == *action);
        ui.painter()
            .text(box_.center(), Align2::CENTER_CENTER, text, bold(15.), tint);
    }
}
