//! Follow an illustrated hand from the preflop grid onto one concrete flop.
pub(super) mod cards;
mod walk;
use super::*;
use cards::Edit;
pub(super) use cards::Editor;
use chart::{rate, signed};
use late::{Runouts, flop::Price};
use wsolver::table::streets::Node;

const SHORT: [&str; 3] = ["BTN", "SB", "BB"];

pub(super) struct Play {
    seat: usize,
    node: usize,
    cards: Arc<Runouts>,
    chosen: Option<usize>,
    prior: f64,
    own: f64,
    price: Price,
}

fn example(hand: [u8; 2]) -> [u8; 3] {
    // Prefer A hearts, 7 diamonds, 2 clubs. Keep the ranks if blocked.
    [50, 21, 0].map(|mut c| {
        while hand.contains(&c) {
            c = c / 4 * 4 + (c + 1) % 4;
        }
        c
    })
}

impl Study {
    pub fn start_flop(&mut self, node: usize) {
        let last = self.current().seat + 3;
        let next = self.policy.tree().node(node).unwrap();
        let shown = chart::hand(self.selected);
        let (seat, hand) = if next.live_mask() & (1 << last) != 0 {
            (last, shown)
        } else {
            // Start a separate example. The folded hand is unknown again.
            let suited = (0..4)
                .map(|s| [40 + s, 36 + s])
                .find(|pair| pair.iter().all(|c| !shown.contains(c)))
                .unwrap();
            (next.actor().unwrap(), suited)
        };
        self.apply_cards(node, seat, hand, example(hand));
    }

    fn apply_cards(&mut self, node: usize, seat: usize, hand: [u8; 2], flop: [u8; 3]) {
        let policy = self.policy.clone();
        self.past.clear();
        self.flop = Screen::launch(move |flag| {
            let cards = Runouts::new(hand, flop, 4, flag)?.ok_or("Stopped.")?;
            Play::priced(&policy, node, seat, Arc::new(cards), flag)
        });
    }

    pub fn show_flop(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        r: Rect,
        gap: f32,
        focus: &mut bool,
    ) -> bool {
        if let Some(edit) = &mut self.editor {
            let node = edit.node;
            if let Some(change) = edit.show(ui, row, r, self.policy.tree().node(node).unwrap()) {
                let seat = edit.seat;
                self.editor = None;
                if let Edit::Start([h, k, a, b, c]) = change {
                    self.apply_cards(node, seat, [h, k], [a, b, c]);
                }
                *focus = true;
                ui.ctx().request_discard("Finish editing flop cards");
            }
            return false;
        }
        if self.flop.running(
            ui,
            row,
            r,
            "Counting shared runouts…",
            "Using both opponents’ cards, even when one folded",
        ) {
            *focus = true;
            return false;
        }
        let back = "Back to chart";
        if *focus && can_focus(ui) {
            *focus = false;
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(back)));
        }
        if button(ui, row.with_min_x(row.right() - 140.), back, None) {
            return true;
        }
        let stepped =
            !self.past.is_empty() || matches!(&self.flop,Screen::Ready(v) if v.chosen.is_some());
        let esc = can_focus(ui) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if stepped
            && (button(
                ui,
                rect(row.right() - 267., row.top(), 119., row.height()),
                "Step back",
                None,
            ) || esc)
        {
            self.back_flop(false);
            *focus = true;
            ui.ctx().request_discard("Previous flop decision");
            return false;
        }
        if esc {
            return true;
        }
        heading(ui, row.left_center(), "Your flop", 19., TEXT);
        let Screen::Ready(view) = &self.flop else {
            panel(ui, r);
            if let Screen::Error(e) = &self.flop {
                paragraph(ui, r.shrink(26.), e, GOLD);
            }
            return false;
        };
        let spot = self.current();
        let trail = if stepped {
            self.past
                .iter()
                .chain(std::iter::once(&**view))
                .filter_map(|x| x.trace(&self.policy))
                .collect::<Vec<_>>()
                .join("  ›  ")
        } else {
            let action = spot
                .moves
                .iter()
                .find(|m| m.next == Some(view.node))
                .unwrap();
            format!(
                "{}  ›  {} {}",
                spot.line,
                SHORT[spot.seat],
                action.text.to_lowercase()
            )
        };
        label(ui, row.left_center() + vec2(124., 0.), &trail, 15., MUTED);
        readout(ui, row, "flop history", || trail.clone());
        let left = r.with_max_x(r.left() + r.width() * 0.46);
        let detail = r.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, detail);
        let node = self.policy.tree().node(view.node).unwrap();
        let b = detail.shrink(21.);
        let start = self.past.first().unwrap_or(view);
        let origin = self.policy.tree().node(start.node).unwrap();
        let from = if origin.live_mask() & (1 << (spot.seat + 3)) == 0 {
            spot.seat + 3
        } else {
            view.seat
        };
        if let Some(i) = view.chosen {
            let end = node.choices().nth(i).unwrap().1;
            view.table(ui, left.shrink(18.), end, from);
            if view.finish(ui, b, end, i) {
                self.back_flop(true);
                *focus = true;
                ui.ctx().request_discard("Replay the flop");
                return false;
            }
        } else {
            view.table(ui, left.shrink(18.), node, from);
            if let Some(i) = view.choices(ui, b, node) {
                self.follow(i);
                *focus = true;
                ui.ctx().request_discard("See the next flop move");
                return false;
            }
        }
        if button(
            ui,
            rect(left.right() - 151., left.top() + 29., 123., 36.),
            "Change cards",
            None,
        ) {
            self.editor = Some(Editor::new(start));
            ui.ctx().request_discard("Choose player and cards");
        }
        false
    }
}

