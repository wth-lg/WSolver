use super::{result::amount, *};
use wsolver::navigation::{Action as Move, Kind};

impl Panel {
    pub(super) fn play(&self, ui: &Ui, r: Rect, page: Page, first: bool) -> Option<Intent> {
        let (Page::Run(i) | Page::Restart(i) | Page::Delete(i)) = page else {
            return None;
        };
        let (ticket, set) = self.book.as_ref()?.entries().nth(i)?;
        let edit = |op| Intent::Edit(i, ticket, op);
        if matches!(page, Page::Delete(_)) {
            return library::confirm(
                ui,
                r,
                "Delete this personal drill?",
                &format!("Remove “{}” and all its answers?", set.name()),
                "Delete set",
                edit(Action::Delete),
            );
        }
        if matches!(page, Page::Restart(_)) {
            return library::confirm(
                ui,
                r,
                "Restart all questions?",
                "This replaces the current attempt and keeps the saved hands and prices.",
                "Start over",
                edit(Action::Restart),
            );
        }
        let (done, total) = set.progress();
        let view = set.resume();
        let p = r.min;
        if let View::Complete {
            misses,
            total_loss_bb,
        } = view
        {
            text(ui, p + vec2(0., 18.), set.name(), 24., TEXT);
            text(
                ui,
                p + vec2(0., 112.),
                if set.missed_only() {
                    "Missed questions complete"
                } else {
                    "Drill complete"
                },
                28.,
                MINT,
            );
            text(
                ui,
                p + vec2(0., 171.),
                format!(
                    "{total} answered    ·    {misses} missed    ·    {} bb total EV loss",
                    amount(total_loss_bb)
                ),
                21.,
                TEXT,
            );
            text(
                ui,
                p + vec2(0., 218.),
                "A miss costs more than 0.01 bb against the saved model. The total includes smaller differences too.",
                16.,
                MUTED,
            );
            if misses > 0
                && control(
                    ui,
                    rect(p.x, p.y + 282., 186., 42.),
                    "Retry misses",
                    true,
                    first,
                )
                .clicked()
            {
                return Some(edit(Action::RetryMissed));
            }
            if control(
                ui,
                rect(
                    p.x + if misses == 0 { 0. } else { 202. },
                    p.y + 282.,
                    186.,
                    42.,
                ),
                "Restart",
                misses == 0,
                first && misses == 0,
            )
            .clicked()
            {
                return Some(Intent::Open(Page::Restart(i)));
            }
            return None;
        }
        let q = match view {
            View::Question(q) | View::Feedback { question: q, .. } => q,
            _ => return None,
        };
        let number = done + usize::from(matches!(view, View::Question(_)));
        text(
            ui,
            p + vec2(0., 18.),
            format!("River   ·   {number} of {total}"),
            24.,
            TEXT,
        );
        if button(ui, rect(r.right() - 224., p.y, 100., 36.), "Restart", None) {
            return Some(Intent::Open(Page::Restart(i)));
        }
        let body = r.with_min_y(p.y + 103.);
        let left = body.with_max_x(p.x + r.width() * 0.44);
        let side = body.with_min_x(left.right() + 32.);
        situation(ui, q, left);
        match view {
            View::Question(prompt) => {
                ask(ui, side, prompt, first).map(|col| edit(Action::Answer(col)))
            }
            View::Feedback {
                column, feedback, ..
            } => {
                result::show(ui, side, q, column, feedback);
                let name = if done == total { "Finish" } else { "Next" };
                control(
                    ui,
                    rect(side.left(), side.bottom() - 45., side.width(), 42.),
                    name,
                    true,
                    first,
                )
                .clicked()
                .then(|| edit(Action::Advance))
            }
            _ => None,
        }
    }
}

fn name(a: Move) -> String {
    let n = chips(a.amount);
    match a.kind {
        Kind::Check => "Check".into(),
        Kind::Fold => "Fold".into(),
        Kind::Bet => format!("Bet {n} bb"),
        Kind::Raise => format!("Raise to {n} bb"),
        Kind::Call => format!("Call {n} bb"),
        Kind::AllIn => format!("All-in to {n} bb"),
    }
}

