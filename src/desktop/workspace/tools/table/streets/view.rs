use super::{
    Boards, Draw, Explorer, Frame, Holding, Page, Profile, Start, Street, amount,
    field::list,
    flops,
    setup::{Mode, TARGET, role},
};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::Action;

const NUMBERS: [Key; 6] = [
    Key::Num1,
    Key::Num2,
    Key::Num3,
    Key::Num4,
    Key::Num5,
    Key::Num6,
];

fn key(ui: &Ui, k: Key) -> bool {
    ui.is_enabled() && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k))
}

impl Explorer {
    pub(super) fn position(&self, seat: usize) -> (&'static str, &'static str) {
        let button = match self.start {
            Start::Blinds(_) => 0,
            Start::Turn { button, .. } => button,
        };
        let n = self.stacks.len();
        role(n, (seat + n - button) % n)
    }

    pub(in super::super) fn show(&mut self, ui: &Ui, row: Rect, area: Rect, gap: f32) {
        let info = rect(row.right() - 136., row.top(), 136., 34.);
        if button(
            ui,
            info,
            if self.guide {
                "Close guide"
            } else {
                "How it works"
            },
            None,
        ) {
            self.guide = !self.guide;
        }
        let left = area.with_max_x(area.left() + area.width() * 0.462);
        let side = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, side);
        self.table(ui, left.shrink(18.));
        let r = side.shrink(18.);
        if self.guide {
            guide(ui, r, self);
            return;
        }
        let x = r.left();
        let y = r.top();
        let change = self
            .line
            .iter()
            .enumerate()
            .rev()
            .skip(1)
            .find_map(|(i, frame)| {
                let label = match (&self.boards, &frame.page) {
                    (Boards::Rivers(cards), Page::Draw(_)) if cards.len() > 1 => "Change river",
                    (Boards::Selected(prefixes), Page::Deal(choices)) if choices.len() > 1 => {
                        match prefixes[choices[0].index].key.len() {
                            3 => "Change flop",
                            4 => "Change turn",
                            _ => "Change river",
                        }
                    }
                    _ => return None,
                };
                Some((i, label))
            });
        if let Some((draw, title)) = change {
            let change = rect(left.center().x - 62., left.top() + 14., 124., 34.);
            if button(ui, change, title, None) {
                self.line.truncate(draw + 1);
                ui.ctx().request_discard("Return to the draw");
                return;
            }
        }
        if self.line.len() > 1 {
            let back = rect(r.right() - 186., y, 70., 33.);
            if button(ui, back, "Back", None) || key(ui, Key::ArrowLeft) {
                self.line.pop();
                ui.ctx().request_discard("Go back one step");
                return;
            }
            if button(
                ui,
                rect(back.right() + 8., y, 108., 33.),
                "Start over",
                None,
            ) || key(ui, Key::Home)
            {
                self.line.truncate(1);
                ui.ctx().request_discard("Return to the start");
                return;
            }
        }
        let node = self.tree.node(self.line.last().unwrap().node).unwrap();
        let position = node.actor().map(|i| self.position(i).0);
        let practice = self.offer();
        if matches!(practice, Some(Ok(())))
            && (button(
                ui,
                rect(r.right() - 333., y, 139., 33.),
                "Practice hand",
                Some(MINT),
            ) || (ui.memory(|m| m.allows_interaction(ui.layer_id()))
                && !Popup::is_any_open(ui.ctx())
                && !ui.ctx().text_edit_focused()
                && key(ui, Key::P)))
        {
            self.begin();
            ui.ctx().request_discard("Practice this decision");
            return;
        }
        let tickets = matches!(&self.start, Start::Blinds(d) if d.prizes && d.field.tickets);
        let cash = self.cash_lesson();
        let f = self.line.last_mut().unwrap();
        label(ui, pos2(x, y + 52.), &f.last, 14., MUTED);
        let choice = match &mut f.page {
            Page::Decision { hands, selected } => {
                let actor = node.actor().unwrap();
                heading(
                    ui,
                    pos2(x, y + 16.),
                    format_args!("Seat {} to act", actor + 1),
                    23.,
                    TEXT,
                );
                if hands.is_empty() {
                    paragraph(
                        ui,
                        r.with_min_y(y + 92.),
                        "No possible hands for this card. Go back and choose another river.",
                        GOLD,
                    );
                    return;
                }
                if matches!(practice, Some(Ok(()))) {
                    right(
                        ui,
                        r.right_bottom() - vec2(0., 9.),
                        "P to practice",
                        14.,
                        MUTED,
                    );
                }
                decision(
                    ui,
                    r,
                    hands,
                    selected,
                    position.unwrap(),
                    if let Some(Err(note)) = practice {
                        Some(note)
                    } else if f.node == 0 {
                        self.hint
                    } else if cash && node.board_len() == 0 {
                        Some("Check to see both flops. The big blind cannot raise in this lesson.")
                    } else if cash && node.bets().contains(&2) {
                        Some(
                            "Call 2 makes an 8-chip pot. Compare turn odds after the call. Prices on rare lines can be uncertain.",
                        )
                    } else if self.lesson
                        && actor == 1
                        && node.board_len() > 0
                        && node.bets().contains(&2)
                    {
                        Some(
                            "Calling adds your last chip. You can win the main pot only. Fold and your earlier chips stay in the pot.",
                        )
                    } else {
                        None
                    },
                    &self.start,
                )
            }
            Page::Deal(chances) => {
                let Boards::Selected(prefixes) = &self.boards else {
                    unreachable!()
                };
                choose_board(ui, r, prefixes, chances)
            }
            Page::Draw(draws) => {
                heading(
                    ui,
                    pos2(x, y + 16.),
                    if draws.len() == 1 {
                        "Deal the river"
                    } else {
                        "Choose the river"
                    },
                    22.,
                    TEXT,
                );
                draw(
                    ui,
                    r,
                    draws,
                    f.mass.iter().any(|&p| p > 0.),
                    matches!(self.start, Start::Turn { .. }),
                )
            }
            Page::Finish { net, uncalled } => {
                let live = node.live_mask();
                let fold = live.count_ones() == 1;
                if fold {
                    heading(
                        ui,
                        pos2(x, y + 16.),
                        format_args!("Seat {} wins", live.trailing_zeros() + 1),
                        22.,
                        MINT,
                    );
                } else {
                    heading(ui, pos2(x, y + 16.), "Showdown", 22., MINT);
                }
                let split = self.lesson.then(|| lesson_pots(node)).flatten();
                paragraph(
                    ui,
                    r.with_min_y(y + 92.),
                    if split.is_some() {
                        "The short stack can win only the main pot. Folded chips stay in. Final stacks average the compatible hands and boards."
                    } else if fold {
                        "Everyone else folded. Uncalled chips return to the bettor. The remaining player takes the pot."
                    } else if cash {
                        "The turn and river checked through. Final stacks average the hands that fit this board, weighted by how often they play this line."
                    } else if node.board_len() < 5 {
                        "No more betting. Final stacks average over the remaining compatible boards and hands. Only live hands can win."
                    } else {
                        "Final stacks average the deals that fit this line. Tied winners split each pot. The first winner left of the button gets the first odd chip."
                    },
                    TEXT,
                );
                if let Some((main, side)) = split {
                    heading(
                        ui,
                        pos2(x, y + 146.),
                        format!("Main pot  {main} chips    ·    Side pot  {side} chips"),
                        16.,
                        MINT,
                    );
                }
                if let Some((seat, chips)) = *uncalled
                    && (self.lesson
                        || matches!(self.profile, Profile::Prizes(..))
                        || matches!(self.start, Start::Turn { .. })
                        || matches!(self.boards, Boards::Selected(_)))
                {
                    label(
                        ui,
                        pos2(x, y + 150.),
                        format!(
                            "Uncalled amount returned to Seat {}   ·   {chips}",
                            seat + 1
                        ),
                        14.,
                        BLUE,
                    );
                }
                let prize = matches!(self.profile, Profile::Prizes(..));
                let column = |fraction| x + 12. + (r.width() - 24.) * fraction;
                let chips = column(if prize { 0.35 } else { 0.50 });
                let net_x = column(if prize { 0.55 } else { 1. });
                label(ui, pos2(x + 12., y + 174.), "Seat", 14., MUTED);
                right(ui, pos2(chips, y + 174.), "Final chips", 14., MUTED);
                right(ui, pos2(net_x, y + 174.), "Net chips", 14., MUTED);
                if prize {
                    right(
                        ui,
                        pos2(column(0.77), y + 174.),
                        if tickets { "Qualify" } else { "Prize EV" },
                        14.,
                        MUTED,
                    );
                    right(
                        ui,
                        pos2(column(1.), y + 174.),
                        if tickets {
                            "Net tickets"
                        } else {
                            "Net prize EV"
                        },
                        14.,
                        MUTED,
                    );
                }
                if let Some(net) = net {
                    let step = ((r.height() - 285.) / (net.len() - 1) as f32).min(44.);
                    for (i, result) in net.iter().enumerate() {
                        let cy = y + 208. + i as f32 * step;
                        ui.painter().rect_filled(
                            rect(x, cy - step / 2. + 3., r.width(), step - 6.),
                            7,
                            WELL,
                        );
                        heading(
                            ui,
                            pos2(x + 12., cy),
                            if i < self.stacks.len() {
                                format!("Seat {}", i + 1)
                            } else {
                                format!("Outside {}", i + 1 - self.stacks.len())
                            },
                            15.,
                            TEXT,
                        );
                        right(
                            ui,
                            pos2(chips, cy),
                            amount(result.final_chips, 3, false),
                            15.,
                            TEXT,
                        );
                        let change = |x, value: f64| {
                            let color = if value < 0. {
                                CORAL
                            } else if value > 0. {
                                MINT
                            } else {
                                TEXT
                            };
                            right(ui, pos2(x, cy), amount(value, 3, true), 15., color);
                        };
                        change(net_x, result.net_chips);
                        if prize {
                            right(
                                ui,
                                pos2(column(0.77), cy),
                                if tickets {
                                    super::percent(result.prize_ev.clamp(0., 1.), false)
                                } else {
                                    amount(result.prize_ev, 3, false)
                                },
                                15.,
                                TEXT,
                            );
                            change(column(1.), result.net_prize);
                        }
                    }
                } else {
                    label(
                        ui,
                        pos2(x, y + 216.),
                        "No reach on this line. Results unavailable.",
                        15.,
                        GOLD,
                    );
                }
                paragraph(
                    ui,
                    r.with_min_y(r.bottom() - 56.),
                    if tickets {
                        "Qualify shows the chance of a ticket after this hand. Tied finishers share qualifying places by a fair draw."
                    } else if prize {
                        "Prize EV averages the payouts and remaining prize chances for this line. Net prize EV is the change from before the blinds."
                    } else if f.node == 0 {
                        "The blinds leave no decision. Uncalled chips return to the bettor. Choose Edit game to try deeper stacks."
                    } else {
                        "Choose Back to change the last action or Start over to try a different line."
                    },
                    BLUE,
                );
                None
            }
        };
        if let Some(index) = choice {
            self.advance(index);
            ui.ctx().request_discard("Follow public line");
        }
    }

    pub(super) fn table(&self, ui: &Ui, r: Rect) {
        let Frame {
            node,
            draw: selected,
            page,
            ..
        } = self.line.last().unwrap();
        let n = self.tree.node(*node).unwrap();
        let pot = n.committed().iter().copied().map(u64::from).sum::<u64>();
        let turn = matches!(self.start, Start::Turn { .. });
        let x = r.left();
        let y = r.top();
        let draw = matches!(page, Page::Draw(_) | Page::Deal(_));
        let street = match (&self.boards, page) {
            (Boards::Selected(prefixes), Page::Deal(choices)) => {
                match prefixes[choices[0].index].key.len() {
                    3 => "Flop draw",
                    4 => "Turn draw",
                    _ => "River draw",
                }
            }
            (Boards::Selected(prefixes), Page::Finish { .. })
                if selected.is_some_and(|i| prefixes[i].key.len() == 5) =>
            {
                "River"
            }
            _ => match n.board_len() {
                0 => "Preflop",
                3 => "Flop",
                4 => "Turn",
                _ if draw => "River draw",
                _ => "River",
            },
        };
        heading(ui, pos2(x, y + 13.), street, 22., TEXT);
        right(
            ui,
            pos2(r.right(), y + 13.),
            format_args!("Pot   {pot} chips"),
            18.,
            MINT,
        );
        let extra = (r.height() - 470.).clamp(0., 110.);
        let felt = rect(x, y + 43., r.width(), 118. + extra * 0.36);
        ui.painter().rect_filled(felt, 12, rgb(18, 57, 58));
        let (visible, river): (&[super::Card], _) = match &self.boards {
            Boards::Selected(prefixes) => {
                let visible = selected.map_or(&[][..], |i| prefixes[i].cards.as_slice());
                if !visible.is_empty() {
                    readout(ui, felt, "public board", || {
                        format!("Board, {}", card_names(visible))
                    });
                }
                (visible, visible.get(4).copied())
            }
            Boards::Rivers(rivers) => (
                &self.deals[0].board(Street::Turn)[..n.board_len().min(4)],
                selected.map(|i| rivers[i].0),
            ),
        };
        let width = (64. + extra * 0.16).min((felt.width() - 52.) / 5.);
        for i in 0..5 {
            let center = felt.center() + vec2((i as f32 - 2.) * (width + 8.), -1.);
            let slot = Rect::from_center_size(center, vec2(width, width * 1.33));
            let face = if i == 4 {
                river
            } else {
                visible.get(i).copied()
            };
            if let Some(c) = face {
                card(ui, slot, c);
            } else {
                ui.painter().rect_filled(slot, 8, rgb(15, 48, 50));
                outline(ui, slot, 8, rgb(40, 83, 83));
                ui.painter()
                    .circle_filled(slot.center(), 3., rgb(57, 99, 98));
            }
        }
        let top = felt.bottom() + 27.;
        let at = |p: f32, h: f32| pos2(x + 6. + p * (r.width() - 14.), top + h);
        label(ui, at(0., 0.), "Seat", 14., MUTED);
        let practice = self.trial.is_some();
        let cumulative = practice
            || self.lesson
            || turn
            || matches!(self.profile, Profile::Prizes(..))
            || matches!(self.boards, Boards::Selected(_));
        let (paid, remaining, start, bet) = match &self.boards {
            _ if matches!(self.profile, Profile::Prizes(..)) => (0.34, 0.43, 0.61, 0.82),
            Boards::Selected(_) => (0.37, 0.45, 0.61, 0.82),
            Boards::Rivers(_) if practice => (0.45, 0.62, 0.8, 1.),
            Boards::Rivers(_) if cumulative => (0.37, 0.47, 0.61, 0.82),
            Boards::Rivers(_) => (0.32, 0.42, 0.61, 0.82),
        };
        for (p, title) in [
            (paid, if cumulative { "Paid" } else { "Bet" }),
            (remaining, "Left"),
            (
                start,
                if matches!(self.profile, Profile::Prizes(..)) {
                    "Start EV"
                } else {
                    "Start"
                },
            ),
            (bet, if practice { "Bet" } else { "Net EV" }),
            (1., if practice { "" } else { "Gain" }),
        ] {
            if !title.is_empty() {
                right(ui, at(p, 0.), title, 14., MUTED);
            }
        }
        let seats = self.stacks.len();
        let height = (180. / seats as f32).min(43.) + extra * 0.10;
        for (i, value) in self.profile.report().seats.iter().enumerate() {
            let active = !draw && n.actor() == Some(i);
            let left = self.stacks[i] - n.committed()[i];
            let folded = n.live_mask() & (1 << i) == 0;
            let (position, short) = self.position(i);
            let label = if cumulative {
                let short = if seats == 2
                    && i == 0
                    && (folded || left == 0)
                    && matches!(self.profile, Profile::Prizes(..))
                {
                    "SB"
                } else {
                    short
                };
                if folded {
                    format!("{short} · Fold")
                } else if left == 0 {
                    format!("{short} · All-in")
                } else {
                    short.to_owned()
                }
            } else if folded {
                format!("{short} · Folded")
            } else if left == 0 {
                format!("{short} · All-in")
            } else {
                position.to_owned()
            };
            let cy = 10. + (i as f32 + 0.5) * height;
            let color = if active {
                MINT
            } else if folded {
                MUTED
            } else {
                TEXT
            };
            let band = rect(x, top + cy - height / 2. + 2., r.width(), height - 5.);
            ui.painter()
                .rect_filled(band, 7, if active { rgb(24, 63, 64) } else { WELL });
            heading(
                ui,
                at(0., cy),
                format_args!("{}   {label}", i + 1),
                14.,
                color,
            );
            right(
                ui,
                at(paid, cy),
                if cumulative {
                    n.committed()[i]
                } else {
                    n.bets()[i]
                },
                15.,
                color,
            );
            right(ui, at(remaining, cy), left, 15., color);
            match &self.profile {
                Profile::Chips(_) => right(ui, at(start, cy), self.stacks[i], 14., TEXT),
                Profile::Prizes(report, _) => right(
                    ui,
                    at(0.61, cy),
                    amount(report.baseline[i], 3, false),
                    14.,
                    TEXT,
                ),
            }
            if practice {
                right(ui, at(bet, cy), n.bets()[i], 14., TEXT);
                continue;
            }
            right(ui, at(0.82, cy), amount(value.ev, 4, true), 14., TEXT);
            let gain = if value.gain > 0. && value.gain < 0.00005 {
                "<0.0001".to_owned()
            } else {
                amount(value.gain, 4, false)
            };
            right(ui, at(1., cy), gain, 14., GOLD);
        }
        if practice {
            let history = self.street_line();
            readout(ui, felt, "practice board", || {
                let mut board = visible.to_vec();
                board.extend(river);
                format!("Board, {}. Pot {pot} chips. {history}", card_names(&board))
            });
            paragraph(
                ui,
                r.with_min_y(top + 18. + seats as f32 * height),
                history,
                TEXT,
            );
            label(
                ui,
                pos2(x, r.bottom() - 24.),
                "Blinds 1 / 2    ·    Selected boards    ·    No rake",
                14.,
                MUTED,
            );
            return;
        }
        paragraph(
            ui,
            r.with_min_y(top + 18. + seats as f32 * height),
            if turn {
                "Paid includes antes and bets. Net EV and gain describe the turn start. EV counts from before posts."
            } else if self.cash_lesson() {
                "Whole game in chips (2 = 1 bb). Net EV starts before blinds. Gain is the most a seat could add by changing its play against the other seat’s strategy."
            } else if self.lesson {
                "Paid includes blinds. Net EV and best-response gain are in chips from before posting. The turn checks through."
            } else if matches!(&self.start, Start::Blinds(d) if d.prizes && d.field.tickets) {
                "Paid includes blinds. Start EV is the chance of a ticket before posting. A gain of 0.01 adds one percentage point."
            } else if matches!(self.profile, Profile::Prizes(..)) {
                "Paid includes blinds. Net EV counts from before posting. Gain is the extra value of a best response."
            } else {
                "Net EV is the average chip change from the start. Gain is the extra value of a best response to the other seats."
            },
            MUTED,
        );
        if self.cash_lesson() {
            heading(
                ui,
                pos2(x, r.bottom() - 105.),
                "Selected runouts   ·   Flop, then turn and river",
                15.,
                BLUE,
            );
            paragraph(
                ui,
                r.with_min_y(r.bottom() - 90.),
                "2c 7d 9h    ·    Jc 3s (double weight), Qc Kh or As Ks\nAc 4h 6s    ·    2d Jh or 9d Qh",
                TEXT,
            );
        }
        label(ui, pos2(x, r.bottom() - 36.), &self.status, 14., GOLD);
        label(
            ui,
            pos2(x, r.bottom() - 9.),
            if let (Start::Blinds(draft), Profile::Prizes(_, field)) = (&self.start, &self.profile)
            {
                let outside = &field.stacks()[field.dealt()..];
                let pool = field.payouts().iter().sum::<f64>();
                let awards = if draft.field.tickets {
                    format!("Tickets {pool}")
                } else if outside.is_empty() {
                    format!("Payouts  {}", list(field.payouts()))
                } else {
                    format!("Pool {pool}")
                };
                let chips = list(outside);
                if outside.is_empty() {
                    format!("Target {TARGET} · {awards}")
                } else if chips.len() > 23 {
                    format!(
                        "Target {TARGET} · {awards} · {} outside · See How it works",
                        outside.len()
                    )
                } else {
                    format!("Target {TARGET} · {awards} · Outside {chips}")
                }
            } else if self.cash_lesson() {
                format!("Target {TARGET} chips   ·   4,096 rounds max   ·   No rake")
            } else if matches!(&self.start, Start::Blinds(draft) if draft.mode == Mode::Flops) {
                format!("Target {TARGET} chips   ·   Turn and river checked through")
            } else if turn {
                let goal = if self.profile.report().stopped == super::Stop::Iterations {
                    "Missed target"
                } else {
                    "Target"
                };
                format!("{goal} {TARGET} chips   ·   Selected rivers   ·   No raises")
            } else {
                format!("Target {TARGET} chips   ·   Selected boards only")
            },
            14.,
            MUTED,
        );
    }
}

