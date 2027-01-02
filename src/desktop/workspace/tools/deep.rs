//! A public preflop line. Cards have no place in the betting cursor.
mod felt;
mod setup;
mod solve;
use crate::desktop::paint::*;
use eframe::egui::*;
pub(super) use solve::{Editor, GridChange, JointGrid, Lesson, PracticeGroup, book};
use wsolver::table::{Action as Move, Game, Menu, external::Position};

#[derive(Clone)]
struct Spot {
    game: Game,
    line: Vec<Move>,
}

impl Spot {
    fn standard(n: usize) -> Game {
        Game {
            stacks: vec![200; n],
            button: if n == 2 { 0 } else { n - 3 },
            small_blind: 1,
            big_blind: 2,
            ante: 0,
            raises: [5, 20, 48, 110]
                .map(|to| Menu {
                    to: vec![to],
                    all_in: false,
                })
                .to_vec(),
            allow_limps: true,
        }
    }
    fn shortcut(game: &Game, raises: usize) -> Option<Vec<Move>> {
        let mut p = Position::new(game).ok()?;
        let mut line = Vec::new();
        for step in 0..raises {
            let (a, child) = p.choices().find(|(m, _)| matches!(m, Move::RaiseTo(_)))?;
            p = child;
            line.push(a);
            if step == 0 {
                while p.actor()? != game.stacks.len() - 1 {
                    p = p.play(p.actor()?, Move::Fold).ok()?;
                    line.push(Move::Fold);
                }
            }
        }
        p.actor()?;
        Some(line)
    }
    fn pos(&self) -> Position<'_> {
        let mut p = Position::new(&self.game).expect("validated preflop game");
        for &m in &self.line {
            p = p
                .play(p.actor().unwrap(), m)
                .expect("recorded legal choice");
        }
        p
    }
    fn pot(&self, p: Position<'_>) -> u64 {
        p.bets().iter().map(|b| u64::from(b + self.game.ante)).sum()
    }
}

pub(super) struct Panel {
    spot: Spot,
    editor: Option<setup::Editor>,
    study: solve::Study,
}

impl Default for Panel {
    fn default() -> Self {
        let game = Spot::standard(6);
        let line = Spot::shortcut(&game, 3).unwrap();
        Self {
            spot: Spot { game, line },
            editor: None,
            study: solve::Study::default(),
        }
    }
}

fn amount(n: impl Into<u64>) -> String {
    let n = n.into();
    format!("{}{}", n / 2, if n.is_multiple_of(2) { "" } else { ".5" })
}

pub(super) fn seat(n: usize, i: usize) -> &'static str {
    match (n, n - i) {
        (2, 2) => "Button",
        (_, 1) => "Big blind",
        (_, 2) => "Small blind",
        (_, 3) => "Button",
        (_, 4) => "Cutoff",
        (_, 5) => "Hijack",
        _ if i == 0 => "Under the gun",
        (_, 6) => "Lojack",
        _ if i == 1 => "UTG +1",
        _ => "UTG +2",
    }
}

fn title(m: Move, cost: u32) -> String {
    match m {
        Move::Call => format!("Call {} bb", amount(cost)),
        Move::RaiseTo(to) => format!("Raise to {} bb", amount(to)),
        Move::Check => "Check".into(),
        Move::Fold => "Fold".into(),
    }
}
fn key(ui: &Ui, k: Key) -> bool {
    ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k))
}

