mod compare;
mod decision;
mod report;

pub(super) use report::Report;
pub(super) const REPORT: &str = "Line report";

pub(super) const COMPARE: &str = "Compare two rivers";

use super::{Inspector, Load, Move, Next, Position, Step};
use crate::desktop::{model::display_chips as chips, paint::*};
use chop_solver::cards::card_name;
use eframe::egui::*;
use wsolver::{
    navigation::{Action, Kind},
    postflop::inspect::Decision,
};

const SEAT: [&str; 2] = ["OOP", "IP"];

fn chance(p: f64) -> String {
    if p > 0. && p < 0.0001 {
        "<0.01%".into()
    } else if (0.99995..1.).contains(&p) {
        ">99.99%".into()
    } else {
        format!("{:.2}%", p * 100.)
    }
}

fn action_name(action: Action, paid: f32) -> String {
    let total = chips(action.amount);
    match action.kind {
        Kind::Call => format!("Call {}", chips(action.amount - paid)),
        Kind::Raise => format!("Raise to {total}"),
        Kind::AllIn => format!("All-in to {total}"),
        _ => study_action(&action, 0).0,
    }
}

fn child(ui: &mut Ui, r: Rect, key: &str) -> Ui {
    let mut child = ui.new_child(UiBuilder::new().max_rect(r).id_salt(key));
    child.shrink_clip_rect(r);
    child
}

