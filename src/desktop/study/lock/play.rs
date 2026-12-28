//! A private deal belongs to one completed experiment. It never enters Practice history.
use super::*;
use std::hash::{BuildHasher, RandomState};
use wsolver::play::{Grade, Hand as Game, Outcome, Phase as Turn, View};

pub(super) const PLAY: &str = "Play against these rules";
const BACK: &str = "Back to comparison";
const AGAIN: &str = "Deal again";
const SEAT: [&str; 2] = [
    "You act first · Out of position",
    "You act second · In position",
];

#[derive(PartialEq)]
pub(super) enum Page {
    Prepared,
    Playing,
    Returned,
}

pub(super) struct Candidate {
    pub solved: Arc<Solved>,
    pub page: Page,
    scopes: Vec<Scope>,
    hand: Result<Game, &'static str>,
    grades: Vec<(String, Grade)>,
}

fn deal(solved: &Arc<Solved>) -> Result<Game, &'static str> {
    Game::against_locked_opponent(solved.clone(), RandomState::new().hash_one(()))
}

impl Candidate {
    pub fn new(result: Solved, scopes: Vec<Scope>, river: bool) -> Self {
        let solved = Arc::new(result);
        // Prepare the first deal once on the worker. The same check that
        // admits a game supplies the reason when play is unavailable.
        let hand = if !river || solved.tree().spot().locks.len() != scopes.len() {
            Err("Start with an unlocked river Study.")
        } else {
            deal(&solved)
        };
        Self {
            solved,
            page: Page::Prepared,
            scopes,
            hand,
            grades: Vec::new(),
        }
    }

    pub fn offer(&mut self, ui: &Ui, r: Rect, s: f32) {
        let row = r.with_min_y(r.bottom() - 44.);
        let v = match &self.hand {
            Err(reason) => {
                let text = format!("River practice · {reason}");
                note(ui, row, &text, 14. * s, GOLD);
                return;
            }
            Ok(hand) => hand.view(),
        };
        let seat = row
            .with_min_x(row.left() + 272.)
            .with_min_y(row.top() + 12.);
        note(ui, seat, SEAT[v.hero], 15. * s, TEXT);
        let button = row.with_max_x(row.left() + 254.);
        if control(ui, button, PLAY, Some(MINT), s) && !practice::repeating(ui) {
            if self.page == Page::Returned {
                self.redeal();
            }
            self.page = Page::Playing;
            self.advance(ui);
        }
    }

    fn redeal(&mut self) {
        self.hand = deal(&self.solved);
        self.grades.clear();
    }

    fn advance(&mut self, ui: &Ui) {
        if let Ok(hand) = &mut self.hand {
            if hand.view().phase == Turn::Opponent {
                // On failure the game retains the public line and stop reason.
                let _ = hand.advance();
            }
            let focus = if hand.view().phase == Turn::Hero {
                BACK
            } else {
                AGAIN
            };
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(focus)));
        }
        ui.ctx().request_discard("Show the next public state");
    }

    pub fn show(&mut self, ui: &Ui, r: Rect, s: f32) -> bool {
        let button = rect(r.right() - 222., r.top(), 222., 42.);
        if control(ui, button, BACK, None, s) && !practice::repeating(ui) {
            return true;
        }
        let Ok(hand) = &mut self.hand else {
            return true;
        };
        let v = hand.view();
        header(ui, r, v.hero, &self.scopes, s);
        let body = r.with_min_y(r.top() + 83.).with_max_y(r.bottom() - 202.);
        let split = r.left() + r.width() * 0.58;
        let pot = self.solved.tree().spot().pot;
        table(ui, body.with_max_x(split - 10.), &v, s);
        history(ui, body.with_min_x(split + 10.), &v, pot, s);

        let bottom = r.with_min_y(body.bottom() + 20.);
        if v.phase == Turn::Hero {
            if let Some(i) = choice(ui, bottom, &v, s) {
                let c = &v.choices[i];
                let name = study_action(&c.action, i).0;
                let key = c.key.clone();
                match hand.choose(&key) {
                    Ok(grade) => self.grades.push((name, grade)),
                    Err(reason) => self.hand = Err(reason),
                }
                self.advance(ui);
            }
        } else {
            feedback(ui, bottom, &self.grades, v.phase, s);
            let again = rect(r.right() - 181., bottom.top(), 181., 44.);
            if control(ui, again, AGAIN, Some(MINT), s) && !practice::repeating(ui) {
                self.redeal();
                self.advance(ui);
            }
        }
        false
    }
}

