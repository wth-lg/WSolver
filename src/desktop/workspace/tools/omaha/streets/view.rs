use super::super::report::{cards, decimal, pct};
use crate::desktop::paint::*;
use chop_solver::cards::{Card, card_name, rank, suit};
use eframe::egui::*;
use wsolver::{
    equity::omaha::postflop::navigation::{Explorer, Holding, Next, Position, Step},
    pot_limit::Action,
};

const SEAT: [&str; 2] = ["OOP", "IP"];

#[derive(Default)]
pub(super) struct View {
    line: Vec<Step>,
    selected: usize,
}

fn shortcut(ui: &Ui, key: Key) -> bool {
    ui.is_enabled()
        && !ui.ctx().text_edit_focused()
        && !Popup::is_any_open(ui.ctx())
        && ui.memory(|m| m.top_modal_layer().is_none())
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, key))
}

fn action_name(action: Action) -> String {
    match action {
        Action::Fold => "Fold".into(),
        Action::Check => "Check".into(),
        Action::Bet(n) => format!("Bet {n}"),
        Action::Call(n) => format!("Call {n}"),
        Action::RaiseTo(n) => format!("Raise to {n}"),
    }
}

impl View {
    pub fn show(&mut self, ui: &Ui, desk: Rect, gap: f32, game: &Explorer) {
        let top = desk.with_max_y(desk.top() + (desk.height() * 0.24).min(176.));
        let main = desk.with_min_y(top.bottom() + gap);
        panel(ui, top);
        panel(ui, main);
        let r = main.shrink(16.);
        let p = r.min;
        if !self.line.is_empty() {
            let y = p.y;
            let back = rect(r.right() - 180., y, 76., 32.);
            let reset = rect(r.right() - 96., y, 96., 32.);
            if button(ui, back, "Back", None) || shortcut(ui, Key::ArrowLeft) {
                self.line.pop();
                self.selected = 0;
                ui.ctx().request_discard("Previous Omaha step");
                return;
            }
            if button(ui, reset, "Start over", None) || shortcut(ui, Key::Home) {
                *self = Self::default();
                ui.ctx().request_discard("Restart Omaha line");
                return;
            }
        }
        let pos = match game.replay(&self.line) {
            Ok(pos) => pos,
            Err(e) => {
                heading(ui, top.min + vec2(18., 30.), "Unavailable line", 20., GOLD);
                paragraph(ui, top.shrink(18.).with_min_y(top.top() + 56.), e, TEXT);
                return;
            }
        };
        self.board(ui, top.shrink(16.), &pos);
        let step = match &pos.next {
            Next::Act {
                seat,
                actions,
                hands,
            } => self.play(ui, r, *seat, actions, hands, &pos),
            Next::Deal(cards) => draw(ui, r, pos.board.len(), cards),
            Next::Fold { folder, net } => {
                let title = format!("{} wins by fold", SEAT[1 - folder]);
                finish(
                    ui,
                    r,
                    &title,
                    "The other seat folded. No more board cards are needed.",
                    net,
                    &pos,
                );
                None
            }
            Next::Showdown { net } => {
                let text = if pos.board.len() < 5 {
                    "Betting is over. The result averages both remaining ranges and every legal runout, weighted by this line."
                } else {
                    "The result averages both ranges after this line. Inspecting a hand leaves both ranges in play."
                };
                finish(ui, r, "Showdown", text, net, &pos);
                None
            }
        };
        if let Some(step) = step {
            self.line.push(step);
            self.selected = 0;
            ui.ctx().request_discard("Follow Omaha line");
        }
    }

