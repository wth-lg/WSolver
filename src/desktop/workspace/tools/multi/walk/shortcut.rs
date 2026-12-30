//! The lesson's conditional question uses the same game and strategy
//! as the two action prices, with both responses observed afterwards.
use super::*;

pub(in super::super) struct Calls {
    history: Vec<Step>,
    result: Arc<Solution>,
    budget: usize,
    report: runouts::Report,
}

impl Calls {
    pub fn open(ui: &Ui, result: &Arc<Solution>, budget: usize, hand: [Card; 2]) -> Option<Self> {
        let game = result.profile.game();
        let mut node = game.tree().root();
        let board = game.cards().start();
        let mut history = vec![Step {
            id: node.index(),
            board: board.to_vec(),
            label: "Start of hand".into(),
        }];
        for (actor, action) in [
            Action::RaiseTo(game.stacks()[0]),
            Action::Call,
            Action::Call,
        ]
        .into_iter()
        .enumerate()
        {
            let child = node.play(actor, action).ok()?;
            let label = format!(
                "Seat {}  ·  {}",
                actor + 1,
                decision::name(action, node, child)
            );
            history.push(Step {
                id: child.index(),
                board: board.to_vec(),
                label,
            });
            node = child;
        }
        if node.actor().is_some()
            || node.board_len() != board.len()
            || node.live_mask().count_ones() != 3
        {
            return None;
        }
        let report = runouts::Report::observed(ui, result, history.last()?, budget, hand);
        Some(Self {
            history,
            result: Arc::clone(result),
            budget,
            report,
        })
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect) -> bool {
        self.report.show(
            ui,
            body,
            &self.result,
            &self.history,
            self.budget,
            "Both boards",
        )
    }
}