fn header(ui: &Ui, r: Rect, hero: usize, scopes: &[Scope], s: f32) {
    let top = r.min + vec2(0., 19.);
    heading(ui, top, "River practice", 24. * s, TEXT);
    let scope = match scopes {
        [Scope::Hand] => "1 hand rule".into(),
        [Scope::Class] => "1 class rule".into(),
        [Scope::Range] => "1 range rule".into(),
        _ => format!("{} rules", scopes.len()),
    };
    let title = format!("What if  ·  {scope}");
    label(ui, top + vec2(190. * s, 0.), &title, 16. * s, MINT);
    ui.ctx().accesskit_node_builder(ui.layer_id().id, |node| {
        node.set_modal();
        node.set_label(format!("River practice. {title}"));
    });
    let text = format!(
        "{}    ·    Your opponent uses the strategy solved with your rules.",
        SEAT[hero]
    );
    let subtitle = rect(r.left(), r.top() + 46., r.width(), 27.);
    note(ui, subtitle, &text, 15. * s, MUTED);
}

fn table(ui: &Ui, r: Rect, v: &View<'_>, s: f32) {
    let p = ui.painter();
    p.rect_filled(r, 18, rgb(16, 57, 62));
    outline(ui, r, 18, rgb(48, 92, 95));
    let mid = r.center();
    let h = r.height() * 0.226;
    let draw = |at: Pos2, cards: &[Card]| {
        for (i, &c) in cards.iter().enumerate() {
            let x = (i as f32 - (cards.len() - 1) as f32 / 2.) * (h * 0.72 + 9.);
            card(
                ui,
                Rect::from_center_size(at + vec2(x, 0.), vec2(h * 0.72, h)),
                c,
            );
        }
    };
    draw(mid, v.board);
    readout(
        ui,
        Rect::from_center_size(mid, vec2(r.width(), h)),
        "board",
        || format!("River board. {}", card_names(v.board)),
    );
    for (seat, who, y) in [
        (1 - v.hero, "Opponent", r.top() + h * 0.77),
        (v.hero, "You", r.bottom() - h * 0.77),
    ] {
        let at = pos2(mid.x, y);
        let name = format!("{who}  ·  {}", ["OOP", "IP"][seat]);
        let stack = format!("{} bb left", display_chips(v.behind[seat]));
        right(ui, at - vec2(h + 12., 0.), &name, 16. * s, TEXT);
        label(ui, at + vec2(h + 12., 0.), &stack, 16. * s, TEXT);
        let cards = if seat == v.hero {
            Some(v.cards)
        } else if let Turn::Showdown { opponent, .. } = v.phase {
            Some(opponent)
        } else {
            None
        };
        if let Some(cards) = cards {
            draw(at, &cards);
        } else {
            for sign in [-1., 1.] {
                let back = Rect::from_center_size(
                    at + vec2(sign * (h * 0.36 + 4.5), 0.),
                    vec2(h * 0.72, h),
                );
                p.rect_filled(back, 7, rgb(39, 65, 99));
                outline(ui, back, 7, rgb(122, 156, 201));
                outline(ui, back.shrink(5.), 4, rgb(79, 111, 156));
            }
        }
        readout(
            ui,
            Rect::from_center_size(at, vec2(r.width(), h)),
            who,
            || {
                format!(
                    "{name}. {stack}. {}",
                    cards.map_or_else(|| "Cards hidden".into(), |c| card_names(&c))
                )
            },
        );
    }
}

fn history(ui: &Ui, r: Rect, v: &View<'_>, pot: f32, s: f32) {
    ui.painter().rect_filled(r, 14, WELL);
    let body = r.shrink(21.);
    let x = body.left();
    let y = body.top();
    let total = format!("Pot   {} bb", display_chips(v.pot));
    heading(ui, pos2(x, y + 13.), &total, 22. * s, TEXT);
    let corner = body.right_top() + vec2(0., 13.);
    right(ui, corner, "River", 15. * s, MUTED);
    // Each public amount is that seat's new street total.
    let mut paid = [0.; 2];
    let mut line = Vec::new();
    for (i, a) in v.history.iter().enumerate() {
        let who = if a.player == v.hero {
            "You"
        } else {
            "Opponent"
        };
        paid[a.player] = a.action.amount;
        let name = move_name(&a.action);
        let at = pos2(x, y + 71. + i as f32 * 41.);
        label(ui, at, who, 16. * s, MUTED);
        right(ui, pos2(body.right(), at.y), &name, 17. * s, TEXT);
        line.push(format!("{who} {name}"));
    }
    if line.is_empty() {
        label(ui, pos2(x, y + 71.), "No action yet", 16. * s, MUTED);
    }
    readout(ui, body.with_max_y(body.bottom() - 85.), "history", || {
        format!("{total}. {}", line.join(". "))
    });
    let mine = paid[v.hero];
    let win = pot + paid[1 - v.hero];
    let settled = |label, net: f32| {
        let sign = if net > 0. {
            "+"
        } else if net < 0. {
            "-"
        } else {
            ""
        };
        let chips = display_chips(net.abs());
        (label, format!("This deal   {sign}{chips} bb net"))
    };
    let (title, caption) = match v.phase {
        Turn::Stopped(reason) => ("Hand stopped", reason.to_owned()),
        Turn::Hero if v.price > 0. => (
            "Your turn",
            format!("{} bb to call", display_chips(v.price)),
        ),
        Turn::Hero => ("Your turn", "You can check for free".into()),
        Turn::Fold { folder } if folder == v.hero => settled("You folded", -mine),
        Turn::Fold { .. } => settled("Opponent folded", win),
        Turn::Showdown { outcome, .. } => match outcome {
            Outcome::Win => settled("You won at showdown", win),
            Outcome::Loss => settled("You lost at showdown", -mine),
            Outcome::Split => settled("Split pot", pot / 2.),
        },
        _ => return,
    };
    let y = body.bottom() - 91.;
    ui.painter().hline(body.x_range(), y, Stroke::new(1., LINE));
    heading(ui, pos2(x, y + 27.), title, 18. * s, MINT);
    let detail = rect(x, y + 47., body.width(), 60.);
    note(ui, detail, &caption, 16. * s, TEXT);
    readout(ui, rect(x, y + 10., body.width(), 34.), "outcome", || {
        title.into()
    });
}

