//! A pin identifies rows in the original solve, independent of the comparison cursor.
use super::*;
use crate::desktop::model::class_index;

impl Scope {
    pub(super) fn includes(self, selected: [Card; 2], candidate: [Card; 2]) -> bool {
        match self {
            Self::Hand => candidate == selected,
            Self::Class => class_index(candidate) == class_index(selected),
            Self::Range => true,
        }
    }
}

pub(super) struct Rule {
    pub(super) node: usize,
    pub(super) rows: Vec<usize>,
    title: String,
    pub(super) scope: Scope,
    pub(super) mix: Vec<u32>,
}

impl Rule {
    pub(super) fn new(
        study: &Study,
        draft: &Editor,
        mix: Vec<u32>,
        pinned: &[Self],
    ) -> Result<Self, String> {
        let hand = &study.decisions[draft.node].hands[draft.selected];
        Self::for_hand(study, draft.node, hand, draft.scope, mix, pinned)
    }

    pub(super) fn for_hand(
        study: &Study,
        node: usize,
        hand: &Hand,
        scope: Scope,
        mix: Vec<u32>,
        pinned: &[Self],
    ) -> Result<Self, String> {
        if mix.len() != study.decisions[node].actions.len()
            || mix.iter().copied().try_fold(0u32, u32::checked_add) != Some(10_000)
        {
            return Err("Set the legal actions to a total of 100%.".into());
        }
        // Include even live rows whose action values were unavailable in Study.
        let deals = study
            .solved
            .distribution(node)?
            .ok_or("This line is unreachable.")?;
        let rows: Vec<_> = deals.hands[deals.decision.player]
            .iter()
            .enumerate()
            .filter(|(_, h)| h.probability > 0. && scope.includes(hand.cards, h.combo.cards))
            .map(|(i, _)| i)
            .collect();
        if rows.is_empty() {
            return Err("No hands reach this decision. Choose another draft.".into());
        }
        // Native locks allow overrides. A set in Study must be order independent.
        for (i, rule) in pinned.iter().enumerate() {
            if rule.node == node
                && let Some(&row) = rows.iter().find(|r| rule.rows.binary_search(r).is_ok())
            {
                let name = &study.solved.solution().nodes[node].combos[row].cards;
                return Err(format!(
                    "{name} is already in rule {} here. Remove it or choose other hands.",
                    i + 1
                ));
            }
        }
        let title = match scope {
            Scope::Hand => cards(hand),
            Scope::Class => class(hand.cell()),
            Scope::Range => "Live range".into(),
        };
        Ok(Self {
            node,
            rows,
            title,
            scope,
            mix,
        })
    }

    fn names(&self, study: &Study, separator: &str) -> String {
        let combos = &study.solved.solution().nodes[self.node].combos;
        self.rows
            .iter()
            .map(|&i| combos[i].cards.as_str())
            .collect::<Vec<_>>()
            .join(separator)
    }

    pub(super) fn lock(&self, study: &Study) -> Lock {
        let native = &study.solved.tree().decisions()[self.node];
        Lock {
            line: native.line.clone(),
            hands: Some(self.names(study, ",")),
            strategy: native
                .choices
                .iter()
                .map(|c| (c.key.clone(), self.mix[c.column] as f32 / 10000.))
                .collect(),
        }
    }

    pub(super) fn show(
        &self,
        ui: &mut Ui,
        number: usize,
        study: &Study,
        phase: Option<&Phase>,
    ) -> bool {
        let node = &study.decisions[self.node];
        let seat = if study.solved.tree().decisions()[self.node].player == 0 {
            "OOP"
        } else {
            "IP"
        };
        let remove = ui
            .horizontal(|ui| {
                ui.label(
                    RichText::new(format!("{number}   {seat}   ·   {}", self.title))
                        .size(16.)
                        .strong()
                        .color(TEXT),
                );
                phase.is_some()
                    && ui
                        .with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.button("Remove").clicked()
                        })
                        .inner
            })
            .inner;
        ui.colored_label(MUTED, line(node));
        let mix = self
            .mix
            .iter()
            .enumerate()
            .filter(|(_, p)| phase.is_none() || **p > 0)
            .map(|(i, p)| format!("{}  {}%", action(&node.actions[i], i).0, *p as f64 / 100.))
            .collect::<Vec<_>>()
            .join("   ·   ");
        ui.colored_label(MINT, mix);
        if let Some(Phase::Ready(locked)) = phase {
            let combos = &locked.solved.solution().nodes[self.node].combos;
            let missing = self
                .rows
                .iter()
                .filter(|&&i| !compare::live(&combos[i]))
                .count();
            if missing > 0 {
                ui.colored_label(GOLD, format!("{missing} unreachable or without EV"));
            }
        }
        if self.scope != Scope::Hand {
            let noun = if self.rows.len() == 1 {
                "hand"
            } else {
                "hands"
            };
            ui.collapsing(format!("{} original {noun}", self.rows.len()), |ui| {
                ui.label(self.names(study, "  "));
            });
        }
        remove
    }
}

