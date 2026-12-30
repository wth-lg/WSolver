//! Follow the legal actions around a six-seat table.
mod extra;
mod flop;
pub(super) use flop::shelf::Shelf;
mod methods;
mod practice;
mod prices;
mod seats;
mod sizes;
mod squeeze;
use super::{
    Screen,
    hands::{Grid, action_color, color, rate},
};
use crate::desktop::{model::class, paint::*};
use eframe::egui::*;
use sizes::Totals;
pub(super) use squeeze::Panel as Squeeze;
use std::sync::{Arc, LazyLock};
use wsolver::table::{
    Action, Game, Menu, Node, Tree,
    sampled::six::{Decision, Opening, Profile, Rule},
};

const SHORT: [&str; 6] = ["UTG", "HJ", "CO", "BTN", "SB", "BB"];
const FULL: [&str; 6] = [
    "Under the gun",
    "Hijack",
    "Cutoff",
    "Button",
    "Small blind",
    "Big blind",
];
const HANDS: [usize; 5] = [0, 1, 27, 99, 163];
type Line = Vec<(usize, Action)>;

fn bb(n: u32) -> String {
    format!("{}", n as f64 / 2.)
}
fn game(totals: Totals) -> Game {
    Game {
        stacks: vec![200; 6],
        button: 3,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        allow_limps: true,
        raises: vec![Menu {
            to: totals.amounts().collect(),
            all_in: false,
        }],
    }
}
fn preset(i: usize, totals: Totals) -> Line {
    let mut line: Line = (0..[0, 2, 5, 5][i]).map(|s| (s, Action::Call)).collect();
    if i == 3 {
        line.push((5, Action::RaiseTo(totals.high())));
    }
    line
}
#[derive(Default)]
pub(super) struct Panel {
    screen: Screen<Lesson>,
    editor: Option<sizes::Editor>,
    requested: bool,
}

impl Panel {
    pub(super) fn request_sizes(&mut self) {
        self.requested = self.editor.is_none();
    }
    pub(super) fn stop(&self) {
        self.screen.stop();
        if let Some(editor) = &self.editor {
            editor.pending.stop();
        }
    }
}

trait Setup: Copy + Send + 'static {
    const THREE_BETS: bool;
    const SPOTS: [&'static str; 4];
    const RETURN: &'static str;
    fn prepare(self) -> (Game, wsolver::table::sampled::Options);
    fn removed(self, line: &Line) -> Option<usize>;
    fn preset(self, i: usize) -> Line;
}