pub(super) fn choice(q: &Question, i: usize) -> String {
    let mut a = q.choices[i];
    if a.kind == Kind::Call {
        a.amount = q.price;
    }
    name(a)
}

pub(super) fn seat(s: Seat) -> &'static str {
    if s == Seat::Oop { "OOP" } else { "IP" }
}
fn situation(ui: &Ui, q: &Question, r: Rect) {
    let mut line = format!("River start   ·   {} bb", chips(q.start_pot));
    for step in &q.line {
        line.push_str(&format!(
            "   ›   {} {}",
            seat(step.actor),
            name(step.action)
        ));
    }
    text(ui, r.min - vec2(0., 36.), line, 15., MUTED);
    let felt = r.with_max_y(r.bottom() - 128.);
    ui.painter().rect_filled(felt, 14, rgb(19, 55, 53));
    let h = (felt.height() * 0.31).min(100.);
    let title = if q.actor == Seat::Oop {
        "Your hand   ·   Out of position (OOP)"
    } else {
        "Your hand   ·   In position (IP)"
    };
    for (at, caption, cards) in [
        (0.25, "Board", q.board.as_slice()),
        (0.75, title, q.hand.as_slice()),
    ] {
        let mid = pos2(felt.center().x, felt.top() + felt.height() * at + 14.);
        ui.painter().text(
            mid - vec2(0., h / 2. + 18.),
            Align2::CENTER_CENTER,
            caption,
            bold(15.),
            TEXT,
        );
        let w = h * 0.71;
        for (j, &c) in cards.iter().enumerate() {
            let x = (j as f32 - (cards.len() - 1) as f32 * 0.5) * (w + 8.);
            card(ui, Rect::from_center_size(mid + vec2(x, 0.), vec2(w, h)), c);
        }
        readout(
            ui,
            Rect::from_center_size(mid, vec2(r.width(), h)),
            caption,
            || format!("{caption}. {}", card_names(cards)),
        );
    }
    let a = q.actor as usize;
    for (j, (caption, value)) in [
        ("Pot", q.pot),
        ("To call", q.price),
        ("You paid", q.paid[a]),
        ("They paid", q.paid[1 - a]),
        ("Your stack", q.behind[a]),
        ("Their stack", q.behind[1 - a]),
    ]
    .into_iter()
    .enumerate()
    {
        let p = pos2(
            r.left() + (j % 2) as f32 * (r.width() / 2. + 10.),
            felt.bottom() + 29. + (j / 2) as f32 * 39.,
        );
        label(ui, p, caption, 14., MUTED);
        right(
            ui,
            p + vec2(r.width() / 2. - 10., 0.),
            format!("{} bb", chips(value)),
            15.,
            if j < 2 { MINT } else { TEXT },
        );
        readout(
            ui,
            rect(p.x, p.y - 14., r.width() / 2. - 10., 28.),
            caption,
            || format!("{caption} {value} big blinds"),
        );
    }
}

fn ask(ui: &Ui, r: Rect, q: &Question, first: bool) -> Option<usize> {
    text(ui, r.min + vec2(0., 23.), "What would you do?", 24., TEXT);
    text(
        ui,
        r.min + vec2(0., 61.),
        "Choose a move or press its number.",
        16.,
        MUTED,
    );
    let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
    let step = ((r.height() - 88.) / q.choices.len() as f32).min(88.);
    for (i, a) in q.choices.iter().enumerate() {
        let mut s = format!("{}    {}", i + 1, choice(q, i));
        if matches!(a.kind, Kind::AllIn | Kind::Raise) {
            s.push_str(&format!("   ·   Pay {} bb", chips(q.cost(i).unwrap())));
        }
        let b = control(
            ui,
            rect(
                r.left(),
                r.top() + 88. + step * i as f32,
                r.width(),
                step - 10.,
            ),
            &s,
            false,
            first && i == 0,
        );
        let numbered = ui.input(|input| {
            input.focused
                && input.events.iter().any(|event| {
                    matches!(event, egui::Event::Key {
                    key, pressed: true, repeat: false, modifiers, ..
                } if *key == keys[i] && modifiers.is_none())
                })
        });
        if b.clicked() || numbered {
            return Some(i);
        }
    }
    None
}
