//! Requests identify a record and a review decision within this import.
//! The worker borrows no editor state. It returns the queue with its report.
mod breakdown;
mod hand;
mod panel;
mod patterns;
pub(super) mod retry;
mod selection;
mod speed;
mod start;

use super::*;
use history::{
    analysis::Assumptions,
    batch::{Report, Session, draft::Draft},
};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicUsize, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};

const SAMPLE: &[u8] = include_bytes!("../../../../examples/session.json");

const CAPACITY: usize = 32;
const GRADE_NOTE: &str = "Grades include the model’s later play. Rare lines can be unreliable even when the target is met.";

fn request(hand_index: usize, decision_index: usize, ranges: &[String; 2]) -> Request {
    let [oop_range, ip_range] = ranges.clone();
    Request {
        hand_index,
        decision_index,
        assumptions: Assumptions {
            oop_range,
            ip_range,
            target_exploitability: None,
            threads: None,
            max_iterations: None,
        },
    }
}

fn check_ranges(ranges: &[String; 2]) -> Result<(), String> {
    if ranges
        .iter()
        .any(|s| s.trim().is_empty() || s.len() > 16 * 1024)
    {
        return Err("Enter both street-start ranges, up to 16 KiB each.".into());
    }
    Ok(())
}

#[derive(Default)]
struct Progress {
    done: AtomicUsize,
    cancel: AtomicBool,
}

struct Job {
    progress: Arc<Progress>,
    total: usize,
    jobs: usize,
    reply: Receiver<(Session, Result<Report, String>)>,
    retired: bool,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.progress.cancel.store(true, Ordering::Relaxed);
    }
}

enum Jump {
    Copies { include_queue: bool },
    Request(usize),
    Replay(usize, Cursor),
}

enum Preview {
    Matches(Box<selection::Preview>),
    Hand(Box<hand::Preview>),
}

#[derive(Default)]
pub(super) struct Queue {
    pub open: bool,
    open_board: bool,
    restored: bool,
    confirming_reset: bool,
    // Two sample requests target the same choice with different ranges.
    pub inspected: Option<usize>,
    requests: Vec<Request>,
    seconds: Option<f64>,
    speed: speed::Speed,
    job: Option<Job>,
    report: Option<Report>,
    view: breakdown::View,
    patterns: Option<Box<patterns::Page>>,
    focus: Option<Id>,
    retry: Option<retry::Drill>,
    preview: Option<Preview>,
    error: Option<String>,
    scroll_to: Option<usize>,
}

impl Queue {
    pub fn accepts_drop(&self) -> bool {
        self.open
            && !self.confirming_reset
            && !self.speed.open
            && self.retry.is_none()
            && self.preview.is_none()
            && self.patterns.is_none()
            && matches!(self.view, breakdown::View::All)
    }

    pub fn replacement_summary(&self) -> Option<String> {
        // While grading, the worker owns the requests until poll restores them.
        let (n, status) = match &self.job {
            Some(job) if !job.retired => (job.total, " · Grading in progress"),
            _ if self.report.is_some() => (self.requests.len(), " · Session report"),
            _ if !self.requests.is_empty() => (self.requests.len(), ""),
            _ => return None,
        };
        let noun = if n == 1 { "decision" } else { "decisions" };
        Some(format!("{n} queued {noun}{status}"))
    }

    pub fn count(&self) -> usize {
        self.requests.len()
    }