    fn board(&self, ui: &Ui, r: Rect, pos: &Position<'_>) {
        let line = self
            .line
            .iter()
            .map(|step| match *step {
                Step::Deal(c) => card_name(c),
                Step::Play(i, a) => format!("{} {}", SEAT[i], action_name(a).to_lowercase()),
            })
            .collect::<Vec<_>>()
            .join(" · ");
        let street = match pos.board.len() {
            3 => "Flop",
            4 => "Turn",
            _ => "River",
        };
        let text = if line.is_empty() {
            match pos.next {
                Next::Deal(_) => "No bets on this street. Pick a card to continue.",
                Next::Showdown { .. } => {
                    "No bets enabled. Choose Edit game to add an opening size."
                }
                _ => "OOP acts first   ·   IP acts second   ·   All amounts in chips",
            }
        } else {
            &line
        };
        let line = ui.painter().layout(
            text.into(),
            FontId::proportional(14.),
            TEXT,
            r.width() - 52.,
        );
        let w = ((r.height() - (line.size().y + 5.).max(39.)) / 1.36).min(60.);
        let y = r.top() + w * 0.68;
        let x = r.left();
        cards(ui, r.min, w, pos.board, &[]);
        for i in pos.board.len()..5 {
            let slot = rect(x + i as f32 * (w + 7.), r.top(), w, w * 1.36);
            ui.painter().rect_filled(slot, 7, WELL);
            outline(ui, slot, 7, LINE);
        }
        let rest = r.with_min_x(x + 5. * (w + 7.) + 14.);
        let label_pot = if matches!(pos.next, Next::Fold { .. } | Next::Showdown { .. }) {
            "Gross pot"
        } else {
            "Pot"
        };
        for (i, (name, n)) in [
            (label_pot, pos.pot),
            ("OOP behind", pos.behind[0]),
            ("IP behind", pos.behind[1]),
        ]
        .into_iter()
        .enumerate()
        {
            let c = pos2(rest.left() + rest.width() * (i as f32 + 0.5) / 3., y);
            ui.painter().text(
                c - vec2(0., 15.),
                Align2::CENTER_CENTER,
                name,
                FontId::proportional(14.),
                MUTED,
            );
            ui.painter().text(
                c + vec2(0., 11.),
                Align2::CENTER_CENTER,
                n,
                bold(23.),
                if i == 0 { GOLD } else { TEXT },
            );
        }
        let y = r.bottom() - line.size().y;
        heading(ui, pos2(x, y + 9.), format!("{street}  ·"), 14., MINT);
        ui.painter().galley(pos2(x + 52., y), line, TEXT);
    }

