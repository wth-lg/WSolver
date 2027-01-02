use super::*;
use wsolver::{
    postflop::update::METHODS,
    table::turn::{RiverBets, TurnStudy},
};
impl Game {
    pub(super) fn document(&self, tuning: Tuning) -> Result<TurnStudy, String> {
        let mut source = self.source.clone()?;
        source.rounds[1].levels = self.turn_sizes.levels(2);
        let river = match self.info.river {
            River::Same => RiverBets::MatchTurn,
            River::Forced | River::Cached => RiverBets::Checkdown {
                cached: self.info.river == River::Cached,
            },
            other => RiverBets::Separate(other.levels(self.turn_sizes)),
        };
        Ok(TurnStudy {
            source,
            river,
            method: METHODS[tuning.index].2.into(),
            rounds: tuning.rounds,
            workers: tuning.workers,
            memory_mib: tuning.mb,
            goal_bp: tuning.goal,
        })
    }

    pub(super) fn copy(&mut self, ui: &Ui, r: Rect, tuning: Tuning) {
        if button(ui, r, "Copy setup", None) || key(ui, Key::F) {
            self.turn_error = None;
            self.receipt = Some(
                self.document(tuning)
                    .and_then(|doc| doc.to_json())
                    .map(|text| {
                        let n = text.len();
                        ui.ctx().copy_text(text);
                        n
                    }),
            );
            ui.ctx().request_repaint();
        }
    }
}
