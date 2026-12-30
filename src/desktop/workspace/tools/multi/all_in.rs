mod pair;
use super::*;
use chop_solver::cards::{Card, parse_card};
pub(super) use pair::Pair;

#[derive(Clone, Copy)]
pub(super) enum Exit {
    Back,
    Explore(usize, [Card; 2]),
    Flop,
    Turn,
}

impl Exit {
    pub(super) fn load(self) -> Option<Study> {
        let text = match self {
            Self::Back | Self::Explore(..) => return None,
            Self::Flop => include_str!("../../../../../examples/three-study-all-in-flop.json"),
            Self::Turn => include_str!("../../../../../examples/three-study-all-in-turn.json"),
        };
        Some(from_json(text.as_bytes()).expect("bundled all-in exercise"))
    }
}

fn deal(ui: &Ui, area: Rect, cards: &[Card], height: f32) {
    let stride = height * 0.72 + 6.;
    let x = area.center().x - (stride * cards.len() as f32 - 6.) * 0.5;
    let y = area.center().y - height * 0.5;
    for (i, &c) in cards.iter().enumerate() {
        card(ui, rect(x + i as f32 * stride, y, stride - 6., height), c);
    }
}

pub(super) fn show(ui: &Ui, body: Rect, gap: f32, pair: &mut Pair) -> Option<Exit> {
    pair.poll(ui);
    let back = rect(body.right() - 145., body.top() + 18., 145., 36.);
    let hero = ["Kh", "Jd"].map(|v| parse_card(v).unwrap());
    deal(ui, rect(body.left(), body.top(), 104., 74.), &hero, 62.);
    let title = "Would you shove more often with a straight?";
    let note =
        "Seat 1 can check or bet the full 17 bb into 11 bb. The other stacks are 9 bb and 23 bb.";
    let x = body.left() + 119.;
    heading(ui, pos2(x, body.top() + 20.), title, 24., TEXT);
    label(ui, pos2(x, body.top() + 51.), note, 14., MUTED);
    readout(ui, body.with_max_y(body.top() + 74.), "question", || {
        format!("You hold {}. {title} {note}", card_names(&hero))
    });
    if button(ui, back, "Back to setup", None)
        || (ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
    {
        return Some(Exit::Back);
    }

    let cards = parse_board("3h Qc 9d Tc").unwrap();
    let w = (body.width() - gap) * 0.5;
    let h = body.height() - 169.;
    for i in 0..2 {
        let r = rect(body.left() + i as f32 * (w + gap), body.top() + 91., w, h);
        panel(ui, r);
        let r = r.shrink(22.);
        let (street, description, detail, count, open, accent, exit) = if i == 0 {
            (
                "Flop",
                "King high",
                "A ten makes a straight from nine to king.",
                "1,176 final pairs",
                "Open flop",
                BLUE,
                Exit::Flop,
            )
        } else {
            (
                "Turn",
                "King-high straight",
                "A club on the river could complete a flush.",
                "48 possible rivers",
                "Open turn",
                MINT,
                Exit::Turn,
            )
        };
        let board = &cards[..3 + i];
        heading(ui, r.left_top() + vec2(0., 13.), street, 21., TEXT);
        let status = pair.status(i, count);
        right(ui, r.right_top() + vec2(0., 13.), &status, 14., accent);
        let felt = r.with_min_y(r.top() + 42.).with_max_y(r.bottom() - 130.);
        ui.painter().rect_filled(felt, 12, rgb(19, 63, 61));
        outline(ui, felt, 12, rgb(44, 103, 96));
        deal(ui, felt, board, (felt.height() - 32.).clamp(55., 109.));
        let details = if let Some(report) = &pair.reports[i] {
            report.rows(ui, r, hero, i);
            r.with_max_y(felt.bottom())
        } else {
            heading(ui, pos2(r.left(), r.bottom() - 98.), description, 19., TEXT);
            label(ui, pos2(r.left(), r.bottom() - 72.), detail, 14., MUTED);
            r.with_max_y(r.bottom() - 50.)
        };
        readout(ui, details, ("street", i), || {
            format!(
                "{street}. {}. {description}. {detail} {status}.",
                card_names(board)
            )
        });
        if !pair.running() {
            let mut setup = r.with_min_y(r.bottom() - 42.);
            let ready = pair.reports[i].is_some();
            if ready {
                let view = setup.with_min_x(setup.center().x + 5.);
                setup.max.x = setup.center().x - 5.;
                if button(
                    ui,
                    view,
                    if i == 0 {
                        "Explore flop"
                    } else {
                        "Explore turn"
                    },
                    Some(accent),
                ) {
                    return Some(Exit::Explore(i, hero));
                }
            }
            if button(ui, setup, open, (!ready).then_some(accent)) {
                return Some(exit);
            }
        }
    }
    pair.controls(ui, body.with_min_y(body.bottom() - 55.), hero);
    None
}
