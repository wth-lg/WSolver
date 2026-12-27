mod bounty;
mod comparison;

use crate::desktop::{fields, paint::*};
use comparison::Comparison;
use eframe::egui::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
};
use wsolver::icm::{
    self,
    shove::{Limits, Spot, Utility},
};

const RANGE_BYTES: usize = 64 * 1024;
type Reply = Result<Comparison, String>;

struct Job {
    cancel: Arc<AtomicBool>,
    reply: Receiver<Reply>,
}

#[derive(Default)]
pub(super) struct PushFold {
    draft: Draft,
    job: Option<Job>,
    screen: Screen,
}

#[derive(Default)]
enum Screen {
    #[default]
    Initial,
    Draft,
    Running,
    Cancelled,
    Failed(String),
    Ready(Box<Comparison>),
}

#[derive(Clone)]
struct Draft {
    bounty: bounty::Options,
    stacks: String,
    prizes: String,
    seats: [String; 2],
    posts: [String; 2],
    ranges: [String; 2],
    rounds: String,
    targets: [String; 2],
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            bounty: bounty::Options::default(),
            stacks: "8,6,6".into(),
            prizes: "60,40".into(),
            seats: ["1".into(), "2".into()],
            posts: ["0.5".into(), "1".into()],
            ranges: ["QdQh".into(), "AcKc".into()],
            rounds: "256".into(),
            targets: ["1e-6".into(), "1e-6".into()],
        }
    }
}

impl Draft {
    fn knockout_example() -> Self {
        let mut draft = Self {
            stacks: "80,120,100".into(),
            prizes: "120,60".into(),
            posts: ["5".into(), "10".into()],
            ranges: ["QdQh".into(), "AcKs".into()],
            ..Self::default()
        };
        draft.bounty.enabled = true;
        draft
    }

    fn solve(&self, cancel: &AtomicBool) -> Reply {
        let number = |s: &str| {
            let value = s.trim().parse::<f64>().map_err(|_| "Enter a number.")?;
            let mantissa = s.split(['e', 'E']).next().unwrap_or_default();
            if value == 0. && mantissa.bytes().any(|c| matches!(c, b'1'..=b'9')) {
                return Err("This amount is too small. Rescale the inputs.");
            }
            Ok(value)
        };
        let list = |s: &str, name: &str| {
            s.split(',')
                .enumerate()
                .map(|(i, item)| number(item).map_err(|e| format!("{name} entry {}. {e}", i + 1)))
                .collect::<Result<Vec<_>, _>>()
        };
        let stacks = list(&self.stacks, "Stack")?;
        let payouts = list(&self.prizes, "Prize")?;
        icm::calculate(&stacks, &payouts)?;
        let seat = |s: &str| {
            s.trim()
                .parse::<usize>()
                .ok()
                .filter(|i| (1..=stacks.len()).contains(i))
                .map(|i| i - 1)
                .ok_or_else(|| format!("Choose seat numbers from 1 to {}.", stacks.len()))
        };
        let spot = Spot {
            stacks: &stacks,
            active: [seat(&self.seats[0])?, seat(&self.seats[1])?],
            posts: [number(&self.posts[0])?, number(&self.posts[1])?],
            ranges: self.ranges.each_ref().map(|s| match s.trim() {
                "*" => "22+,32+,42+,52+,62+,72+,82+,92+,T2+,J2+,Q2+,K2+,A2+",
                s => s,
            }),
            utility: Utility::Icm(&payouts),
        };
        let iterations = self
            .rounds
            .trim()
            .parse()
            .map_err(|_| "Use 1 to 100,000 whole rounds.")?;
        let prize_target = number(&self.targets[1])?;
        let targets = if self.bounty.enabled {
            [prize_target; 2]
        } else {
            [number(&self.targets[0])?, prize_target]
        };
        if targets.iter().any(|t| !t.is_finite() || *t < 0.) {
            return Err("Gain targets must be finite and nonnegative.".into());
        }
        let limits = |target| Limits {
            iterations,
            target,
            ..Limits::default()
        };
        // Solve sequentially so only one matrix of legal deals is resident.
        let (reports, outcomes) = if self.bounty.enabled {
            let heads = list(&self.bounty.heads, "Bounty")?;
            let (reports, outcomes) =
                self.bounty
                    .solve(spot, &heads, limits(prize_target), cancel)?;
            (reports, Some(outcomes))
        } else {
            let chips = icm::shove::solve(
                Spot {
                    utility: Utility::Chips,
                    ..spot
                },
                limits(targets[0]),
                cancel,
            )?;
            if cancel.load(Ordering::Relaxed) {
                return Err("Cancelled".into());
            }
            let prize = icm::shove::solve(spot, limits(prize_target), cancel)?;
            ([chips, prize], None)
        };
        let risk = stacks[spot.active[0]].min(stacks[spot.active[1]]);
        Comparison::new(
            reports,
            outcomes,
            spot.active.map(|i| i + 1),
            spot.posts.map(|p| risk - p),
            targets,
            payouts[0] == payouts.get(stacks.len() - 1).copied().unwrap_or(0.),
        )
    }

