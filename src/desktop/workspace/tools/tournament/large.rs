//! A field edit invalidates both snapshots, even if a worker is still finishing.
mod results;

use super::*;
use crate::desktop::fields;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle},
    time::Duration,
};
use wsolver::icm::field::{self, Report};

const WORKERS: usize = 4;
const LIMIT: f64 = 1_000_000_000.;

#[derive(Clone)]
struct Draft {
    stacks: String,
    prizes: String,
    compare: bool,
    transfer: [String; 3],
}

struct Results {
    before: Report,
    prizes: Vec<f64>,
    transfer: Option<Transfer>,
}

struct Transfer {
    from: usize,
    to: usize,
    after: Report,
    others: f64,
}

struct Job {
    // Wait for the old private pool to exit before pricing a replacement preset.
    restart: bool,
    cancel: Arc<AtomicBool>,
    handle: JoinHandle<Result<Results, String>>,
}

pub(super) struct Field {
    draft: Draft,
    seat: String,
    saved: Option<(Draft, String)>,
    job: Option<Job>,
    result: Result<Results, String>,
}

impl Drop for Field {
    fn drop(&mut self) {
        self.cancel();
    }
}

fn values(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
}

fn list(text: &str, chips: bool) -> Result<Vec<f64>, String> {
    if text.split(',').any(|part| part.trim().is_empty()) {
        return Err("Fill each list and remove empty entries between commas.".into());
    }
    values(text)
        .take(field::MAX_PLAYERS + 1)
        .enumerate()
        .map(|(i, s)| {
            if chips {
                s.parse::<u32>()
                    .ok()
                    .filter(|&v| v > 0 && f64::from(v) <= LIMIT)
                    .map(f64::from)
                    .ok_or_else(|| format!("Stack {} needs 1 to 1 billion whole chips.", i + 1))
            } else {
                s.parse::<f64>()
                    .ok()
                    .filter(|&v| {
                        (0.0..=LIMIT).contains(&v)
                            && s.bytes().all(|b| b.is_ascii_digit() || b == b'.')
                            && s.split_once('.').is_none_or(|(_, d)| d.len() <= 2)
                    })
                    .ok_or_else(|| {
                        format!(
                            "Prize {} needs 0 to 1 billion with up to two decimal places.",
                            i + 1
                        )
                    })
            }
        })
        .collect()
}

fn index(s: &str, n: usize) -> Option<usize> {
    s.trim()
        .parse::<usize>()
        .ok()
        .filter(|i| (1..=n).contains(i))
        .map(|i| i - 1)
}

impl Draft {
    fn example() -> Self {
        let stacks = (0..512)
            .map(|i| (10000 + (i * 37 % 181) * 500).to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let prizes = [
            (1, 25000),
            (1, 16000),
            (1, 10000),
            (2, 6000),
            (5, 3000),
            (10, 1500),
            (20, 800),
            (24, 500),
        ]
        .into_iter()
        .flat_map(|(n, p)| std::iter::repeat_n(p.to_string(), n))
        .collect::<Vec<_>>()
        .join(", ");
        Self {
            stacks,
            prizes,
            compare: true,
            transfer: ["512", "1", "30000"].map(String::from),
        }
    }

    fn solve(&self, cancel: &AtomicBool) -> Result<Results, String> {
        let mut stacks = list(&self.stacks, true)?;
        let prizes = list(&self.prizes, false)?;
        field::estimate(&stacks, &prizes, WORKERS).map_err(|error| {
            if prizes.windows(2).any(|p| p[0] < p[1]) {
                "Enter prizes from highest to lowest.".into()
            } else {
                error
            }
        })?;
        let solve = |s: &[f64]| {
            field::calculate(s, &prizes, WORKERS, cancel)?
                .ok_or_else(|| String::from("Calculation cancelled."))
        };
        let (before, transfer) = if self.compare {
            let [from, to, chips] = &self.transfer;
            let n = stacks.len();
            let (Some(from), Some(to)) = (index(from, n), index(to, n)) else {
                return Err(format!("Use seat numbers from 1 to {n}."));
            };
            if from == to {
                return Err("Choose two different seats.".into());
            }
            let amount = chips
                .trim()
                .parse::<u32>()
                .ok()
                .map(f64::from)
                .filter(|&a| a > 0. && a < stacks[from])
                .ok_or_else(|| {
                    format!(
                        "Move whole chips and leave seat {} at least one chip.",
                        from + 1
                    )
                })?;
            if stacks[to] + amount > LIMIT {
                return Err("Keep the receiving stack at or below 1 billion chips.".into());
            }
            let before = solve(&stacks)?;
            stacks[from] -= amount;
            stacks[to] += amount;
            let after = solve(&stacks)?;
            let others = after
                .players
                .iter()
                .zip(&before.players)
                .enumerate()
                .filter(|(i, _)| *i != from && *i != to)
                .map(|(_, (a, b))| a.expected_prize - b.expected_prize)
                .sum();
            (
                before,
                Some(Transfer {
                    from,
                    to,
                    after,
                    others,
                }),
            )
        } else {
            (solve(&stacks)?, None)
        };
        Ok(Results {
            before,
            prizes,
            transfer,
        })
    }
}

impl Field {
    pub(super) fn new() -> Self {
        let mut field = Self {
            draft: Draft {
                stacks: "50, 30, 20".into(),
                prizes: "60, 40".into(),
                compare: true,
                transfer: ["2", "1", "10"].map(String::from),
            },
            result: Err(String::new()),
            job: None,
            seat: "1".into(),
            saved: None,
        };
        field.start();
        field
    }