impl Inspector {
    pub(super) fn show(&mut self, ui: &mut Ui) -> Option<Move> {
        let area = ui.max_rect();
        ui.painter().rect_filled(area, 0, BG);
        let r = area.shrink(20.);
        let (x, y) = (r.left(), r.top());
        let status = if self.provisional {
            "Provisional · Round limit"
        } else {
            "Target reached"
        };
        let info = format!(
            "{status}   ·   Round {}   ·   Gap {}",
            self.revision.iterations(),
            super::super::view::percent(self.gap)
        );
        let reporting = self.report.is_some();
        let title = if reporting {
            REPORT
        } else {
            "Inspect live strategy"
        };
        heading(ui, pos2(x, y + 13.), title, 25., TEXT);
        label(
            ui,
            pos2(x, y + 41.),
            &info,
            if self.provisional { 13. } else { 14. },
            if self.provisional { GOLD } else { MINT },
        );
        readout(ui, rect(x, y, 360., 54.), "inspection status", || {
            format!("{title}. {info}")
        });
        let comparing = self.comparison.is_some() || reporting;
        let back = if comparing {
            "Back to line"
        } else {
            "Back to Study"
        };
        if button(ui, rect(r.right() - 142., y + 4., 142., 40.), back, None)
            || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            return Some(if comparing { Move::Return } else { Move::Leave });
        }
        if !self.line.is_empty()
            && ((!comparing
                && button(
                    ui,
                    rect(r.right() - 278., y + 4., 124., 40.),
                    "Undo move",
                    None,
                ))
                || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Backspace)))
        {
            return Some(if comparing { Move::Return } else { Move::Undo });
        }
        right(
            ui,
            pos2(r.right(), y + 55.),
            if reporting {
                "Esc returns to your decision"
            } else if comparing {
                "Esc returns to the first river"
            } else if self.line.is_empty() {
                "Esc returns to Study"
            } else {
                "Backspace undoes a move   ·   Esc returns to Study"
            },
            12.,
            MUTED,
        );
        let Load::Done(Ok(p)) = &self.position else {
            let msg = match &self.position {
                Load::Done(Err(e)) => *e,
                _ => "Reading the current strategy…",
            };
            let center = r.center();
            heading(ui, center - vec2(200., 28.), msg, 17., TEXT);
            readout(
                ui,
                rect(center.x - 200., center.y - 48., 440., 38.),
                "reading",
                || msg.into(),
            );
            if matches!(self.position, Load::Done(_))
                && button(
                    ui,
                    Rect::from_center_size(center, vec2(130., 34.)),
                    "Retry read",
                    None,
                )
            {
                return Some(Move::Retry);
            }
            return None;
        };
        ledger(
            ui,
            rect(x, y + 64., r.width(), 100.),
            p,
            self.comparison.is_some(),
        );
        let lower = r.with_min_y(y + 178.);
        let history = lower.with_max_x(x + 226.);
        let main = lower.with_min_x(history.right() + 14.);
        panel(ui, history);
        panel(ui, main);
        self.history(ui, history.shrink(16.), p);
        let body = main.shrink(18.);
        match &p.next {
            Next::Decision(d) => {
                if let Some(compare) = &self.comparison {
                    return compare.show(ui, body, p, d, self.selected?);
                }
                if let Some(report) = &mut self.report {
                    report.show(ui, body, p, d, d.hands().nth(self.selected?)?.0.cards);
                    return None;
                }
                let deals = self
                    .line
                    .iter()
                    .filter(|s| matches!(s, Step::Deal(_)))
                    .count();
                let available =
                    !matches!(self.prices, Some(Load::Waiting(_))) && d.hands().len() > 0;
                let pair = p.board.len() == 5 && deals == 1;
                if self.unlocked
                    && available
                    && deals > 0
                    && button(
                        ui,
                        rect(
                            r.right() - if pair { 610. } else { 412. },
                            y + 4.,
                            122.,
                            40.,
                        ),
                        REPORT,
                        Some(BLUE),
                    )
                {
                    return Some(Move::Report(*p.board.last()?));
                }
                if pair
                    && available
                    && button(
                        ui,
                        rect(r.right() - 476., y + 4., 186., 40.),
                        COMPARE,
                        Some(MINT),
                    )
                {
                    return Some(Move::Compare(None));
                }
                self.decision(ui, body, p, d)
            }
            Next::Chance { street, cards } => {
                let title = if *street == wsolver::postflop::Street::Turn {
                    "Deal turn"
                } else {
                    "Deal river"
                };
                deals(ui, body, title, cards)
            }
            Next::Fold { folder } => {
                message(
                    ui,
                    body,
                    &format!("{} folds", SEAT[*folder]),
                    &format!(
                        "{} takes the pot. The amounts above are before settlement.",
                        SEAT[1 - folder]
                    ),
                );
                None
            }
            Next::Showdown => {
                message(
                    ui,
                    body,
                    "Showdown",
                    if p.board.len() == 5 {
                        "Betting is complete. Amounts above are before the pot is awarded."
                    } else {
                        "All-in called. The remaining cards run out without another decision."
                    },
                );
                None
            }
        }
    }

    fn history(&self, ui: &mut Ui, r: Rect, p: &Position) {
        let mut sidebar = child(ui, r, "public line");
        sidebar.label(RichText::new("Public line").font(bold(17.)));
        let comparing = self.comparison.is_some();
        let probability = if p.probability > 0. && p.probability < 0.0001 {
            format!("{:.3e}%", p.probability * 100.)
        } else {
            chance(p.probability)
        };
        if self.report.is_some() {
            sidebar.label(RichText::new("Original line").color(MINT));
        } else if comparing {
            sidebar.label(RichText::new("Same moves on both rivers").color(MINT));
        } else {
            sidebar.label(RichText::new(format!("{probability} chance")).color(MINT));
        }
        sidebar.add_space(5.);
        let area = sidebar
            .available_rect_before_wrap()
            .with_max_y(r.bottom() - 94.);
        let mut history = child(&mut sidebar, area, "moves");
        ScrollArea::vertical()
            .stick_to_bottom(true)
            .show(&mut history, |ui| {
                let n = self
                    .line
                    .iter()
                    .filter(|s| matches!(s, Step::Deal(_)))
                    .count();
                let first = p.board.len() - n;
                let mut paid = [0.; 2];
                let mut street = first;
                ui.label(
                    RichText::new(["Flop", "Turn", "River"][first - 3])
                        .color(GOLD)
                        .font(bold(14.)),
                );
                for &step in &self.line {
                    match step {
                        Step::Act { player, action } => {
                            ui.label(format!(
                                "{}   {}",
                                SEAT[player],
                                action_name(action, paid[player])
                            ));
                            paid[player] = action.amount;
                        }
                        Step::Deal(c) => {
                            paid = [0.; 2];
                            let name = if street == 3 { "Turn" } else { "River" };
                            ui.label(
                                RichText::new(if comparing {
                                    "River".into()
                                } else {
                                    format!("{name}   {}", card_name(c))
                                })
                                .color(GOLD)
                                .font(bold(14.)),
                            );
                            street += 1;
                        }
                    }
                }
            });
        let note = if self.report.is_some() {
            "Only the last card changes. Earlier untrained hands split evenly between moves. This affects reach."
        } else if comparing {
            "Both rivers use the same measured strategy. Back to line restores the first river."
        } else {
            "Chance includes each move and exact deal. Picking a hand leaves both ranges in play."
        };
        let note_area = r.with_min_y(r.bottom() - 82.);
        paragraph(ui, note_area, note, MUTED);
        readout(ui, note_area, "chance note", || note.into());
    }
}