    fn play(
        &mut self,
        ui: &Ui,
        r: Rect,
        seat: usize,
        actions: &[(Action, f64)],
        hands: &[Holding<'_>],
        pos: &Position<'_>,
    ) -> Option<Step> {
        let (x, y, width) = (r.left(), r.top(), r.width());
        heading(
            ui,
            pos2(x, y + 15.),
            format!("{} to act", SEAT[seat]),
            22.,
            TEXT,
        );
        label(
            ui,
            pos2(x + 149., y + 16.),
            format!("Line reach {}", pct(pos.reach)),
            14.,
            MUTED,
        );
        let wide = hands.len() > 2;
        let first = if wide {
            let pages = hands.len().div_ceil(4);
            let mut page = self.selected / 4;
            if page > 0
                && button(
                    ui,
                    rect(r.right() - 202., y + 34., 93., 28.),
                    "Prev hands",
                    None,
                )
            {
                page -= 1;
                self.selected = page * 4;
            }
            if page + 1 < pages
                && button(
                    ui,
                    rect(r.right() - 100., y + 34., 100., 28.),
                    "Next hands",
                    None,
                )
            {
                page += 1;
                self.selected = page * 4;
            }
            let first = page * 4;
            label(
                ui,
                pos2(x, y + 49.),
                format!(
                    "Hands {}–{} of {}   ·   Share now   ·   Selected weight {:?}",
                    first + 1,
                    (first + 4).min(hands.len()),
                    hands.len(),
                    hands[self.selected].combo.weight
                ),
                14.,
                MUTED,
            );
            first
        } else {
            let guide = match (actions.len(), seat, hands.len()) {
                (1, 0, _) => "Check to pass the action to IP.",
                (1, _, _) => "Check to close the betting on this street.",
                (_, _, 1) => {
                    "Only one hand fits this line. Its frequencies match the entire range."
                }
                _ => "Choose a hand to compare actions. The range still plays as a whole.",
            };
            label(ui, pos2(x, y + 50.), guide, 14., MUTED);
            0
        };
        let extra = (r.height() - 364.).clamp(0., 155.);
        let height = 78. + extra * 0.18;
        let columns = hands.len().min(4) as f32;
        let panel_width = (width + 10.) / columns - 10.;
        for (i, h) in hands.iter().enumerate().skip(first).take(4) {
            let tile = rect(
                x + (i - first) as f32 * (panel_width + 10.),
                y + 69.,
                panel_width,
                height,
            );
            let response = hit(ui, tile, ("holding", i));
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::Button,
                    true,
                    i == self.selected,
                    h.combo.cards.map(card_name).concat(),
                )
            });
            if response.clicked() {
                self.selected = i;
                ui.ctx().request_discard("Inspect Omaha hand");
            }
            let active = i == self.selected;
            ui.painter()
                .rect_filled(tile, 10, if active { rgb(23, 57, 61) } else { WELL });
            outline(
                ui,
                tile,
                10,
                if active {
                    MINT
                } else if response.hovered() || response.has_focus() {
                    TEXT
                } else {
                    LINE
                },
            );
            if wide {
                let w = ((height - 35.) / 1.36).min((panel_width - 37.) / 4.);
                cards(
                    ui,
                    pos2(tile.center().x - 2. * w - 10.5, tile.top() + 7.),
                    w,
                    &h.combo.cards,
                    &[],
                );
                ui.painter().text(
                    tile.center_bottom() - vec2(0., 15.),
                    Align2::CENTER_CENTER,
                    pct(h.share),
                    bold(14.),
                    if active { MINT } else { TEXT },
                );
                continue;
            }
            let w = ((height - 20.) / 1.36).min((panel_width - 132.) / 4.);
            cards(
                ui,
                pos2(tile.left() + 11., tile.center().y - w * 0.68),
                w,
                &h.combo.cards,
                &[],
            );
            let at = tile.right_center() - vec2(13., 0.);
            right(
                ui,
                at - vec2(0., 10.),
                pct(h.share),
                15.,
                if active { MINT } else { TEXT },
            );
            right(ui, at + vec2(0., 11.), "of range", 13., MUTED);
        }
        let hand = &hands[self.selected];
        let y = y + height + 96. + extra * 0.14;
        let hand_x = x + width * 0.60;
        let mix = x + width * 0.78;
        label(ui, pos2(x, y), "Play  ·  number keys", 14., MUTED);
        for (end, name) in [(hand_x, "This hand"), (mix, "Range"), (r.right(), "Net EV")] {
            right(ui, pos2(end, y), name, 14., MUTED);
        }
        let stride = ((r.bottom() - y - 46.) / actions.len() as f32).min(64. + extra * 0.15);
        for (i, &(action, range)) in actions.iter().enumerate() {
            let cy = y + 15. + stride * (i as f32 + 0.5);
            let color = match action {
                Action::Check | Action::Call(_) => MINT,
                Action::Fold => BLUE,
                Action::Bet(_) => GOLD,
                Action::RaiseTo(_) => CORAL,
            };
            let all_in = match action {
                Action::Call(n) | Action::Bet(n) => n == pos.behind[seat],
                Action::RaiseTo(n) => n == pos.bets[seat] + pos.behind[seat],
                _ => false,
            };
            let mut name = action_name(action);
            if all_in {
                name.push_str("  ·  all-in");
            }
            let b = rect(x + 24., cy - stride * 0.39, 155., stride * 0.78);
            label(ui, pos2(x, cy), i + 1, 15., MUTED);
            if button(ui, b, &name, Some(color))
                || shortcut(ui, [Key::Num1, Key::Num2, Key::Num3][i])
            {
                return Some(Step::Play(seat, action));
            }
            let prob = hand.policy[i];
            let bar = rect(b.right() + 16., cy - 3., hand_x - b.right() - 97., 6.);
            ui.painter().rect_filled(bar, 3, WELL);
            ui.painter().rect_filled(
                bar.with_max_x(bar.left() + bar.width() * prob as f32),
                3,
                color,
            );
            right(ui, pos2(hand_x, cy), pct(prob), 16., TEXT);
            right(ui, pos2(mix, cy), pct(range), 15., MUTED);
            let value = hand
                .metrics
                .action_ev
                .map_or_else(|| "Unavailable".into(), |ev| decimal(ev[i], 4));
            right(ui, pos2(r.right(), cy), value, 16., TEXT);
        }
        label(
            ui,
            pos2(x, r.bottom() - 9.),
            "Net EV is this hand’s expected chips from the start, after bets and calls.",
            14.,
            MUTED,
        );
        None
    }
}

