//! Two views of the same decision. Browsing changes only the selected hand.
use super::*;
use wsolver::navigation::Kind;

pub(super) fn controls(
    ui: &Ui,
    r: Rect,
    table: &mut bool,
    selected: &mut usize,
    count: usize,
    board: Option<&[Card]>,
) {
    let p = ui.painter();
    let bar = rect(r.left(), r.top(), 132., 32.);
    p.rect_filled(bar, 9, WELL);
    for (name, show, x) in [("Table", true, 2.), ("Grid", false, 67.)] {
        let slot = rect(bar.left() + x, bar.top() + 2., 63., 28.);
        let response = hit(ui, slot, ("study view", name));
        if response.clicked() && *table != show {
            *table = show;
            ui.ctx().request_discard("Change Study view");
        }
        let active = *table == show;
        response.widget_info(|| WidgetInfo::selected(Role::Tab, true, active, name));
        if active {
            p.rect_filled(slot, 7, MINT);
        }
        if response.has_focus() || response.hovered() {
            outline(ui, slot.expand(1.), 8, TEXT);
        }
        p.text(
            slot.center(),
            Align2::CENTER_CENTER,
            name,
            bold(14.),
            if active { INK } else { TEXT },
        );
    }
    let span = (r.width() - if board.is_some() { 410. } else { 220. }).min(272.);
    if !*table && let Some(cards) = board {
        space::board(
            ui,
            r.with_min_x(r.left() + 220.).with_max_x(r.right() - span),
            cards,
        );
    }
    if count == 1 {
        return;
    }
    let compact = span < 238.;
    let back = if compact { "Prev" } else { "Previous" };
    let prev = rect(
        r.right() - span,
        bar.top(),
        if compact { 48. } else { 78. },
        32.,
    );
    let next = rect(r.right() - 48., bar.top(), 48., 32.);
    for (area, name, offset) in [(prev, back, count - 1), (next, "Next", 1)] {
        let response = hit(ui, area, ("browse", name == "Next"));
        response.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name} hand")));
        p.rect_filled(area, 8, rgb(34, 44, 60));
        outline(
            ui,
            area,
            8,
            if response.has_focus() || response.hovered() {
                MINT
            } else {
                LINE
            },
        );
        p.text(area.center(), Align2::CENTER_CENTER, name, bold(14.), TEXT);
        if response.clicked() {
            *selected = (*selected + offset) % count;
        }
    }
    let text = if compact {
        format!("{} / {count}", *selected + 1)
    } else {
        format!("Hand {} of {count}", *selected + 1)
    };
    let font = fit(ui, &text, 14., next.left() - prev.right() - 8.);
    p.text(
        prev.right_center().lerp(next.left_center(), 0.5),
        Align2::CENTER_CENTER,
        text,
        font,
        MUTED,
    );
}

// Only the public line and the player's own cards belong in an unanswered question.
pub(super) fn situation(board: &[Card], node: &Decision, cards: &[Card]) -> String {
    let street = ["Flop", "Turn", "River"][board.len() - 3];
    let mut line = format!("{street}. Amounts in big blinds.");
    for (_, step) in &node.path {
        line.push_str(&format!(" {step}."));
    }
    let price = node
        .actions
        .iter()
        .find(|a| a.kind == Kind::Call)
        .map_or_else(
            || "Free to check".to_owned(),
            |a| format!("{} big blinds to call", display_chips(a.amount)),
        );
    format!(
        "{line} The board shows {}. You hold {}. {}. Pot now {} big blinds. {} behind. {price}.",
        card_names(board),
        card_names(cards),
        node.position,
        display_chips(node.pot),
        display_chips(node.behind)
    )
}

