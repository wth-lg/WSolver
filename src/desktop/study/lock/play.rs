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
    pub replies: Option<replies::Page>,
    pub hands: Option<rate::Hands>,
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
            replies: None,
            hands: None,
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
        let Ok(hand) = &mut self.hand else {
            return true;
        };
        let v = hand.view();
        header(ui, r, v.hero, &self.scopes, s);
        let content = r.with_min_y(r.top() + 83.);
        let body = if v.phase == Turn::Hero {
            content.with_max_y(r.bottom() - 202.)
        } else {
            // Without raises, only check followed by fold or call can give us two rows.
            let height = if self.grades.len() > 1 { 202. } else { 164. };
            let scores = content.with_max_y(content.top() + height);
            feedback(ui, scores, &self.grades, v.phase, s);
            content.with_min_y(scores.bottom() + 16.)
        };
        let split = r.left() + r.width() * 0.58;
        let pot = self.solved.tree().spot().pot;
        table(ui, body.with_max_x(split - 10.), &v, s);
        history(ui, body.with_min_x(split + 10.), &v, pot, &self.grades, s);

        // Read all buttons before advance transfers keyboard focus to the next view.
        let (pick, redeal) = if v.phase == Turn::Hero {
            let bottom = r.with_min_y(body.bottom() + 20.);
            (choice(ui, bottom, &v, s), false)
        } else {
            let again = rect(r.right() - 419., r.top(), 181., 44.);
            let deal = control(ui, again, AGAIN, Some(MINT), s) && !practice::repeating(ui);
            (None, deal)
        };
        let back = rect(r.right() - 222., r.top(), 222., 44.);
        if control(ui, back, BACK, None, s) && !practice::repeating(ui) {
            return true;
        }
        if let Some(i) = pick {
            let c = &v.choices[i];
            let name = move_name(&c.action);
            let key = c.key.clone();
            match hand.choose(&key) {
                Ok(grade) => self.grades.push((name, grade)),
                Err(reason) => self.hand = Err(reason),
            }
            self.advance(ui);
        } else if redeal {
            self.redeal();
            self.advance(ui);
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

fn history(ui: &Ui, r: Rect, v: &View<'_>, pot: f32, grades: &[(String, Grade)], s: f32) {
    ui.painter().rect_filled(r, 14, WELL);
    let body = r.shrink(21.);
    let x = body.left();
    let y = body.top();
    let total = format!("Pot   {} bb", display_chips(v.pot));
    ui.painter().text(
        pos2(x, y + 13.),
        Align2::LEFT_CENTER,
        &total,
        fit(ui, &total, 22. * s, body.width() - 62.),
        TEXT,
    );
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
    let mine = paid[v.hero];
    let win = pot + paid[1 - v.hero];
    // Only relate a single choice to the deal. Each later decision has its own price.
    let (win_note, loss_note) = match grades {
        [(_, g)] if g.loss > 0. => (
            Some("You won this deal. Another move earns more on average."),
            None,
        ),
        [(_, g)] if g.loss == 0. => (
            None,
            Some("The best move on average can still lose a deal."),
        ),
        _ => (None, None),
    };
    let settled = |label, net: f32, lesson| {
        let sign = if net > 0. {
            "+"
        } else if net < 0. {
            "-"
        } else {
            ""
        };
        let chips = display_chips(net.abs());
        (label, format!("{sign}{chips} bb net"), lesson)
    };
    let (title, caption, lesson) = match v.phase {
        Turn::Stopped(reason) => ("Hand stopped", reason.to_owned(), None),
        Turn::Hero if v.price > 0. => (
            "Your turn",
            format!("{} bb to call", display_chips(v.price)),
            None,
        ),
        Turn::Hero => ("Your turn", "You can check for free".into(), None),
        Turn::Fold { folder } if folder == v.hero => settled("You folded", -mine, None),
        Turn::Fold { .. } => settled("Opponent folded", win, win_note),
        Turn::Showdown { outcome, .. } => match outcome {
            Outcome::Win => settled("You won at showdown", win, win_note),
            Outcome::Loss => settled("You lost at showdown", -mine, loss_note),
            Outcome::Split => settled("Split pot", pot / 2., None),
        },
        _ => return,
    };
    let y = body.bottom() - if lesson.is_some() { 133. } else { 91. };
    readout(ui, body.with_max_y(y), "history", || {
        format!("{total}. {}", line.join(". "))
    });
    ui.painter().hline(body.x_range(), y, Stroke::new(1., LINE));
    let summary = body.with_min_y(y + 10.);
    if matches!(v.phase, Turn::Fold { .. } | Turn::Showdown { .. }) {
        label(ui, pos2(x, y + 27.), "This deal", 16. * s, MUTED);
        right(ui, pos2(body.right(), y + 27.), &caption, 17. * s, TEXT);
        label(ui, pos2(x, y + 63.), title, 17. * s, TEXT);
        readout(ui, summary.with_max_y(y + 78.), "outcome", || {
            format!("This deal. {title}. {caption}")
        });
        if let Some(text) = lesson {
            note(ui, summary.with_min_y(y + 82.), text, 15. * s, MUTED);
        }
    } else {
        let color = if v.phase == Turn::Hero { MINT } else { TEXT };
        heading(ui, pos2(x, y + 27.), title, 18. * s, color);
        readout(ui, summary.with_max_y(y + 44.), "status", || title.into());
        note(ui, summary.with_min_y(y + 47.), &caption, 16. * s, TEXT);
    }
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

fn value(v: f32) -> String {
    let sign = if v > 0. { "+" } else { "" };
    if v == 0. {
        "0".into()
    } else if v.abs() < 0.001 {
        format!("{sign}{v:.3e}")
    } else {
        format!("{sign}{v:.3}")
    }
}

fn feedback(ui: &Ui, r: Rect, grades: &[(String, Grade)], phase: Turn, s: f32) {
    ui.painter().rect_filled(r, 14, WELL);
    let x = r.left() + 21.;
    let y = r.top();
    let title = "Decision cost";
    heading(ui, pos2(x, y + 28.), title, 21. * s, TEXT);
    let explanation = match grades.len() {
        0 => "No choice to grade on this line.",
        1 => "EV loss is what you gave up on average compared with the best move.",
        _ => "Compare each move with its best option. Don’t add the two losses.",
    };
    label(ui, pos2(x + 166. * s, y + 28.), explanation, 15. * s, MUTED);
    readout(ui, r.with_max_y(y + 49.), "cost", || {
        format!("{title}. {explanation}")
    });
    if grades.is_empty() {
        return;
    }

    let cols = [0., 0.28, 0.54, 0.77].map(|fraction| x + r.width() * fraction);
    for (left, name) in cols
        .into_iter()
        .zip(["Your move", "EV loss", "Your EV", "Best EV"])
    {
        label(ui, pos2(left, y + 65.), name, 15. * s, MUTED);
    }
    for (i, (name, g)) in grades.iter().enumerate() {
        let at = y + 98. + i as f32 * 38.;
        let (cost, color) = if g.loss == 0. {
            ("0 bb · Best".to_owned(), MINT)
        } else if g.loss < 0.001 {
            ("<0.001 bb".to_owned(), GOLD)
        } else {
            (format!("{:.3} bb", g.loss), GOLD)
        };
        let chosen = value(g.chosen_ev);
        let best = value(g.best_ev);
        ui.painter().text(
            pos2(x, at),
            Align2::LEFT_CENTER,
            name,
            fit(ui, name, 19. * s, cols[1] - x - 12.),
            TEXT,
        );
        heading(ui, pos2(cols[1], at), &cost, 20. * s, color);
        label(ui, pos2(cols[2], at), &chosen, 18. * s, TEXT);
        label(ui, pos2(cols[3], at), &best, 18. * s, TEXT);
        let row = rect(r.left(), at - 18., r.width(), 36.);
        readout(ui, row, ("grade", i), || {
            format!("{name}. EV loss {cost}. Your EV {chosen} bb. Best EV {best} bb.")
        });
    }
    let help = if matches!(phase, Turn::Stopped(_)) {
        "Earlier moves show average net bb from the river start. This deal has no outcome."
    } else {
        "What if EV is average net bb from the river start if both players follow the strategy after your move."
    };
    note(
        ui,
        r.shrink2(vec2(21., 0.)).with_min_y(r.bottom() - 39.),
        help,
        15. * s,
        MUTED,
    );
}
