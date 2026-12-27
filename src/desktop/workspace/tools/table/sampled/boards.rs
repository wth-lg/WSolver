//! Inspect a frozen preflop line. The private hand picker never enters the deal calculation.
mod data;
mod turn;
use turn::Turn;

use super::{super::play, Profile, Screen};
use crate::desktop::{fields, paint::*};
use data::{Comparison, Row, Selection};
use eframe::egui::*;
use wsolver::table::{Game, Node};

pub(super) struct Panel {
    pub open: bool,
    demo: bool,
    turn: Option<Turn>,
    input: Selection,
    screen: Screen<Comparison>,
    seat: usize,
    pages: [usize; 2],
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

impl Panel {
    pub fn new(demo: bool) -> Self {
        Self {
            open: demo,
            turn: None,
            demo,
            input: Selection::default(),
            screen: Screen::First,
            seat: 0,
            pages: [0; 2],
        }
    }

    pub fn reset_line(&mut self) {
        self.demo = false;
        self.screen = Screen::First;
        self.pages = [0; 2];
    }
}

impl Profile {
    pub(super) fn show_boards(&mut self, ui: &mut Ui, row: Rect, area: Rect, gap: f32) {
        let node = self.tree.replay(&self.line).expect("completed line");
        if matches!(self.boards.screen, Screen::First) {
            self.boards.seat = node.live_mask().trailing_zeros() as usize;
            self.boards.screen = self.boards.input.compare(self);
        }
        let view = &mut self.boards;
        if view.screen.running(
            ui,
            row,
            area,
            "Comparing deals…",
            "Counting legal deals before and after this line",
        ) {
            return;
        }
        let back = row.with_max_x(row.left() + 132.);
        let left = area.with_max_x(area.left() + (area.width() * 0.422).min(500.));
        let main = area.with_min_x(left.right() + gap);
        let a = left.shrink(16.);
        let b = main.shrink(16.);
        if let Some(turn) = &mut view.turn
            && let Screen::Ready(result) = &view.screen
        {
            if turn.screen.running(
                ui,
                row,
                area,
                "Training turn and river…",
                "Using the selected deals with preflop fixed",
            ) {
                return;
            }
            if button(ui, back, "Back to board", None) {
                view.turn = None;
                ui.ctx().request_discard("Resume board inspection");
                return;
            }
            if turn.show(ui, row, area, gap) {
                return;
            }
            panel(ui, left);
            panel(ui, main);
            turn.edit(ui, a, &self.game, &self.line, result);
            if seats(
                ui,
                a.with_min_y(a.top() + 192.),
                node,
                &self.game,
                &mut view.seat,
            ) {
                view.pages[0] = 0;
            }
            if let Screen::Error(message) = &turn.screen {
                heading(ui, b.min + vec2(0., 16.), "Check the turn setup", 21., TEXT);
                paragraph(ui, b.with_min_y(b.top() + 50.), message, CORAL);
                paragraph(
                    ui,
                    b.with_min_y(b.top() + 150.),
                    "Try fewer rounds for a large solve. Back to board keeps the hands and actions from your preflop sample.",
                    MUTED,
                );
            } else {
                result.show(ui, b, view.seat, &mut view.pages, false);
            }
            return;
        }
        if button(ui, back, "Back to hand", None) {
            view.open = false;
            ui.ctx().request_discard("Resume preflop line");
            return;
        }
        heading(
            ui,
            row.left_center() + vec2(150., 0.),
            "Board reach",
            19.,
            TEXT,
        );
        let mut at = self.tree.root();
        let mut steps = Vec::new();
        for &(seat, action) in &self.line {
            let name = play::describe(
                action,
                at.bets()[seat],
                self.game.stacks[seat] - self.game.ante,
                *at.bets().iter().max().unwrap(),
            );
            steps.push(format!("Seat {}  {name}", seat + 1));
            at = at.play(seat, action).unwrap();
        }
        let line = steps.join("   /   ");
        let mut trail = row.with_min_x(row.left() + 295.);
        if let Screen::Ready(result) = &view.screen {
            if result.board.len() == 3 {
                right(
                    ui,
                    row.right_center(),
                    "Pick rivers to play the turn",
                    14.,
                    BLUE,
                );
                trail.max.x -= 210.;
            } else {
                if button(
                    ui,
                    row.with_min_x(row.right() - 134.),
                    "Play turn",
                    Some(MINT),
                ) {
                    view.turn = Some(Turn::new(&self.game, node));
                    ui.ctx().request_discard("Set up turn betting");
                    return;
                }
                trail.max.x -= 146.;
            }
        }
        ui.put(
            trail,
            Label::new(RichText::new(line).size(14.).color(MUTED)).truncate(),
        );

        panel(ui, left);
        panel(ui, main);
        let (changed, run) = edit(ui, a, &mut view.input);
        if changed {
            view.demo = false;
            view.screen = Screen::Edited;
        }
        if run {
            self.boards.screen = self.boards.input.compare(self);
            self.boards.pages = [0; 2];
            ui.ctx().request_discard("Refresh board comparison");
            return;
        }
        if seats(
            ui,
            a.with_min_y(a.top() + 192.),
            node,
            &self.game,
            &mut view.seat,
        ) {
            view.pages[0] = 0;
        }
        match &view.screen {
            Screen::Ready(result) => result.show(ui, b, view.seat, &mut view.pages, view.demo),
            state => {
                heading(
                    ui,
                    b.min + vec2(0., 16.),
                    "Compare possible deals",
                    21.,
                    TEXT,
                );
                if let Screen::Error(message) = state {
                    paragraph(ui, b.with_min_y(b.top() + 48.), message, CORAL);
                } else {
                    paragraph(
                        ui,
                        b.with_min_y(b.top() + 48.),
                        "Board changed. Choose Compare or press Enter to update the odds.",
                        GOLD,
                    );
                }
                paragraph(
                    ui,
                    b.with_min_y(b.top() + 128.),
                    "Use a flop for every legal turn and river, or add a turn and a short list of possible rivers. Each player needs a hand that fits the board and the other hands.",
                    TEXT,
                );
                paragraph(
                    ui,
                    b.with_min_y(b.top() + 220.),
                    "Each candidate combines a board with one hand per seat. Folded cards still count. You can change the board without retraining.",
                    MUTED,
                );
            }
        }
    }
}

fn edit(ui: &mut Ui, r: Rect, d: &mut Selection) -> (bool, bool) {
    let x = r.left();
    let y = r.top();
    heading(ui, pos2(x, y + 16.), "Board", 19., TEXT);
    let mut changed = false;
    for (all, dx, name) in [(true, 239., "All turns"), (false, 116., "Pick rivers")] {
        if button(
            ui,
            rect(r.right() - dx, y, 116., 32.),
            name,
            (d.all == all).then_some(BLUE),
        ) && d.all != all
        {
            d.all = all;
            changed = true;
        }
    }
    let mut enter = false;
    let mut field = |dx, w, title: &str, text: &mut String| {
        label(ui, pos2(x + dx, y + 51.), title, 14., MUTED);
        let focus = ui.memory(|m| m.has_focus(ui.make_persistent_id(title)));
        changed |= fields::input(ui, rect(x + dx, y + 65., w, 32.), title, text, false);
        enter |= ui.is_enabled()
            && focus
            && ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.is_none());
    };
    field(0., 98., "Flop", &mut d.flop);
    if d.all {
        paragraph(
            ui,
            r.with_min_x(x + 111.).with_min_y(y + 56.),
            "Every legal turn and river in order. Cards held by any seat stay out.",
            MUTED,
        );
    } else {
        field(106., 60., "Turn", &mut d.turn);
        field(174., r.width() - 174., "Rivers · up to 6", &mut d.rivers);
        label(
            ui,
            pos2(x, y + 114.),
            "Kc,9d:2 gives 9d twice the weight of Kc.",
            14.,
            MUTED,
        );
    }
    let run = button(ui, rect(x, y + 136., 135., 36.), "Compare", Some(MINT));
    right(
        ui,
        pos2(r.right(), y + 154.),
        "Up to 500,000 candidates",
        14.,
        MUTED,
    );
    (changed, run || enter)
}

