//! One fixed heads-up shove. Both assumptions use the same physical showdowns.
use super::{Job, lesson::action, report::cards};
use crate::desktop::paint::*;
use chop_solver::cards::Card;
use eframe::egui::*;
use std::sync::{LazyLock, atomic::AtomicBool};
use wsolver::{
    equity::omaha::{
        Combo, parse_hand,
        preflop::{self, BOARDS_PER_PAIR, Pair},
    },
    pot_limit::{
        Action,
        preflop::{Game, Status},
    },
};

const GAME: Game = Game {
    button: 0,
    stacks: [16, 16],
    small_blind: 1,
    big_blind: 2,
};

struct Spot {
    hero: [Card; 4],
    hands: [[Card; 4]; 3],
    paid: [u32; 2],
    pot: u32,
    call: u32,
    final_pot: u32,
}

static SPOT: LazyLock<Spot> = LazyLock::new(|| {
    let line = GAME
        .replay(&[
            (0, Action::RaiseTo(6)),
            (1, Action::RaiseTo(GAME.stacks[1])),
        ])
        .expect("lesson line");
    let Status::Decision(d) = line.status() else {
        unreachable!("button faces a shove")
    };
    let called = line
        .play(GAME.button, Action::Call(d.call))
        .expect("lesson call");
    let hand = |s| parse_hand(s).expect("lesson hand");
    Spot {
        hero: hand("Ac7d9hJs"),
        hands: ["AsAhKsKh", "KdKcQdJc", "AcKcQcJd"].map(hand),
        paid: line.committed(),
        pot: line.pot(),
        call: d.call,
        final_pot: called.settlement().expect("called all-in").contested,
    }
});

type Counts = [Pair; 2];

fn share(p: Pair) -> f64 {
    f64::from(2 * p.wins + p.ties) / f64::from(2 * BOARDS_PER_PAIR)
}