    pub fn draft(&self, records: &[Record]) -> Result<Draft, &'static str> {
        if self.busy() {
            return Err("Wait for grading to finish before saving the queue.");
        }
        Draft::capture(records, &self.requests, self.seconds, self.speed.jobs)
    }

    pub fn resume(&mut self, saved: history::batch::draft::Restored) {
        self.reset();
        let session = saved.session;
        self.speed.jobs = saved.jobs;
        self.requests = session.requests;
        self.restored = true;
        self.seconds = session.max_seconds;
        self.scroll_to = Some(0);
        self.open = true;
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }

    pub fn reset(&mut self) {
        // Keep the slot occupied until the old solve actually exits.
        let mut job = self.job.take();
        if let Some(job) = &mut job {
            job.retired = true;
            job.progress.cancel.store(true, Ordering::Relaxed);
        }
        *self = Self {
            job,
            ..Self::default()
        };
    }

    pub fn index(&self, hand: usize, decision: usize) -> Option<usize> {
        let matches = |r: &Request| (r.hand_index, r.decision_index) == (hand, decision);
        self.inspected
            .filter(|&i| self.requests.get(i).is_some_and(matches))
            .or_else(|| self.requests.iter().position(matches))
    }

    pub fn invalidate(&mut self) {
        self.restored = false;
        self.report = None;
        self.view = breakdown::View::All;
        self.patterns = None;
        self.focus = None;
        self.retry = None;
        self.error = None;
    }

    pub fn save(
        &mut self,
        hand_index: usize,
        decision_index: usize,
        ranges: &[String; 2],
    ) -> Result<(), String> {
        check_ranges(ranges)?;
        self.open = true;
        let item = if let Some(i) = self.index(hand_index, decision_index) {
            let a = &mut self.requests[i].assumptions;
            if a.oop_range == ranges[0] && a.ip_range == ranges[1] {
                return Ok(());
            }
            a.oop_range.clone_from(&ranges[0]);
            a.ip_range.clone_from(&ranges[1]);
            i
        } else {
            if self.requests.len() == CAPACITY {
                self.error = Some("Session full. Remove a decision before adding another.".into());
                return Ok(());
            }
            self.requests
                .push(request(hand_index, decision_index, ranges));
            self.requests.len() - 1
        };
        self.invalidate();
        self.scroll_to = Some(item);
        Ok(())
    }

    fn remove(&mut self, i: usize) {
        self.requests.remove(i);
        self.inspected = self
            .inspected
            .filter(|&item| item != i)
            .map(|item| if item > i { item - 1 } else { item });
        self.invalidate();
    }

    fn start(&mut self, ctx: &Context, records: Arc<[Record]>) {
        self.invalidate();
        let session = Session {
            requests: std::mem::take(&mut self.requests),
            max_seconds: self.seconds,
        };
        let jobs = self.speed.jobs;
        let progress = Arc::new(Progress::default());
        let (tx, reply) = mpsc::channel();
        self.job = Some(Job {
            progress: progress.clone(),
            total: session.requests.len(),
            jobs,
            reply,
            retired: false,
        });
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = session.analyze_with_jobs(&records, jobs, |done| {
                progress.done.store(done, Ordering::Relaxed);
                ctx.request_repaint();
                progress.cancel.load(Ordering::Relaxed)
            });
            let _ = tx.send((session, result));
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        let Some(job) = &self.job else { return };
        match job.reply.try_recv() {
            Err(TryRecvError::Empty) => return,
            _ if job.retired => (),
            Err(TryRecvError::Disconnected) => {
                self.error = Some("Session stopped. Queue the decisions again.".into())
            }
            Ok((session, result)) => {
                self.requests = session.requests;
                self.scroll_to = Some(0);
                match result {
                    Ok(report) => self.report = Some(report),
                    Err(e) => self.error = Some(e),
                }
            }
        }
        self.job = None;
    }
}

impl Table {
    pub(in super::super) fn open_board_report(&mut self) {
        self.queue.open = true;
        self.queue.open_board = !self.queue.busy();
    }