fn seats(ui: &Ui, r: Rect, node: Node<'_>, game: &Game, selected: &mut usize) -> bool {
    let x = r.left();
    let y = r.top();
    let pot: u64 = node.bets().iter().map(|&b| u64::from(b + game.ante)).sum();
    heading(ui, pos2(x, y + 10.), format!("Pot  {pot} chips"), 18., TEXT);
    right(
        ui,
        pos2(r.right(), y + 10.),
        format!("Ante per seat   {}", game.ante),
        14.,
        MUTED,
    );
    let paid = r.right() - 106.;
    label(ui, pos2(x + 8., y + 42.), "Choose a live seat", 14., MUTED);
    right(ui, pos2(paid, y + 42.), "Paid", 14., MUTED);
    right(ui, pos2(r.right() - 8., y + 42.), "Left", 14., MUTED);
    let step = ((r.height() - 56.) / game.stacks.len() as f32).min(40.);
    let mut changed = false;
    for (seat, &stack) in game.stacks.iter().enumerate() {
        let band = rect(x, y + 56. + step * seat as f32, r.width(), step - 3.);
        let live = node.live_mask() & (1 << seat) != 0;
        let total = node.bets()[seat] + game.ante;
        let status = if !live {
            "Folded"
        } else if total == stack {
            "All-in"
        } else {
            "Active"
        };
        let active = seat == *selected;
        let title = format!("Seat {}   ·   {status}", seat + 1);
        ui.painter()
            .rect_filled(band, 6, if active { rgb(23, 61, 63) } else { WELL });
        if live {
            let hit = hit(ui, band, ("view range", seat));
            hit.widget_info(|| WidgetInfo::labeled(Role::Button, true, &title));
            if hit.clicked() {
                *selected = seat;
                changed = true;
                ui.ctx().request_discard("Inspect another seat");
            }
            if active || hit.has_focus() || hit.hovered() {
                outline(ui, band, 6, if active { MINT } else { TEXT });
            }
        }
        let color = if active {
            MINT
        } else if live {
            TEXT
        } else {
            MUTED
        };
        let mid = band.center().y;
        label(ui, pos2(x + 8., mid), title, 14., color);
        right(ui, pos2(paid, mid), total, 14., color);
        right(ui, pos2(r.right() - 8., mid), stack - total, 14., color);
    }
    let note = y + 56. + step * game.stacks.len() as f32 + 12.;
    if r.bottom() - note > 44. {
        paragraph(
            ui,
            r.with_min_y(note),
            "Choosing a seat changes only the display. These odds cannot tell you what a player holds or how to act.",
            MUTED,
        );
    }
    changed
}