fn count(cancel: &AtomicBool) -> Result<Counts, String> {
    // Start with equal weights. Apply the chosen shove rates only after card removal.
    let combo = |cards| Combo { cards, weight: 1. };
    let result = preflop::exact(
        [&[combo(SPOT.hero)], &SPOT.hands.map(combo)],
        Default::default(),
        cancel,
    )?
    .ok_or("Counting stopped.")?;
    match result.pairs.as_slice() {
        [a, b] if a.hands == [0, 0] && b.hands == [0, 1] => Ok([*a, *b]),
        _ => Err("The hands no longer match this lesson.".into()),
    }
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Mix {
    #[default]
    A,
    B,
}

impl Mix {
    fn rates(self) -> [f64; 2] {
        match self {
            Self::A => [1., 0.125],
            Self::B => [0.125, 1.],
        }
    }

    fn equity(self, counts: Counts) -> f64 {
        let [a, b] = self.rates();
        (share(counts[0]) * a + share(counts[1]) * b) / (a + b)
    }

    fn next(self) -> (Self, &'static str) {
        match self {
            Self::A => (Self::B, "Try mix B"),
            Self::B => (Self::A, "Try mix A"),
        }
    }
}

#[derive(Clone, Copy)]
enum Choice {
    Fold,
    Call,
}

#[derive(Default)]
pub struct Lesson {
    pub focus_prompt: bool,
    mix: Mix,
    step: Step,
}

enum Step {
    Blind(Option<Counts>),
    Counting(Choice, Job<Counts>),
    Error(String),
    Review(Choice, Counts),
}

impl Default for Step {
    fn default() -> Self {
        Self::Blind(None)
    }
}

impl Lesson {
    fn reset(&mut self, mix: Mix) {
        self.mix = mix;
        // Dropping a pending job cancels it and retires its receiver.
        self.step = match self.step {
            Step::Review(_, counts) => Step::Blind(Some(counts)),
            Step::Blind(counts) => Step::Blind(counts),
            _ => Step::Blind(None),
        };
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        if let Step::Counting(choice, job) = &self.step
            && let Some(done) = job.poll()
        {
            self.step = match done {
                Ok(counts) => Step::Review(*choice, counts),
                Err(error) => Step::Error(error),
            };
        }
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("Omaha preflop").max_rect(body));
        let left = body.with_max_x(body.left() + body.width() * 0.46);
        let range = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, range);
        let r = left.shrink(24.);

        let h = deal(ui, r);
        let repeat = ui.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key {
                        pressed: true,
                        repeat: true,
                        ..
                    }
                )
            })
        });
        let y = r.bottom() - 48.;
        let footer = r.with_min_y(h + 6.).with_max_y(y - 8.);
        let prompt = ui.interact(
            footer,
            ui.make_persistent_id("prompt"),
            Sense::focusable_noninteractive(),
        );
        if self.focus_prompt
            && ui.is_enabled()
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        {
            prompt.request_focus();
            self.focus_prompt = false;
        }
        if prompt.has_focus() {
            outline(ui, footer.expand2(vec2(9., 0.)), 9, GOLD);
        }

        let result = match self.step {
            Step::Review(_, counts) => Some(counts),
            _ => None,
        };
        let switch = range_table(ui, range.shrink(24.), self.mix, result);
        if !repeat && let Some(mix) = switch {
            self.reset(mix);
            ui.ctx().request_discard("Change Omaha range");
            return;
        }
        self.decision(ui, r.with_min_y(h), &prompt, repeat);
    }

    fn decision(&mut self, ui: &Ui, r: Rect, prompt: &Response, repeat: bool) {
        let describe =
            |msg: &str| prompt.widget_info(|| WidgetInfo::labeled(Role::Label, true, msg));
        let h = r.top();
        let y = r.bottom() - 48.;
        let w = (r.width() - 12.) / 2.;
        let first = rect(r.left(), y, w, 48.);
        let second = first.translate(vec2(w + 12., 0.));
        let x = r.left();
        let call = format!("Call {}", SPOT.call);
        match &self.step {
            Step::Blind(counts) => {
                heading(ui, pos2(x, h + 23.), "Would you call?", 22., TEXT);
                label(
                    ui,
                    pos2(x, h + 56.),
                    "Choose a move for this shove range.",
                    16.,
                    MUTED,
                );
                describe(&format!(
                    "Would you call? You hold {}. Press 1 to fold or 2 to call {} into {}.",
                    card_names(&SPOT.hero),
                    SPOT.call,
                    SPOT.pot
                ));
                let key = |k| {
                    ui.is_enabled()
                        && !ui.ctx().text_edit_focused()
                        && !Popup::is_any_open(ui.ctx())
                        && ui.memory(|m| m.top_modal_layer().is_none())
                        && ui.input_mut(|i| {
                            i.focused && i.modifiers.is_none() && i.consume_key(Modifiers::NONE, k)
                        })
                };
                let fold = action(ui, first, "1    Fold", false);
                let pay = action(ui, second, &format!("2    {call}"), false);
                let choice = if !repeat && (fold || key(Key::Num1)) {
                    Choice::Fold
                } else if !repeat && (pay || key(Key::Num2)) {
                    Choice::Call
                } else {
                    return;
                };
                self.step = if let Some(counts) = counts {
                    Step::Review(choice, *counts)
                } else {
                    match Job::spawn(ui.ctx().clone(), count) {
                        Ok(job) => Step::Counting(choice, job),
                        Err(error) => Step::Error(error),
                    }
                };
            }
            Step::Counting(..) => {
                let msg = "Counting all possible boards…";
                heading(ui, pos2(x, h + 28.), msg, 18., TEXT);
                describe(msg);
                if !action(ui, first, "Cancel", false) || repeat {
                    return;
                }
                self.reset(self.mix);
            }
            Step::Error(error) => {
                let msg = format!("Couldn’t count this hand. {error}");
                paragraph(ui, prompt.rect.shrink(8.), &msg, CORAL);
                describe(&msg);
                if !action(ui, first, "Try again", false) || repeat {
                    return;
                }
                self.reset(self.mix);
            }
            Step::Review(choice, counts) => {
                let equity = self.mix.equity(*counts);
                let picked = match choice {
                    Choice::Fold => "Fold",
                    Choice::Call => &call,
                };
                let delta = equity * f64::from(SPOT.final_pot) - f64::from(SPOT.call);
                let (best, direction, ink) = if delta > 0. {
                    ("Call is better", "above", MINT)
                } else {
                    ("Fold is better", "below", GOLD)
                };
                let title = format!("You chose {picked}   ·   {best}");
                let amount = format!("{delta:+.6} chips");
                heading(ui, pos2(x, h + 23.), &title, 18., TEXT);
                heading(ui, pos2(x, h + 57.), &amount, 27., ink);
                right(ui, pos2(r.right(), h + 57.), "Call vs. fold", 16., MUTED);
                let hand = match self.mix {
                    Mix::A => "AAKK",
                    Mix::B => "KKQJ",
                };
                let why = format!("More {hand} puts your equity {direction} break-even.");
                label(ui, pos2(x, h + 85.), &why, 15., MUTED);
                describe(&format!(
                    "{title}. Call versus fold, {amount} on average. {why}"
                ));
                let (next, name) = self.mix.next();
                if action(ui, first, "Try again", false) && !repeat {
                    self.reset(self.mix);
                } else if action(ui, second, name, true) && !repeat {
                    self.reset(next);
                } else {
                    return;
                }
            }
        }
        prompt.request_focus();
        ui.ctx().request_discard("Refresh Omaha question");
    }
}