// In this lesson only the small blind can be short. Two full contributions
// must match above that seat's cap, otherwise the extra chip is returned.
pub(super) fn lesson_pots(node: wsolver::table::streets::Node<'_>) -> Option<(u32, u32)> {
    let paid = node.committed();
    let cap = paid[1];
    let main = paid.iter().map(|&p| p.min(cap)).sum();
    let side = paid.iter().map(|p| p.saturating_sub(cap)).sum();
    (node.live_mask() & 2 != 0 && side >= 2 && cap == 3).then_some((main, side))
}

fn decision(
    ui: &Ui,
    r: Rect,
    hands: &[Holding],
    selected: &mut usize,
    position: &str,
    hint: Option<&str>,
    start: &Start,
) -> Option<usize> {
    let x = r.left();
    let y = r.top();
    let extra = (r.height() - 470.).clamp(0., 110.);
    let w = 61. + extra * 0.17;
    let hx = x + 2. * w + 28.;
    heading(
        ui,
        pos2(hx, y + 89. + extra * 0.04),
        format_args!("{position} hand"),
        16.,
        TEXT,
    );
    if hands.len() > 3 {
        let top = y + 105. + extra * 0.09;
        if button(ui, rect(hx, top, 84., 32.), "Previous", None) {
            *selected = (*selected + hands.len() - 1) % hands.len();
        }
        if button(ui, rect(hx + 222., top, 66., 32.), "Next", None) {
            *selected = (*selected + 1) % hands.len();
        }
        heading(
            ui,
            pos2(hx + 94., top + 16.),
            format_args!(
                "{}   {} / {}",
                hands[*selected].name,
                *selected + 1,
                hands.len()
            ),
            15.,
            BLUE,
        );
    } else if hands.len() > 1 {
        for (i, h) in hands.iter().enumerate() {
            if button(
                ui,
                rect(hx + i as f32 * 90., y + 105. + extra * 0.09, 82., 32.),
                &h.name,
                (*selected == i).then_some(BLUE),
            ) {
                *selected = i;
                ui.ctx().request_discard("Inspect private hand");
            }
        }
    } else {
        heading(
            ui,
            pos2(hx, y + 120. + extra * 0.09),
            &hands[0].name,
            18.,
            BLUE,
        );
    }
    let hand = &hands[*selected];
    for (i, &c) in hand.cards.iter().enumerate() {
        card(ui, rect(x + i as f32 * (w + 8.), y + 77., w, w * 1.37), c);
    }
    label(
        ui,
        pos2(hx, y + 155. + extra * 0.16),
        &hand.reach,
        14.,
        MUTED,
    );
    let y = y + extra * 0.34;
    let freq = r.right() - 132.;
    label(ui, pos2(x, y + 198.), "Action (chips)", 15., TEXT);
    right(ui, pos2(freq, y + 198.), "Frequency", 14., MUTED);
    right(
        ui,
        pos2(r.right() - 12., y + 198.),
        match start {
            Start::Blinds(d) if d.prizes && d.field.tickets => "Net tickets",
            Start::Blinds(d) if d.prizes => "Net prize EV",
            _ => "Net EV (chips)",
        },
        14.,
        MUTED,
    );
    let height = ((r.height() - 309.) / 3.).clamp(49., 66.);
    for (i, c) in hand.choices.iter().enumerate() {
        let area = rect(x, y + 215. + i as f32 * height, r.width(), height - 6.);
        let cy = area.center().y;
        let resp = hit(ui, area, ("play", i));
        resp.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!(
                    "{}, {}, net EV {} {}",
                    c.name,
                    c.frequency,
                    c.value,
                    match start {
                        Start::Blinds(d) => d.unit(),
                        Start::Turn { .. } => "chips",
                    }
                ),
            )
        });
        let color = match c.action {
            Action::Fold => CORAL,
            Action::Call | Action::Check => MINT,
            Action::RaiseTo(_) => GOLD,
        };
        ui.painter().rect_filled(area, 8, WELL);
        if resp.hovered() || resp.has_focus() {
            outline(ui, area, 8, color);
        }
        label(ui, pos2(x + 12., cy), i + 1, 14., MUTED);
        heading(ui, pos2(x + 36., cy), &c.name, 15., color);
        let bar = rect(x + 166., cy - 4., freq - x - 251., 8.);
        ui.painter().rect_filled(bar, 4, LINE);
        ui.painter().rect_filled(
            bar.with_max_x(bar.left() + bar.width() * c.probability as f32),
            4,
            color,
        );
        right(ui, pos2(freq, cy), &c.frequency, 15., TEXT);
        right(ui, pos2(r.right() - 12., cy), &c.value, 15., TEXT);
        if resp.clicked() || key(ui, NUMBERS[i]) {
            return Some(i);
        }
    }
    let hint = hint.unwrap_or(if hands.len() > 1 {
        "Switch hands to compare strategies. Only the action passes to the next player."
    } else {
        "This seat responds to the actions so far. It cannot see which hands you inspected."
    });
    paragraph(ui, r.with_min_y(r.bottom() - 80.), hint, BLUE);
    label(
        ui,
        pos2(x, r.bottom() - 9.),
        "Number keys play actions. Left arrow goes back.",
        14.,
        MUTED,
    );
    None
}

