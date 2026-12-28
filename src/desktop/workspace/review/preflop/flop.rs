//! Prepare an editable draft from the full reached ranges, without training.
use super::*;
use crate::desktop::model::{Compact, Limits};
use std::sync::atomic::AtomicBool;
use wsolver::{postflop::Preflight, table::sampled::Report};

pub(super) struct Preview {
    setup: Setup,
    counts: [usize; 2],
    starting: [usize; 2],
    board: Vec<u8>,
    probability: f64,
    legal: usize,
    positive: usize,
    bytes: usize,
}

impl Preview {
    pub fn prepare(
        flop: &Flop,
        button: usize,
        report: &Report,
        stop: &AtomicBool,
    ) -> Result<Self, String> {
        let mut reach = flop.reach(report, stop)?;
        // Study always uses OOP, IP. The history keeps its original seat order.
        reach.ranges.swap(1, button);
        let [oop, ip] = reach.ranges;
        let setup = Setup {
            board: flop.board.clone(),
            pot: chips(flop.pot_bb),
            stack: chips(flop.stack_bb),
            oop,
            ip,
            bets: "50".into(),
            menus: None,
            threads: "1".into(),
            target: "0.1".into(),
            limits: Limits {
                compact: Some(Compact::Stock),
                max_memory_mb: 128,
                max_iterations: 500,
                max_seconds: 10,
                isomorphism: false,
                ..Default::default()
            },
            line: Vec::new(),
        };
        let board = setup.cards()?;
        let tree = setup.tree()?;
        let quote = Preflight::new(tree.spot().clone(), setup.limits.sharing(), stop)?
            .estimate(Compact::Stock.schedule())?;
        Ok(Self {
            setup,
            board,
            counts: reach.counts,
            starting: reach.starting,
            probability: reach.probability,
            legal: reach.legal,
            positive: reach.positive,
            bytes: quote.with_reports_bytes,
        })
    }

    pub fn show(
        &self,
        ui: &mut Ui,
        flop: &Flop,
        seats: [u8; 2],
        model: &Model,
        report: &Report,
        busy: bool,
    ) -> Option<Setup> {
        let s = &self.setup;
        let actor = model.tree.node(model.node).unwrap().actor().unwrap();
        let button_seat = model.game.button;
        ui.horizontal(|ui| {
            for &c in &self.board {
                let (_, r) = ui.allocate_space(vec2(34., 44.));
                card(ui, r, c);
            }
            ui.add_space(6.);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{}    ·    Pot {} ({} bb)    ·    Effective stack {} bb",
                        s.board,
                        cash(flop.pot),
                        s.pot,
                        s.stack
                    ))
                    .font(bold(17.))
                    .color(MINT),
                );
                let line = flop
                    .line
                    .iter()
                    .map(|&(_, i, a)| format!("Seat {} {}", seats[i], name(a)))
                    .collect::<Vec<_>>()
                    .join("   /   ");
                ui.label(line);
            });
        });
        ui.add_space(3.);
        ui.separator();
        ui.columns(2, |columns| {
            for (ui, (i, role, range)) in columns.iter_mut().zip([
                (1 - button_seat, "Out of position · BB", &s.oop),
                (button_seat, "In position · Button", &s.ip),
            ]) {
                let you = if i == actor { "   ·   You" } else { "" };
                ui.label(
                    RichText::new(format!("{role}   ·   Seat {}{you}", seats[i])).font(bold(15.)),
                );
                let n = self.counts[i];
                let start = self.starting[i];
                ui.label(format!(
                    "{} behind    ·    Starting hands {start}    ·    Reached {n}",
                    cash(flop.behind[i].into())
                ));
                let mut sample = range.split(',').take(2).collect::<Vec<_>>().join("    ");
                if n > 2 {
                    sample.push_str(&format!("    + {} more", n - 2));
                }
                ui.colored_label(MUTED, sample);
            }
        });
        ui.add_space(4.);
        let pct = 100. * self.probability;
        let chance = if pct < 0.000001 {
            "below 0.000001%".into()
        } else {
            format!("{pct:.6}%")
        };
        ui.colored_label(MINT, format!(
            "Chance of this line given the flop   {chance}     ·     {} of {} compatible deals reach it",
            self.positive, self.legal
        ));
        ui.label("Multiply each starting weight by that player’s action frequencies. We scale each side’s largest weight to 1. Study pairs hands without reusing cards.");
        ui.colored_label(MUTED, format!(
            "Seed {}   ·   {} updates   ·   {} training deals   ·   All required hands had training support. Rare lines can still be unreliable.",
            report.seed, report.iterations, report.accepted
        ));
        ui.separator();
        ui.label(RichText::new("New flop study   ·   Compact Stock   ·   No rake").font(bold(16.)));
        ui.label("The preflop model checks down. This separate solve allows a half-pot bet on each street and no raises. Bets reaching 95% of the stack go all-in. The gap goal applies only to this solve.");
        let cap = s.limits.max_memory_mb;
        let fits = self.bytes <= (cap as usize) << 20;
        ui.colored_label(if fits { MUTED } else { GOLD }, format!(
            "Estimate with reports   {:.1} MiB of {cap} MiB    ·    {} worker    ·    {}% goal    ·    {} rounds or {} s",
            self.bytes as f64 / 1048576., s.threads, s.target, s.limits.max_iterations, s.limits.max_seconds
        ));
        if !fits {
            ui.colored_label(GOLD, "These ranges exceed the limit. Go back, choose narrower starting ranges and price again. That changes the model.");
        } else if busy {
            ui.label("Wait for Study to finish.");
        } else {
            ui.add_space(6.);
            ui.label("Replacing Study ends live analysis and clears unsaved work. Edit before solving. Review keeps your price.");
            let (_, b) = ui.allocate_space(vec2(174., 38.));
            if button(ui, b, "Replace Study", Some(MINT)) && !repeating(ui) {
                return Some(s.clone());
            }
        }
        None
    }
}
