use super::*;
mod gallery;
mod guide;
use gallery::{Gallery, Pick};
use wsolver::table::external::board::{BoardStudy, presets};

#[derive(Default)]
pub(in crate::desktop::workspace::tools) struct Lesson {
    session: Option<Session>,
    gallery: Option<Gallery>,
    guide: Option<guide::Study>,
    open: Option<reopen::Open>,
    saved: Option<local::Shelf>,
}

impl Lesson {
    pub(in crate::desktop::workspace::tools) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("Turn lab").max_rect(body));
        let head = body.with_max_y(body.top() + 36.);
        let area = body.with_min_y(head.bottom() + gap);
        if let Some(g) = &mut self.guide {
            if g.show(ui, head, area) {
                self.guide = None;
                ui.ctx().request_discard("Back to the starting turns");
            }
            return;
        }
        if let Some(session) = &mut self.session {
            if session.show(ui, head, area) {
                self.session = None;
                ui.ctx().request_discard("Return to examples");
            }
            return;
        }
        if let Some(gallery) = &mut self.gallery {
            match gallery.show(ui, head, area) {
                Pick::Choose => {}
                Pick::Exit => {
                    self.gallery = None;
                    ui.ctx().request_discard("Return to Turn lab");
                }
                Pick::Study(study) => self.begin(ui, *study),
            }
            return;
        }
        if let Some(shelf) = &mut self.saved {
            if shelf.show(ui, head, area, &mut self.session) {
                self.saved = None;
                ui.ctx().request_discard("Return from saved turns");
            }
            return;
        }
        if let Some(dialog) = &mut self.open {
            if dialog.show(ui, head, area, &mut self.session) {
                self.open = None;
                ui.ctx().request_discard("Back to the examples");
            }
            return;
        }
        if button(
            ui,
            rect(head.left() + 122., head.top(), 157., head.height()),
            "Open setup",
            None,
        ) || key(ui, Key::O)
        {
            self.open = Some(reopen::Open::default());
            ui.ctx().request_discard("Open turn setup");
            return;
        }
        if button(
            ui,
            rect(head.left() + 289., head.top(), 150., head.height()),
            "Saved turns",
            None,
        ) || key(ui, Key::L)
        {
            self.saved = Some(local::Shelf::default());
            ui.ctx().request_discard("See saved turns");
            return;
        }
        if button(
            ui,
            rect(head.left() + 449., head.top(), 143., head.height()),
            "More boards",
            None,
        ) || key(ui, Key::B)
        {
            self.gallery = Some(Gallery::default());
            ui.ctx().request_discard("Choose a turn board");
            return;
        }
        heading(ui, head.left_center(), "Turn lab", 21., TEXT);
        let note = "Same hand, two different pots. Should you check or bet?";
        if button(
            ui,
            rect(head.left() + 602., head.top(), 156., head.height()),
            "Method guide",
            None,
        ) || key(ui, Key::G)
        {
            self.guide = Some(guide::Study::default());
            ui.ctx().request_discard("Learn about the turn methods");
            return;
        }
        if head.width() > 1240. {
            right(ui, head.right_center(), note, 16., MUTED);
        }
        let study = presets::heads_up().expect("known cards");
        let strip = area.with_max_y(area.top() + (area.height() * 0.36).min(199.));
        context(ui, strip, &study, note);
        let row = area.with_min_y(strip.bottom() + gap);
        let left = row.with_max_x(row.center().x - gap / 2.);
        let right = row.with_min_x(row.center().x + gap / 2.);
        if choice(ui, left, false) || key(ui, Key::Num1) {
            self.begin(ui, study)
        } else if choice(ui, right, true) || key(ui, Key::Num2) {
            self.begin(ui, presets::four_bet().expect("known cards"))
        }
    }

    fn begin(&mut self, ui: &Ui, study: BoardStudy) {
        let budget = Budget::loaded(&study.rounds[1], 2).expect("built-in turn settings");
        self.session = Some(Session::prepare(
            ui.ctx(),
            budget,
            study.example,
            if self.gallery.is_some() {
                "More boards"
            } else {
                "Examples"
            },
            None,
            move |stop| {
                let s = &study.preflop;
                let pre = s
                    .schedule
                    .solve(&s.game, &s.line, stop, |_, _| {})?
                    .ok_or("Preflop stopped.")?;
                let board = study
                    .rebuild_turn(&pre.reply, stop, |_| {})?
                    .ok_or("Flop stopped.")?;
                Ok((board, study.turn_start()))
            },
        ));
        ui.ctx().request_discard("Prepare the turn");
    }
}

