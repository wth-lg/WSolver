mod filters;
mod groups;
mod guide;
mod hand;
mod next;
mod picker;
use groups::{Kind, Tab};
mod table;
mod values;

#[derive(Clone, Copy)]
enum Sheet {
    Guide,
    Values,
}

use super::{
    super::report::pct,
    Measurement, cards,
    practice::Practice,
    view::{SEAT, Values, move_name, shortcut},
};
use crate::desktop::paint::*;
use chop_solver::cards::Card;
use eframe::egui::*;
use wsolver::{
    equity::omaha::postflop::navigation::{
        Holding, Position, Step,
        breakdown::{Breakdown, Group, MadeHand},
    },
    pot_limit::Action,
};

pub(super) const RANGE: &str = "Range mix";

struct Move {
    name: String,
    verb: String,
    rate: String,
    share: &'static str,
}

impl Move {
    fn new<N>(a: Action, seat: usize, pos: &Position<'_, N>, menu: &[(Action, f64)]) -> Self {
        let (rate, share) = match a {
            Action::Bet(_) => ("Bet rate", "Share of bets"),
            Action::Check => ("Check rate", "Share of checks"),
            Action::Call(_) => ("Call rate", "Share of calls"),
            Action::Fold => ("Fold rate", "Share of folds"),
            Action::RaiseTo(_) => ("Raise rate", "Share of raises"),
        };
        let several = menu.iter().any(|&(other, _)| {
            a != other
                && matches!(
                    (a, other),
                    (Action::Bet(_), Action::Bet(_)) | (Action::RaiseTo(_), Action::RaiseTo(_))
                )
        });
        let action = super::view::action_name(a);
        Self {
            name: move_name(a, seat, pos),
            verb: action.to_lowercase(),
            rate: if several {
                format!("{action} rate")
            } else {
                rate.into()
            },
            share: if several { "Share of move" } else { share },
        }
    }
}

fn hands(n: usize) -> String {
    if n == 1 {
        "1 hand".into()
    } else {
        format!("{n} hands")
    }
}

pub(super) struct Mix {
    seat: usize,
    pot: u32,
    reach: f64,
    board: Vec<Card>,
    book: Breakdown,
    moves: Vec<Move>,
    action: usize,
    chosen: Option<Kind>,
    tab: Tab,
    filters: filters::Selection,
    undo: Vec<filters::Selection>,
    picker: Option<Vec<Card>>,
    next: Option<next::Next>,
    sheet: Option<Sheet>,
    hand: Option<usize>,
    practice: Option<Box<Practice>>,
}