fn draw(ui: &Ui, r: Rect, draws: &[Draw], reached: bool, turn: bool) -> Option<usize> {
    let x = r.left();
    let y = r.top();
    let tip = if !reached {
        "This line has zero reach. River chances are unavailable."
    } else {
        "These chances include earlier actions and all compatible hands. Folded cards still block the draw."
    };
    paragraph(ui, r.with_min_y(y + 88.), tip, TEXT);
    let w = (r.width() / draws.len() as f32).min(152.);
    let x0 = r.center().x - w * draws.len() as f32 / 2.;
    for (i, d) in draws.iter().enumerate() {
        let tile = rect(x0 + i as f32 * w + 2., y + 154., w - 4., 188.);
        let click = if d.available {
            hit(ui, tile, ("river", d.card))
        } else {
            ui.interact(
                tile,
                ui.make_persistent_id(("river", d.card)),
                Sense::hover(),
            )
        };
        click.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                d.available,
                format!("River {}, {}", d.name, d.frequency),
            )
        });
        ui.painter().rect_filled(tile, 9, WELL);
        if d.available && (click.hovered() || click.has_focus()) {
            outline(ui, tile, 9, MINT);
        }
        let cx = tile.center().x;
        card(ui, rect(cx - 28., tile.top() + 11., 56., 77.), d.card);
        for (dy, text, col) in [
            (110., d.name.as_str(), TEXT),
            (134., &d.frequency, if d.available { MINT } else { MUTED }),
        ] {
            ui.painter().text(
                pos2(cx, tile.top() + dy),
                Align2::CENTER_CENTER,
                text,
                bold(14.),
                col,
            );
        }
        ui.painter().text(
            pos2(cx, tile.top() + 163.),
            Align2::CENTER_CENTER,
            &d.basis,
            FontId::proportional(13.),
            MUTED,
        );
        if d.available && (click.clicked() || key(ui, NUMBERS[i])) {
            return Some(i);
        }
    }
    paragraph(
        ui,
        r.with_min_y(r.bottom() - 80.),
        if turn && !reached {
            "Use Back to try a different action."
        } else if turn {
            "Green shows the chance now. The figure below is the chance before turn betting. Only cards with positive reach can be dealt."
        } else if draws.len() == 1 {
            "Only one river fits the starting ranges. Choose it to continue."
        } else {
            "Weights set the starting mix. Use Change river to compare the same line on another card."
        },
        BLUE,
    );
    label(
        ui,
        pos2(x, r.bottom() - 9.),
        if turn && !reached {
            "Left arrow goes back."
        } else if draws.len() == 1 {
            "Press 1 to deal this card."
        } else {
            "Number keys deal cards from left to right."
        },
        14.,
        MUTED,
    );
    None
}

