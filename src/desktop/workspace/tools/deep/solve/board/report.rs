use super::pending::Work;
use super::*;
use wsolver::table::external::board::{Checkup, Duel};
mod sampled;

pub(super) enum ResultSet {
    Exact(Duel),
    Sample(Checkup),
}

pub(super) type Check = Work<ResultSet>;

impl Study {
    pub(super) fn open_report(&mut self, ui: &Ui, head: Rect) -> bool {
        let exact = self.fit.policy().board().line().game().stacks.len() == 2;
        let go = rect(head.right() - 654., head.top(), 168., head.height());
        if !button(ui, go, "Strategy check", None) && !key(ui, Key::I) {
            return false;
        }
        self.checking = true;
        self.report.get_or_insert_with(|| {
            let count = self.prices.draws.clamp(1024, 8192);
            let f = self.fit.clone();
            Work::start(move |stop| {
                let cfg = f.plan().config();
                if exact {
                    f.policy()
                        .heads_up(cfg.threads, cfg.max_memory_mb, stop)?
                        .map(ResultSet::Exact)
                } else {
                    // Beyond both price blocks. Each actor gets a search
                    // and a disjoint test, including the last odd seat.
                    f.checkup(262_144, count, stop)?.map(ResultSet::Sample)
                }
                .ok_or_else(|| "Check stopped.".into())
            })
        });
        ui.ctx().request_discard("Check the whole betting round");
        true
    }

    pub(super) fn check(&mut self, ui: &Ui, head: Rect, area: Rect) {
        heading(ui, head.left_center(), "Strategy check", 20., TEXT);
        let check = self.report.as_mut().unwrap();
        let seats = self.fit.policy().board().line().game().stacks.len();
        let msg = if seats == 2 {
            "Checking both players against all compatible hands and runouts. The earlier ranges stay fixed."
        } else {
            "Finding a change for each player and testing it on separate deals. Earlier actions and ranges stay fixed."
        };
        if check.update(ui, head, area, msg, "Back to prices") {
            if !matches!(check, Work::Done(_)) {
                self.report = None;
            }
            self.checking = false;
            ui.ctx().request_discard("Close strategy check");
            return;
        }
        let Work::Done(reading) = check else {
            return;
        };
        let board = self.fit.policy().board();
        let root = board.tree().root();
        let pot = root.committed().iter().map(|&a| u64::from(a)).sum::<u64>();
        let cards = board.cards();
        let street = match cards.len() {
            3 => "flop",
            4 => "turn",
            _ => "river",
        };
        let top = format!("Whole {street}    ·    {} bb at the start", amount(pot));
        panel(ui, area);
        let b = area.shrink(24.);
        heading(ui, b.min + vec2(0., 15.), &top, 19., TEXT);
        for (i, &c) in cards.iter().enumerate() {
            card_badge(
                ui,
                rect(b.right() - 245. + 50. * i as f32, b.top() + 1., 45., 28.),
                c,
            );
        }
        readout(ui, b.with_max_y(b.top() + 40.), "strategy scope", || {
            format!("{top}. Board {}.", card_names(cards))
        });
        let panel = b.with_min_y(b.top() + 62.);
        match reading.as_ref() {
            ResultSet::Exact(result) => duel(ui, panel, result, pot),
            ResultSet::Sample(result) => sampled::show(ui, panel, result, seats),
        }
    }
}

fn duel(ui: &Ui, b: Rect, r: &Duel, pot: u64) {
    let gap = r.gap();
    let pct = 100. * gap / pot as f64;
    let title = "Exploitability in this round";
    let reading = format!("{:.6} bb    ·    {pct:.6}% of the pot", gap / 2.);
    let at = |y| b.min + vec2(0., y);
    heading(ui, at(12.), title, 16., MUTED);
    heading(ui, at(51.), &reading, 24., MINT);
    let width = (b.width() - 14.) / 2.;
    for i in 0..2 {
        let who = seat(2, i);
        let region = rect(
            b.left() + i as f32 * (width + 14.),
            b.top() + 91.,
            width,
            132.,
        );
        let line = |y| region.min + vec2(17., y);
        let baseline = format!("Average net    {:+.6} bb", r.net[i] / 2.);
        let gain = format!("Can gain    {:+.6} bb", r.gain[i] / 2.);
        ui.painter().rect_filled(region, 12, WELL);
        heading(ui, line(26.), who, 17., TEXT);
        heading(ui, line(66.), &gain, 18., MINT);
        label(ui, line(102.), &baseline, 15., MUTED);
        readout(ui, region, ("best response", i), || {
            format!("{who}. {gain}. {baseline}.")
        });
    }
    let what = "How much could a player gain against a fixed opponent?";
    let detail = "Either player can change every decision from the start of the round. The average of the two best gains is the gap above. The earlier ranges stay fixed. Later cards go straight to showdown.";
    let count = match r.runouts {
        1 => "All compatible hands on the final board".to_string(),
        n => format!("{n} public runouts before removing private cards"),
    };
    let scope = format!("Two seats dealt in    ·    {count}    ·    No rake");
    heading(ui, at(264.), what, 17., TEXT);
    paragraph(ui, b.with_min_y(b.top() + 293.), detail, TEXT);
    label(ui, b.left_bottom() - vec2(0., 12.), &scope, 14., MUTED);
    readout(ui, b, "exact scope", || {
        format!("{title}. {reading}. {what} {detail} {scope}.")
    });
}