fn move_name(a: &wsolver::navigation::Action) -> String {
    let mut name = study_action(a, 0).0;
    if a.amount > 0. {
        name.push_str(" bb");
    }
    name
}

fn choice(ui: &Ui, r: Rect, v: &View<'_>, s: f32) -> Option<usize> {
    let title = r.min + vec2(0., 18.);
    heading(ui, title, "What would you do?", 21. * s, TEXT);
    let key = ui.input(|i| {
        i.events.iter().find_map(|event| match event {
            Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } if modifiers.is_none() && i.focused => Some(*key),
            _ => None,
        })
    });
    let width = (r.width() - 16.) * 0.5;
    for (i, c) in v.choices.iter().enumerate() {
        let text = format!("{}    {}", i + 1, move_name(&c.action));
        let x = r.left() + i as f32 * (width + 16.);
        let slot = rect(x, r.top() + 49., width, 76.);
        if (control(ui, slot, &text, None, s * 1.25) || Some([Key::Num1, Key::Num2][i]) == key)
            && !practice::repeating(ui)
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        {
            return Some(i);
        }
    }
    note(
        ui,
        r.with_min_y(r.top() + 144.),
        "Press 1 or 2, or choose a move. This hand stays out of Practice history.",
        15. * s,
        MUTED,
    );
    None
}

fn value(v: f32, signed: bool) -> String {
    let sign = if signed && v > 0. { "+" } else { "" };
    if v == 0. {
        "0".into()
    } else if v.abs() < 0.001 {
        format!("{sign}{v:.3e}")
    } else {
        format!("{sign}{v:.3}")
    }
}

fn feedback(ui: &Ui, r: Rect, grades: &[(String, Grade)], phase: Turn, s: f32) {
    if grades.is_empty() {
        note(ui, r, "No choice to grade on this line.", 17. * s, MUTED);
        return;
    }
    let title = "What if EV   ·   bb from the river start";
    heading(ui, r.min + vec2(0., 19.), title, 20. * s, TEXT);
    let cols = [
        r.left() + r.width() * 0.4,
        r.left() + r.width() * 0.64,
        r.right() - 16.,
    ];
    label(ui, r.min + vec2(0., 65.), "Your move", 15. * s, MUTED);
    for (x, name) in cols.into_iter().zip(["EV", "Best EV", "EV loss"]) {
        right(ui, pos2(x, r.top() + 65.), name, 15. * s, MUTED);
    }
    for (i, (name, g)) in grades.iter().enumerate() {
        let at = r.min + vec2(0., 93. + i as f32 * 30.);
        label(ui, at, name, 17. * s, TEXT);
        let values = [
            value(g.chosen_ev, true),
            value(g.best_ev, true),
            value(g.loss, false),
        ];
        for (x, val) in cols.into_iter().zip(&values) {
            right(ui, pos2(x, at.y), val, 17. * s, TEXT);
        }
        let row = rect(at.x, at.y - 14., r.width(), 28.);
        readout(ui, row, ("grade", i), || {
            let [ev, best, loss] = &values;
            format!("{title}. {name}. EV {ev}. Best EV {best}. EV loss {loss}.")
        });
    }
    let help = if matches!(phase, Turn::Stopped(_)) {
        "Only earlier choices have a grade. This deal has no outcome."
    } else {
        "EV uses measured play after each choice. Loss is the gap to the highest EV here."
    };
    note(ui, r.with_min_y(r.top() + 148.), help, 15. * s, MUTED);
}
