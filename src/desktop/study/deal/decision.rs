//! Choose exact keys from one legal child tree. Its private ranges are never
//! used to filter hands on other cards.
mod results;
use super::explorer::{REPORT_SECONDS, State, budget};
use super::*;
use chop_solver::cards::parse_board;
use wsolver::{
    navigation::{Method, Next, Tree},
    reports::decisions::Report,
};

fn name_of(a: &wsolver::navigation::Action) -> String {
    if a.kind == wsolver::navigation::Kind::Raise {
        format!("Raise to {}", display_chips(a.amount))
    } else {
        action(a, 0).0
    }
}

const SEATS: [&str; 2] = ["OOP", "IP"];

pub(super) struct View {
    tree: Result<Tree, String>,
    steps: Vec<(usize, String)>,
    exact: bool,
    input: String,
    selected: Option<Card>,
    column: usize,
    open_error: Option<String>,
    pub(super) report: Option<State<Report>>,
}

impl View {
    pub(super) fn new(study: &Study, picker: &Picker) -> Self {
        let selected = picker
            .explorer
            .as_ref()
            .and_then(|e| e.selected)
            .or(picker.selected);
        let mut unavailable =
            "No legal deals reach this line. Try another action in Study.".to_string();
        let tree = (0..52)
            .filter(|c| !study.board.contains(c))
            .find_map(|c| match study.solved.next_spot(&picker.line, c) {
                Ok(spot) => Some(spot),
                Err(error) => {
                    if error != NO_HANDS {
                        unavailable = error;
                    }
                    None
                }
            })
            .ok_or(unavailable)
            .and_then(Tree::new);
        Self {
            tree,
            steps: vec![],
            exact: false,
            input: String::new(),
            selected,
            column: 0,
            open_error: None,
            report: None,
        }
    }

    pub(super) fn open(
        &mut self,
        setup: &Setup,
        study: &Study,
        card: Card,
    ) -> Option<(Setup, Option<Focus>)> {
        let State::Ready(data) = self.report.as_ref()? else {
            return None;
        };
        let mut child = setup
            .next_street(study, &data.parent_line, card)
            .inspect_err(|e| self.open_error = Some(e.clone()))
            .ok()?;
        child.line.clone_from(&data.line);
        let focus = Focus::Decision {
            card,
            player: data.player,
            hand: data.hand,
        };
        Some((child, Some(focus)))
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        trail: &str,
        amounts: &str,
        idle: bool,
    ) -> Option<Action> {
        let p = r.min;
        let street = if study.board.len() == 3 {
            "Turn"
        } else {
            "River"
        };
        heading(
            ui,
            p + vec2(0., 15.),
            format!("{street} decision"),
            23.,
            TEXT,
        );
        for (i, &c) in study.board.iter().enumerate() {
            card(ui, rect(p.x + 186. + 34. * i as f32, p.y, 29., 37.), c);
        }
        let engine = match study.solved.method() {
            Method::Native => "Native".to_string(),
            Method::Compact(info) => format!(
                "Compact · {}",
                crate::desktop::model::schedule_name(info.schedule)
            ),
        };
        let met = study.stopped == Stop::Target;
        let status = if met {
            "Parent at target"
        } else {
            "Provisional · Parent missed target"
        };
        right(
            ui,
            r.right_top() + vec2(0., 15.),
            format!(
                "{engine}    ·    {status}    ·    Gap {}",
                results::percent(study.gap / 100.)
            ),
            15.,
            if met { MINT } else { GOLD },
        );
        ui.painter().text(
            p + vec2(0., 50.),
            Align2::LEFT_CENTER,
            trail,
            fit(ui, trail, 15., 590.),
            MUTED,
        );
        right(ui, r.right_top() + vec2(0., 50.), amounts, 15., TEXT);
        ui.painter()
            .hline(r.x_range(), p.y + 70., Stroke::new(1., LINE));

        let back = rect(p.x, r.bottom() - 38., 155., 38.);
        if let Some(report) = &mut self.report {
            if report.poll() {
                self.column = 0;
            }
            match report {
                State::Running(job) => return job.show(ui, r),
                State::Failed(msg) => paragraph(ui, r.with_min_y(p.y + 110.), msg, CORAL),
                State::Ready(data) => {
                    let path = path_label(&self.steps);
                    if let Some(action) = results::show(
                        ui,
                        p,
                        &path,
                        data,
                        &mut self.selected,
                        &mut self.column,
                        &mut self.open_error,
                    ) {
                        return Some(action);
                    }
                }
            }
            if button(ui, back, "Edit decision", None) {
                self.report = None;
                self.open_error = None;
                ui.ctx().request_discard("Edit decision");
            }
            return None;
        }
        if button(ui, back, "Back", None) {
            return Some(Action::CloseDecision);
        }
        self.choose(ui, r, study, &engine, idle)
    }