impl Setup for Totals {
    const THREE_BETS: bool = false;
    const SPOTS: [&'static str; 4] = ["First to act", "Two limps", "Five limps", "Face a raise"];
    const RETURN: &'static str = "Return to five limps";
    fn prepare(self) -> (Game, wsolver::table::sampled::Options) {
        (game(self), self.options())
    }
    fn removed(self, line: &Line) -> Option<usize> {
        self.removed(line)
    }
    fn preset(self, i: usize) -> Line {
        preset(i, self)
    }
}

struct Lesson<T = Totals> {
    totals: T,
    line: Line,
    hand: usize,
    grid: bool,
    profile: Arc<Profile>,
    prices: prices::Prices,
    methods: methods::Comparison,
    extra: extra::Extra,
    practice: practice::Practice,
    flop: Option<flop::Panel>,
}

fn train<T: Setup>(totals: T, previous: Option<&Lesson<T>>) -> Screen<Lesson<T>> {
    let mut line = previous.map_or_else(|| totals.preset(2), |p| p.line.clone());
    let hand = previous.map_or(27, |p| p.hand);
    let grid = previous.is_some_and(|p| p.grid);
    let rule = previous.map_or(Rule::Linear, |p| p.profile.rule());
    if let Some(i) = totals.removed(&line) {
        line.truncate(i);
    }
    Screen::launch(move |stop| {
        let (game, opts) = totals.prepare();
        let profile = Opening::new(&game)?
            .train_rule(opts, rule, stop)?
            .ok_or("Training stopped.")?;
        profile.tree().replay(&line)?;
        let profile = Arc::new(profile);
        Ok(Lesson {
            totals,
            line,
            hand,
            grid,
            prices: prices::Prices::new(&profile),
            profile,
            methods: methods::Comparison::default(),
            extra: extra::Extra::default(),
            practice: practice::Practice::default(),
            flop: None,
        })
    })
}

// Price every action against a check or call when available. A player
// opening a raise-first-in pot can only fold or raise. The tree lists Fold first.
fn reference(actions: &[Action]) -> (usize, &'static str) {
    actions
        .iter()
        .enumerate()
        .find_map(|(i, a)| match a {
            Action::Check => Some((i, "Check")),
            Action::Call => Some((i, "Call")),
            _ => None,
        })
        .unwrap_or((0, "Fold"))
}

fn raise_label(actions: &[Action], a: Action) -> String {
    if let Action::RaiseTo(t) = a
        && matches!(actions, [.., Action::RaiseTo(_), Action::RaiseTo(_)])
    {
        return format!("Raise {}", bb(t));
    }
    match a {
        Action::Check => "Check",
        Action::Call => "Call",
        Action::Fold => "Fold",
        Action::RaiseTo(_) => "Raise",
    }
    .to_owned()
}

fn range(ui: &Ui, r: Rect, node: Node<'_>, d: &Decision, hand: &mut usize, focus: bool) {
    panel(ui, r);
    let b = r.shrink(16.);
    let pot = bb(node.bets().iter().sum());
    let active = node.live_mask().count_ones();
    let who = format!("{} hands", FULL[d.actor]);
    let state = format!("Pot {pot} bb   ·   {active} in");
    heading(ui, b.min + vec2(0., 12.), &who, 18., TEXT);
    right(ui, b.right_top() + vec2(0., 12.), &state, 15., MUTED);
    readout(ui, b.with_max_y(b.top() + 32.), "spot", || {
        format!("{who}. {state}.")
    });
    Grid {
        actions: &d.actions,
        focus,
        pool: None,
    }
    .draw(
        ui,
        b.with_min_y(b.top() + 42.).with_max_y(b.bottom() - 62.),
        hand,
        |i| {
            let row = &d.classes[i];
            (row.coverage.counterfactual > 0).then(|| row.strategy())
        },
    );
    let y = b.bottom() - 36.;
    for (i, &a) in d.actions.iter().enumerate() {
        let label = raise_label(&d.actions, a);
        let x = b.left() + i as f32 * b.width() / d.actions.len() as f32;
        ui.painter()
            .rect_filled(rect(x, y - 5., 16., 10.), 3, action_color(&d.actions, a));
        heading(ui, pos2(x + 24., y), label, 14., TEXT);
    }
    let tip = "Browse with the arrow keys   ·   s same suit   ·   o different suits";
    label(ui, b.left_bottom() - vec2(0., 9.), tip, 14., MUTED);
    readout(ui, b.with_min_y(y - 12.), "grid help", || {
        let labels = d
            .actions
            .iter()
            .map(|&a| raise_label(&d.actions, a))
            .collect::<Vec<_>>()
            .join(", ");
        format!("Bars from left to right in big blinds. {labels}. {tip}")
    });
}

fn intro(ui: &Ui, r: Rect, error: Option<&str>) -> bool {
    panel(ui, r);
    let b = r.shrink(23.);
    let at = |y| b.min + vec2(0., y);
    heading(ui, at(10.), "BIG BLIND", 13., MINT);
    heading(ui, at(50.), "Five calls. Your turn.", 26., TEXT);
    paragraph(
        ui,
        b.with_min_y(at(80.).y),
        "You have already posted 1 bb. Everyone matched it. What happens if you check or raise?",
        TEXT,
    );
    for (i, (title, tip)) in [
        ("Check for free", "See a flop with six players."),
        (
            "Raise to 2.5 bb",
            "Add 1.5 bb. The first caller gets another turn.",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let tile = Rect::from_min_size(at(142. + 82. * i as f32), vec2(b.width(), 72.));
        ui.painter().rect_filled(tile, 10, WELL);
        heading(
            ui,
            tile.left_top() + vec2(14., 22.),
            title,
            16.,
            [MINT, GOLD][i],
        );
        label(ui, tile.left_top() + vec2(14., 49.), tip, 14., MUTED);
    }
    let note = error.unwrap_or(
        "Train all six seats on 491,520 local deals. One raise size, no rake and no postflop bets.",
    );
    paragraph(
        ui,
        b.with_min_y(b.bottom() - 112.),
        note,
        if error.is_some() { CORAL } else { MUTED },
    );
    readout(ui, b.with_max_y(b.bottom() - 57.), "introduction", || {
        format!("Five calls. Your turn. Check for free, or add 1.5 bb to raise to 2.5 bb. {note}")
    });
    button(
        ui,
        b.with_min_y(b.bottom() - 46.),
        if error.is_some() {
            "Retry training"
        } else {
            "Train six seats"
        },
        Some(MINT),
    )
}

pub(super) fn show(ui: &mut Ui, body: Rect, gap: f32, app: &mut Panel) {
    let row = body.with_max_y(body.top() + 36.);
    let area = body.with_min_y(row.bottom() + gap);
    let screen = &mut app.screen;
    if let Some(editor) = &mut app.editor {
        if editor.pending.running(
            ui,
            row,
            area,
            "Training six seats…",
            "Training a new game with these opening totals",
        ) {
            return;
        }
        if matches!(editor.pending, Screen::Ready(_)) {
            *screen = std::mem::take(&mut editor.pending);
            app.editor = None;
            ui.ctx().request_discard("Show new game");
        } else {
            let previous = match &*screen {
                Screen::Ready(old) => Some(old.as_ref()),
                _ => None,
            };
            if editor.show(ui, row, area, gap, previous) {
                app.editor = None;
                ui.ctx().request_discard("Close sizes");
            }
            return;
        }
    }
    if screen.running(
        ui,
        row,
        area,
        "Training six seats…",
        "Dealing 491,520 hands on this Mac",
    ) {
        return;
    }
    if std::mem::take(&mut app.requested) {
        let current = match screen {
            Screen::Ready(study) => study.totals,
            _ => sizes::BASE,
        };
        app.editor = Some(sizes::Editor::new(current));
        ui.ctx().request_discard("Open the raise picker");
        return;
    }
    let left = area.with_max_x(area.left() + area.width() * 0.524);
    let right = area.with_min_x(left.right() + gap);
    if let Screen::Ready(study) = screen {
        if study.review(ui, row, left, right) {
            return;
        }
        if button(ui, row.with_max_x(row.left() + 94.), "Raise sizes", None) {
            app.editor = Some(sizes::Editor::new(study.totals));
            ui.ctx().request_discard("Edit opening totals");
            return;
        }
        study.show(ui, row, left, right);
        return;
    }
    heading(ui, row.left_center(), "Limp pots", 20., TEXT);
    if button(
        ui,
        row.with_min_x(row.right() - 148.),
        "Raise sizes",
        Some(BLUE),
    ) {
        app.editor = Some(sizes::Editor::new(sizes::BASE));
        ui.ctx().request_discard("Set opening totals");
        return;
    }
    static TABLE: LazyLock<Tree> = LazyLock::new(|| Tree::new(&game(sizes::BASE), 2048).unwrap());
    let line = preset(2, sizes::BASE);
    seats::draw(ui, left, TABLE.replay(&line).unwrap(), &line, false);
    let error = if let Screen::Error(e) = screen {
        Some(e.as_str())
    } else {
        None
    };
    if intro(ui, right, error) {
        *screen = train(sizes::BASE, None);
        ui.ctx().request_discard("Train six seats");
    }
}

impl<T: Setup> Lesson<T> {
    fn review(&mut self, ui: &mut Ui, row: Rect, left: Rect, right: Rect) -> bool {
        if let Some(panel) = &mut self.flop {
            if panel.show(ui, row, left, right, &self.profile, &self.line) {
                self.flop = None;
                ui.ctx().request_discard("Restore the last preflop action");
            }
            return true;
        }
        if self.practicing(ui, row, left, right) {
            return true;
        }
        if self.extra.open {
            let before = self.hand;
            self.extra
                .show(ui, row, left, right, &mut self.hand, &mut self.prices);
            if self.hand != before {
                self.prices.all = false;
            }
            return true;
        }
        let before = self.profile.rule();
        if self.methods.show(ui, row, left, right, &mut self.profile) {
            if before != self.profile.rule() {
                self.prices = prices::Prices::new(&self.profile);
                self.extra = extra::Extra::default();
            }
            return true;
        }
        false
    }

    fn show(&mut self, ui: &Ui, row: Rect, left: Rect, right: Rect) {
        for (i, name) in T::SPOTS.into_iter().enumerate() {
            let r = rect(
                row.left() + 100. + i as f32 * 106.,
                row.top(),
                100.,
                row.height(),
            );
            let line = self.totals.preset(i);
            if button(ui, r, name, (self.line == line).then_some(BLUE)) {
                self.line = line;
                ui.ctx().request_discard("Change opening line");
            }
        }
        if !self.line.is_empty() && button(ui, row.with_min_x(row.right() - 99.), "Undo move", None)
        {
            self.line.pop();
            ui.ctx().request_discard("Undo last seat");
        }
        let node = self.profile.tree().replay(&self.line).unwrap();

        panel(ui, right);
        let r = right.shrink(20.);
        let Some(actor) = node.actor() else {
            seats::draw(ui, left, node, &self.line, T::THREE_BETS);
            let count = node.live_mask().count_ones();
            let (title, detail) = if count == 1 {
                let winner = node.live_mask().trailing_zeros() as usize;
                let won = node.bets().iter().sum::<u32>() - node.bets()[winner];
                (
                    format!("{} wins the pot", FULL[winner]),
                    format!(
                        "Everyone else folded. The winner gets back {} bb and wins {} bb from the other seats.",
                        bb(node.bets()[winner]),
                        bb(won)
                    ),
                )
            } else {
                (format!("{count} players see the flop"),"No more betting in this study. The solver deals five board cards and divides the pot among the best hands.".to_owned())
            };
            heading(ui, r.min + vec2(0., 24.), &title, 22., TEXT);
            paragraph(ui, r.with_min_y(r.top() + 53.), &detail, MUTED);
            readout(ui, r.with_max_y(r.top() + 130.), "last move", || {
                format!("{title}. {detail}")
            });
            let back = r.with_min_y(r.bottom() - 46.);
            let can_bet = count > 1 && node.bets().iter().all(|&paid| paid < 200);
            if can_bet {
                let intro = r.with_min_y(r.top() + 153.).with_max_y(back.top() - 72.);
                let hint = "Want to play on? Take these bets and all six ranges into a separate flop study. Your preflop results stay the same.";
                paragraph(ui, intro, hint, TEXT);
                readout(ui, intro, "Continue past preflop", || hint.into());
                if button(
                    ui,
                    back.translate(vec2(0., -56.)),
                    "Study this flop",
                    Some(MINT),
                ) {
                    self.flop = Some(flop::Panel::default());
                    ui.ctx().request_discard("Study the flop after this action");
                    return;
                }
            }
            if button(ui, back, T::RETURN, (!can_bet).then_some(MINT)) {
                self.line = self.totals.preset(2);
                ui.ctx().request_discard("Return to the big blind");
            }
            return;
        };
        if !self.line.is_empty()
            && button(
                ui,
                rect(row.left() + 776., row.top(), 107., row.height()),
                "Train here",
                Some(BLUE),
            )
        {
            self.extra.start(&self.profile, node.index());
            ui.ctx().request_discard("Compare extra training");
            return;
        }
        let d = self.profile.decision(node.index()).unwrap();
        let switch = button(
            ui,
            rect(row.left() + 524., row.top(), 124., row.height()),
            if self.grid {
                "Show table"
            } else {
                "All 169 hands"
            },
            Some(MINT),
        );
        if switch {
            self.grid = !self.grid;
            ui.ctx().request_discard("Change hand view");
        }
        let previous_hand = self.hand;
        if self.grid {
            range(ui, left, node, d, &mut self.hand, switch)
        } else {
            seats::draw(ui, left, node, &self.line, T::THREE_BETS);
            let practice =
                Rect::from_center_size(left.center_top() + vec2(-16., 30.), vec2(134., 32.));
            if button(ui, practice, "Practice here", None) {
                self.start_practice();
                ui.ctx().request_discard("Hide strategy");
                return;
            }
        }
        let title = format!("{} to act", FULL[actor]);
        let paid = node.bets()[actor];
        let owed = node.bets().iter().max().unwrap() - paid;
        let cost = if d.actions.contains(&Action::Check) {
            "Check for free".to_owned()
        } else if d.actions.contains(&Action::Call) {
            format!("{} bb to call", bb(owed))
        } else {
            "Raise or fold".to_owned()
        };
        let caption = format!(
            "{} bb already in   ·   {cost}   ·   {}",
            bb(paid),
            methods::name(self.profile.rule())
        );
        heading(ui, r.min + vec2(0., 14.), &title, 22., TEXT);
        label(ui, r.min + vec2(0., 45.), &caption, 15., MUTED);
        readout(
            ui,
            r.with_max_y(r.top() + 60.).with_max_x(r.right() - 136.),
            "player price",
            || format!("{title}. {caption}."),
        );
        let width = (r.width() - 24.) / 5.;
        for (i, h) in HANDS.into_iter().enumerate() {
            if button(
                ui,
                rect(
                    r.left() + (width + 6.) * i as f32,
                    r.top() + 72.,
                    width,
                    34.,
                ),
                &class(h),
                (self.hand == h).then_some(BLUE),
            ) {
                self.hand = h;
                self.prices.all = false;
                ui.ctx().request_discard("Sample another hand");
            }
        }
        if self.hand != previous_hand {
            self.prices.all = false;
        }
        if self.prices.show(ui, r, node.index(), self.hand) {
            return;
        }
        let cards = example(self.hand);
        for (i, c) in cards.into_iter().enumerate() {
            card(
                ui,
                rect(r.left() + i as f32 * 38., r.top() + 126., 34., 48.),
                c,
            );
        }
        let row = &d.classes[self.hand];
        let mix = format!("{}   ·   Trained frequency", class(self.hand));
        let seen = row.coverage.counterfactual;
        let help = if seen == 0 {
            "No training support for this hand.".to_owned()
        } else {
            let combos = if self.hand / 13 == self.hand % 13 {
                6
            } else if self.hand / 13 < self.hand % 13 {
                4
            } else {
                12
            };
            let deals = if seen == 1 { "deal" } else { "deals" };
            format!(
                "{seen} supporting {deals}   ·   {}/{combos} combos",
                row.trained_combos()
            )
        };
        heading(ui, r.min + vec2(87., 139.), &mix, 16., TEXT);
        label(
            ui,
            r.min + vec2(87., 163.),
            &help,
            14.,
            if seen < 100 { GOLD } else { MUTED },
        );
        readout(
            ui,
            r.with_min_y(r.top() + 121.).with_max_y(r.top() + 174.),
            "actor",
            || format!("{mix}. Sample cards, {}. {help}", card_names(&cards)),
        );
        let step = if d.actions.len() == 4 {
            ((r.height() - 255.) / 4.).min(62.)
        } else {
            62.
        };
        for (i, (a, child)) in node.choices().enumerate() {
            let extra = bb(child.bets()[actor] - paid);
            let (name, ink) = match a {
                Action::Fold => ("Fold".into(), color(a)),
                Action::Check => ("Check".into(), MINT),
                Action::Call => (format!("Call {extra} bb"), MINT),
                Action::RaiseTo(t) => (
                    if T::THREE_BETS && paid + owed > 2 {
                        format!("3-bet to {} bb", bb(t))
                    } else {
                        format!("Raise to {} bb", bb(t))
                    },
                    action_color(&d.actions, a),
                ),
            };
            let tile = rect(
                r.left(),
                r.top() + 196. + i as f32 * step,
                r.width(),
                step - 7.,
            );
            let response = hit(ui, tile, ("move", node.index(), i));
            ui.painter().rect_filled(
                tile,
                10,
                if response.hovered() {
                    rgb(37, 51, 66)
                } else {
                    WELL
                },
            );
            outline(
                ui,
                tile,
                10,
                if response.has_focus() {
                    TEXT
                } else if response.hovered() {
                    ink
                } else {
                    LINE
                },
            );
            let val = if row.coverage.counterfactual > 0 {
                rate(row.strategy()[i])
            } else {
                "Untrained".into()
            };
            if row.coverage.counterfactual > 0 {
                let base = rect(
                    tile.left() + 14.,
                    tile.bottom() - 10.,
                    tile.width() - 28.,
                    3.,
                );
                ui.painter().rect_filled(base, 2, LINE);
                let len = base.width() * row.strategy()[i] as f32;
                if len >= 0.5 {
                    ui.painter()
                        .rect_filled(base.with_max_x(base.left() + len), 2, ink);
                }
            }
            let add = if matches!(a, Action::RaiseTo(_)) {
                format!("Add {extra} bb")
            } else {
                String::new()
            };
            heading(ui, tile.left_center() + vec2(14., -3.), &name, 16., ink);
            label(ui, tile.left_center() + vec2(156., -3.), &add, 14., MUTED);
            ui.painter().text(
                tile.right_center() - vec2(16., 3.),
                Align2::RIGHT_CENTER,
                &val,
                bold(16.),
                TEXT,
            );
            response.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("{name}   {add}   {val}"))
            });
            if response.clicked() {
                self.line.push((actor, a));
                ui.ctx().request_discard("Next seat");
                return;
            }
        }
        let text = if self.grid {
            "Support counts deals where opponents could play this line. Gold flags fewer than 100. No bar means no training support."
        } else if seen < 100 {
            "Few deals support this hand. Treat these frequencies with caution. Each seat keeps its whole range. No postflop bets."
        } else {
            "Choose a move to continue. Each seat keeps its whole range. No betting on or after the flop."
        };
        paragraph(ui, r.with_min_y(r.bottom() - 56.), text, MUTED);
        readout(ui, r.with_min_y(r.bottom() - 56.), "hand context", || {
            text.to_owned()
        });
    }
}

fn example(i: usize) -> [u8; 2] {
    let (x, y) = ((i / 13) as u8, (i % 13) as u8);
    [4 * (12 - x.min(y)), 4 * (12 - x.max(y)) + u8::from(x >= y)]
}