impl Mix {
    pub(super) fn open<N, M: Values>(
        line: &[Step],
        seat: usize,
        actions: &[(Action, f64)],
        hands: &[Holding<'_, M>],
        pos: &Position<'_, N>,
    ) -> Result<Box<Self>, String> {
        let book = Breakdown::new(pos.board, hands)?;
        let moves = actions
            .iter()
            .map(|&(a, _)| Move::new(a, seat, pos, actions))
            .collect::<Vec<_>>();
        Ok(Box::new(Self {
            seat,
            pot: pos.pot,
            reach: pos.reach,
            board: pos.board.to_vec(),
            book,
            action: moves.len() - 1,
            moves,
            chosen: None,
            tab: Tab::Made,
            filters: Default::default(),
            undo: Vec::new(),
            picker: None,
            next: None,
            hand: None,
            sheet: None,
            practice: Practice::prepare(line, seat, actions, hands, pos),
        }))
    }

    pub(super) fn show(
        book: &mut Result<Box<Self>, String>,
        ui: &mut Ui,
        body: Rect,
        gap: f32,
        m: Measurement,
        selected: &mut usize,
    ) -> bool {
        if let Ok(mix) = book
            && let Some(practice) = mix.practice.as_deref_mut()
            && practice.in_group()
        {
            if !practice.show(ui, body, gap, &m) {
                practice.leave_group();
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Practice group")));
                ui.ctx().request_discard("Back to the selected group");
            }
            return true;
        }
        let top = body.with_max_y(body.top() + 82.);
        panel(ui, top);
        let x = top.left() + 18.;
        let y = top.top() + 16.;
        if button(
            ui,
            rect(top.right() - 172., y + 5., 154., 40.),
            "Back to explorer",
            None,
        ) || (!book
            .as_ref()
            .is_ok_and(|v| v.sheet.is_some() || v.picker.is_some() || v.next.is_some())
            && shortcut(ui, Key::Escape))
        {
            return false;
        }
        let mix = match book {
            Ok(v) => v,
            Err(err) => {
                paragraph(
                    ui,
                    top.shrink(20.).with_max_x(top.right() - 202.),
                    &*err,
                    TEXT,
                );
                readout(ui, top, "error", || err.clone());
                return true;
            }
        };
        let title = format!("Range mix  ·  {}", SEAT[mix.seat]);
        let unit = if m.unit == "chips" { "Chips" } else { "Prizes" };
        let sub = format!("{unit}  ·  Pot {}  ·  Reach {}", mix.pot, pct(mix.reach));
        heading(ui, pos2(x, y + 11.), &title, 20., TEXT);
        label(ui, pos2(x, y + 40.), &sub, 14., MUTED);
        cards(ui, pos2(x + 263., y), 37., &mix.board, &[]);
        let at = x + 498.;
        let progress = format!("{}  ·  {} rounds", m.status, m.rounds);
        heading(ui, pos2(at, y + 11.), &progress, 15., m.color);
        label(ui, pos2(at, y + 40.), &m.score, 14., MUTED);
        readout(
            ui,
            top.with_max_x(top.right() - 180.),
            "range title",
            || {
                format!(
                    "{title}. {sub}. Board, {}. {progress}. {}",
                    card_names(&mix.board),
                    m.score
                )
            },
        );
        let area = body.with_min_y(top.bottom() + gap);
        let right = area.with_min_x(area.right() - (area.width() * 0.34).clamp(328., 411.));
        let left = area.with_max_x(right.left() - gap);
        panel(ui, left);
        panel(ui, right);
        if let Some(next) = mix.next.as_mut() {
            if !next.show(
                ui,
                left.shrink(16.),
                right.shrink(18.),
                mix.board.len() == 3,
            ) {
                mix.next = None;
                ui.ctx().request_discard("Back to Omaha hand");
            }
            return true;
        }
        if mix.picker.is_some() {
            mix.choose(ui, left.shrink(16.), right.shrink(18.));
            return true;
        }
        if let Some(sheet) = mix.sheet {
            let side = right.shrink(18.);
            let (key, launch) = match sheet {
                Sheet::Guide => {
                    mix.read_mix(ui, left.shrink(16.), side, &m);
                    (Key::I, "Guide")
                }
                Sheet::Values => {
                    mix.prices(ui, left.shrink(16.), side, &m);
                    (Key::V, "Move EV")
                }
            };
            if button(
                ui,
                side.with_min_y(side.bottom() - 42.),
                "Back to mix",
                Some(MINT),
            ) || shortcut(ui, key)
                || shortcut(ui, Key::Escape)
            {
                mix.sheet = None;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(launch)));
                ui.ctx().request_discard("Close range guide");
            }
            return true;
        }
        let guide = button_response(ui, rect(x + 185., y - 2., 61., 29.), "Guide", None);
        guide.widget_info(|| WidgetInfo::labeled(Role::Button, guide.enabled(), "Guide"));
        if guide.clicked() || shortcut(ui, Key::I) {
            mix.sheet = Some(Sheet::Guide);
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to mix")));
            ui.ctx().request_discard("Explain the selected group");
            return true;
        }
        guide.on_hover_text("I · Where the three percentages come from");
        if let Some(source) = mix.table(ui, left.shrink(16.), right.shrink(18.)) {
            *selected = source;
            return false;
        }
        true
    }
}

fn rate(p: Option<f64>) -> String {
    p.map(pct).unwrap_or_else(|| "—".into())
}