fn guide(ui: &Ui, r: Rect, study: &Explorer) {
    let stacks = study
        .stacks
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(" / ");
    let mut sections = match &study.start {
        Start::Turn { button, blinds: [sb,bb], ante, bets: [turn,river] } => [
            ("From the preflop line", format!("Button at Seat {}. Blinds {sb} / {bb}, ante {ante} each. Starting stacks {stacks}. The flop checked through.", button + 1)),
            ("Selected rivers only", format!("The sampled preflop strategy assumed a check-down. It stays fixed. One bet per street, {turn} on the turn and {river} on the river. No raises. Short stacks can call all-in.")),
            ("Reading the odds", "Hand + line includes earlier moves since the turn. Viewing a hand changes no odds. Every action updates river chances across all hands, including folded blockers.".into()),
            ("Net chips and gain", "Action EV counts from before posts, assuming average play after the action. Gain measures a best response from the turn only. The target uses the mean over all seats.".into()),
        ],
        Start::Blinds(draft) if draft.mode == Mode::Cash => [
            ("One strategy from the blinds", "Each starts with 8 chips. Button posts 1, big blind posts 2. No raises. Either seat can bet 2 on the flop, then the turn and river check through.".into()),
            ("Button  AsAd or KdKc    ·    Big blind  AsQc or 9s9d", "Start each hand and path at weight 1, except the double path. Remove deals with repeated cards. The 10 legal deals split 13 weight units, 9 on the first flop and 4 on the second.".into()),
            ("Why the paths matter preflop", "Only these boards can come. Holding As rules out the As turn, so even the starting hand odds change. After actions also counts how often each hand takes this line.".into()),
            ("Reading a decision", "Net EV counts from before posts and assumes trained play resumes after your move. The target uses the mean of both gains. Rare lines can still be uncertain.".into()),
        ],
        Start::Blinds(draft) if draft.mode == Mode::Paths => {
            let [raise, flop, turn, river] = draft.sizes.each_ref().map(|s| s.trim());
            let before = if raise == "0" { "No raises.".to_owned() } else { format!("Raise to {raise}.") };
            [
                ("Play from the blinds", format!("Stacks {stacks}. Blinds 1 / 2. {before} One bet per street. Flop {flop}, turn {turn}, river {river}. A zero checks that street through.")),
                ("Only selected paths", "Each weight covers a whole path. Paths with the same board so far share a decision. The next card stays hidden until you deal it.".into()),
                ("Compare the odds", "Before play uses the board so far. After actions also counts how likely each hand was to play this line. Folded hands still block cards.".into()),
                ("Value from the start", "Net EV counts from before the blinds. Gain measures the best improvement against the other seats. The target uses the mean.".into()),
            ]
        },
        Start::Blinds(draft) if draft.mode == Mode::Flops => [
            ("Play from the blinds", format!("Stacks {stacks}. Blinds 1 / 2. One raise to {}, one flop bet of {}. Zero turns a size off. All legal turns and rivers run out without betting.",draft.sizes[0].trim(), draft.sizes[1].trim())),
            ("Why these flops matter", "Only your listed flops can come. This can change preflop choices. Deals with identical hands, visible cards and finish order train together.".into()),
            ("Compare the odds", "Earlier actions change which hands are likely. Even folded cards can block a flop. Inspecting a hand never changes the odds.".into()),
            ("Value from the start", "Net EV counts from before the blinds. Gain measures the best improvement against the other seats. The target uses the mean.".into()),
        ],
        Start::Blinds(_) if study.lesson => [
            ("Six dealt · Button at Seat 1", "Blinds 1 and 2. All six put in 2 before the flop. Seat 2 started with 3 and can call for less, but cannot win the side pot.".into()),
            ("Hands in seat order", "QcQd, AsAd, KcKd, JcJd, KsKh or 6c6d (2 to 1), TcTd. Folded cards still block the board. A hand you inspect never fixes the deal.".into()),
            ("Selected boards and moves", "Flop 2c 3d 7h. Turn 8s checks through. River 9c or Ks (1 to 2 before blockers). One bet of 2 on flop or river. No raises. Other boards or moves can change play.".into()),
            ("Replay the short call", "Start over. Call around, then check. On the flop check, bet 2, call, fold and call twice. Compare folding with calling the last chip. This line is rare.".into()),
        ],
        Start::Blinds(draft) => blinds_guide(draft, &stacks),
    };
    if let Profile::Prizes(_, field) = &study.profile {
        let payouts = list(field.payouts());
        let outside = &field.stacks()[field.dealt()..];
        let away = if outside.is_empty() {
            "No outside players.".to_owned()
        } else {
            format!("Outside stacks {} stay fixed.", list(outside))
        };
        sections[3] = (
            "Tournament field",
            format!(
                "Payouts {payouts}. {away} ICM values survivors. Players who bust together rank by starting stack. Ties split prizes."
            ),
        );
    }
    heading(ui, r.min + vec2(0., 16.), "How this hand works", 22., TEXT);
    for (i, (title, text)) in sections.into_iter().enumerate() {
        let y = r.top() + 58. + i as f32 * ((r.height() - 94.) / 4.);
        heading(ui, pos2(r.left(), y), title, 16., MINT);
        paragraph(ui, r.with_min_y(y + 15.), &text, TEXT);
    }
    paragraph(
        ui,
        r.with_min_y(r.bottom() - 33.),
        if study.cash_lesson() {
            "Heads-up charts assume no later betting. Cash shelf studies start on separate flops."
        } else {
            "Small gains don’t guarantee equilibrium in multiplayer."
        },
        GOLD,
    );
}

