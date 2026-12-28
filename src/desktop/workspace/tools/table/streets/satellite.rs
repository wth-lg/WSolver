//! Compare the same fixed river bet under both objectives, independent of the editor.
use super::{Panel, Screen, amount, percent};
use crate::desktop::paint::*;
use chop_solver::{cards::Card, equity::combo_cards};
use eframe::egui::{Key, Modifiers, Popup, Rect, Ui, pos2, vec2};
use std::sync::atomic::AtomicBool;
use wsolver::table::{
    Action::{Call, Check, Fold, RaiseTo},
    Game, Menu,
    deals::streets::{Street, exact},
    streets::{Postflop, Tree},
    train::{
        Options, PrizeOptions, TournamentField,
        streets::{Plan, Report},
    },
};

pub(super) struct Lesson {
    board: Vec<Card>,
    hand: [Card; 2],
    stacks: Vec<u32>,
    paid: Vec<u32>,
    chips: [f64; 2],
    qualify: [f64; 2],
    pick: Option<usize>,
}

pub(super) fn compare(cancel: &AtomicBool) -> Result<Lesson, String> {
    let game = Game {
        stacks: vec![5, 6, 5],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        raises: vec![],
        allow_limps: true,
    };
    let menu = Postflop {
        river: vec![Menu {
            to: vec![],
            all_in: true,
        }],
        ..Default::default()
    };
    let tree = Tree::after_preflop(&game, &menu, &[(0, Call), (1, Fold), (2, Check)], 64)?;
    let worlds = exact(
        &["QhQs", "6h6s", "JdJc,JsJc,QdQc,KdKc,KhKc,KsKc,KhKd,KsKd"],
        &[("2c3d7h8s9c", 1.)],
        1,
        cancel,
    )?
    .ok_or("Stopped")?;
    let plan = Plan::new(&tree, &worlds, 1, 8, cancel)?.ok_or("Stopped")?;
    let field = TournamentField::new(&game.stacks, &[7], &[1., 1.])?;
    let facing = tree.root().play(2, RaiseTo(3))?;
    if facing.actor() != Some(0) || !facing.choices().map(|(a, _)| a).eq([Fold, Call]) {
        return Err("The button needs a fold or call decision.".into());
    }
    let row = plan.row(facing.index(), 0).ok_or("Missing button hand.")?;
    // The first average uses a uniform policy. Later rounds would let the
    // big blind adapt its betting range and change the question.
    let values = |report: &Report| -> Result<[f64; 2], String> {
        let Some([fold, call]) = report.row(row.index).and_then(|h| h.action_ev) else {
            return Err("This river bet has no response values.".into());
        };
        Ok([*fold, *call])
    };
    let cash = plan
        .solve(
            Options {
                threads: 1,
                max_iterations: 1,
                max_memory_mb: 8,
                target_ticks: None,
            },
            cancel,
        )?
        .ok_or("Stopped")?;
    let prizes = plan
        .solve_field(
            &field,
            PrizeOptions {
                threads: 1,
                max_iterations: 1,
                max_memory_mb: 8,
                target_prize: None,
            },
            cancel,
        )?
        .ok_or("Stopped")?;
    Ok(Lesson {
        board: worlds[0].board(Street::River).to_vec(),
        hand: combo_cards(worlds[0].combos()[0] as usize),
        stacks: field.stacks().to_vec(),
        paid: facing.committed().to_vec(),
        chips: values(&cash)?,
        qualify: values(&prizes.changes)?.map(|change| prizes.baseline[0] + change),
        pick: None,
    })
}

impl Panel {
    pub(super) fn satellite(&mut self, ui: &Ui, row: Rect, area: Rect, gap: f32) {
        let ready = ui.is_enabled()
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && !Popup::is_any_open(ui.ctx())
            && ui.input(|i| i.focused);
        let key = |k| ready && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        let escape = key(Key::Escape);
        if escape {
            self.satellite.stop();
        }
        if self.satellite.running(
            ui,
            row,
            area,
            "Comparing the river bet…",
            "Pricing the same hands for chips and tickets",
        ) {
            return;
        }
        if escape
            || button(
                ui,
                row.with_max_x(row.left() + 148.),
                "Back to editor",
                None,
            )
        {
            self.satellite = Screen::First;
            ui.ctx().request_discard("Return to the unchanged draft");
            return;
        }
        heading(
            ui,
            row.left_center() + vec2(169., 0.),
            "Satellite   ·   Four players, two tickets",
            19.,
            TEXT,
        );
        right(
            ui,
            row.right_center(),
            "Fixed example   ·   Escape to return",
            14.,
            MUTED,
        );
        match &mut self.satellite {
            Screen::Ready(s) => {
                let a = area.with_max_x(area.center().x - gap / 2.);
                let b = area.with_min_x(area.center().x + gap / 2.);
                panel(ui, a);
                panel(ui, b);
                s.table(ui, a.shrink(20.));
                s.question(ui, b.shrink(20.), key);
            }
            Screen::Error(e) => paragraph(ui, area.shrink(20.), e, CORAL),
            _ => unreachable!(),
        }
    }
}