    fn cancel(&mut self) {
        if let Some(job) = &mut self.job {
            job.restart = false;
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn start(&mut self) {
        self.result = Err("Calculating finish chances…".into());
        if let Some(job) = &mut self.job {
            job.cancel.store(true, Ordering::Relaxed);
            job.restart = true;
            return;
        }
        let draft = self.draft.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        match thread::Builder::new()
            .name("Field ICM".into())
            .spawn(move || draft.solve(&flag))
        {
            Ok(handle) => {
                self.job = Some(Job {
                    handle,
                    cancel,
                    restart: false,
                })
            }
            Err(_) => self.result = Err("Could not start the calculation. Try again.".into()),
        }
    }

    fn poll(&mut self, ui: &Ui) {
        if self.job.as_ref().is_some_and(|j| j.handle.is_finished()) {
            let job = self.job.take().unwrap();
            let result = job.handle.join();
            if job.restart {
                self.start();
            } else if !job.cancel.load(Ordering::Relaxed) {
                self.result = result.unwrap_or_else(|_| {
                    Err("Calculation failed. Check your inputs and try again.".into())
                });
                if let Ok(r) = &self.result
                    && index(&self.seat, r.before.players.len()).is_none()
                {
                    self.seat = "1".into();
                }
            }
        }
        if self.job.is_some() {
            ui.ctx().request_repaint_after(Duration::from_millis(30));
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) -> bool {
        self.poll(ui);
        let left = body.with_max_x(body.left() + (body.width() * 0.39).min(500.));
        let right_panel = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right_panel);
        let a = left.shrink(16.);
        let b = right_panel.shrink(16.);
        heading(ui, a.min + vec2(0., 16.), "Large field", 21., TEXT);
        if button(
            ui,
            rect(a.right() - 112., a.top(), 112., 32.),
            "Exact table",
            None,
        ) {
            self.cancel();
            if self.job.is_some() {
                self.result = Err("Calculation cancelled.".into());
            }
            ui.ctx().request_discard("Return to exact ICM");
            return false;
        }
        let changed = self.draft.edit(ui, a);
        if changed != Ok(false) {
            self.cancel();
            self.result = Err(changed
                .err()
                .unwrap_or("Calculate to see the updated estimates.")
                .into());
        }
        let run = rect(a.left(), a.bottom() - 38., a.width(), 38.);
        let busy = self.job.is_some();
        if button(
            ui,
            run,
            if busy { "Cancel" } else { "Calculate" },
            Some(if busy { GOLD } else { MINT }),
        ) {
            if busy {
                self.cancel();
                self.result = Err("Calculation cancelled.".into());
            } else {
                self.start();
            }
            ui.ctx().request_repaint();
        }
        heading(ui, b.min + vec2(0., 16.), "Prize estimates", 21., TEXT);
        let preset = if self.saved.is_some() {
            "Restore inputs"
        } else {
            "Try 512 seats"
        };
        if button(ui, rect(b.right() - 132., b.top(), 132., 32.), preset, None) {
            if let Some((draft, seat)) = self.saved.take() {
                self.draft = draft;
                self.seat = seat;
            } else {
                self.saved = Some((
                    std::mem::replace(&mut self.draft, Draft::example()),
                    std::mem::replace(&mut self.seat, "1".into()),
                ));
            }
            self.start();
            ui.ctx().request_discard("Load field example");
        }
        let content = b.with_min_y(b.top() + 48.);
        match &self.result {
            Ok(result) => result.show(ui, content, &mut self.seat),
            Err(msg) => {
                paragraph(
                    ui,
                    content,
                    msg,
                    if self.job.is_some() { MINT } else { GOLD },
                );
                heading(
                    ui,
                    content.min + vec2(0., 80.),
                    "What changes when chips move?",
                    18.,
                    TEXT,
                );
                paragraph(
                    ui,
                    content.with_min_y(content.top() + 105.),
                    "Calculate the field as entered or compare two stacks after a transfer. The prizes stay fixed. Even seats that keep their chips can gain or lose prize value.",
                    MUTED,
                );
                paragraph(
                    ui,
                    content.with_min_y(content.top() + 182.),
                    "Enter up to 1 billion per stack or prize. Use whole chips and up to two decimal places for prizes.",
                    MUTED,
                );
            }
        }
        true
    }
}

impl Draft {
    fn edit(&mut self, ui: &mut Ui, a: Rect) -> Result<bool, &'static str> {
        let x = a.left();
        let y = a.top();
        let w = a.width();
        paragraph(
            ui,
            a.with_min_y(y + 45.),
            "Paste lists with commas, spaces or line breaks. Use 1000 for one thousand.",
            MUTED,
        );
        let height = (a.height() - 416.) / 2.;
        let mut changed = false;
        let mut top = y + 96.;
        for (title, id, text) in [
            ("Stacks · whole chips", "Field stacks", &mut self.stacks),
            ("Prizes · highest first", "Field prizes", &mut self.prizes),
        ] {
            heading(ui, pos2(x, top), title, 15., TEXT);
            let count = values(text).count();
            right(
                ui,
                pos2(a.right(), top),
                if id == "Field stacks" {
                    format!("{count} seats · 2–1000")
                } else {
                    format!("{count} listed")
                },
                14.,
                MUTED,
            );
            changed |= entry(ui, rect(x, top + 16., w, height), id, text, true)?;
            top += height + 38.;
        }
        changed |= ui
            .put(
                rect(x, top - 4., 208., 26.),
                Checkbox::new(
                    &mut self.compare,
                    RichText::new("Compare a chip transfer").font(bold(15.)),
                ),
            )
            .changed();
        if self.compare {
            let step = w * 0.29;
            for (i, (name, value)) in ["From seat", "To seat", "Chips"]
                .into_iter()
                .zip(&mut self.transfer)
                .enumerate()
            {
                let left = x + step * i as f32;
                label(ui, pos2(left, top + 43.), name, 14., MUTED);
                changed |= entry(
                    ui,
                    rect(
                        left,
                        top + 56.,
                        if i == 2 { a.right() - left } else { step - 10. },
                        32.,
                    ),
                    name,
                    value,
                    false,
                )?;
            }
            label(
                ui,
                pos2(x, top + 105.),
                "Leave at least one chip in each stack.",
                14.,
                MUTED,
            );
        }
        paragraph(
            ui,
            a.with_min_y(a.bottom() - 120.),
            "This numerical ICM estimate uses chip stacks alone and assumes all players have equal skill.",
            MUTED,
        );
        label(
            ui,
            pos2(x, a.bottom() - 61.),
            "DE-ICM  ·  Up to 4 workers  ·  32 KiB per list",
            14.,
            BLUE,
        );
        Ok(changed)
    }
}

// Reject an oversized paste as a whole so a prefix cannot pass as a field.
fn entry(
    ui: &mut Ui,
    r: Rect,
    name: &str,
    text: &mut String,
    multi: bool,
) -> Result<bool, &'static str> {
    let limit = if multi { fields::INLINE_BYTES } else { 16 };
    let id = ui.make_persistent_id(name);
    let rejected = ui.memory(|m| m.has_focus(id))
        && ui.input_mut(|input| {
            let n = input.events.len();
            input
                .events
                .retain(|e| !matches!(e, Event::Paste(v) | Event::Text(v) if v.len() > limit));
            input.events.len() != n
        });
    let changed = if multi {
        ui.painter().rect_filled(r, 7, WELL);
        let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r.shrink(7.)));
        child.shrink_clip_rect(r.shrink(7.));
        let response = ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.add(
                    TextEdit::multiline(text)
                        .desired_rows(1)
                        .id(id)
                        .font(FontId::proportional(15.))
                        .desired_width(f32::INFINITY)
                        .min_size(vec2(ui.available_width(), r.height() - 14.))
                        .frame(Frame::NONE)
                        .margin(0),
                )
            })
            .inner;
        outline(ui, r, 7, if response.has_focus() { MINT } else { LINE });
        response.changed()
    } else {
        fields::input(ui, r, name, text, false)
    };
    if rejected || text.len() > limit {
        text.clear();
        return Err(if multi {
            "List cleared. Paste at most 32 KiB per list."
        } else {
            "Enter a single seat number or chip amount."
        });
    }
    Ok(changed)
}
