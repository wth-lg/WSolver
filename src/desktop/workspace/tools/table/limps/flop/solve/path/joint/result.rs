use super::{FULL, Game, ResultView, Spot, bb};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::equity::features::describe;

pub(super) fn rate(v: f64) -> String {
    if v > 0. && v < 0.0001 {
        "<0.01%".to_string()
    } else if v < 1. && v > 0.9999 {
        ">99.99%".to_string()
    } else {
        format!("{:.2}%", 100. * v)
    }
}

fn tracks(ui: &Ui, r: Rect, check: f64) {
    let edge = r.left() + r.width() * check as f32;
    ui.painter().rect_filled(r, 4, GOLD);
    if check > 0. {
        ui.painter().rect_filled(r.with_max_x(edge), 4, MINT);
    }
    if (0.01..0.99).contains(&check) {
        ui.painter()
            .vline(edge, r.y_range(), Stroke::new(2., PANEL));
    }
}

fn price(ui: &mut Ui, r: Rect, g: &Game, spot: Spot, title: &str, key: &str) {
    let chips = g.solved.plan().chips();
    let row = g.start.hand(spot.id()).unwrap();
    let policy = [&row.offers[0], &row.offers[1]];
    let [check, bet] = policy.map(|x| rate(x.frequency));
    let [a, b] = policy.map(|x| format!("{:+.4} bb", (x.played - f64::from(chips.paid[0])) / 2.));
    let gap = g.solved.evaluation().gap() / 2.;
    let cost = bb(spot.bet);
    let pt = |v: f32| pos2(r.left(), r.top() + v);
    heading(ui, pt(12.), title, 18., TEXT);
    right(
        ui,
        pos2(r.right(), pt(12.).y),
        format!("Gap {gap:.4} bb"),
        13.,
        MUTED,
    );
    tracks(
        ui,
        rect(r.left(), r.top() + 35., r.width(), 10.),
        policy[0].frequency,
    );
    heading(ui, pt(69.), format!("Check   {check}"), 16., MINT);
    right(
        ui,
        pos2(r.right(), pt(69.).y),
        format!("Bet {cost} bb   {bet}"),
        16.,
        GOLD,
    );
    label(ui, pt(95.), &a, 16., TEXT);
    right(ui, pos2(r.right(), pt(95.).y), &b, 16., TEXT);
    readout(ui, r, key, || {
        format!("{title}. Check {check}, net {a}. Bet {cost} bb {bet}, net {b}. Gap {gap:.6} bb.")
    });
}