impl Lesson {
    fn table(&self, ui: &Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 14.), "River", 22., TEXT);
        right(
            ui,
            pos2(r.right(), y + 14.),
            format!("Pot   {} chips", self.paid.iter().sum::<u32>()),
            18.,
            MINT,
        );
        let felt = rect(x, y + 44., r.width(), (r.height() * 0.25).min(160.));
        ui.painter().rect_filled(felt, 12, rgb(18, 57, 58));
        let h = felt.height() - 30.;
        let stride = h * 0.72 + 9.;
        for (i, &c) in self.board.iter().enumerate() {
            card(
                ui,
                rect(
                    felt.center().x + (i as f32 - 2.) * stride - h * 0.36,
                    felt.top() + 15.,
                    h * 0.72,
                    h,
                ),
                c,
            );
        }
        readout(ui, felt, "satellite board", || card_names(&self.board));
        let y = felt.bottom() + 27.;
        for (at, title) in [(0.57, "Start"), (0.78, "Paid"), (1., "Left")] {
            right(ui, pos2(x + r.width() * at, y), title, 14., MUTED);
        }
        label(ui, pos2(x, y), "Chips", 14., MUTED);
        for (i, title) in [
            "1   Button · You",
            "2   Small blind · Fold",
            "3   Big blind · All-in",
            "Outside",
        ]
        .iter()
        .enumerate()
        {
            let cy = y + 32. + i as f32 * 32.;
            let start = self.stacks[i];
            let paid = self.paid.get(i).copied().unwrap_or(0);
            let color = if i == 0 { MINT } else { TEXT };
            heading(ui, pos2(x, cy), title, 15., color);
            for (at, value) in [(0.57, start), (0.78, paid), (1., start - paid)] {
                right(ui, pos2(x + r.width() * at, cy), value, 15., color);
            }
        }
        paragraph(
            ui,
            r.with_min_y(y + 153.),
            "Blinds 1 / 2. You called, the small blind folded sixes (6h 6s) and the big blind checked. The flop and turn checked through. The outside player keeps 7 chips. We assume no play at other tables.",
            MUTED,
        );
    }

    fn question(&mut self, ui: &Ui, r: Rect, key: impl Fn(Key) -> bool) {
        let x = r.left();
        let y = r.top();
        for (i, &card_id) in self.hand.iter().enumerate() {
            card(ui, rect(x + i as f32 * 67., y, 58., 80.), card_id);
        }
        heading(
            ui,
            pos2(x + 146., y + 18.),
            "Seat 1   ·   Button",
            19.,
            TEXT,
        );
        label(
            ui,
            pos2(x + 146., y + 56.),
            "Qh Qs   ·   3 to call, all-in",
            16.,
            MINT,
        );
        paragraph(
            ui,
            r.with_min_y(y + 100.),
            "The big blind went all-in for 3. Assume a 50% bet rate with every hand. Of eight equally likely hands, two are JJ, one is QQ and five are KK.",
            MUTED,
        );
        heading(
            ui,
            pos2(x, y + 174.),
            "Which play gives you a better chance to qualify?",
            17.,
            TEXT,
        );
        let w = (r.width() - 12.) / 2.;
        for (i, (title, k)) in [("1   Fold", Key::Num1), ("2   Call 3", Key::Num2)]
            .into_iter()
            .enumerate()
        {
            if button(
                ui,
                rect(x + i as f32 * (w + 12.), y + 196., w, 40.),
                title,
                (self.pick == Some(i)).then_some(BLUE),
            ) || key(k)
            {
                self.pick = Some(i);
            }
        }
        if let Some(pick) = self.pick {
            let a = r.right() - 134.;
            let b = r.right();
            label(ui, pos2(x, y + 266.), "Action", 14., MUTED);
            right(ui, pos2(a, y + 266.), "Net chips", 14., MUTED);
            right(ui, pos2(b, y + 266.), "Qualify", 14., MUTED);
            for (i, action) in ["Fold", "Call 3"].iter().enumerate() {
                let cy = y + 294. + 30. * i as f32;
                heading(
                    ui,
                    pos2(x, cy),
                    if pick == i {
                        format!("{action}   ·   Your pick")
                    } else {
                        action.to_string()
                    },
                    16.,
                    TEXT,
                );
                right(
                    ui,
                    pos2(a, cy),
                    amount(self.chips[i], 3, true),
                    16.,
                    if i == 1 { MINT } else { TEXT },
                );
                right(
                    ui,
                    pos2(b, cy),
                    percent(self.qualify[i], false),
                    16.,
                    if i == 0 { MINT } else { TEXT },
                );
            }
            let chips = self.chips[1] - self.chips[0];
            let points = 100. * (self.qualify[1] - self.qualify[0]);
            paragraph(
                ui,
                r.with_min_y(y + 351.),
                format!(
                    "Folding keeps 3 chips. Calling wins twice, ties once and busts five times in eight. That gains {chips:.3} chips over folding on average and cuts your chance to qualify by {:.2} percentage points.",
                    -points
                ),
                MINT,
            );
        }
        paragraph(
            ui,
            r.with_min_y(r.bottom() - 43.),
            "Net chips count from before blinds. One round keeps bet rates fixed for both comparisons. Solve game trains your draft separately.",
            BLUE,
        );
    }
}
