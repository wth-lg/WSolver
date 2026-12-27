use super::{Draw, Explorer, Frame, Holding, Page, STACKS, Street};
use crate::desktop::paint::*;
use eframe::egui::*;

const ROLES: [&str; 3] = ["Button", "Small blind", "Big blind"];
const NUMBERS: [Key; 5] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];

fn key(ui: &Ui, k: Key) -> bool {
    ui.input_mut(|i| i.consume_key(Modifiers::NONE, k))
}

impl Explorer {
    pub(super) fn show(&mut self, ui: &Ui, row: Rect, area: Rect, gap: f32) {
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
            guide(ui, r);
            return;
        }
        let x = r.left();
        let y = r.top();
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
                ui.ctx().request_discard("Return to the blinds");
                return;
            }
        }
        let f = self.line.last_mut().unwrap();
        let node = self.tree.node(f.node).unwrap();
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
                decision(ui, r, hands, selected, actor, f.node == 0)
            }
            Page::Draw(draws) => {
                heading(ui, pos2(x, y + 16.), "Choose the river", 22., TEXT);
                draw(ui, r, draws)
            }
            Page::Finish { net } => {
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
                paragraph(
                    ui,
                    r.with_min_y(y + 92.),
                    if fold {
                        "Everyone else folded. The last player takes the pot, including any uncalled chips."
                    } else {
                        "Only live hands can win. These results average the compatible deals after the actions and cards you chose."
                    },
                    TEXT,
                );
                label(ui, pos2(x, y + 174.), "Final stacks", 15., MUTED);
                right(
                    ui,
                    pos2(r.right() - 12., y + 174.),
                    "Net chips from start",
                    14.,
                    MUTED,
                );
                if let Some(net) = net {
                    for (i, &delta) in net.iter().enumerate() {
                        let cy = y + 208. + i as f32 * 44.;
                        ui.painter()
                            .rect_filled(rect(x, cy - 19., r.width(), 38.), 7, WELL);
                        heading(
                            ui,
                            pos2(x + 12., cy),
                            format_args!("Seat {}", i + 1),
                            15.,
                            TEXT,
                        );
                        right(
                            ui,
                            pos2(x + 156., cy),
                            format_args!("{:.3}", STACKS[i] as f64 + delta),
                            15.,
                            TEXT,
                        );
                        right(
                            ui,
                            pos2(r.right() - 12., cy),
                            format_args!("{delta:+.3}"),
                            16.,
                            if delta < 0. { CORAL } else { MINT },
                        );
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
                    "Choose Back to change the last action or Start over to try a different line.",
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

    fn table(&self, ui: &Ui, r: Rect) {
        let Frame {
            node, river, page, ..
        } = self.line.last().unwrap();
        let n = self.tree.node(*node).unwrap();
        let pot = n.committed().iter().sum::<u32>();
        let x = r.left();
        let y = r.top();
        let draw = matches!(page, Page::Draw(_));
        let street = if draw {
            "Turn".to_string()
        } else {
            format!("{:?}", n.street())
        };
        heading(ui, pos2(x, y + 13.), street, 22., TEXT);
        right(
            ui,
            pos2(r.right(), y + 13.),
            format_args!("Pot   {pot} chips"),
            18.,
            MINT,
        );
        let felt = rect(x, y + 43., r.width(), 118.);
        ui.painter().rect_filled(felt, 12, rgb(18, 57, 58));
        let cards = self.deals[0].board(Street::Turn);
        for i in 0..5 {
            let slot = rect(
                felt.center().x - 176. + i as f32 * 72.,
                felt.top() + 15.,
                64.,
                86.,
            );
            if let Some(c) = cards[..n.board_len().min(4)].get(i).copied().or(*river) {
                card(ui, slot, c);
            } else {
                ui.painter().rect_filled(slot, 8, rgb(15, 48, 50));
                outline(ui, slot, 8, rgb(40, 83, 83));
                ui.painter()
                    .circle_filled(slot.center(), 3., rgb(57, 99, 98));
            }
        }
        let at = |p: f32, h: f32| pos2(x + 6. + p * (r.width() - 14.), y + h);
        label(ui, at(0., 188.), "Seat", 14., MUTED);
        for (p, title) in [
            (0.42, "Bet"),
            (0.56, "Left"),
            (0.79, "Net EV"),
            (1., "Gain"),
        ] {
            right(ui, at(p, 188.), title, 14., MUTED);
        }
        for (i, value) in self.report.seats.iter().enumerate() {
            let active = !draw && n.actor() == Some(i);
            let left = STACKS[i] - n.committed()[i];
            let folded = n.live_mask() & (1 << i) == 0;
            let role = if folded {
                "Folded"
            } else if left == 0 {
                "All-in"
            } else {
                ROLES[i]
            };
            let cy = 220. + i as f32 * 43.;
            let color = if active {
                MINT
            } else if folded {
                MUTED
            } else {
                TEXT
            };
            let band = rect(x, y + cy - 19., r.width(), 38.);
            ui.painter()
                .rect_filled(band, 7, if active { rgb(24, 63, 64) } else { WELL });
            heading(
                ui,
                at(0., cy),
                format_args!("{}   {role}", i + 1),
                14.,
                color,
            );
            right(ui, at(0.42, cy), n.bets()[i], 15., color);
            right(ui, at(0.56, cy), left, 15., color);
            right(
                ui,
                at(0.79, cy),
                format_args!("{:+.4}", value.ev),
                14.,
                TEXT,
            );
            right(ui, at(1., cy), format_args!("{:.4}", value.gain), 14., GOLD);
        }
        paragraph(
            ui,
            r.with_min_y(y + 345.),
            "Net EV is the average change in chips from the start. Gain is what a seat could add by responding optimally to the others’ average play.",
            MUTED,
        );
        label(ui, pos2(x, r.bottom() - 36.), &self.status, 14., GOLD);
        label(
            ui,
            pos2(x, r.bottom() - 9.),
            "Multiplayer gains are diagnostics only.",
            14.,
            MUTED,
        );
    }
}

fn decision(
    ui: &Ui,
    r: Rect,
    hands: &[Holding],
    selected: &mut usize,
    actor: usize,
    root: bool,
) -> Option<usize> {
    let x = r.left();
    let y = r.top();
    let hx = x + 150.;
    heading(
        ui,
        pos2(hx, y + 89.),
        format_args!("{} hand", ROLES[actor]),
        16.,
        TEXT,
    );
    if hands.len() > 1 {
        for (i, h) in hands.iter().enumerate() {
            if button(
                ui,
                rect(hx + i as f32 * 90., y + 105., 82., 32.),
                &h.name,
                (*selected == i).then_some(BLUE),
            ) {
                *selected = i;
                ui.ctx().request_discard("Inspect private hand");
            }
        }
    } else {
        heading(ui, pos2(hx, y + 120.), &hands[0].name, 18., BLUE);
    }
    let hand = &hands[*selected];
    for (i, &c) in hand.cards.iter().enumerate() {
        card(ui, rect(x + i as f32 * 69., y + 77., 61., 84.), c);
    }
    label(ui, pos2(hx, y + 155.), &hand.reach, 14., MUTED);
    let freq = r.right() - 119.;
    label(ui, pos2(x, y + 198.), "Play an action", 15., TEXT);
    right(ui, pos2(freq, y + 198.), "Frequency", 14., MUTED);
    right(
        ui,
        pos2(r.right() - 12., y + 198.),
        "EV (chips)",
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
                format!("{}, {}, EV {} chips", c.name, c.frequency, c.value),
            )
        });
        let color = match i {
            _ if c.name == "Fold" => CORAL,
            _ if c.name.starts_with("Call") || c.name == "Check" => MINT,
            _ => GOLD,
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
    let hint = if root {
        "Try raising to 4, then call from both blinds. Check around on the flop and turn to compare the rivers."
    } else if hands.len() > 1 {
        "Switch hands to compare strategies. Only the action passes to the next player."
    } else {
        "The acting hand is a view of this seat’s range. Earlier hand selections never fix the deal."
    };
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

fn draw(ui: &Ui, r: Rect, draws: &[Draw]) -> Option<usize> {
    let x = r.left();
    let y = r.top();
    paragraph(
        ui,
        r.with_min_y(y + 88.),
        "Choose one of the five selected rivers. Each percentage includes the earlier actions and all compatible hands.",
        TEXT,
    );
    let w = r.width() / draws.len() as f32;
    for (i, d) in draws.iter().enumerate() {
        let tile = rect(x + i as f32 * w + 2., y + 154., w - 4., 188.);
        let click = hit(ui, tile, ("river", d.card));
        click.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!("River {}, {}", d.name, d.frequency),
            )
        });
        ui.painter().rect_filled(tile, 9, WELL);
        if click.hovered() || click.has_focus() {
            outline(ui, tile, 9, MINT);
        }
        let cx = tile.center().x;
        card(ui, rect(cx - 28., tile.top() + 11., 56., 77.), d.card);
        for (dy, text, col) in [(110., d.name.as_str(), TEXT), (134., &d.frequency, MINT)] {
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
            format_args!("Weight {}", d.weight),
            FontId::proportional(13.),
            MUTED,
        );
        if click.clicked() || key(ui, NUMBERS[i]) {
            return Some(i);
        }
    }
    paragraph(
        ui,
        r.with_min_y(r.bottom() - 80.),
        "Weights set the starting mix. A blocked card rules out that deal. Go back after the draw to try another river.",
        BLUE,
    );
    label(
        ui,
        pos2(x, r.bottom() - 9.),
        "Press 1–5 to deal a card from left to right.",
        14.,
        MUTED,
    );
    None
}

fn guide(ui: &Ui, r: Rect) {
    heading(ui, r.min + vec2(0., 16.), "How this hand works", 22., TEXT);
    for (i,(title,text)) in [
        ("One selected game","Three seats start with 10, 16 and 22 chips. Blinds are 1 and 2. There is no ante or rake. One fixed flop and turn lead to five weighted rivers. This selection affects play from the blinds."),
        ("Limited bets","Limp or raise to 4 before the flop. Each later street allows one bet of 2. Check around to see the next card."),
        ("Reading the actions","Frequency is the average strategy. EV is the net change from the initial stack if you take that action and resume average play. Hand + line is the chance of reaching this spot with that hand."),
        ("Changing hands","Hand choices inspect one player’s range. They do not reveal an opponent’s cards. River odds and final payouts average over deals consistent with the whole line.")
    ].into_iter().enumerate(){
        let y=r.top()+62.+i as f32*103.;
        heading(ui,pos2(r.left(),y),title,16.,MINT);
        paragraph(ui,r.with_min_y(y+15.),text,TEXT);
    }
}