fn blinds_guide(draft: &super::Draft, stacks: &str) -> [(&'static str, String); 4] {
    let [raise, flop, turn, river] = draft.sizes.each_ref().map(|s| s.trim());
    let preflop = if raise == "0" {
        "No preflop raises.".to_owned()
    } else {
        format!("One preflop raise to {raise}.")
    };
    let game = format!(
        "Starting chips in seat order are {stacks}. Blinds are 1 and 2. No ante or rake. The fixed flop, turn and selected rivers affect play from the blinds."
    );
    let bets = format!(
        "Limps allowed. {preflop} One bet per street. Flop {flop}, turn {turn}, river {river}. A zero checks that street through. Sizes above a stack are skipped."
    );
    let actions = format!(
        "Left shows chips behind. Net EV is the change in {} from before blinds if you take this action and resume average play. Inspecting a hand keeps all ranges intact.",
        draft.unit()
    );

    [
        ("One selected game", game),
        ("Limited bets", bets),
        ("Reading the actions", actions),
        ("Changing hands", "Hand + line includes the hand, cards and actions so far. Try Prize ICM to compare this decision using tournament payouts.".into()),
    ]
}

fn choose_board(
    ui: &Ui,
    r: Rect,
    prefixes: &[flops::Prefix],
    chances: &[flops::Chance],
) -> Option<usize> {
    let x = r.left();
    let y = r.top();
    let street = prefixes[chances[0].index].street().to_lowercase();
    heading(
        ui,
        pos2(x, y + 16.),
        format!("Choose the {street}"),
        22.,
        TEXT,
    );
    let reached = chances.iter().any(|c| c.available);
    paragraph(
        ui,
        r.with_min_y(y + 78.),
        if reached {
            "Both columns use the board so far. Actions change which hands are likely. Folded cards still block the draw."
        } else {
            "This line has zero reach. Go back and try another action."
        },
        if reached { TEXT } else { GOLD },
    );
    let before = r.right() - 132.;
    let now = r.right() - 14.;
    label(
        ui,
        pos2(x + 12., y + 138.),
        format!("Selected {street}"),
        14.,
        MUTED,
    );
    right(ui, pos2(before, y + 138.), "Before play", 14., MUTED);
    right(ui, pos2(now, y + 138.), "After actions", 14., MUTED);
    let step = ((r.height() - 237.) / 3.).clamp(66., 84.);
    for (i, chance) in chances.iter().enumerate() {
        let prefix = &prefixes[chance.index];
        let tile = rect(x, y + 154. + i as f32 * step, r.width(), step - 6.);
        let cy = tile.center().y;
        ui.painter().rect_filled(tile, 8, WELL);
        label(ui, pos2(x + 12., cy), i + 1, 14., MUTED);
        for (j, &c) in prefix.dealt().iter().enumerate() {
            card(ui, rect(x + 36. + j as f32 * 40., cy - 23., 34., 46.), c);
        }
        label(
            ui,
            pos2(x + 42. + 40. * prefix.dealt().len() as f32, cy),
            &prefix.name,
            14.,
            TEXT,
        );
        right(ui, pos2(before, cy), &chance.before, 15., TEXT);
        right(
            ui,
            pos2(now, cy),
            &chance.now,
            16.,
            if chance.available { MINT } else { MUTED },
        );
        if chance.available {
            let click = hit(ui, tile, ("public draw", chance.index));
            click.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!(
                        "{street}, {}, before play {}, now {}",
                        card_names(prefix.dealt()),
                        chance.before,
                        chance.now
                    ),
                )
            });
            if click.hovered() || click.has_focus() {
                outline(ui, tile, 8, MINT);
            }
            if click.clicked() || key(ui, NUMBERS[i]) {
                return Some(i);
            }
        }
    }
    paragraph(
        ui,
        r.with_min_y(r.bottom() - 72.),
        "Click a row or press its number. Only positive chances can be dealt. Inspecting a hand leaves the odds unchanged.",
        BLUE,
    );
    None
}