    pub(super) fn session(&mut self, ui: &mut Ui, bar: Rect) {
        self.grade.poll();
        self.queue.poll();
        if self.draft.is_some() {
            return;
        }
        let b = bar
            .with_min_x(bar.right() - 192.)
            .with_max_x(bar.right() - 116.);
        let boards = bar.with_min_x(bar.right() - 294.).with_max_x(b.left() - 8.);
        if !self.queue.busy() && button(ui, boards, "Board report", None) && !repeating(ui) {
            self.open_board_report();
        }
        let q = &mut self.queue;
        if button(ui, b, "Session", q.report.is_some().then_some(MINT)) {
            q.open = true;
        }
        if !q.open {
            return;
        }
        // Suppress the rest of Review, including the recorded action and any later cards.
        let private = q.retry.is_some() || q.preview.is_some();
        if private {
            ui.set_invisible();
        }
        let modal = Modal::new(Id::unique("review session"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(if private {
                BG
            } else {
                Color32::from_black_alpha(185)
            })
            .show(ui.ctx(), |ui| {
                if let Some(mut preview) = q.preview.take() {
                    let outcome = match &mut preview {
                        Preview::Matches(m) => {
                            m.show(ui, &self.hands, &self.filter, q, &self.grade.ranges)
                        }
                        Preview::Hand(h) => h.show(ui, &self.hands, q),
                    };
                    match outcome {
                        Some(true) => {
                            let start = q.requests.len();
                            match preview {
                                Preview::Matches(m) => q.requests.extend(m.requests()),
                                Preview::Hand(h) => {
                                    q.requests.extend(h.requests().take(CAPACITY - start))
                                }
                            }
                            q.invalidate();
                            q.scroll_to = Some(start);
                        }
                        Some(false) => (),
                        None => q.preview = Some(preview),
                    }
                    None
                } else {
                    let open_board = std::mem::take(&mut q.open_board);
                    if open_board {
                        q.start_board_report(ui, &self.hands, &self.filter);
                    }
                    let jump = q.draw(
                        ui,
                        &self.hands,
                        self.source,
                        self.grade.busy(),
                        &self.filter,
                        (self.selected, self.cursor),
                    );
                    if open_board {
                        // Let the modal register its controls before requesting focus.
                        q.focus = Some(ui.make_persistent_id("By board"));
                        ui.ctx().request_repaint();
                    }
                    jump
                }
            });
        if let Some(jump) = modal.inner {
            let (index, cursor, item) = match jump {
                Jump::Copies { include_queue } => {
                    q.open = false;
                    self.copies = Some(archive::Copies::from_session(include_queue));
                    ui.ctx()
                        .request_discard("Open Review copies from a session");
                    return;
                }
                Jump::Request(i) => {
                    let req = &q.requests[i];
                    let d = self.hands[req.hand_index]
                        .review
                        .as_ref()
                        .and_then(|r| r.decisions.get(req.decision_index));
                    (req.hand_index, d.map(Cursor::at), Some(i))
                }
                Jump::Replay(index, cursor) => (index, Some(cursor), None),
            };
            if self
                .filter
                .hits
                .binary_search_by_key(&index, |h| h.index)
                .is_err()
            {
                self.filter.clear(&self.hands);
            }
            self.filter.reset_scroll = true;
            self.selected = index;
            self.reveal = false;
            self.cursor = cursor.unwrap_or_default();
            let demo = self.source == Source::Examples
                && index == example().hand_index
                && self.cursor.street == Street::River as usize;
            self.grade.reset(demo);
            if let Some(i) = item
                && cursor.is_some()
            {
                self.grade.restore(&q.requests[i].assumptions);
            }
            q.inspected = item;
            q.open = false;
        } else if modal.should_close() && !q.busy() {
            if q.speed.open {
                q.close_speed(ui);
            } else if std::mem::take(&mut q.confirming_reset) {
                ui.ctx().request_discard("Keep the session");
            } else if let Some(preview) = &mut q.preview {
                let nested = match preview {
                    Preview::Matches(m) => m.back(),
                    Preview::Hand(_) => false,
                };
                if !nested {
                    q.preview = None;
                }
            } else {
                q.open = q.retry.take().is_some() || q.back_from_patterns() || q.view.back();
            }
        }
    }
}