pub(super) fn hand_readout(ui: &Ui, area: Rect, session: &Session) {
    let study = &session.study;
    let node = session.current();
    let hand = &node.hands[session.selected];
    if !session.show_table {
        readout(ui, area, "decision", || {
            situation(&study.board, node, &hand.cards)
        });
    }
    readout(ui, area, "hand strategy", || {
        let mut summary = format!(
            "{}. Exact hand, {}. Deal share here {}. ",
            chooser::name(hand.cell()),
            card_names(&hand.cards),
            grid::percent(hand.deal_share)
        );
        if !practice::on_target(study) {
            summary.push_str("Target missed. Provisional values. ");
        }
        summary.push_str("How often the solver plays each move with this hand.");
        for (i, &f) in hand.frequency.iter().enumerate() {
            let name = path::action_label(node, i).0;
            summary.push_str(&format!(
                " {name}, {}. EV {} big blinds.",
                reach(f),
                ev_text(hand.ev[i])
            ));
        }
        summary
    });
}

pub(super) fn draw(ui: &Ui, r: Rect, session: &Session) {
    let study = &session.study;
    let node = session.current();
    let tree = study.solved.tree();
    let native = &tree.decisions()[session.node];
    // A native call matches the opponent's total on this street. The display
    // action only gives the extra cost and would overstate their stack after a raise.
    let committed = native
        .choices
        .iter()
        .find(|c| c.action.kind == Kind::Call)
        .map_or(0., |c| c.action.amount);
    let opponent = tree.spot().stack - committed;
    let p = ui.painter();
    let center = r.center();
    let h = r.height().min(520.).min(r.width() * 1.08);
    let w = r.width().min(h * 1.85);
    let scale = (h / 340.).clamp(0.52, 1.25);
    let table = Rect::from_center_size(center, vec2(w, h));
    let felt = table
        .with_min_y(table.top() + 31. * scale)
        .with_max_y(table.bottom() - 40. * scale);
    let radius = ((felt.height() * 0.48) as u8).max(18);
    p.rect_filled(felt.translate(vec2(0., 4.)), radius, BG);
    p.rect_filled(felt, radius, rgb(30, 54, 64));
    outline(ui, felt, radius, rgb(59, 87, 98));
    p.rect_filled(felt.shrink(10.), radius - 10, rgb(17, 75, 72));
    outline(ui, felt.shrink(10.), radius - 10, rgb(10, 39, 46));
    outline(ui, felt.shrink(18.), radius - 18, rgb(48, 108, 99));

    let height = (84. * scale).min(w / 4.6);
    let step = height * 0.82;
    for (i, &c) in study.board.iter().enumerate() {
        let x = (i as f32 - (study.board.len() - 1) as f32 / 2.) * step;
        let slot = Rect::from_center_size(
            center + vec2(x, (15. * scale).max(12.)),
            vec2(height * 0.72, height),
        );
        card(ui, slot, c);
    }
    let price = center - vec2(0., 70. * scale);
    let mut title = format!("Pot now {} bb", display_chips(node.pot));
    let hand = &node.hands[session.selected];
    readout(ui, table, "study cards", || {
        situation(&study.board, node, &hand.cards)
    });
    if let Some(call) = explain::call_price(study, session.node) {
        let total = display_chips(node.pot + call.cost);
        title.push_str(&format!("  ·  After a call {total} bb"));
        let cue = if call.ends_betting {
            format!(
                "Break even with {} of the pot · Splits count",
                reach(call.share)
            )
        } else {
            "Later bets can change the value of calling.".into()
        };
        p.text(
            price + vec2(0., 18.),
            Align2::CENTER_CENTER,
            &cue,
            fit(ui, &cue, 14., w - 46.),
            MINT,
        );
        readout(
            ui,
            Rect::from_center_size(price, vec2(w, 56.)),
            "call price",
            || format!("After a call {total} big blinds. {cue}"),
        );
        pot(ui, price - vec2(0., 10.), title, w);
    } else {
        pot(ui, price, title, w);
    }
    let frequency = "Frequency shows how often a move is played.";
    p.text(
        center + vec2(0., 70. * scale),
        Align2::CENTER_CENTER,
        frequency,
        FontId::proportional(14.),
        TEXT,
    );
    hand_readout(ui, table, session);
    let names = ["Out of position", "In position"];
    seat(
        ui,
        table.center_top() + vec2(0., (31. * scale).max(22.)),
        scale,
        names[1 - native.player],
        opponent,
        None,
    );
    seat(
        ui,
        table.center_bottom() - vec2(0., 44. * scale),
        scale,
        node.position,
        node.behind,
        Some(node.hands[session.selected].cards),
    );
}