    fn choose(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        engine: &str,
        idle: bool,
    ) -> Option<Action> {
        let p = r.min;
        let path = path_label(&self.steps);
        let tree = match &self.tree {
            Ok(tree) => tree,
            Err(msg) => {
                let area = r.with_min_y(p.y + 110.).with_max_y(p.y + 178.);
                paragraph(ui, area, msg, CORAL);
                readout(ui, area, "decision unavailable", || msg.clone());
                return None;
            }
        };
        let node = &tree.decisions()[self.steps.last().map_or(0, |s| s.0)];
        let actor = SEATS[node.player];
        heading(ui, p + vec2(0., 101.), format!("{actor} to act"), 19., TEXT);
        ui.painter().text(
            p + vec2(140., 101.),
            Align2::LEFT_CENTER,
            &path,
            fit(ui, &path, 16., 595.),
            MINT,
        );
        if !self.steps.is_empty()
            && button(
                ui,
                rect(r.right() - 139., p.y + 83., 139., 36.),
                "Undo action",
                None,
            )
        {
            self.steps.pop();
            return None;
        }
        label(
            ui,
            p + vec2(0., 142.),
            "Choose an action to move forward, or compare this decision now. Bets and raises show totals in bb.",
            15.,
            TEXT,
        );
        let mut x = p.x;
        for choice in &node.choices {
            let Next::Decision(child) = choice.next else {
                continue;
            };
            let name = name_of(&choice.action);
            if button(ui, rect(x, p.y + 166., 174., 42.), &name, None) {
                self.steps.push((child, format!("{actor} {name}")));
                return None;
            }
            x += 184.;
        }
        if x == p.x {
            label(
                ui,
                p + vec2(0., 186.),
                "Every reply ends betting on this street.",
                15.,
                GOLD,
            );
        }
        ui.painter()
            .hline(r.x_range(), p.y + 233., Stroke::new(1., LINE));

        let hand = selection(ui, p, study, node.player, &mut self.exact, &mut self.input);
        let hint = "Cards count more when this decision and your selection are more likely. Only solves at target count.";
        match &hand {
            Ok(_) => label(ui, p + vec2(0., 365.), hint, 15., MUTED),
            Err(message) => label(ui, p + vec2(0., 365.), message, 15., GOLD),
        }
        let b = budget(study);
        ui.painter()
            .rect_filled(rect(p.x, p.y + 400., r.width(), 90.), 10, WELL);
        heading(
            ui,
            p + vec2(18., 425.),
            format!(
                "Fresh {engine} solves    ·    Target {}% of pot    ·    {} iterations per card",
                chips(b.target_pct),
                b.max_iterations
            ),
            15.,
            TEXT,
        );
        label(
            ui,
            p + vec2(18., 460.),
            format!(
                "{} s and {} MiB estimated per card    ·    {REPORT_SECONDS} s total    ·    Time limits are soft. Earlier locks end here.",
                b.max_seconds, b.max_memory_mb
            ),
            14.,
            MUTED,
        );
        if idle
            && let Ok(hand) = hand
            && button(
                ui,
                rect(r.right() - 202., r.bottom() - 38., 202., 38.),
                "Compare all cards",
                Some(MINT),
            )
        {
            return Some(Action::Compare(node.line.clone(), hand));
        }
        None
    }
}

fn path_label(steps: &[(usize, String)]) -> String {
    if steps.is_empty() {
        return "Street start".into();
    }
    steps
        .iter()
        .map(|(_, s)| s.as_str())
        .collect::<Vec<_>>()
        .join("   ›   ")
}

fn selection(
    ui: &mut Ui,
    p: Pos2,
    study: &Study,
    player: usize,
    exact: &mut bool,
    input: &mut String,
) -> Result<Option<[Card; 2]>, &'static str> {
    let actor = SEATS[player];
    let mut focus = false;
    heading(
        ui,
        p + vec2(0., 268.),
        format!("Which {actor} hands?"),
        18.,
        TEXT,
    );
    for (i, name) in ["Whole range", "Exact hand"].iter().enumerate() {
        if button(
            ui,
            rect(p.x + i as f32 * 154., p.y + 295., 144., 40.),
            name,
            (*exact == (i == 1)).then_some(MINT),
        ) {
            *exact = i == 1;
            focus = *exact;
        }
    }
    if *exact {
        let field = rect(p.x + 316., p.y + 295., 160., 40.);
        ui.painter().rect_filled(field, 8, WELL);
        let edit = ui.put(
            field.shrink2(vec2(10., 4.)),
            TextEdit::singleline(input)
                .hint_text("e.g. JhTh")
                .font(FontId::proportional(16.))
                .frame(Frame::NONE)
                .char_limit(12)
                .align(Align2::LEFT_CENTER),
        );
        if focus {
            edit.request_focus();
        }
        outline(ui, field, 8, if edit.has_focus() { MINT } else { LINE });
        label(
            ui,
            p + vec2(496., 315.),
            "Enter both cards, in either order.",
            15.,
            TEXT,
        );
        holding(input, study, player).map(Some)
    } else {
        Ok(None)
    }
}

fn holding(s: &str, study: &Study, player: usize) -> Result<[Card; 2], &'static str> {
    let error = "Enter two different cards, such as JhTh.";
    let pair: [Card; 2] = parse_board(s.trim())
        .map_err(|_| error)?
        .try_into()
        .map_err(|_| error)?;
    if pair[0] == pair[1] {
        return Err(error);
    }
    if pair.iter().any(|c| study.board.contains(c)) {
        return Err("One of these cards is already on the board.");
    }
    let seat = study
        .solved
        .solution()
        .nodes
        .iter()
        .find(|n| n.player == player)
        .ok_or("No hands for this seat.")?;
    let [a, b] = pair.map(card_name);
    let names = [format!("{a}{b}"), format!("{b}{a}")];
    if !seat.combos.iter().any(|c| names.contains(&c.cards)) {
        return Err("This hand is outside the acting range. Check the suits and the seat.");
    }
    Ok(pair)
}
