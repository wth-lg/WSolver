use super::super::result::rate;
use super::{FULL, Walk, bb, id, key, verb, wager};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::Action;

pub(super) fn public(
    ui: &mut Ui,
    area: Rect,
    plan: &wsolver::table::turn::Plan,
    path: &[super::Step],
    board: &[u8],
    hint: &str,
) -> Rect {
    let here = path.last().unwrap();
    let chips = plan.chips();
    let node = plan.tree().node(here.id).unwrap();
    let seats = plan.runouts().chance().seats();
    let pot = chips.pot + node.committed().iter().sum::<u32>();
    let mid = area.left() + area.width() * 0.435;
    let a = area.with_max_x(mid - 7.);
    let b = area.with_min_x(mid + 7.);
    panel(ui, a);
    panel(ui, b);
    let a = a.shrink(19.);
    let b = b.shrink(21.);
    let felt = a.with_max_y(a.top() + (a.height() * 0.36).min(214.));
    ui.painter().rect_filled(felt, 10, rgb(14, 56, 60));
    let total = format!("{} bb in the pot", bb(pot));
    heading(ui, felt.min + vec2(15., 23.), &total, 18., TEXT);
    let w = ((felt.width() - 54.) / 5.).min((felt.height() - 59.) * 0.72);
    let x = felt.center().x - (5. * w + 28.) / 2.;
    for i in 0..5 {
        let r = rect(x + (w + 7.) * i as f32, felt.top() + 45., w, w / 0.72);
        if let Some(&c) = board.get(i) {
            card(ui, r, c)
        } else {
            outline(ui, r, 6, rgb(69, 126, 126));
        }
    }
    readout(ui, felt, "follow board", || {
        format!("{total}. Board {}.", card_names(board))
    });
    let y = felt.bottom() + 32.;
    for (s, seat) in seats.into_iter().enumerate() {
        let r = rect(a.left(), y - 14. + s as f32 * 29., a.width(), 28.);
        let money = format!("{} bb left", bb(chips.left[s] - node.committed()[s]));
        let name = FULL[seat];
        let ink = if node.actor() == Some(s) { MINT } else { TEXT };
        heading(ui, r.left_center(), name, 16., ink);
        right(ui, r.right_center(), &money, 16., ink);
        readout(ui, r, ("follow stack", s), || format!("{name}. {money}."));
    }
    let line = y + 59.;
    ui.painter().hline(a.x_range(), line, Stroke::new(1., LINE));
    let r = a.with_min_y(line + 10.);
    if path.len() == 1 {
        paragraph(ui, r, hint, MUTED);
        readout(ui, r, "follow keys", || hint.into());
    }
    for (i, item) in path.iter().skip(1).enumerate() {
        let rr = rect(r.left(), r.top() + i as f32 * 25., r.width(), 25.);
        let text = format!("{}   {}", i + 1, item.event);
        label(
            ui,
            rr.left_center(),
            &text,
            15.,
            if i + 2 == path.len() { TEXT } else { MUTED },
        );
        readout(ui, rr, ("follow move", i), || text.clone());
    }
    b
}