    fn edit(&mut self, ui: &mut Ui, r: Rect) -> Result<bool, String> {
        let x = r.left();
        let w = r.width();
        let top = r.top();
        let space = (r.height() - 524.).clamp(0., 180.) / 9.;
        let ko = self.bounty.enabled;
        let mut changed = false;
        let unit = (w - 8.) / 3.;
        for (i, name) in ["Chips / ICM", "Bounties"].into_iter().enumerate() {
            let selected = ko == (i == 1);
            if button(
                ui,
                rect(x + (unit + 4.) * i as f32, top, unit, 30.),
                name,
                selected.then_some(MINT),
            ) && !selected
            {
                self.bounty.enabled = !ko;
                ui.ctx().request_discard("Switch push / fold comparison");
                return Ok(true);
            }
        }
        if button(
            ui,
            rect(r.right() - unit, top, unit, 30.),
            if ko { "KO example" } else { "Example" },
            None,
        ) {
            *self = if ko {
                Self::knockout_example()
            } else {
                Self::default()
            };
            ui.ctx().request_discard("Restore push / fold inputs");
            return Ok(true);
        }
        let mut error = None;
        let mut field = |ui: &mut Ui, r: Rect, name: &str, text: &mut String, limit: usize| {
            changed |= fields::input(ui, r, name, text, limit == RANGE_BYTES);
            if text.len() > limit {
                *text = String::new();
                error = Some(format!("{name} was cleared. The limit is {limit} bytes."));
                ui.ctx().request_discard("Reject oversized input");
            }
        };
        let mut y = top + 54.;
        for (title, text) in [
            ("Stacks including posts  ·  2–10", &mut self.stacks),
            ("Prizes  ·  highest first", &mut self.prizes),
            ("Whole bounties  ·  seat order", &mut self.bounty.heads),
        ]
        .into_iter()
        .take(if ko { 3 } else { 2 })
        {
            label(ui, pos2(x, y - 13.), title, 13., MUTED);
            field(ui, rect(x, y, w, 30.), title, text, 192);
            if ui
                .painter()
                .layout_no_wrap(text.clone(), FontId::proportional(15.), TEXT)
                .size()
                .x
                > w - 16.
            {
                right(ui, pos2(r.right(), y - 13.), "Full list", 12., MINT);
                ui.interact(
                    rect(x, y - 22., w, 19.),
                    ui.scope_id().with(("list", title)),
                    Sense::hover(),
                )
                .on_hover_text(text.replace(',', ", "));
            }
            y += 52. + space;
        }
        let col = (w - 113.) / 2.;
        for (i, role) in ["Shove", "Call"].into_iter().enumerate() {
            let left = x + 39. + i as f32 * (col + 6.);
            label(ui, pos2(left, y - 9.), role, 13., MUTED);
            field(
                ui,
                rect(left, y + 4., col, 30.),
                &format!("{role} seat"),
                &mut self.seats[i],
                2,
            );
            field(
                ui,
                rect(left, y + 40. + space, col, 30.),
                &format!("{role} post"),
                &mut self.posts[i],
                24,
            );
        }
        label(ui, pos2(x, y + 19.), "Seat", 13., TEXT);
        label(ui, pos2(x, y + 55. + space), "Post", 13., TEXT);
        let swap = button(ui, rect(r.right() - 60., y + 4., 60., 30.), "Swap", None);
        if swap {
            self.seats.swap(0, 1);
            ui.ctx().request_discard("Switch active stacks");
        }
        y += 94. + 2. * space;
        let range_height = if ko { 36. } else { 43. } + space;
        for (i, title) in ["Shove range", "Call range"].into_iter().enumerate() {
            label(ui, pos2(x, y - 13.), title, 13., MUTED);
            right(
                ui,
                pos2(r.right(), y - 13.),
                ["QQ:0.5 half weight", "* for all hands"][i],
                13.,
                MUTED,
            );
            field(
                ui,
                rect(x, y, w, range_height),
                title,
                &mut self.ranges[i],
                RANGE_BYTES,
            );
            y += range_height + 25.;
        }
        let [chips, prize] = &mut self.targets;
        let col = (w + 6.) / if ko { 2. } else { 3. } - 6.;
        for (i, (title, text)) in [
            Some(("Rounds", &mut self.rounds)),
            (!ko).then_some(("Chip gain", chips)),
            Some((
                if ko {
                    "Prize gain target"
                } else {
                    "Prize gain"
                },
                prize,
            )),
        ]
        .into_iter()
        .flatten()
        .enumerate()
        {
            let left = x + i as f32 * (col + 6.);
            label(ui, pos2(left, y - 13.), title, 13., MUTED);
            field(ui, rect(left, y, col, 31.), title, text, 24);
        }
        if !ko {
            label(
                ui,
                pos2(x, y + 50.),
                "Target gain per seat, per deal",
                13.,
                MUTED,
            );
        }
        label(
            ui,
            pos2(x, y + if ko { 45. } else { 70. }),
            format!(
                "One worker  ·  {} s per model",
                Limits::default().time.as_secs()
            ),
            13.,
            MUTED,
        );
        error.map_or(Ok(changed || swap), Err)
    }
}

