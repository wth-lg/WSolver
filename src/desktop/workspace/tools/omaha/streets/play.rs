//! One private deal from the current public line. The explorer owns the prefix.
mod review;

use super::{
    practice::{self, unit},
    view::{SEAT, action_name, line_text, shortcut},
    *,
};
use wsolver::{
    equity::omaha::postflop::navigation::{
        Explorer, Step,
        lesson::{Lesson, Next, Review, View},
    },
    pot_limit::Action,
};

pub(super) const PLAY: &str = "Play from here";

pub(super) struct Play {
    lesson: Result<Lesson, &'static str>,
    reviews: Vec<Review>,
    page: usize,
    changed: u64,
    last_frame: u64,
}

fn street(n: usize) -> &'static str {
    match n {
        3 => "Flop",
        4 => "Turn",
        _ => "River",
    }
}

impl Play {
    pub(super) fn start(ui: &Ui, game: &Arc<Explorer>, line: &[Step]) -> Self {
        let frame = ui.ctx().cumulative_frame_nr();
        Self {
            lesson: game.lesson(line, unit()),
            reviews: Vec::new(),
            page: 0,
            changed: frame,
            last_frame: frame,
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        gap: f32,
        game: &Solved,
        source: &Spot,
        line: &[Step],
    ) -> bool {
        let frame = ui.ctx().cumulative_frame_nr();
        if frame > self.last_frame + 1 || shortcut(ui, Key::Escape) {
            return false;
        }
        self.last_frame = frame;
        let ready = practice::ready(ui, self.changed);
        let ui = &ui.new_child(
            UiBuilder::new()
                .id_salt(("Omaha hand", self.changed))
                .max_rect(body),
        );
        let left = body.with_max_x(body.left() + body.width() * 0.44);
        let right_pane = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right_pane);
        let r = right_pane.shrink(20.);
        let back = rect(r.right() - 151., r.top(), 151., 34.);
        right(ui, back.left_center() - vec2(10., 0.), "Esc", 14., MUTED);
        if button(ui, back, "Back to explorer", None) && ready {
            return false;
        }
        let lesson = match &mut self.lesson {
            Ok(lesson) => lesson,
            Err(message) => {
                heading(ui, r.min + vec2(0., 17.), "Hand unavailable", 20., GOLD);
                paragraph(ui, r.with_min_y(r.top() + 60.), *message, TEXT);
                readout(ui, r, "error", || message.to_string());
                return true;
            }
        };
        let v = lesson.view();
        let mut board = [0; 5];
        let v = View {
            board: game.visible(v.board, &mut board),
            ..v
        };
        context(ui, left.shrink(20.), &v, line, source.opening.is_some());
        let stats = game.policy(true).measure(source);
        if let Next::Act(actions) = &v.next {
            // The next decision can reuse exactly the same button bounds.
            let ready = ready
                && !ui.input(|i| {
                    i.pointer.button_double_clicked(PointerButton::Primary)
                        || i.pointer.button_triple_clicked(PointerButton::Primary)
                });
            if let Some(action) = prompt(ui, r, &v, actions, &stats, self.changed, ready) {
                match lesson.play(action, unit) {
                    Ok(()) => self.reviews = lesson.review().unwrap_or_default(),
                    Err(message) => self.lesson = Err(message),
                }
                self.changed = frame;
                ui.ctx().request_discard("Follow the private Omaha hand");
            }
        } else {
            review::show(ui, r, &v, &self.reviews, &mut self.page, &stats, ready);
            let again = button_response(
                ui,
                rect(r.right() - 154., r.bottom() - 40., 154., 40.),
                "Another hand",
                Some(MINT),
            );
            again
                .widget_info(|| WidgetInfo::labeled(Role::Button, again.enabled(), "Another hand"));
            if frame == self.changed {
                again.request_focus();
            }
            if ready && (again.clicked() || shortcut(ui, Key::N)) {
                *self = Self::start(ui, &game.chips, line);
                ui.ctx()
                    .request_discard("Draw again from the original line");
            }
        }
        true
    }
}