pub(in crate::desktop) fn pot(ui: &Ui, center: Pos2, name: String, width: f32) {
    let p = ui.painter();
    let font = fit(ui, &name, 17., width - 132.);
    let chips = font.size >= 14.;
    let (font, padding) = if chips {
        (font, 74.)
    } else {
        (fit(ui, &name, 17., width - 76.), 32.)
    };
    let text = p.layout_no_wrap(name, font, TEXT);
    let bar = Rect::from_center_size(center, vec2(text.size().x + padding, 32.));
    p.rect_filled(bar, 16, rgb(10, 49, 51));
    p.galley(
        bar.right_center() - vec2(text.size().x + 16., text.size().y * 0.5),
        text,
        TEXT,
    );
    if !chips {
        return;
    }
    for (x, count, color) in [(22., 3, GOLD), (35., 2, CORAL)] {
        for i in 0..count {
            let c = bar.left_center() + vec2(x, 5. - i as f32 * 4.);
            p.add(Shape::ellipse_filled(c + vec2(0., 2.), vec2(9., 5.), INK));
            p.add(Shape::ellipse_filled(c, vec2(9., 5.), color));
            p.add(Shape::ellipse_stroke(c, vec2(6., 3.), Stroke::new(1., INK)));
        }
    }
}

fn seat(ui: &Ui, center: Pos2, scale: f32, position: &str, behind: f32, cards: Option<[Card; 2]>) {
    let p = ui.painter();
    let (who, ink, height) = if cards.is_some() {
        ("You", MINT, 84.)
    } else {
        ("Opponent", TEXT, 54.)
    };
    let h = height * scale;
    let step = h * 0.78;
    let area = Rect::from_center_size(center, vec2(step * 2. + 228., (h - 6.).max(42.)));
    p.rect_filled(
        area.translate(vec2(0., 3.)),
        13,
        Color32::from_black_alpha(55),
    );
    p.rect_filled(area, 13, WELL);
    outline(
        ui,
        area,
        13,
        if cards.is_some() {
            MINT
        } else {
            rgb(76, 98, 116)
        },
    );
    let offset = (area.height() * 0.21).min(11.5);
    let label = area.left_center() + vec2(2. * step + 26., -offset);
    heading(ui, label, format!("{who} · {position}"), 15., ink);
    let stack = format!("{} bb behind", display_chips(behind));
    p.text(
        label + vec2(0., 2. * offset),
        Align2::LEFT_CENTER,
        &stack,
        fit(ui, &stack, 15., 185.),
        TEXT,
    );
    for i in 0..2 {
        let at = area.left_center() + vec2(12. + (i as f32 + 0.5) * step, 0.);
        let slot = Rect::from_center_size(at, vec2(h * 0.7, h));
        if let Some(hand) = cards {
            card(ui, slot, hand[i]);
        } else {
            p.rect_filled(slot, 5, rgb(191, 210, 230));
            p.rect_filled(slot.shrink(2.), 4, rgb(36, 67, 104));
            outline(ui, slot.shrink(5.), 3, rgb(86, 123, 166));
            let d = h * 0.11;
            p.add(Shape::convex_polygon(
                vec![
                    at - vec2(d, 0.),
                    at - vec2(0., d * 1.4),
                    at + vec2(d, 0.),
                    at + vec2(0., d * 1.4),
                ],
                rgb(103, 153, 200),
                Stroke::NONE,
            ));
        }
    }
}
