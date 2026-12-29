//! Chip strategies from fresh chance batches. Keep the native report and its tree together.
mod boards;
mod chart;
mod defend;
mod evaluation;
mod view;

pub(super) use defend::Defense;

use super::{
    Screen,
    setup::{Draft, Training},
};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::Arc;
use wsolver::table::{
    Action, Game, MAX_SEATS, Tree,
    deals::sample::{FULL_RANGE, MAX_BATCH},
    sampled::{self, Options, Report},
};

pub(super) struct Budget {
    pub batches: String,
    pub size: String,
    pub seed: String,
}

impl Budget {
    fn options(&self) -> Result<Options, String> {
        let parse =
            |s: &str, limit: usize| s.trim().parse().ok().filter(|n| (1..=limit).contains(n));
        let batches = parse(&self.batches, 100_000).ok_or("Choose 1 to 100,000 batches.")?;
        let batch_size =
            parse(&self.size, MAX_BATCH).ok_or("Choose 1 to 65,536 tries per batch.")?;
        if batches * batch_size > 20_000_000 {
            return Err("Over 20 million tries. Reduce batches or tries per batch.".into());
        }
        let message = "Use a nonnegative 64-bit integer for the seed.";
        let seed = self.seed.trim().parse().map_err(|_| message)?;
        Ok(Options {
            seed,
            batches: batches as u32,
            batch_size,
            start: 0,
            threads: 4,
            max_memory_mb: 128,
        })
    }
}

pub(super) struct Wide {
    draft: Draft,
    budget: Budget,
    screen: Screen<Profile>,
    chart: Option<chart::Panel>,
    editing: bool,
}

#[derive(PartialEq)]
enum Example {
    Ranges,
    Blockers,
    BigBlind,
}

struct Profile {
    example: Example,
    game: Game,
    tree: Arc<Tree>,
    report: Arc<Report>,
    evaluation: evaluation::Panel,
    boards: boards::Panel,
    line: Vec<(usize, Action)>,
    selected: [usize; MAX_SEATS],
    search: String,
}

impl Profile {
    fn new(
        game: Game,
        tree: Tree,
        report: Report,
        line: Vec<(usize, Action)>,
        example: Example,
    ) -> Self {
        Self {
            boards: boards::Panel::new(example == Example::Blockers),
            example,
            evaluation: evaluation::Panel::new(game.stacks.len()),
            game,
            tree: Arc::new(tree),
            report: Arc::new(report),
            line,
            selected: [0; MAX_SEATS],
            search: String::new(),
        }
    }
}

impl Default for Wide {
    fn default() -> Self {
        Self::example(1, false)
    }
}

impl Drop for Wide {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

impl Wide {
    fn example(preset: usize, editing: bool) -> Self {
        let (draft, batches, size) = match preset {
            Draft::BLOCKERS => (Draft::blockers(), "2", "512"),
            Draft::SIX => (Draft::six(), "12", "32768"),
            1 => (Draft::wide(), "100", "512"),
            _ => (Draft::preset(0), "1000", "512"),
        };
        Self {
            draft,
            budget: Budget {
                batches: batches.into(),
                size: size.into(),
                seed: "42".into(),
            },
            chart: None,
            screen: if editing {
                Screen::Edited
            } else {
                Screen::First
            },
            editing,
        }
    }

    fn train(&self) -> Screen<Profile> {
        let b = &self.budget;
        if self.draft.too_long() || [&b.seed, &b.batches, &b.size].iter().any(|s| s.len() > 512) {
            return Screen::Error("Use up to 16 KiB per range and 512 bytes per setting.".into());
        }
        let options = match b.options() {
            Ok(options) => options,
            Err(error) => return Screen::Error(error),
        };
        let draft = self.draft.clone();
        Screen::launch(move |cancel| {
            let game = draft.game()?;
            let tree = Tree::new(&game, 4096)?;
            let mut ranges = draft.ranges();
            for range in &mut ranges {
                if range.trim() == "*" {
                    *range = FULL_RANGE;
                }
            }
            let report = sampled::solve(&tree, &ranges, options, cancel)?.ok_or("Stopped")?;
            let demo = draft.preset == Some(Draft::BLOCKERS);
            let line = if demo {
                let line = vec![(0, Action::Call), (1, Action::Fold), (2, Action::Check)];
                tree.replay(&line)?;
                line
            } else {
                Vec::new()
            };
            let example = if demo {
                Example::Blockers
            } else {
                Example::Ranges
            };
            Ok(Profile::new(game, tree, report, line, example))
        })
    }