impl ResultView {
    pub(super) fn show(&mut self, ui: &mut Ui, row: Rect, area: Rect) -> [bool; 2] {
        let spot = self.spot;
        let plan = self.both.solved.plan();
        let chips = plan.chips();
        let chance = plan.runouts().chance();
        let [first, last] = chance.seats().map(|s| FULL[s]);
        let title = format!("Turn and river   ·   {first} vs {last}");
        heading(ui, row.left_center(), &title, 18., TEXT);
        readout(
            ui,
            row.with_max_x(row.left() + 390.),
            "comparison title",
            || title.clone(),
        );
        let cut = area.left() + area.width() * 0.43;
        let left = area.with_max_x(cut - 7.);
        let side = area.with_min_x(cut + 7.);
        panel(ui, left);
        panel(ui, side);
        let a = left.shrink(20.);
        let b = side.shrink(21.);
        let board = a.with_max_y(a.top() + (a.height() * 0.39).min(211.));
        ui.painter().rect_filled(board, 11, rgb(14, 56, 60));
        let pot = format!("{} bb in the pot", bb(chips.pot));
        let stack = format!("{} bb left", bb(chips.left[0]));
        heading(ui, board.min + vec2(16., 23.), &pot, 17., TEXT);
        right(ui, board.right_top() + vec2(-16., 23.), &stack, 14., MINT);
        let width = ((board.height() - 65.) * 0.72).min((board.width() - 58.) / 5.);
        let top = board.top() + 47.;
        let x = board.center().x - (5. * width + 32.) / 2.;
        let face = |i| rect(x + i as f32 * (width + 8.), top, width, width / 0.72);
        for (i, &c) in spot.board.iter().enumerate() {
            card(ui, face(i), c);
        }
        let last = face(4);
        outline(ui, last, 7, rgb(67, 117, 119));
        ui.painter()
            .text(last.center(), Align2::CENTER_CENTER, "?", bold(25.), MINT);
        let id = describe(&spot.board, spot.pair).unwrap().label();
        let hero = rect(a.left(), board.bottom() + 20., a.width(), 74.);
        for (i, &c) in spot.pair.iter().enumerate() {
            card(
                ui,
                rect(hero.left() + 61. * i as f32, hero.top(), 54., 74.),
                c,
            );
        }
        heading(ui, hero.min + vec2(136., 21.), first, 19., TEXT);
        label(ui, hero.min + vec2(136., 51.), id, 16., MUTED);
        let mix = self.both.start.mix().unwrap();
        let wager = rate(mix[1].1);
        let range = format!("Your range bets {wager}");
        heading(ui, pos2(a.left(), hero.bottom() + 37.), &range, 17., TEXT);
        let full = rate(self.only.start.mix().unwrap()[1].1);
        let alt = format!("Without a river bet   ·   {full}");
        label(ui, pos2(a.left(), hero.bottom() + 63.), &alt, 14., MUTED);
        let fallback = chance.fallback().iter().sum::<u16>();
        let context = if fallback > 0 {
            format!("{fallback} earlier hand policies used a fallback.")
        } else {
            "Four folded ranges included.".into()
        };
        let config = spot.config;
        let help = format!(
            "{}   ·   {} rounds   ·   No rake",
            config.name(),
            self.both.solved.rounds()
        );
        let terms = format!("River   ·   {}   ·   No raises", config.amount());
        label(ui, pos2(a.left(), a.bottom() - 60.), &terms, 15., TEXT);
        label(ui, pos2(a.left(), a.bottom() - 35.), &help, 14., MUTED);
        label(
            ui,
            pos2(a.left(), a.bottom() - 10.),
            &context,
            14.,
            if fallback > 0 { GOLD } else { MUTED },
        );
        readout(ui, a, "turn seat", || {
            format!(
                "Board {}. {pot}. {stack}. {first} holds {}. {id}. {range}. {alt}. {terms}. {help}. {context}",
                card_names(&spot.board),
                card_names(&spot.pair)
            )
        });
        heading(
            ui,
            b.min + vec2(0., 14.),
            "What changes with a river bet?",
            23.,
            TEXT,
        );
        let note = format!(
            "Net results include the {} bb already paid.",
            bb(chips.paid[0])
        );
        label(ui, b.min + vec2(0., 45.), &note, 15., MUTED);
        readout(ui, b.with_max_y(b.top() + 53.), "read net", || {
            format!("What changes with a river bet? {note}")
        });
        let h = (b.height() - 147.) * 0.5;
        let top = b.top() + 66.;
        let prices = |i: f32| rect(b.left(), top + h * i, b.width(), 113.);
        price(
            ui,
            prices(0.),
            &self.both,
            spot,
            "River betting allowed",
            "joint values",
        );
        let y = top + h * 0.5 + 54.;
        ui.painter().hline(b.x_range(), y, Stroke::new(1., LINE));
        price(
            ui,
            prices(1.),
            &self.only,
            spot,
            "No river bets",
            "single values",
        );
        let foot = b.with_min_y(b.bottom() - 72.);
        ui.painter().rect_filled(foot, 9, WELL);
        let row = &self.both.start.hand(spot.id()).unwrap().offers;
        let diff = (row[1].played - row[0].played).abs() / 2.;
        let text = format!("With river betting, the choices are {diff:.3} bb apart.");
        let more = "The gap measures the whole game from this turn.";
        heading(ui, foot.min + vec2(14., 21.), &text, 15., TEXT);
        label(ui, foot.min + vec2(14., 49.), more, 14., MUTED);
        readout(
            ui,
            foot.with_max_x(foot.right() - 140.),
            "read difference",
            || format!("{text} {more}"),
        );
        let history = button(
            ui,
            rect(a.right() - 137., a.bottom() - 75., 137., 35.),
            "Action history",
            None,
        );
        let guide = button(
            ui,
            rect(foot.right() - 133., foot.center().y - 19., 121., 38.),
            "Read guide",
            Some(BLUE),
        );
        [history, guide]
    }
}
