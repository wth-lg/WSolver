//! Prepare every public line from one frozen average. Clicking a hand or
//! following a bet only looks up an existing page on the UI thread.
use eframe::egui::Context;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};
use wsolver::{
    postflop::update::Schedule,
    table::{
        Game, Menu, Tree,
        heads_up::{Chart, MAX_NODES, Options, Prepared, Reach},
    },
};

pub(super) enum Page {
    Decision(Chart),
    End(Box<Reach>),
}

pub(super) struct Book {
    pub tree: Tree,
    pub pages: Vec<Page>,
    pub iterations: u32,
    pub gap_bb: f64,
}

fn solve(bb: u32, cancel: &AtomicBool) -> Result<Book, &'static str> {
    let game = Game {
        stacks: vec![2 * bb; 2],
        button: 0,
        small_blind: 1,
        big_blind: 2,
        ante: 0,
        allow_limps: true,
        raises: [vec![5], vec![15], vec![]]
            .map(|to| Menu { to, all_in: true })
            .into(),
    };
    let tree = Tree::new(&game, MAX_NODES)?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(4)
        .build()
        .map_err(|_| "Could not start the chart workers.")?;
    let mut prepared = Prepared::new(&tree, &pool, cancel)?.ok_or("Cancelled")?;
    let options = Options {
        schedule: Schedule::Stock,
        max_iterations: 256,
        target_ticks: None,
    };
    let report = prepared.train(options, cancel)?.ok_or("Cancelled")?;
    let mut pages = Vec::with_capacity(tree.node_count());
    for index in 0..tree.node_count() {
        pages.push(if tree.node(index).unwrap().actor().is_some() {
            Page::Decision(
                prepared
                    .chart(&report.policy, index, cancel)?
                    .ok_or("Cancelled")?,
            )
        } else {
            let reach = prepared
                .reach(&report.policy, index, cancel)?
                .ok_or("Cancelled")?;
            Page::End(Box::new(reach))
        });
    }
    Ok(Book {
        iterations: report.iterations,
        gap_bb: report.evaluation.mean_gain / 2.,
        pages,
        tree,
    })
}

struct Job {
    stack: usize,
    cancel: Arc<AtomicBool>,
    result: Receiver<Result<Book, &'static str>>,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub(super) const STACKS: [u32; 3] = [8, 12, 20];

#[derive(Default)]
pub(super) struct Library {
    books: [Option<Book>; STACKS.len()],
    job: Option<Job>,
    pub error: Option<&'static str>,
}

impl Library {
    pub fn cancel(&mut self) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.error = None;
    }

    // A cancelled worker retains its slot until it replies. A rapid switch
    // back to the same stack must also discard the cancelled generation.
    pub fn open(&mut self, ctx: &Context, stack: usize) -> Option<&Book> {
        if let Some(job) = &self.job {
            let reply = match job.result.try_recv() {
                Err(TryRecvError::Empty) => return self.books[stack].as_ref(),
                Err(TryRecvError::Disconnected) => Err("The chart worker stopped."),
                Ok(reply) => reply,
            };
            if job.stack == stack && !job.cancel.load(Ordering::Relaxed) {
                match reply {
                    Ok(book) => self.books[stack] = Some(book),
                    Err(message) => self.error = Some(message),
                }
            }
            self.job = None;
        }
        if self.books[stack].is_none() && self.error.is_none() {
            let (tx, result) = mpsc::sync_channel(1);
            let cancel = Arc::new(AtomicBool::new(false));
            let flag = cancel.clone();
            let ctx = ctx.clone();
            let start = std::thread::Builder::new()
                .name("heads-up charts".into())
                .spawn(move || {
                    let _ = tx.send(solve(STACKS[stack], &flag));
                    ctx.request_repaint();
                });
            if start.is_ok() {
                self.job = Some(Job {
                    stack,
                    cancel,
                    result,
                });
            } else {
                self.error = Some("Could not start the chart worker.");
            }
        }
        self.books[stack].as_ref()
    }
}
