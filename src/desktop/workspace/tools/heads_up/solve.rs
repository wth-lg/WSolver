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
        heads_up::{CLASSES, Chart, MAX_NODES, Options, Prepared, Reach},
    },
};

pub(super) enum Page {
    Decision(Chart),
    End(Box<Reach>),
}

pub(super) struct Book {
    pub tree: Tree,
    // Charts omit unsupported hands. Preserve every row of the returned
    // average so a later board is always conditioned on the complete policy.
    pub rows: Vec<Vec<f64>>,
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
    let mut rows = vec![Vec::new(); tree.node_count()];
    let mut pages = Vec::with_capacity(tree.node_count());
    for (index, matrix) in rows.iter_mut().enumerate() {
        let node = tree.node(index).unwrap();
        pages.push(if node.actor().is_some() {
            matrix.reserve_exact(CLASSES * node.choices().len());
            for class in 0..CLASSES {
                matrix.extend_from_slice(report.policy.row(node, class).expect("trained decision"));
            }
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
        rows,
        tree,
    })
}

pub(super) struct Job<T> {
    cancel: Arc<AtomicBool>,
    result: Receiver<Result<T, String>>,
}

impl<T> Job<T> {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn start(
        ctx: &Context,
        work: impl FnOnce(&AtomicBool) -> Result<T, String> + Send + 'static,
    ) -> Result<Self, String>
    where
        T: Send + 'static,
    {
        let (tx, result) = mpsc::sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let ctx = ctx.clone();
        std::thread::Builder::new()
            .name("heads-up charts".into())
            .spawn(move || {
                let _ = tx.send(work(&flag));
                ctx.request_repaint();
            })
            .map_err(|_| "Could not start the chart worker.")?;
        Ok(Self { cancel, result })
    }

    // Keep the slot until a cancelled worker drains, even if the user
    // selects the exact same stack or flop in the meantime.
    pub fn poll(slot: &mut Option<Self>) -> Option<Result<T, String>> {
        let job = slot.as_ref()?;
        let result = match job.result.try_recv() {
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("The chart worker stopped.".into()),
            Ok(reply) => reply,
        };
        let publish = !job.cancel.load(Ordering::Relaxed);
        *slot = None;
        publish.then_some(result)
    }
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.cancel();
    }
}

pub(super) const STACKS: [u32; 3] = [8, 12, 20];

#[derive(Default)]
pub(super) struct Library {
    books: [Option<Arc<Book>>; STACKS.len()],
    job: Option<Job<(usize, Book)>>,
    pub error: Option<String>,
}

impl Library {
    pub fn cancel(&mut self) {
        if let Some(job) = &self.job {
            job.cancel();
        }
        self.error = None;
    }

    pub fn open(&mut self, ctx: &Context, stack: usize) -> Option<&Arc<Book>> {
        if let Some(reply) = Job::poll(&mut self.job) {
            match reply {
                Ok((index, book)) => self.books[index] = Some(Arc::new(book)),
                Err(message) => self.error = Some(message),
            }
        }
        if self.books[stack].is_none() && self.error.is_none() && self.job.is_none() {
            match Job::start(ctx, move |stop| Ok((stack, solve(STACKS[stack], stop)?))) {
                Ok(job) => self.job = Some(job),
                Err(message) => self.error = Some(message),
            }
        }
        self.books[stack].as_ref()
    }
}