fn context(ui: &Ui, r: Rect, v: &View<'_>, prefix: &[Step], from_blinds: bool) {
    let at = |y| r.min + vec2(0., y);
    let who = if from_blinds {
        [
            "BB · OOP · Paid & net from flop",
            "BTN · IP · Paid & net from flop",
        ][v.seat]
    } else {
        ["OOP · out of position", "IP · in position"][v.seat]
    };
    let title = format!("Omaha  ·  {}", street(v.board.len()));
    heading(ui, at(15.), &title, 20., MINT);
    right(ui, pos2(r.right(), at(15.).y), who, 15., TEXT);
    let opponent = match v.next {
        Next::Showdown { opponent, .. } => Some(opponent),
        _ => None,
    };
    let mut steps = prefix.to_vec();
    steps.extend(v.events.iter().map(|e| e.step));
    let story = if steps.is_empty() {
        "First action of the street".into()
    } else {
        line_text(&steps)
    };
    let text = ui
        .painter()
        .layout(story.clone(), FontId::proportional(14.), TEXT, r.width());
    let rows = if opponent.is_some() { 3. } else { 2. };
    let stride = ((r.height() - 148. - text.size().y.max(57.)) / rows).min(178.);
    let w = ((stride - 39.) / 1.36).min((r.width() - 28.) / 5.);
    let strip = |i: f32, name: &str, hand: &[_]| {
        let y = 50. + stride * i;
        label(ui, at(y), name, 15., MUTED);
        cards(ui, at(y + 16.), w, hand, &[]);
    };
    strip(0., "Board", v.board);
    strip(1., "Your hand", &v.hand);
    if let Some(hand) = opponent {
        strip(2., "Opponent at showdown", &hand);
    }
    let y = 50. + stride * rows;
    practice::stacks(ui, r, at(y).y, v.pot, v.behind, v.committed);
    heading(ui, at(y + 82.), "Action so far", 15., MINT);
    ui.painter().galley(at(y + 98.), text, TEXT);
    readout(ui, r, "hand", || {
        let other = opponent
            .map(|h| format!(" Opponent at showdown {}.", card_names(&h)))
            .unwrap_or_default();
        format!(
            "{title}. You play {who}. Board {}. Your hand {}.{other} Pot {} chips. OOP paid {} with {} left. IP paid {} with {} left. {story}",
            card_names(v.board),
            card_names(&v.hand),
            v.pot,
            v.committed[0],
            v.behind[0],
            v.committed[1],
            v.behind[1]
        )
    });
}

fn prompt(
    ui: &Ui,
    r: Rect,
    v: &View<'_>,
    actions: &[(Action, u32)],
    stats: &Measurement,
    changed: u64,
    ready: bool,
) -> Option<Action> {
    let at = |y| r.min + vec2(0., y);
    let price = practice::price(v.seat, actions, v.bets, v.behind, v.pot);
    let title = format!("Your move  ·  {}", SEAT[v.seat]);
    heading(ui, at(17.), &title, 22., TEXT);
    heading(ui, at(65.), &price, 16., GOLD);
    let draw = "One deal for the whole hand, weighted by both ranges and prior play.";
    let policy = format!("Original chip strategy  ·  {}", stats.status);
    let help = if actions.len() == 1 {
        "Click or press 1 for the only move. Review after the hand.".into()
    } else {
        format!(
            "Click or press 1–{} to play. Review your choices after the hand.",
            actions.len()
        )
    };
    label(ui, at(96.), draw, 14., TEXT);
    label(ui, at(121.), &policy, 14., stats.color);
    label(ui, at(154.), &help, 14., MUTED);
    let rule = "Use exactly 2 of your cards and 3 from the board.";
    label(ui, r.left_bottom() - vec2(0., 18.), rule, 14., MUTED);
    readout(ui, r.with_max_y(at(170.).y), "turn", || {
        format!("{title}. {price}. {draw} {policy}. {help} {rule}")
    });
    let names: Vec<_> = actions
        .iter()
        .map(|&(a, cost)| {
            let mut name = match a {
                Action::RaiseTo(n) => format!("Raise to {n} total  ·  Pay {cost} now"),
                Action::Call(n) => format!("Call {n} more"),
                _ => action_name(a),
            };
            if cost == v.behind[v.seat] && cost > 0 {
                name.push_str("  ·  all-in");
            }
            name
        })
        .collect();
    practice::choices(ui, r, &names, changed, ready).map(|i| actions[i].0)
}