fn draw(ui: &Ui, r: Rect, visible: usize, choices: &[(Card, f64)]) -> Option<Step> {
    let title = if visible == 3 {
        "Deal the turn"
    } else {
        "Deal the river"
    };
    heading(ui, r.min + vec2(0., 15.), title, 22., TEXT);
    label(
        ui,
        r.min + vec2(0., 49.),
        format!(
            "{} possible cards  ·  Odds use both ranges after this line, regardless of the hand inspected.",
            choices.len()
        ),
        14.,
        MUTED,
    );
    let dx = r.width() / 13.;
    let dy = (r.height() - 68.) / 4.;
    let w = (dx - 10.).min((dy - 26.) / 1.36).min(52.);
    for &(c, p) in choices {
        let tile = rect(
            r.left() + (12 - rank(c)) as f32 * dx,
            r.top() + 68. + (3 - suit(c)) as f32 * dy,
            dx,
            dy,
        );
        let response = hit(ui, tile, ("deal", c));
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!("Deal {}, {}", card_name(c), pct(p)),
            )
        });
        if response.hovered() || response.has_focus() {
            outline(ui, tile.shrink(1.), 8, MINT);
        }
        let cy = tile.center().y - 10.;
        card(
            ui,
            rect(tile.center().x - w / 2., cy - 0.68 * w, w, 1.36 * w),
            c,
        );
        ui.painter().text(
            pos2(tile.center().x, cy + 0.68 * w + 12.),
            Align2::CENTER_CENTER,
            pct(p),
            FontId::proportional(13.),
            TEXT,
        );
        if response.clicked() {
            return Some(Step::Deal(c));
        }
    }
    None
}

fn finish(ui: &Ui, r: Rect, title: &str, note: &str, net: &[f64; 2], pos: &Position<'_>) {
    heading(ui, r.min + vec2(0., 15.), title, 22., MINT);
    paragraph(ui, r.with_min_y(r.top() + 52.), note, TEXT);
    let [a, b] = pos.committed;
    let refund = a.abs_diff(b);
    if refund > 0 {
        let who = SEAT[usize::from(a < b)];
        label(
            ui,
            r.min + vec2(0., 102.),
            format!(
                "{who} gets {refund} unmatched chips back. That leaves {} in the pot.",
                pos.pot - refund
            ),
            15.,
            GOLD,
        );
    }
    for (i, n) in net.iter().enumerate() {
        let b = rect(
            r.left() + i as f32 * (r.width() + 12.) / 2.,
            r.center().y - 46.,
            (r.width() - 12.) / 2.,
            116.,
        );
        ui.painter().rect_filled(b, 10, WELL);
        label(
            ui,
            b.min + vec2(16., 21.),
            format!("{}  ·  Expected net chips", SEAT[i]),
            14.,
            MUTED,
        );
        heading(ui, b.min + vec2(16., 57.), format!("{n:+.4}"), 24., TEXT);
        let stack = f64::from(pos.behind[i] + pos.committed[i]) + n;
        label(
            ui,
            b.min + vec2(16., 91.),
            format!("Expected stack  {stack:.4}"),
            15.,
            TEXT,
        );
    }
    paragraph(
        ui,
        r.with_min_y(r.bottom() - 67.),
        if pos.committed == [0, 0] {
            "Neither player put in more chips. Expected net is each player’s share of the starting pot."
        } else {
            "Net chips include winnings from the starting pot and deduct bets after refunds. Choose Back to try another action or Start over to replay."
        },
        MUTED,
    );
}