impl Editor {
    pub(super) fn list(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        pinned: &mut Vec<Rule>,
        busy: bool,
    ) -> Option<Task> {
        ui.painter().rect_filled(r, 12, WELL);
        let x = r.left() + 16.;
        let y = r.top();
        let width = r.width() - 32.;
        let scale = self.scale();
        heading(ui, pos2(x, y + 28.), "Pinned rules", 18. * scale, TEXT);
        let river = study.board.len() == 5;
        let estimate = !pinned.is_empty() && memory::available(study);
        let start = y + if river || estimate { 106. } else { 60. };
        if estimate && memory::offer(ui, rect(x, y + 56., width, 36.), &self.phase, busy, scale) {
            return Some(Task::Estimate(
                pinned.iter().map(|rule| rule.lock(study)).collect(),
            ));
        }
        if river && !busy {
            let label = if pinned.is_empty() {
                "Open rules"
            } else {
                "Save rules"
            };
            if control(ui, rect(x, y + 56., width, 36.), label, None, scale) {
                self.saved = Some(presets::Page::new(study, pinned));
                ui.ctx().request_discard("Review saved rules");
                return None;
            }
        }
        if pinned.is_empty() {
            note(
                ui,
                rect(x, start, width, 152.),
                "Choose a hand on the right and select Use as draft. Set a mix and choose Pin rule to solve several rules together.",
                15. * scale,
                MUTED,
            );
            return None;
        }
        let clear = control(
            ui,
            rect(x + width - 108., y + 11., 108., 34.),
            "Clear all",
            None,
            scale,
        );
        let mut list = ui.new_child(UiBuilder::new().max_rect(rect(
            x,
            start,
            width,
            r.bottom() - start - 142.,
        )));
        list.style_mut().override_font_id = Some(FontId::proportional(14. * scale));
        let mut remove = None;
        let scroll = ScrollArea::vertical()
            .id_salt(("pins", pinned.len()))
            .stick_to_bottom(true)
            .show(&mut list, |ui| {
                ui.set_width(ui.available_width() - 10.);
                for (i, rule) in pinned.iter().enumerate() {
                    ui.push_id(i, |ui| {
                        if rule.show(ui, i + 1, study, Some(&self.phase)) {
                            remove = Some(i);
                        }
                        ui.add_space(4.);
                        ui.separator();
                        ui.add_space(4.);
                    });
                }
            });
        if clear || remove.is_some() {
            if let Some(i) = remove {
                pinned.remove(i);
            } else {
                pinned.clear();
            }
            self.tab = if pinned.is_empty() {
                Tab::Draft
            } else {
                Tab::Pins
            };
            self.opened = None;
            self.phase = Phase::Draft;
            ui.ctx().request_discard("Update pins");
            return None;
        }
        note(
            ui,
            rect(x, r.bottom() - 132., width, 62.),
            if let Some(name) = &self.opened
                && matches!(self.phase, Phase::Draft)
            {
                name
            } else if scroll.content_size.y > scroll.inner_rect.height() {
                "Scroll to review all pinned rules. Amounts in bb. Draft excluded."
            } else {
                "The solve uses only pinned rules. Bet and call amounts are in bb."
            },
            14. * scale,
            MUTED,
        );
        let run = rect(x, r.bottom() - 60., width, 44.);
        if let Phase::Ready(result) = &self.phase
            && result.solved.tree().spot().max_memory_mb != study.solved.tree().spot().max_memory_mb
        {
            if control(ui, run, "Back to rules", None, scale) {
                self.phase = Phase::Draft;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Check memory")));
                ui.ctx().request_discard("Review rules again");
            }
            return None;
        }
        let title = if pinned.len() == 1 {
            "Solve 1 rule".into()
        } else {
            format!("Solve {} rules", pinned.len())
        };
        self.solve_button(ui, run, busy, &title).map(|limit| {
            Task::Solve(
                pinned
                    .iter()
                    .map(|rule| (rule.lock(study), rule.scope))
                    .collect(),
                limit,
            )
        })
    }
}
