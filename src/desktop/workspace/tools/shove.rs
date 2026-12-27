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
    fn solve(&self, cancel: &AtomicBool) -> Reply {
        let number = |s: &str| {
            s.trim()
                .parse::<f64>()
                .map_err(|_| "Use numbers and separate stacks and prizes with commas.")
        };
        let list = |s: &str| s.split(',').map(number).collect::<Result<Vec<_>, _>>();
        let stacks = list(&self.stacks)?;
        let payouts = list(&self.prizes)?;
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
            utility: Utility::Chips,
        };
        let iterations = self
            .rounds
            .trim()
            .parse()
            .map_err(|_| "Use 1 to 100,000 whole rounds.")?;
        let targets = [number(&self.targets[0])?, number(&self.targets[1])?];
        if targets.iter().any(|t| !t.is_finite() || *t < 0.) {
            return Err("Gain targets must be finite and nonnegative.".into());
        }
        let solve = |utility, target| {
            icm::shove::solve(
                Spot { utility, ..spot },
                Limits {
                    iterations,
                    target,
                    ..Limits::default()
                },
                cancel,
            )
        };
        // Solve sequentially so only one matrix of legal deals is resident.
        let chips = solve(Utility::Chips, targets[0])?;
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let prize = solve(Utility::Icm(&payouts), targets[1])?;
        let risk = stacks[spot.active[0]].min(stacks[spot.active[1]]);
        Comparison::new(
            [chips, prize],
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
        heading(ui, pos2(x, top + 15.), "Tournament", 18., TEXT);
        if button(ui, rect(r.right() - 92., top, 92., 30.), "Example", None) {
            *self = Self::default();
            ui.ctx().request_discard("Restore push / fold inputs");
            return Ok(true);
        }
        let mut changed = false;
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
        ] {
            label(ui, pos2(x, y - 13.), title, 13., MUTED);
            field(ui, rect(x, y, w, 30.), title, text, 192);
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
                rect(x, y, w, 43. + space),
                title,
                &mut self.ranges[i],
                RANGE_BYTES,
            );
            y += 68. + space;
        }
        let [chips, prize] = &mut self.targets;
        let third = (w - 12.) / 3.;
        for (i, (title, text)) in [
            ("Rounds", &mut self.rounds),
            ("Chip gain", chips),
            ("Prize gain", prize),
        ]
        .into_iter()
        .enumerate()
        {
            let left = x + i as f32 * (third + 6.);
            label(ui, pos2(left, y - 13.), title, 13., MUTED);
            field(ui, rect(left, y, third, 31.), title, text, 24);
        }
        label(
            ui,
            pos2(x, y + 50.),
            "Target gain per seat, per deal",
            13.,
            MUTED,
        );
        label(
            ui,
            pos2(x, y + 70.),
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
        let edit = self.draft.edit(ui, r);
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
                "Solving for chips first, then tournament prizes on this Mac.",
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
        let hints = [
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
        ];
        for (i, (title, copy)) in hints.iter().enumerate() {
            let y = guide.top() + 120. + i as f32 * 110.;
            heading(ui, pos2(guide.left(), y), title, 17., TEXT);
            paragraph(ui, guide.with_min_y(y + 22.), copy, MUTED);
        }
    }
}