impl PushFold {
    fn start(&mut self, ctx: &Context) {
        let draft = self.draft.clone();
        let (tx, reply) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        self.job = Some(Job {
            reply,
            cancel: cancel.clone(),
        });
        self.screen = Screen::Running;
        let ctx = ctx.clone();
        thread::spawn(move || {
            let _ = tx.send(draft.solve(&cancel));
            ctx.request_repaint();
        });
    }

    fn poll(&mut self) {
        let Some(job) = &self.job else { return };
        let reply = match job.reply.try_recv() {
            Ok(r) => r,
            Err(TryRecvError::Disconnected) => Err("The worker stopped. Try again.".into()),
            Err(TryRecvError::Empty) => return,
        };
        if !job.cancel.load(Ordering::Relaxed) {
            self.screen = match reply {
                Ok(result) => Screen::Ready(Box::new(result)),
                Err(error) => Screen::Failed(error),
            };
        }
        self.job = None;
    }

    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        self.poll();
        let form = body.with_max_x(body.left() + (body.width() * 0.27).clamp(270., 344.));
        let rest = body.with_min_x(form.right() + gap);
        panel(ui, form);
        let r = form.shrink(14.);
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("push fold").max_rect(body));
        let mut edit = self.draft.edit(ui, r);
        let ko = self.draft.bounty.enabled;
        let rest = if ko {
            let bar = rest.with_max_y(rest.top() + 32.);
            if self.draft.bounty.controls(ui, bar) {
                ui.ctx().request_discard("Change knockout pricing");
                edit = edit.map(|_| true);
            }
            if let Screen::Ready(result) = &mut self.screen {
                result.toggle(ui, bar.with_min_x(bar.right() - 154.));
            } else {
                right(ui, bar.right_center(), "vs regular ICM", 14., MUTED);
            }
            rest.with_min_y(bar.bottom() + gap)
        } else {
            rest
        };
        if edit != Ok(false) {
            if let Some(job) = &self.job {
                job.cancel.store(true, Ordering::Relaxed);
            }
            self.screen = edit.err().map_or(Screen::Draft, Screen::Failed);
        }
        let run = r.with_min_y(r.bottom() - 40.);
        if let Some(job) = &self.job {
            if job.cancel.load(Ordering::Relaxed) {
                heading(ui, run.left_center(), "Stopping…", 15., GOLD);
            } else if button(ui, run, "Cancel", Some(GOLD)) {
                job.cancel.store(true, Ordering::Relaxed);
                self.screen = Screen::Cancelled;
            }
        } else if matches!(self.screen, Screen::Initial) || button(ui, run, "Compare", Some(MINT)) {
            self.start(ui.ctx());
            ui.ctx().request_repaint();
        }
        let (title, message, color) = match &mut self.screen {
            Screen::Ready(result) => return result.show(ui, rest, gap),
            Screen::Failed(error) if error.len() > 130 => (
                "Check both ranges",
                "Use commas between hands. Weights must be between zero and one.",
                CORAL,
            ),
            Screen::Failed(error) => ("Check your inputs", error.as_str(), CORAL),
            Screen::Running => (
                "Comparing strategies…",
                if ko {
                    "Solving knockout and regular ICM on this Mac."
                } else {
                    "Solving for chips first, then tournament prizes on this Mac."
                },
                GOLD,
            ),
            Screen::Cancelled => (
                "Comparison cancelled",
                "Choose Compare to start again with these inputs.",
                GOLD,
            ),
            Screen::Initial | Screen::Draft => (
                "Ready to compare",
                "Choose Compare to solve both models with the current inputs.",
                MINT,
            ),
        };
        panel(ui, rest);
        let guide = rest.shrink(24.);
        heading(ui, guide.min + vec2(0., 18.), title, 22., color);
        paragraph(ui, guide.with_min_y(guide.top() + 48.), message, TEXT);
        let hints = if ko {
            [
                (
                    "Try the KO example",
                    "In the KO example, seat 2 covers seat 1. Choose Compare to see why a bounty changes the call with ace-king. Enter 0 for prizes to study bounties alone.",
                ),
                (
                    "Enter whole bounties",
                    "Use each seat’s full bounty, excluding cash already banked. Fixed KO pays the full amount on elimination. PKO pays half and adds half to the winner’s bounty. The champion also collects their own.",
                ),
                (
                    "Choose a future estimate",
                    "Cash only adds immediate awards to ICM. Proportional also estimates future awards by chip share. Only two seats play. One gain target applies to both profiles per deal.",
                ),
            ]
        } else {
            [
                (
                    "Pick the active seats",
                    "Number the stacks from left to right. Swap switches the seats. Posts and ranges stay with their roles. Omitted prizes pay zero.",
                ),
                (
                    "Compare the same hand",
                    "Chip EV measures expected chip changes. ICM converts stack changes to expected prizes assuming equal skill. Folding costs the posted chips.",
                ),
                (
                    "Measure the result",
                    "Each target is the largest gain allowed per deal in that model’s units. Idle stacks can benefit, so small gains do not prove equilibrium.",
                ),
            ]
        };
        for (i, (title, copy)) in hints.iter().enumerate() {
            let y = guide.top() + 120. + i as f32 * 110.;
            heading(ui, pos2(guide.left(), y), title, 17., TEXT);
            paragraph(ui, guide.with_min_y(y + 22.), copy, MUTED);
        }
    }
}
