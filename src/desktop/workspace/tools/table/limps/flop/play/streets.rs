//! One new card at a time. Only deal after an explicit choice.
use super::{Practice, Screen, bb, key};
use crate::desktop::paint::*;
use eframe::egui::*;

pub(super) fn toggle(ui: &Ui, row: Rect, h: &mut Practice) {
    let yes = h.playing_through();
    let x = row.right() - 326.;
    let label = if yes { "Flop only" } else { "Play to river" };
    if button(
        ui,
        rect(x, row.top(), 176., row.height()),
        label,
        Some(BLUE),
    ) {
        h.play_to_river(!yes)
            .expect("The first decision is still open.");
        ui.ctx().request_discard("Change hand length");
    }
}

pub(super) fn tip(cards: usize) -> &'static str {
    match cards {
        3 => {
            "Check for free or bet. Keep your cards through the river. Each round trains separately and assumes no bets on later streets."
        }
        4 => {
            "The fourth card is the turn. Check for free or bet half the pot, up to all-in. The river is the last card."
        }
        _ => {
            "The river is the last card. Check for free or bet. If someone calls or everyone checks, the best five cards win."
        }
    }
}

pub(super) fn ready(
    ui: &Ui,
    b: Rect,
    h: &Practice,
    job: &mut Screen<Practice>,
    spoken: &mut String,
) -> bool {
    let turn = h.board().len() == 3;
    let call = if turn { "Deal turn" } else { "Deal river" };
    let step = if turn {
        "Turn   ·   Card 4 of 5"
    } else {
        "River   ·   Last card"
    };
    let pot: u32 = h.node().committed().iter().sum();
    let title = format!("{step}   ·   Pot {} bb", bb(pot));
    heading(ui, b.min + vec2(0., 214.), &title, 17., MINT);
    let buttons = b.with_min_y(b.bottom() - 49.);
    let message = match &*job {
        Screen::Error(e) => e.as_str(),
        _ => {
            "Press Return to keep playing. The next bet is half the pot, up to all-in. Check down to see the remaining cards without more bets."
        }
    };
    paragraph(
        ui,
        b.with_min_y(b.top() + 246.).with_max_y(buttons.top() - 8.),
        message,
        if matches!(job, Screen::Error(_)) {
            CORAL
        } else {
            TEXT
        },
    );
    spoken.push_str(&format!(" {title}. {message}"));
    if button(
        ui,
        buttons.with_max_x(b.center().x - 5.),
        "Check down",
        None,
    ) {
        return true;
    }
    if button(ui, buttons.with_min_x(b.center().x + 5.), call, Some(MINT)) || key(ui, Key::Enter) {
        let pending = h.clone();
        *job = Screen::launch(move |stop| pending.next_street(50, stop)?.ok_or("Stopped.".into()));
        ui.ctx().request_discard("Deal one card");
    }
    false
}