fn ledger(ui: &Ui, r: Rect, p: &Position, comparing: bool) {
    panel(ui, r);
    let x = r.left() + 18.;
    let y = r.center().y;
    let board = if comparing { &p.board[..4] } else { &p.board };
    for (i, &c) in board.iter().enumerate() {
        card(ui, rect(x + i as f32 * 52., y - 32., 45., 63.), c);
    }
    label(ui, pos2(x + 280., y - 18.), "Pot", 14., MUTED);
    heading(
        ui,
        pos2(x + 280., y + 11.),
        format!("{} bb", chips(p.pot)),
        21.,
        TEXT,
    );
    for (i, title) in ["Paid total", "This street", "Behind"].iter().enumerate() {
        let end = r.right() - 22. - (2 - i) as f32 * 122.;
        right(ui, pos2(end, y - 27.), title, 13., MUTED);
        for seat in 0..2 {
            let amount = [p.total[seat], p.street[seat], p.behind[seat]][i];
            right(
                ui,
                pos2(end, y - 1. + seat as f32 * 26.),
                chips(amount),
                15.,
                TEXT,
            );
        }
    }
    for (i, s) in SEAT.iter().enumerate() {
        heading(
            ui,
            pos2(r.right() - 424., y - 1. + 26. * i as f32),
            s,
            15.,
            MINT,
        );
    }
    readout(ui, r, "live ledger", || {
        format!(
            "Board {}. Pot {} big blinds. Total paid, this street, behind. OOP {}, {}, {}. IP {}, {}, {}.",
            card_names(board),
            p.pot,
            p.total[0],
            p.street[0],
            p.behind[0],
            p.total[1],
            p.street[1],
            p.behind[1]
        )
    });
}

fn message(ui: &Ui, r: Rect, title: &str, s: &str) {
    heading(ui, r.left_top() + vec2(0., 14.), title, 21., TEXT);
    paragraph(ui, r.with_min_y(r.top() + 44.), s, MUTED);
    readout(ui, r, "live outcome", || format!("{title}. {s}"));
}

fn deals(ui: &Ui, r: Rect, title: &str, cards: &[(u8, f64)]) -> Option<Move> {
    if cards.is_empty() {
        message(
            ui,
            r,
            "No reachable deals",
            "This line has zero probability. Undo a move to choose another action.",
        );
        return None;
    }
    let note = "Chances use both ranges after these actions. The grid skips dealt cards and cards blocked by every remaining pair of hands.";
    message(ui, r.with_max_y(r.top() + 88.), title, note);
    let w = r.width() / 13.;
    let h = ((r.height() - 94.) / 4.).min(85.);
    // Tab follows the grid from ace to deuce, one suit at a time.
    for &(c, prob) in (0..4).flat_map(|s| cards.iter().rev().filter(move |(c, _)| c % 4 == s)) {
        let tile = rect(
            r.left() + f32::from(12 - c / 4) * w,
            r.top() + 94. + f32::from(c % 4) * h,
            w - 4.,
            h - 6.,
        );
        let response = hit(ui, tile, ("physical deal", c));
        let odds = chance(prob);
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!("{title} {}, {odds}", card_names(&[c])),
            )
        });
        let hot = response.has_focus() || response.hovered();
        ui.painter()
            .rect_filled(tile, 7, if hot { LINE } else { WELL });
        if hot {
            outline(ui, tile, 7, MINT);
        }
        let text = |dy, s: String, size, col| {
            ui.painter().text(
                tile.center() + vec2(0., dy),
                Align2::CENTER_CENTER,
                s,
                bold(size),
                col,
            )
        };
        text(-10., card_name(c), 16., TEXT);
        text(12., odds, 11., MINT);
        if response.clicked() {
            return Some(Move::Follow(Step::Deal(c)));
        }
    }
    None
}