impl Play {
    fn table(&self, ui: &Ui, r: Rect, n: Node, from: usize) {
        let p = ui.painter();
        let who = SEATS[self.seat - 3];
        let pot = format!("Pot {} bb", n.committed().iter().sum::<u32>() as f64 / 4.);
        let felt = r.with_max_y(r.top() + r.height() * 0.49);
        p.rect_filled(felt, 16, rgb(20, 65, 63));
        outline(ui, felt, 16, rgb(57, 110, 103));
        p.text(
            felt.center_top() + vec2(0., 29.),
            Align2::CENTER_CENTER,
            &pot,
            bold(19.),
            TEXT,
        );
        let h = (felt.height() - 128.).clamp(80., 123.);
        let w = h * 0.72;
        let mut x = felt.center().x - 1.5 * w - 9.;
        for c in self.cards.flop() {
            card(ui, rect(x, felt.center().y - 0.5 * h - 11., w, h), c);
            x += w + 9.;
        }
        let mut spoken = format!("Flop {}. {pot}. ", card_names(&self.cards.flop()));
        let step = (felt.width() - 28.) / 3.;
        for seat in 3..6 {
            let x = felt.left() + 14. + step * (seat - 3) as f32;
            let b = rect(x + 3., felt.bottom() - 60., step - 6., 46.);
            let active = n.live_mask() & (1 << seat) != 0;
            let color = if seat == self.seat {
                MINT
            } else if active {
                TEXT
            } else {
                MUTED
            };
            if seat == self.seat {
                p.rect_filled(b, 8, rgb(12, 45, 47));
                outline(ui, b, 8, MINT);
            }
            let name = format!(
                "{}{}",
                SHORT[seat - 3],
                if seat == self.seat { " · You" } else { "" }
            );
            let status = if active {
                format!("{} bb in", n.committed()[seat] as f64 / 4.)
            } else {
                "Folded".into()
            };
            p.text(
                b.center() - vec2(0., 9.),
                Align2::CENTER_CENTER,
                &name,
                bold(14.),
                color,
            );
            p.text(
                b.center() + vec2(0., 10.),
                Align2::CENTER_CENTER,
                &status,
                FontId::proportional(13.),
                color,
            );
            spoken += &format!("{name} {status}. ");
        }
        let a = r.with_min_y(felt.bottom() + 22.);
        for (i, c) in self.cards.hand().into_iter().enumerate() {
            card(ui, rect(a.left() + 60. * i as f32, a.top(), 54., 75.), c);
        }
        let equity = if let Some(i) = self.chosen {
            format!(
                "{} bb net",
                signed(self.price.moves[i].after.unwrap().ticks)
            )
        } else {
            format!("{} showdown share", rate(self.price.equity))
        };
        let title = format!("You · {who}");
        heading(ui, a.min + vec2(132., 19.), &title, 20., TEXT);
        label(ui, a.min + vec2(132., 51.), &equity, 16., MINT);
        let note = if self.chosen.is_some() {
            "Use Step back to try another move from the same decision.".to_string()
        } else if self.seat != from {
            format!(
                "{} folded. New example hand in the {}. The folded cards are unknown.",
                SEATS[from - 3],
                who.to_lowercase()
            )
        } else {
            format!(
                "With these cards the model takes your earlier actions {} of the time.",
                rate(self.own)
            )
        };
        let rare = self.chosen.is_none() && self.seat == from && self.own < 0.01;
        paragraph(
            ui,
            a.with_min_y(a.top() + 94.),
            &note,
            if rare { GOLD } else { TEXT },
        );
        let why = if self.chosen.is_some() {
            "The table shows all chips put in before any uncalled chips are returned."
        } else {
            "Showdown share counts every turn and river against the hands still in. Ties split the pot. This ignores future bets and folds."
        };
        paragraph(ui, a.with_min_y(a.bottom() - 64.), why, MUTED);
        readout(ui, r, "flop cards", || {
            format!(
                "{spoken} {title}. {}. {equity}. {note} {why}",
                card_names(&self.cards.hand())
            )
        });
    }