fn deal(ui: &Ui, r: Rect) -> f32 {
    let x = r.left();
    let y = r.top();
    let intro = format!(
        "Heads-up Omaha   ·   {} chips each   ·   No rake",
        GAME.stacks[0]
    );
    heading(ui, pos2(x, y + 14.), "Facing a shove", 25., TEXT);
    label(ui, pos2(x, y + 47.), &intro, 16., MUTED);
    let extra = (r.height() - 504.).clamp(0., 140.);
    let felt = rect(x, y + 72., r.width(), 130. + extra * 0.5);
    ui.painter().rect_filled(felt, 14, rgb(19, 55, 57));
    let w = ((felt.height() - 40.) / 1.36).min((felt.width() - 64.) / 4.);
    cards(
        ui,
        pos2(
            felt.center().x - 2. * w - 10.5,
            felt.center().y - w * 0.68 - 2.,
        ),
        w,
        &SPOT.hero,
        &[],
    );
    let blinds = format!(
        "You post {} on the button. The big blind posts {}.",
        GAME.small_blind, GAME.big_blind
    );
    let line = format!(
        "You raise to {}. The big blind shoves to {}.",
        SPOT.paid[0], SPOT.paid[1]
    );
    let top = felt.bottom() + 26. + extra * 0.08;
    label(ui, pos2(x, top), &blinds, 16., TEXT);
    label(ui, pos2(x, top + 26.), &line, 16., TEXT);
    let numbers = [
        ("In the pot", SPOT.pot),
        ("To call", SPOT.call),
        ("Pot if called", SPOT.final_pot),
    ];
    for (i, (name, n)) in numbers.into_iter().enumerate() {
        let pos = pos2(x + r.width() * i as f32 / 3., top + 64. + extra * 0.1);
        label(ui, pos, name, 15., MUTED);
        heading(ui, pos + vec2(0., 26.), n, 23., TEXT);
    }
    let bottom = top + 118. + extra * 0.14;
    ui.painter()
        .hline(r.x_range(), bottom, Stroke::new(1., LINE));
    readout(ui, r.with_max_y(bottom), "line", || {
        format!(
            "{intro}. Your cards, {}. {blinds} {line} Pot {}. Call {} for a pot of {}.",
            card_names(&SPOT.hero),
            SPOT.pot,
            SPOT.call,
            SPOT.final_pot
        )
    });
    bottom
}