impl Panel {
    pub(super) fn on_board(&self) -> bool {
        self.study.on_board()
    }
    pub(super) fn setups(&mut self, ui: &Ui, b: Rect) -> bool {
        self.editor.is_none() && self.study.setups(ui, b)
    }
    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("Deep preflop").max_rect(body));
        let head = body.with_max_y(body.top() + 36.);
        let area = body.with_min_y(head.bottom() + gap);
        if self.study.show(ui, head, area, &mut self.spot) {
            return;
        }
        if let Some(editor) = &mut self.editor {
            if let Some(accept) = editor.show(ui, head, area, gap) {
                if accept {
                    self.spot = editor.preview.clone();
                }
                self.editor = None;
                ui.ctx().request_discard("Finish preflop setup");
            }
            return;
        }
        if button(
            ui,
            rect(head.right() - 438., head.top(), 132., 36.),
            "Table setup",
            None,
        ) || key(ui, Key::T)
        {
            self.editor = Some(setup::Editor::new(&self.spot));
            ui.ctx().request_discard("Edit preflop game");
            return;
        }
        heading(ui, head.left_center(), "Deep preflop", 20., TEXT);
        for (i, (name, k)) in [("First move", 0), ("Face an open", 1), ("Face a 4-bet", 3)]
            .into_iter()
            .enumerate()
        {
            let r = rect(head.left() + 168. + i as f32 * 125., head.top(), 117., 36.);
            if let Some(line) = Spot::shortcut(&self.spot.game, k)
                && button(ui, r, name, None)
            {
                self.spot.line = line;
            }
        }
        if !self.spot.line.is_empty()
            && (button(
                ui,
                head.with_min_x(head.right() - 128.),
                "Back one move",
                None,
            ) || key(ui, Key::ArrowLeft))
        {
            self.spot.line.pop();
            ui.ctx().request_discard("Previous public move");
        }
        if self.spot.pos().actor().is_some() {
            let go = rect(head.right() - 296., head.top(), 159., 36.);
            if button(ui, go, "Solve here", Some(MINT)) || key(ui, Key::S) {
                self.study.start(self.spot.clone(), false);
                ui.ctx().request_discard("Calculate the preflop reply");
                return;
            }
        }
        let x = area.left() + area.width() * 0.57;
        let left = area.with_max_x(x - gap / 2.);
        let right = area.with_min_x(x + gap / 2.);
        let p = self.spot.pos();
        felt::show(ui, left, &self.spot, p);
        let choice = decide(ui, right, &self.spot, p);
        if choice.is_none()
            && p.actor().is_some()
            && let Some(action) = to_board(ui, right, &self.spot, p)
        {
            self.study.after_move(self.spot.clone(), action);
            ui.ctx()
                .request_discard("Choose the flop after preflop fitting");
            return;
        }
        if can_continue(&self.spot, p) {
            let go = right.shrink(20.).with_min_y(right.bottom() - 68.);
            if button(ui, go, "Continue to flop", Some(MINT)) || key(ui, Key::F) {
                self.study.start(self.spot.clone(), false);
                ui.ctx().request_discard("Fit preflop and choose a board");
                return;
            }
        }
        if let Some(m) = choice {
            self.spot.line.push(m);
            ui.ctx().request_discard("Preflop move");
        } else if p.actor().is_some()
            && (button(
                ui,
                rect(right.right() - 165., right.top() + 16., 145., 36.),
                "Solve options",
                None,
            ) || key(ui, Key::O))
        {
            self.study.configure();
            ui.ctx().request_discard("Set preflop solve options");
        } else if p.actor().is_some()
            && (button(
                ui,
                rect(right.right() - 165., right.top() + 60., 145., 36.),
                "Practice first",
                Some(BLUE),
            ) || key(ui, Key::P))
        {
            self.study.start(self.spot.clone(), true);
            ui.ctx().request_discard("Practice before seeing prices");
        }
    }
}
fn can_continue(spot: &Spot, p: Position<'_>) -> bool {
    p.actor().is_none()
        && !spot.line.is_empty()
        && p.bets()
            .iter()
            .enumerate()
            .filter(|&(i, &v)| {
                p.live_mask() & (1 << i) != 0 && v + spot.game.ante < spot.game.stacks[i]
            })
            .count()
            >= 2
}

fn to_board(ui: &Ui, area: Rect, spot: &Spot, p: Position<'_>) -> Option<Move> {
    let (choice, _) = p
        .choices()
        .find(|(a, next)| matches!(a, Move::Call | Move::Check) && can_continue(spot, *next))?;
    let b = area.shrink(20.);
    let free = b.height() - 117. - 54. * p.choices().count() as f32 - 54.;
    let name = if choice == Move::Check {
        "Check and choose flop"
    } else {
        "Call and choose flop"
    };
    if free >= 54. {
        let y = b.bottom() - if free >= 99. { 128. } else { 100. };
        let action = rect(b.left() + 25., y, b.width() - 25., 40.);
        label(ui, pos2(b.left(), y + 19.), "F", 15., MUTED);
        if button(ui, action, name, Some(BLUE)) {
            return Some(choice);
        }
        if free >= 99. {
            let at = rect(b.left() + 25., y + 44., b.width() - 25., 26.);
            let text = "Solve preflop first, then add bets on the flop.";
            label(ui, at.left_center(), text, 14., MUTED);
            readout(ui, at, "link to board", || text.into());
        }
    }
    key(ui, Key::F).then_some(choice)
}