impl Walk {
    pub(super) fn table(&self, ui: &mut Ui, row: Rect, area: Rect) -> Option<usize> {
        let plan = self.solution.plan();
        let here = self.path.last().unwrap();
        let node = plan.tree().node(here.id).unwrap();
        let chips = plan.chips();
        let seats = plan.runouts().chance().seats();
        let pot = chips.pot + node.committed().iter().sum::<u32>();
        let board = here.board(self.board);
        let street = if here.river.is_some() {
            "River"
        } else {
            "Turn"
        };
        let title = format!("{street}   ·   Follow bets");
        heading(ui, row.left_center(), &title, 19., TEXT);
        readout(
            ui,
            row.with_max_x(row.left() + 215.),
            "follow street",
            || title.clone(),
        );
        let hint =
            "Choose either action to see the reply. Press 1 or 2 to play, or use the buttons.";
        let b = public(ui, area, plan, &self.path, &board, hint);
        let pt = |y| b.min + vec2(0., y);
        let Some((d, pair)) = &here.prices else {
            let (heading_text, caption) = if node.live_mask().count_ones() == 1 {
                let seat = seats[node.live_mask().trailing_zeros() as usize];
                (
                    format!("{} wins", FULL[seat]),
                    format!("{} bb returned, including the uncalled bet.", bb(pot)),
                )
            } else if node.actor().is_none() {
                (
                    "Showdown".to_string(),
                    "Both players are still in. The winner depends on the actual private cards."
                        .to_string(),
                )
            } else {
                (
                    "Ready for the river".to_string(),
                    "The turn is complete. The calculation includes every possible river."
                        .to_string(),
                )
            };
            heading(ui, pt(22.), &heading_text, 23., TEXT);
            paragraph(ui, b.with_min_y(pt(55.).y), &caption, MUTED);
            readout(ui, b.with_max_y(pt(117.).y), "end of street", || {
                format!("{heading_text}. {caption}")
            });
            return None;
        };
        let hand = d.hand(id(*pair)).unwrap();
        let current = node.actor().unwrap();
        let paid = chips.paid[current];
        let cols = d.mix();
        let top = format!("{} to act", FULL[d.seat]);
        heading(ui, pt(15.), &top, 22., TEXT);
        let freq = if self.path.len() == 1 {
            "100%".into()
        } else {
            rate(d.reach)
        };
        right(
            ui,
            b.right_top() + vec2(0., 15.),
            format!("Line   {freq}"),
            14.,
            MUTED,
        );
        for (i, &c) in pair.iter().enumerate() {
            card(ui, rect(b.left() + 58. * i as f32, pt(45.).y, 51., 71.), c);
        }
        let own = if hand.reach == 0. {
            "Example off this path"
        } else {
            "This player’s example"
        };
        heading(
            ui,
            pt(63.) + vec2(130., 0.),
            own,
            17.,
            if hand.reach == 0. { GOLD } else { TEXT },
        );
        let note = "Other seats’ examples stay out of view.";
        label(ui, pt(95.) + vec2(130., 0.), note, 14., MUTED);
        readout(ui, b.with_max_y(pt(123.).y), "active player", || {
            format!(
                "{top}. This line appears {freq} of the time. {own}. {}. {note}",
                card_names(pair)
            )
        });
        let cost = wager(node);
        let bubble = if hand.offers[0].action == Action::Fold {
            format!(
                "{} bb to call   ·   {} bb after calling",
                bb(cost),
                bb(pot + cost)
            )
        } else {
            format!(
                "Free to check   ·   {} bb already paid",
                bb(paid + node.committed()[current])
            )
        };
        heading(ui, pt(147.), &bubble, 16., TEXT);
        readout(
            ui,
            b.with_min_y(pt(131.).y).with_max_y(pt(162.).y),
            "call price",
            || bubble.clone(),
        );
        let y = b.top() + 176.;
        let w = (b.width() + 10.) / 2.;
        let height = (b.bottom() - y - 78.).min(233.);
        for (i, offer) in hand.offers.iter().enumerate() {
            let r = rect(b.left() + i as f32 * w, y, w - 10., height);
            ui.painter().rect_filled(r, 10, WELL);
            let label_text = verb(offer.action, cost);
            let hue = match offer.action {
                Action::Fold => BLUE,
                Action::RaiseTo(_) => GOLD,
                _ => MINT,
            };
            let pct = rate(offer.frequency);
            let avg = cols.as_ref().map_or("No range".to_string(), |c| {
                format!("Range   {}", rate(c[i].1))
            });
            let price = format!("{:+.4} bb", (offer.played - f64::from(paid)) / 2.);
            heading(ui, r.min + vec2(13., 25.), &pct, 22., hue);
            label(ui, r.min + vec2(13., 56.), &price, 17., TEXT);
            label(ui, r.min + vec2(13., 86.), &avg, 15., MUTED);
            readout(ui, r.with_max_y(r.top() + 99.), ("action price", i), || {
                format!("{}. {label_text}. Hand {pct}. Net {price}. {avg}.", i + 1)
            });
            let cta = r.shrink(10.).with_min_y(r.bottom() - 53.);
            if button(ui, cta, &label_text, Some(hue)) || key(ui, [Key::Num1, Key::Num2][i]) {
                return Some(i);
            }
        }
        let tip = if hand.reach == 0. {
            "This hand never reaches this decision. Its prices are hypothetical."
        } else {
            "The first percentage is for this hand. Range includes every hand that reaches this choice. Net values include all earlier payments."
        };
        let foot = b.with_min_y(b.bottom() - 64.);
        paragraph(ui, foot, tip, MUTED);
        readout(ui, foot, "how to follow", || tip.into());
        None
    }
}