fn range_table(ui: &Ui, r: Rect, mix: Mix, result: Option<Counts>) -> Option<Mix> {
    let x = r.left();
    let y = r.top();
    let extra = (r.height() - 504.).clamp(0., 140.);
    let intro = "Equal starting weights   ·   Assumed shove rates";
    heading(ui, pos2(x, y + 14.), "Big blind’s range", 23., TEXT);
    label(ui, pos2(x, y + 47.), intro, 16., MUTED);
    readout(ui, r.with_max_y(y + 62.), "range", || {
        format!("Big blind’s range. {intro}")
    });
    let width = (r.width() - 10.) / 2.;
    let mut switch = None;
    for (i, (kind, name)) in [
        (Mix::A, "Mix A   ·   More AAKK"),
        (Mix::B, "Mix B   ·   More KKQJ"),
    ]
    .into_iter()
    .enumerate()
    {
        let tab = rect(x + i as f32 * (width + 10.), y + 72., width, 42.);
        let b = hit(ui, tab, name);
        let color = nav_tab(ui, &b, name, kind == mix);
        ui.painter().text(
            tab.center() - vec2(0., 1.),
            Align2::CENTER_CENTER,
            name,
            bold(15.),
            color,
        );
        if kind != mix && b.clicked() {
            switch = Some(kind)
        }
    }
    let header = y + 143. + extra * 0.12;
    let rate = x + r.width() * 0.55;
    let portion = if result.is_some() {
        x + r.width() * 0.76
    } else {
        r.right()
    };
    label(ui, pos2(x, header), "Possible hand", 14., MUTED);
    right(ui, pos2(rate, header), "Shove rate", 14., MUTED);
    if result.is_some() {
        right(ui, pos2(portion, header), "Share", 14., MUTED);
        right(ui, pos2(r.right(), header), "Your equity", 14., MUTED);
    } else {
        right(ui, pos2(portion, header), "Share after shove", 14., MUTED);
    }
    let height = 68. + extra * 0.18;
    let rates = mix.rates();
    for (i, hand) in SPOT.hands.iter().enumerate() {
        let row = rect(x, header + 14. + height * i as f32, r.width(), height);
        let mid = row.center().y;
        ui.painter()
            .hline(row.x_range(), row.top(), Stroke::new(1., LINE));
        let w = ((height - 20.) / 1.36).min((r.width() * 0.39 - 21.) / 4.);
        cards(ui, pos2(x, mid - w * 0.68 - 1.), w, hand, &[]);
        let info = if let Some(&chance) = rates.get(i) {
            let frequency = format!("{}%", 100. * chance);
            let part = format!("{:.2}%", 100. * chance / (rates[0] + rates[1]));
            right(ui, pos2(rate, mid), &frequency, 17., TEXT);
            right(ui, pos2(portion, mid), &part, 18., MINT);
            let mut summary = format!("Shoves {frequency}. Share after shove {part}.");
            if let Some(rows) = result {
                let value = format!("{:.2}%", share(rows[i]) * 100.);
                right(ui, pos2(r.right(), mid), &value, 17., TEXT);
                summary.push_str(&format!(" Your equity {value}."));
            }
            summary
        } else {
            let why = "Excluded · You hold the ace of clubs";
            right(ui, pos2(r.right(), mid), why, 15., GOLD);
            why.into()
        };
        readout(ui, row, ("hand", i), || {
            format!("{}. {info}", card_names(hand))
        });
    }
    let foot = r.with_min_y(header + 14. + 3. * height + 8.);
    explanation(ui, foot, mix, result);
    switch
}

fn explanation(ui: &Ui, foot: Rect, mix: Mix, result: Option<Counts>) {
    ui.painter().rect_filled(foot, 10, WELL);
    let at = foot.min + vec2(16., (foot.height() * 0.18).min(37.));
    if let Some(counts) = result {
        let equity = mix.equity(counts);
        let price = 100. * f64::from(SPOT.call) / f64::from(SPOT.final_pot);
        let title = format!("Exact equity   {:.6}%", equity * 100.);
        let cost = format!(
            "{} into {}   ·   {} / {} = {price:.2}% to break even",
            SPOT.call, SPOT.pot, SPOT.call, SPOT.final_pot
        );
        let n = BOARDS_PER_PAIR;
        let boards = format!(
            "{},{:03},{:03} boards per hand   ·   Ties count half",
            n / 1_000_000,
            n / 1000 % 1000,
            n % 1000
        );
        heading(ui, at, &title, 20., MINT);
        label(ui, at + vec2(0., 30.), &cost, 15., TEXT);
        label(ui, at + vec2(0., 55.), &boards, 14., MUTED);
        let rows = counts.map(|p| format!("{} wins, {} ties", p.wins, p.ties));
        let detail = format!("AAKK   {}     ·     KKQJ   {}", rows[0], rows[1]);
        label(ui, at + vec2(0., 82.), &detail, 14., TEXT);
        readout(ui, foot, "equity", || {
            format!("{title}. {cost}. {boards}. {detail}")
        });
    } else {
        let title = match mix {
            Mix::A => "AAKK shoves 8 times as often as KKQJ.",
            Mix::B => "KKQJ shoves 8 times as often as AAKK.",
        };
        let tip = "The share tells you how often you face each hand after the shove. Try both mixes at the same price.";
        heading(ui, at, title, 17., TEXT);
        paragraph(ui, foot.shrink(16.).with_min_y(at.y + 20.), tip, MUTED);
        readout(ui, foot, "assumption", || format!("{title} {tip}"));
    }
}