    pub fn show(&mut self, ui: &mut Ui, row: Rect, area: Rect, gap: f32) -> bool {
        let scope = UiBuilder::new()
            .id_salt("wide table")
            .max_rect(ui.max_rect());
        let ui = &mut ui.new_child(scope);
        if matches!(self.screen, Screen::First) {
            self.screen = self.train();
        }
        if self.screen.running(
            ui,
            row,
            area,
            "Training sample…",
            "Checking deals and training the table",
        ) {
            return false;
        }
        if let Screen::Ready(profile) = &self.screen
            && let Some(chart) = &mut self.chart
        {
            if chart.show(ui, profile, row, area, gap) {
                self.chart = None;
            }
            return false;
        }
        if let Screen::Ready(profile) = &mut self.screen
            && profile.boards.open
        {
            profile.show_boards(ui, row, area, gap);
            return false;
        }
        if let Screen::Ready(profile) = &mut self.screen
            && profile.evaluation.open
        {
            profile.evaluate(ui, row, area, gap);
            return false;
        }
        self.editing |= matches!(self.screen, Screen::Error(_));
        let tile = |dx, w| rect(row.left() + dx, row.top(), w, row.height());
        if button(ui, tile(0., 122.), "Exact table", None) {
            return true;
        }
        for (preset, dx, name) in [
            (1, 138., "Three seats"),
            (0, 258., "Heads-up"),
            (Draft::BLOCKERS, 378., "Blocker demo"),
            (Draft::SIX, 498., "Six seats"),
        ] {
            let active = self.draft.preset == Some(preset);
            if button(ui, tile(dx, 112.), name, active.then_some(BLUE)) {
                *self = Self::example(preset, self.editing);
                ui.ctx().request_discard("Load sampled example");
                return false;
            }
        }
        let end = row.with_min_x(row.right() - 124.);
        if self.editing {
            if matches!(self.screen, Screen::Ready(_)) && button(ui, end, "Back to study", None) {
                self.editing = false;
                ui.ctx().request_discard("Resume sample");
                return false;
            }
            let error = if let Screen::Error(e) = &self.screen {
                Some(e.as_str())
            } else {
                None
            };
            let training = Training::Sampled(&mut self.budget);
            let (changed, run) = self.draft.edit(ui, area, gap, error, training);
            if changed {
                self.draft.preset = None;
                self.screen = Screen::Edited;
            }
            if run {
                self.screen = Screen::First;
                self.editing = false;
                ui.ctx().request_discard("Train sample");
            }
        } else if let Screen::Ready(profile) = &mut self.screen {
            let current = profile.tree.replay(&profile.line).unwrap();
            let chart = tile(row.width() - 380., 116.);
            if current.actor().is_some()
                && (button(ui, chart, "Chart", Some(MINT)) || chart::key(ui, Key::C))
            {
                self.chart = Some(chart::Panel::new(profile, current.index()));
                ui.ctx().request_discard("Measure this hand chart");
                return false;
            }
            let check = end.translate(vec2(-132., 0.));
            if button(ui, check, "Evaluate", None) {
                profile.open_evaluation();
                ui.ctx().request_discard("Evaluate sampled strategies");
                return false;
            }
            if button(ui, end, "Edit setup", None) {
                self.editing = true;
                ui.ctx().request_discard("Edit sampled table");
            }
            profile.show(ui, area, gap);
        }
        false
    }
}
