//! Prepare an editable draft from the full reached ranges, without training.
use super::*;
use crate::desktop::model::{Compact, Limits};
use std::sync::atomic::AtomicBool;
use wsolver::{postflop::Preflight, table::sampled::Report};

pub(super) struct Preview {
    setup: Setup,
    counts: [usize; 2],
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
        let tree = setup.tree()?;
        let quote = Preflight::new(tree.spot().clone(), setup.limits.sharing(), stop)?
            .estimate(Compact::Stock.schedule())?;
        Ok(Self {
            setup,
            counts: reach.counts,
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
        button_seat: usize,
        report: &Report,
        busy: bool,
    ) -> Option<Setup> {
        let s = &self.setup;
        ui.label(
            RichText::new(format!(
                "{}     ·     Pot {} ({} bb)     ·     Effective stack {} bb",
                s.board,
                cash(flop.pot),
                s.pot,
                s.stack
            ))
            .font(bold(18.))
            .color(MINT),
        );
        let line = flop
            .line
            .iter()
            .map(|&(_, i, a)| format!("Seat {} {}", seats[i], name(a)))
            .collect::<Vec<_>>()
            .join("   /   ");
        ui.label(line);
        ui.separator();
        ui.strong("Ranges at the flop");
        for (i, role, range) in [
            (1 - button_seat, "Out of position · BB", &s.oop),
            (button_seat, "In position · Button", &s.ip),
        ] {
            ui.label(format!(
                "{role}    ·    Seat {}    ·    {} behind    ·    {} hands",
                seats[i],
                cash(flop.behind[i].into()),
                self.counts[i]
            ));
            ui.add(Label::new(RichText::new(range).color(MUTED)).truncate());
        }
        let pct = 100. * self.probability;
        let chance = if pct < 0.000001 {
            "below 0.000001%".into()
        } else {
            format!("{pct:.6}%")
        };
        ui.colored_label(MINT,format!("Line chance on this flop   {chance}     ·     {} of {} compatible deals have positive weight",self.positive,self.legal));
        ui.label("Each hand keeps its starting weight times that player’s action frequencies. Each side’s largest weight becomes 1. Study removes card conflicts when pairing hands.");
        ui.colored_label(MUTED, format!("Seed {}   ·   {} updates   ·   {} training deals   ·   No unsupported play on positive paths. The preflop model checks down. Rare lines can be unreliable.",report.seed,report.iterations,report.accepted));
        ui.separator();
        ui.strong("New flop study   ·   Compact Stock   ·   No rake");
        ui.label("Both players can bet half the pot on each street. No raises. Bets reaching 95% of the stack go all-in. The gap target applies only to this separate solve.");
        let cap = s.limits.max_memory_mb;
        let fits = self.bytes <= (cap as usize) << 20;
        ui.colored_label(if fits{MUTED}else{GOLD},format!("Estimate with reports   {:.1} MiB of {cap} MiB    ·    1 worker    ·    0.1% goal    ·    500 rounds or 10 s",self.bytes as f64/1048576.));
        if !fits {
            ui.colored_label(GOLD,"These ranges exceed the limit. Go back, choose narrower starting ranges and price again. That changes the model.");
        } else if busy {
            ui.label("Wait for Study to finish.");
        } else {
            ui.add_space(6.);
            ui.label("Replacing Study clears unsaved work. You can edit before solving. Review keeps your price.");
            let (_, b) = ui.allocate_space(vec2(174., 38.));
            if button(ui, b, "Replace Study", Some(MINT)) && !repeating(ui) {
                return Some(s.clone());
            }
        }
        None
    }
}