impl Comparison {
    fn show(&self, ui: &mut Ui, r: Rect, seat: usize, pages: &mut [usize; 2], demo: bool) {
        let x = r.left();
        let y = r.top();
        for (i, &c) in self.board.iter().enumerate() {
            card(ui, rect(x + 46. * i as f32, y, 40., 54.), c);
        }
        right(
            ui,
            pos2(r.right(), y + 10.),
            "Line reach on these boards",
            14.,
            MUTED,
        );
        right(
            ui,
            pos2(r.right(), y + 40.),
            play::percent(self.post.line_probability, true),
            24.,
            MINT,
        );
        label(
            ui,
            pos2(x, y + 78.),
            format!(
                "{} candidates    ·    {} legal    ·    {} after the line",
                self.post.candidates,
                self.post.legal,
                self.post.scenarios.len()
            ),
            15.,
            TEXT,
        );
        let lists = r.with_min_y(y + 108.);
        let next = if self.board.len() == 3 {
            "Possible turns"
        } else {
            "Possible rivers"
        };
        list(
            ui,
            lists.with_max_x(r.center().x - 8.),
            &format!("Seat {} hands", seat + 1),
            &self.hands[seat],
            &mut pages[0],
        );
        list(
            ui,
            lists.with_min_x(r.center().x + 8.),
            next,
            &self.cards,
            &mut pages[1],
        );
        if demo {
            heading(
                ui,
                pos2(x, r.bottom() - 143.),
                "Why Kc becomes more likely",
                17.,
                GOLD,
            );
            paragraph(
                ui,
                r.with_min_y(r.bottom() - 122.),
                "Seat 2 folds 7c2d more often than KcKs in this short sample. After a fold, fewer deals put the king of clubs in Seat 2’s hand.",
                TEXT,
            );
        }
        paragraph(
            ui,
            r.with_min_y(r.bottom() - 63.),
            "Line reach is the chance of these actions on the chosen boards. Before counts weighted legal deals. After also weighs every action. Folded cards stay hidden and block draws. Training assumes no bets after preflop.",
            MUTED,
        );
    }
}

