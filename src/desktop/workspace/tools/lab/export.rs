//! Include the same limits as the table. Never put editable range text,
//! names, pasted input or arbitrary error messages on the clipboard.
use super::*;
use chop_solver::cards::card_name;
use wsolver::postflop::sharing::Mode;

const HEADER: [&str; 22] = [
    "position",
    "method",
    "status",
    "rounds",
    "gap_pct_of_pot",
    "oop_gain_bb",
    "ip_gain_bb",
    "wall_seconds",
    "estimated_bytes",
    "learned_bytes",
    "unshared_learned_bytes",
    "shared_suits",
    "board",
    "pot_bb",
    "stack_bb",
    "round_limit",
    "target_pct_of_pot",
    "memory_limit_mib",
    "seconds_per_method",
    "thread_limit",
    "requested_shared_suits",
    "version",
];

impl Lab {
    pub(super) fn copy_table(&mut self, ui: &mut Ui, r: Rect) {
        let now = ui.input(|i| i.time);
        let copied = now < self.copied_until;
        let title = if copied { "Table copied" } else { "Copy table" };
        let b = keyed_button(ui, r, title, copied.then_some(MINT), "copy method table");
        b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), title));
        let b = b.on_hover_text(
            "Copy all nine runs, their limits and the board to a spreadsheet. Ranges stay private.",
        );
        if b.clicked()
            && !ui.input(|i| {
                i.events.iter().any(|e| {
                    matches!(
                        e,
                        Event::Key {
                            pressed: true,
                            repeat: true,
                            ..
                        }
                    )
                })
            })
            && let Some(rows) = self.table()
        {
            ui.ctx().copy_text(rows);
            self.copied_until = now + 1.6;
            ui.ctx().request_repaint();
            ui.ctx().request_repaint_after(Duration::from_millis(1650));
        }
    }

    fn table(&self) -> Option<String> {
        let spot = self.draft.configured().ok()?;
        let board = self
            .draft
            .board
            .iter()
            .map(|&c| card_name(c))
            .collect::<Vec<_>>()
            .join(" ");
        let mut output = HEADER.join("\t");
        for (i, (method, run)) in self.trace.all.iter().enumerate() {
            let (wall, finished) = run.finished.as_ref()?;
            let (_, stop) = overview::outcome(finished);
            let point = run.points.last().filter(|_| finished.is_ok());
            let m = run.memory;
            let row: [String; HEADER.len()] = [
                (i + 1).to_string(),
                method_name(*method).to_string(),
                stop.to_string(),
                cell(point.map(|p| p.iterations)),
                cell(point.map(|p| p.exploitability_pct)),
                cell(point.map(|p| p.gain[0])),
                cell(point.map(|p| p.gain[1])),
                wall.as_secs_f64().to_string(),
                cell(m.map(|m| m.estimate)),
                cell(m.map(|m| m.learned)),
                cell(m.and_then(|m| m.physical)),
                cell(m.map(|m| m.mode == Mode::Suits)),
                board.clone(),
                spot.pot.to_string(),
                spot.stack.to_string(),
                spot.max_iterations.to_string(),
                spot.target_exploitability.to_string(),
                spot.max_memory_mb.to_string(),
                spot.max_seconds.unwrap_or(60.).to_string(),
                spot.threads.to_string(),
                self.share.to_string(),
                env!("CARGO_PKG_VERSION").to_string(),
            ];
            output.push('\n');
            output.push_str(&row.join("\t"));
        }
        Some(output)
    }
}

fn cell(v: Option<impl ToString>) -> String {
    v.map(|x| x.to_string()).unwrap_or_default()
}
