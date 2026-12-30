//! Bring questions across without replacing the hand list or its bookmarks.
use super::{Entry, Table, data::INVALID};
use crate::history::batch::draft::Restored;

#[derive(Clone, Copy, PartialEq)]
pub(super) struct Offer {
    count: usize,
    moved: usize,
    seconds: f64,
    jobs: usize,
}

fn read(entry: &Entry, table: &Table) -> Result<Restored, &'static str> {
    if table.queue.busy() || table.grade.busy() {
        return Err("Wait for grading to finish before bringing in another queue.");
    }
    entry.open()?.queue_for(&table.hands)
}

impl Offer {
    fn summary(items: &Restored) -> Self {
        Self {
            count: items.session.requests.len(),
            moved: items.moved,
            seconds: items.session.max_seconds.unwrap_or(30.),
            jobs: items.jobs,
        }
    }

    pub fn prepare(entry: &Entry, table: &Table) -> Result<Self, &'static str> {
        read(entry, table).map(|result| Self::summary(&result))
    }

    pub fn describe(self, table: &Table) -> String {
        let replace = if table.queue.count() == 0 {
            "Your hands, filters, notes and replay stay open."
        } else {
            "Replaces this queue and its grades. Keeps hands, filters, notes and replay."
        };
        let speed = if self.jobs > 1 {
            format!(" Up to {} at once.", self.jobs)
        } else {
            String::new()
        };
        format!(
            "{} matched · {} at a new position · {} s budget.{speed} {replace} Review the saved ranges before grading.",
            self.count, self.moved, self.seconds
        )
    }

    pub fn accept(self, entry: &Entry, table: &mut Table) -> Result<(), &'static str> {
        let restored = read(entry, table)?;
        if self != Self::summary(&restored) {
            return Err(INVALID);
        }
        table.queue.resume(restored);
        Ok(())
    }
}