fn decide(ui: &Ui, area: Rect, spot: &Spot, p: Position<'_>) -> Option<Move> {
    panel(ui, area);
    let b = area.shrink(20.);
    let loc = |y| b.min + vec2(0., y);
    let line = |y, h| rect(b.left(), b.top() + y, b.width(), h);
    let Some(s) = p.actor() else {
        let pots = p.pots().unwrap();
        let end = if p.live_mask().count_ones() == 1 {
            format!(
                "{} wins",
                seat(p.bets().len(), p.live_mask().trailing_zeros() as usize)
            )
        } else {
            "Ready for the board".to_string()
        };
        heading(ui, loc(17.), &end, 21., TEXT);
        let size = format!("{} bb in play", amount(pots.total()));
        heading(ui, loc(62.), &size, 23., MINT);
        let detail = if can_continue(spot, p) {
            format!(
                "{} players see the board. Fit the earlier moves on this Mac, then choose three cards for a new study.",
                p.live_mask().count_ones()
            )
        } else if let Some((i, n)) = pots.uncalled {
            format!(
                "{} takes back {} bb that nobody matched.",
                seat(p.bets().len(), i),
                amount(n)
            )
        } else {
            format!(
                "{} players see the board. No further bets in this study.",
                p.live_mask().count_ones()
            )
        };
        paragraph(ui, line(98., 67.), &detail, TEXT);
        let help = if can_continue(spot, p) {
            "This keeps the closing move you played. Choose Back one move to change it."
        } else {
            "Choose Back one move or press ← to try another action."
        };
        paragraph(ui, line(180., 65.), help, MUTED);
        readout(ui, b, "preflop done", || {
            format!("{end}. {size}. {detail} {help}")
        });
        return None;
    };
    let n = p.bets().len();
    let who = format!("{} to act", seat(n, s));
    let due = p
        .choices()
        .find(|(a, _)| *a == Move::Call)
        .map_or(0, |(_, x)| x.bets()[s] - p.bets()[s]);
    let cost = if due > 0 {
        format!("{} bb to call", amount(due))
    } else if p.choices().any(|(m, _)| m == Move::Check) {
        "Free to check".into()
    } else {
        "Raise or fold".into()
    };
    let text = format!(
        "{} bb paid   ·   {} bb behind",
        amount(p.bets()[s] + spot.game.ante),
        amount(spot.game.stacks[s] - spot.game.ante - p.bets()[s])
    );
    heading(ui, loc(12.), &who, 19., TEXT);
    heading(ui, loc(53.), &cost, 26., MINT);
    label(ui, loc(87.), &text, 15., MUTED);
    readout(ui, line(0., 106.), "public choice", || {
        format!("{who}. {cost}. {text}")
    });
    let cnt = p.choices().count();
    let h = ((b.height() - 185.) / cnt as f32).min(54.);
    for (i, (a, _)) in p.choices().enumerate() {
        let caption = title(a, due);
        let col = match a {
            Move::Call | Move::Check => Some(MINT),
            Move::RaiseTo(_) => Some(GOLD),
            Move::Fold => None,
        };
        let k = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
            Key::Num7,
        ][i];
        let y = 117. + h * i as f32;
        label(ui, loc(y + h / 2. - 3.), i + 1, 15., MUTED);
        if button(
            ui,
            line(y, h - 7.).with_min_x(b.left() + 25.),
            &caption,
            col,
        ) || key(ui, k)
        {
            return Some(a);
        }
    }
    let t = "Pick a move to follow it. Raise totals include your blind and exclude the ante.";
    let foot = line(b.height() - 54., 54.);
    paragraph(ui, foot, t, MUTED);
    readout(ui, foot, "use totals", || t.into());
    None
}
