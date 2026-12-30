use super::Assessment;
const SIZE: usize = 5;

#[derive(Default)]
pub(super) struct Set {
    current: usize,
    first: Vec<Assessment>,
    replay: bool,
}
impl Set {
    pub(super) fn record(&mut self, m: Assessment) {
        if self.first.len() == self.current {
            self.first.push(m);
        }
    }
    pub(super) fn retry(&mut self) {
        self.replay = true;
    }
    pub(super) fn caption(&self) -> String {
        let suffix = if self.replay { "   ·   Retry" } else { "" };
        format!("Practice here   ·   {} of {SIZE}{suffix}", self.current + 1)
    }
    pub(super) fn next(&mut self) {
        self.current += 1;
        self.replay = false;
        if self.current == SIZE {
            self.current = 0;
            self.first.clear();
        }
    }
    pub(super) fn advance_label(&self) -> &'static str {
        if self.current + 1 == SIZE {
            "New set"
        } else {
            "Next hand"
        }
    }
    pub(super) fn tip(&self) -> &'static str {
        if self.replay {
            "Retry for practice. Your first answer stays on record."
        } else {
            "Only your first answer counts. Choose 1 or 2."
        }
    }
}