fn context(ui: &Ui, area: Rect, study: &BoardStudy, note: &str) {
    ui.painter().rect_filled(area, 14, rgb(16, 51, 52));
    let b = area.shrink(21.);
    let h = b.height() - 25.;
    let w = h * 0.72;
    let x = b.left();
    let y = b.top() + 25.;
    let last = b.right() - 2. * w - 8.;
    heading(ui, pos2(x, b.top() + 5.), "BOARD", 13., MINT);
    heading(ui, pos2(last, b.top() + 5.), "YOUR HAND", 13., MINT);
    let face = |x: f32| rect(x, y, w, h);
    for (i, &c) in study.board[..4].iter().enumerate() {
        card(ui, face(x + i as f32 * (w + 8.)), c);
    }
    let hidden = face(x + 4. * (w + 8.));
    outline(ui, hidden, 8, MINT);
    ui.painter()
        .text(hidden.center(), Align2::CENTER_CENTER, "?", bold(27.), MINT);
    for (i, &c) in study.example.iter().enumerate() {
        card(ui, face(last + i as f32 * (w + 8.)), c);
    }
    let p = pos2(hidden.right() + 31., b.center().y);
    let wide = last - p.x > 378.;
    let title = "Top pair, king kicker";
    let first = "You act first in the big blind.";
    let second = if wide {
        "The solve includes every possible river."
    } else {
        "All possible rivers are included."
    };
    heading(
        ui,
        p - vec2(0., 30.),
        title,
        if wide { 24. } else { 21. },
        TEXT,
    );
    label(ui, p + vec2(0., 5.), first, 16., MINT);
    label(ui, p + vec2(0., 32.), second, 15., TEXT);
    readout(ui, area, "Turn lab hand", || {
        format!(
            "{note} Board {}. Your hand {}. {title}. {first} {second}",
            card_names(&study.board[..4]),
            card_names(&study.example)
        )
    });
}

fn choice(ui: &Ui, area: Rect, large: bool) -> bool {
    panel(ui, area);
    let b = area.shrink(23.);
    let (step, name, pot, left, history, prompt, go, tint) = if large {
        (
            "2    /    FOUR FOLDS",
            "4-bet pot",
            97.5_f32,
            51.5_f32,
            "You called the 4-bet, then checked and called 24.5 bb on the flop.",
            "What changes with only 51.5 bb left?",
            "Open 4-bet pot",
            GOLD,
        )
    } else {
        (
            "1    /    HEADS-UP",
            "Single raise",
            5.,
            97.5,
            "You called the button’s raise. Both of you checked the flop.",
            "What can a bet accomplish with 97.5 bb left?",
            "Open small pot",
            MINT,
        )
    };
    let amount = format!("{pot} bb");
    let at = |dy| b.min + vec2(0., dy);
    let tall = b.height() > 293.;
    let title_y = if tall { 62. } else { 49. };
    let size = if tall { 27. } else { 23. };
    heading(ui, at(8.), step, 13., tint);
    heading(ui, at(title_y), name, size, TEXT);
    right(ui, pos2(b.right(), at(title_y).y), &amount, size, tint);
    paragraph(ui, b.with_min_y(at(title_y + 25.).y), history, TEXT);
    let action = b.with_min_y(b.bottom() - 44.);
    let ratio = format!("Each stack is {:.2} times the pot.", left / pot);
    let mid = (at(title_y + 51.).y + action.top() - 30.) * 0.5;
    let spacing = if tall { 29. } else { 17. };
    let mut bars = String::new();
    if b.height() >= 245. {
        for (i, (caption, value, color)) in [("In the pot", pot, tint), ("Each stack", left, BLUE)]
            .into_iter()
            .enumerate()
        {
            let line = mid + (i as f32 - 0.5) * (spacing + 10.) - if tall { 18. } else { 0. };
            let track = rect(b.left() + 100., line - 5., b.width() - 183., 10.);
            let filled = track.with_max_x(track.left() + value / 100. * track.width());
            ui.painter().rect_filled(track, 6, rgb(44, 57, 75));
            ui.painter().rect_filled(filled, 6, color);
            label(ui, pos2(b.left(), line), caption, 15., TEXT);
            right(ui, pos2(b.right(), line), format!("{value} bb"), 15., TEXT);
            bars += &format!("{caption} {value} bb. ");
        }
        if tall {
            label(ui, pos2(b.left(), mid + 41.), &ratio, 15., MUTED);
        }
    }
    label(ui, action.left_top() - vec2(0., 30.), prompt, 15., MUTED);
    readout(ui, b.with_max_y(action.top() - 8.), name, || {
        format!("{step}. {name}. {amount} in play. {history} {bars}{ratio} {prompt}")
    });
    button(ui, action, go, Some(tint))
}