    fn choices(&self, ui: &Ui, r: Rect, n: Node) -> Option<usize> {
        let mut next = None;
        let actor = n.actor().unwrap();
        let ours = actor == self.seat;
        let title = if ours {
            "Your move".into()
        } else {
            format!("{} to act", SEATS[actor - 3])
        };
        let explain = if ours {
            "Compare the same opposing hands for each move."
        } else {
            "Their move changes the hands you’re likely to face."
        };
        heading(ui, r.min + vec2(0., 14.), &title, 22., TEXT);
        label(ui, r.min + vec2(0., 48.), explain, 15., MUTED);
        let pos = r.min + vec2(12., 89.);
        for (x, head) in [
            (0., "Move"),
            (r.width() * 0.46, "Frequency"),
            (r.width() - 116., "Your net"),
        ] {
            heading(ui, pos + vec2(x, 0.), head, 14., MUTED);
        }
        let mut spoken = format!("{title}. {explain} ");
        let mut shift = 0_f64;
        for (i, m) in self.price.moves.iter().enumerate() {
            let b = rect(r.left(), r.top() + 109. + i as f32 * 72., r.width(), 62.);
            let (name, color) = walk::caption(m.action, n);
            let freq = rate(m.frequency);
            let value = m.after.map_or_else(
                || "—".into(),
                |a| {
                    shift = shift.max((a.high - a.ticks).max(a.ticks - a.low) / 4.);
                    format!("{} bb", signed(a.ticks))
                },
            );
            let resp = hit(ui, b, ("flop move", self.node, i));
            let hot = resp.hovered() || resp.has_focus();
            if m.after.is_some() && (resp.clicked() || walk::action_key(ui, i)) {
                next = Some(i);
            }
            let access = format!("{} {name}. {freq}. Your net {value}.", i + 1);
            resp.widget_info(|| {
                WidgetInfo::labeled(Role::Button, resp.enabled() && m.after.is_some(), &access)
            });
            ui.painter()
                .rect_filled(b, 10, if hot { rgb(43, 57, 77) } else { WELL });
            if hot {
                outline(ui, b, 10, TEXT);
            }
            let key = rect(b.left() + 10., b.center().y - 16., 25., 24.);
            ui.painter().rect_filled(key, 5, LINE);
            ui.painter()
                .text(key.center(), Align2::CENTER_CENTER, i + 1, bold(14.), TEXT);
            let y = b.center().y - 4.;
            heading(ui, pos2(b.left() + 46., y), &name, 18., color);
            heading(
                ui,
                pos2(b.left() + 12. + b.width() * 0.46, y),
                &freq,
                17.,
                TEXT,
            );
            right(ui, pos2(b.right() - 14., y), &value, 17., TEXT);
            let track = rect(b.left() + 12., b.bottom() - 11., b.width() - 24., 4.);
            ui.painter().rect_filled(track, 2, LINE);
            ui.painter().rect_filled(
                track.with_max_x(track.left() + track.width() * m.frequency as f32),
                2,
                color,
            );
            spoken += &format!("{name} {freq}, your net {value}. ");
        }
        let moves = &self.price.moves;
        let summary = match (ours, moves[0].after, moves[1].after) {
            (true, Some(a), Some(b)) if (a.ticks - b.ticks).abs() < 0.0002 => {
                "The difference is below 0.0001 bb.".into()
            }
            (true, Some(a), Some(b)) => format!(
                "The two values differ by {:.4} bb.",
                (a.ticks - b.ticks).abs() / 4.
            ),
            _ => format!("Your average here is {} bb.", signed(self.price.net.ticks)),
        };
        heading(ui, r.min + vec2(0., 269.), &summary, 17., TEXT);
        let (note, color) = if self.prior > 0. || self.price.actor_fallback > 0. {
            ("Some earlier or current moves lack training data. Use these numbers to explore only.".into(), GOLD)
        } else if shift > 0. {
            (
                format!(
                    "Untrained later moves could shift a price by up to {:.3} bb.",
                    (shift * 1000.).ceil() / 1000.
                ),
                GOLD,
            )
        } else if !ours {
            ("The net beside each action is yours. Pick one to explore what happens when they make that move.".into(),MUTED)
        } else {
            ("Prices count every runout here. Frequencies group similar hands and boards, so the most common move can earn less on this flop.".into(), MUTED)
        };
        paragraph(ui, r.with_min_y(r.top() + 296.), &note, color);
        let limits = "Net counts all chips from before the blinds. The model allows a half-pot bet on the flop. Turn and river check through.";
        paragraph(ui, r.with_min_y(r.bottom() - 65.), limits, MUTED);
        readout(ui, r, "flop prices", || {
            format!("{spoken}{summary} {note} {limits}")
        });
        next
    }
}