impl Row {
    fn percent(&self, column: usize, detail: bool) -> String {
        let p = self.chance[column];
        if p > 0. && !self.multiple[column] {
            "100%".into()
        } else if p >= 1. {
            if detail { ">99.9999%" } else { ">99.99%" }.into()
        } else {
            play::percent(p, detail)
        }
    }
}

fn list(ui: &mut Ui, r: Rect, title: &str, rows: &[Row], page: &mut usize) {
    const PAGE: usize = 5;
    let ui = &mut ui.new_child(UiBuilder::new().id_salt(title).max_rect(r));
    let x = r.left();
    let y = r.top();
    let before = r.right() - 85.;
    let after = r.right() - 6.;
    heading(ui, pos2(x, y + 9.), title, 17., TEXT);
    right(
        ui,
        pos2(r.right(), y + 9.),
        format!("{} total", rows.len()),
        13.,
        MUTED,
    );
    right(ui, pos2(before, y + 37.), "Before", 14., MUTED);
    right(ui, pos2(after, y + 37.), "After", 14., MINT);
    let step = ((r.height() - 156.) / PAGE as f32).clamp(40., 59.);
    for (i, row) in rows.iter().skip(*page * PAGE).take(PAGE).enumerate() {
        let band = rect(x, y + 53. + step * i as f32, r.width(), step - 3.);
        ui.painter().rect_filled(band, 6, WELL);
        let cy = band.center().y;
        for (j, &c) in row.cards.iter().enumerate() {
            card(ui, rect(x + 6. + j as f32 * 25., cy - 15., 22., 29.), c);
        }
        label(ui, pos2(x + 61., cy), &row.name, 13., TEXT);
        let chance = |column, detail| row.percent(column, detail);
        right(ui, pos2(before, cy), chance(0, false), 14., MUTED);
        right(ui, pos2(after, cy), chance(1, false), 14., MINT);
        let precision = format!(
            "{}   ·   {}  →  {}",
            row.name,
            chance(0, true),
            chance(1, true)
        );
        ui.interact(band, ui.make_persistent_id(i), Sense::hover())
            .on_hover_text(precision);
    }
    if rows.len() > PAGE {
        let pages = rows.len().div_ceil(PAGE);
        let y = y + 56. + step * PAGE as f32;
        if button(ui, rect(x, y, 64., 29.), "Prev", None) {
            *page = (*page + pages - 1) % pages;
        }
        if button(ui, rect(r.right() - 64., y, 64., 29.), "Next", None) {
            *page = (*page + 1) % pages;
        }
        ui.painter().text(
            pos2(r.center().x, y + 14.),
            Align2::CENTER_CENTER,
            format!("{} / {pages}", *page + 1),
            FontId::proportional(14.),
            TEXT,
        );
    }
}
