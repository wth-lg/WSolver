use super::*;

impl Preview {
    pub(in super::super) fn show(
        &mut self,
        ui: &mut Ui,
        records: &[Record],
        filter: &filter::Filter,
        queue: &Queue,
        editor: &[String; 2],
    ) -> Option<bool> {
        let (_, r) = ui.allocate_space(vec2(800., 540.));
        let p = r.min;
        if let Some(picker) = &mut self.picker {
            let draft = &mut self.drafts[self.street];
            if let Some((row, snapshot)) = picker.show(ui, p, STREETS[self.street], &draft.ranges) {
                draft.ranges = [row.oop, row.ip];
                draft.saved = Some((row.name, snapshot));
                self.picker = None;
                self.reset_fields = true;
                self.validate(records);
                ui.ctx().request_discard("Check the saved ranges");
            }
            return None;
        }
        let at = |x, y| p + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        if let Some(title) = &self.group {
            heading(ui, at(0., 17.), "Add group", 23., TEXT);
            fit(ui, area(150., 0., 460., 34.), title, 16., MINT);
            let choices = self.drafts[self.street].rows.len();
            let amount = if choices == 1 {
                "1 decision".into()
            } else {
                format!("{choices} decisions")
            };
            right(ui, at(800., 18.), &amount, 15., TEXT);
            readout(ui, area(0., 0., 800., 34.), "add group", || {
                format!("Add group. {title}. {amount}.")
            });
        } else {
            heading(ui, at(0., 17.), "Add matches", 23., TEXT);
            label(
                ui,
                at(167., 18.),
                format!(
                    "{} of {} records in Review",
                    filter.hits.len(),
                    records.len()
                ),
                14.,
                MUTED,
            );
            if filter.street() == Some(Street::Preflop) {
                label(
                    ui,
                    at(0., 96.),
                    "Grading starts on the flop. Change the preflop filter in Review to add choices.",
                    16.,
                    TEXT,
                );
                return button(ui, area(648., 497., 152., 38.), "Back", None).then_some(false);
            }
            if let Some(street) = filter.street() {
                right(
                    ui,
                    at(800., 18.),
                    format!("Review filter  ·  {street:?} only"),
                    15.,
                    MINT,
                );
            } else {
                for (i, street) in STREETS.into_iter().enumerate() {
                    let b = area(500. + i as f32 * 102., 0., 96., 34.);
                    if button(
                        ui,
                        b,
                        &format!("{street:?}"),
                        (i == self.street).then_some(MINT),
                    ) && self.street != i
                        && !repeating(ui)
                    {
                        self.street = i;
                        self.reset_fields = true;
                        self.collect(records, filter, queue);
                    }
                }
            }
        }
        heading(ui, at(0., 61.), "Street-start ranges", 17., TEXT);
        let draft = &mut self.drafts[self.street];
        if let Some((name, _)) = &draft.saved {
            fit(
                ui,
                area(175., 46., 340., 30.),
                &format!("Saved · {name}"),
                15.,
                MINT,
            );
        } else {
            label(
                ui,
                at(175., 61.),
                "Draft  ·  Include your cards on the correct side.",
                14.,
                MUTED,
            );
        }
        if button(ui, area(526., 46., 136., 30.), "Saved ranges", None) {
            self.picker = Some(picker::Picker::new());
            ui.ctx().request_discard("Browse saved ranges");
            return None;
        }
        let mut changed = false;
        if self.editor_street == STREETS[self.street] as usize
            && editor.iter().any(|s| !s.is_empty())
            && button(ui, area(674., 46., 126., 30.), "Copy editor", None)
        {
            draft.ranges.clone_from(editor);
            self.reset_fields = true;
            changed = true;
        }
        let reset = std::mem::take(&mut self.reset_fields);
        for (i, name) in ["OOP · acts first", "IP · acts second"]
            .into_iter()
            .enumerate()
        {
            let x = i as f32 * 408.;
            label(ui, at(x, 94.), name, 14., MUTED);
            let id = ui.make_persistent_id(("shared range", i));
            changed |= grading::range_input(
                ui,
                area(x, 109., 392., 35.),
                id,
                reset,
                &mut draft.ranges[i],
            ) != Ok(false);
        }
        if changed {
            draft.saved = None;
            self.validate(records);
        }
        let scope = if self.group.is_some() {
            "Only decisions in this group"
        } else if filter.targets_action() {
            "Every matching hero action on this street"
        } else {
            "All your decisions on this street"
        };
        heading(ui, at(0., 174.), scope, 15., TEXT);
        let rows = &mut self.drafts[self.street].rows;
        if rows.len() > 4 {
            right(
                ui,
                at(558., 174.),
                format!("Scroll · {} rows", rows.len()),
                14.,
                MUTED,
            );
        }
        for (i, name) in ["Select all", "Select none"].into_iter().enumerate() {
            if button(
                ui,
                area(580. + i as f32 * 114., 158., 106., 31.),
                name,
                None,
            ) {
                for row in &mut *rows {
                    row.checked = i == 0;
                }
            }
        }
        let list = area(0., 201., 800., 236.);
        if rows.is_empty() {
            label(
                ui,
                at(16., 250.),
                "No matches. Close Session and change your Review filters.",
                16.,
                MUTED,
            );
        } else {
            let mut inner = ui.new_child(UiBuilder::new().id_salt("preview rows").max_rect(list));
            inner.shrink_clip_rect(list);
            let mut scroll = ScrollArea::vertical();
            if std::mem::take(&mut self.reset_scroll) {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            scroll.show_rows(&mut inner, 56., rows.len(), |ui, range| {
                for (key, step) in [(Key::PageDown, -1.), (Key::PageUp, 1.)] {
                    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                        ui.scroll_with_delta_animation(
                            vec2(0., step * list.height()),
                            style::ScrollAnimation::none(),
                        );
                    }
                }
                for i in range {
                    let (_, tile) = ui.allocate_space(vec2(list.width() - 14., 56.));
                    let row = &mut rows[i];
                    row.draw(ui, tile, &records[row.hand], STREETS[self.street]);
                }
            });
        }
        self.footer(ui, p, queue)
    }

    fn footer(&mut self, ui: &Ui, p: Pos2, queue: &Queue) -> Option<bool> {
        let at = |x, y| p + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        let draft = &mut self.drafts[self.street];
        let rows = &draft.rows;
        let count = rows.iter().filter(|row| row.selected().is_some()).count();
        let skipped = rows.iter().filter(|row| row.reason().is_some()).count();
        let eligible = rows.len() - skipped;
        let excluded = eligible - count;
        let left = CAPACITY - queue.requests.len();
        heading(
            ui,
            at(0., 462.),
            format!(
                "{eligible} eligible   ·   {count} selected   ·   {excluded} excluded   ·   {skipped} skipped"
            ),
            16.,
            TEXT,
        );
        right(
            ui,
            at(800., 462.),
            format!("{left} of {CAPACITY} places left"),
            15.,
            if count > left { GOLD } else { MUTED },
        );
        let error = if left == 0 {
            Some("Session full. Remove a decision before adding another.")
        } else if self.group.is_some()
            && skipped == rows.len()
            && rows.iter().all(|r| r.skip.is_some())
        {
            Some("No decisions to add. See the reason beside each move.")
        } else if let Some(error) = draft.error.as_deref() {
            Some(error)
        } else if count > left {
            Some(if self.group.is_some() {
                "Too many selected. Deselect some decisions to fit the queue."
            } else {
                "Too many selected. Deselect some or narrow your Review filter."
            })
        } else if count == 0 {
            Some(if self.group.is_some() {
                "Select a decision or adjust the ranges for this group."
            } else {
                "Select a decision or change the street, filters or ranges."
            })
        } else {
            None
        };
        let note = if queue.report.is_some() {
            "Adding clears the grades. Grade session again after adding."
        } else {
            "Adds to this queue. Choose Grade session when ready."
        };
        label(
            ui,
            at(0., 516.),
            error.unwrap_or(note),
            14.,
            if error.is_some() { GOLD } else { MUTED },
        );
        if self.group.is_some() {
            readout(ui, area(0., 445., 522., 88.), "group selection", || {
                format!(
                    "{eligible} eligible. {count} selected. {excluded} excluded. {skipped} skipped. {left} places left. {}",
                    error.unwrap_or(note)
                )
            });
        }
        if button(ui, area(534., 497., 102., 38.), "Cancel", None) {
            return Some(false);
        }
        let add = area(648., 497., 152., 38.);
        if error.is_none() {
            if button(ui, add, "Add selected", Some(MINT)) && !repeating(ui) {
                if let Some((_, library)) = &draft.saved
                    && library.current().is_err()
                {
                    draft.saved = None;
                    draft.error = Some(
                        "Saved ranges changed on disk or can’t be read. Choose a pair again."
                            .into(),
                    );
                    ui.ctx().request_repaint();
                    return None;
                }
                return Some(true);
            }
        } else {
            ui.painter().rect_filled(add, 8, WELL);
            ui.painter().text(
                add.center(),
                Align2::CENTER_CENTER,
                "Add selected",
                bold(14.),
                MUTED,
            );
        }
        None
    }
}

impl Row {
    fn draw(&mut self, ui: &mut Ui, tile: Rect, record: &Record, street: Street) {
        let at = |x, y| tile.min + vec2(x, y);
        let id = hand_id(record);
        let selected = self.selected().is_some();
        ui.painter()
            .rect_filled(tile, 8, if selected { rgb(25, 57, 62) } else { WELL });
        let check = rect(tile.left() + 12., tile.top() + 17., 22., 22.);
        if let Some(reason) = self.reason() {
            right(ui, at(772., 28.), reason, 14., GOLD);
            label(ui, at(15., 28.), "—", 14., MUTED);
        } else {
            let response = hit(ui, tile, ("add match", self.hand, self.decision));
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::CheckBox,
                    true,
                    selected,
                    format!("{id} decision {}", self.decision.unwrap() + 1),
                )
            });
            if response.gained_focus() && !ui.clip_rect().contains_rect(tile) {
                response
                    .scroll_to_me_animation(Some(Align::Center), style::ScrollAnimation::none());
            }
            if response.clicked() {
                self.checked = !self.checked;
            }
            if response.hovered() || response.has_focus() {
                outline(ui, tile, 8, MINT);
            }
            outline(ui, check, 5, if selected { MINT } else { MUTED });
            if selected {
                ui.painter().rect_filled(check.shrink(4.), 3, MINT);
            }
            right(
                ui,
                at(772., 28.),
                if selected { "Selected" } else { "Excluded" },
                14.,
                if selected { MINT } else { MUTED },
            );
        }
        heading(ui, at(46., 17.), id, 15., TEXT);
        label(
            ui,
            at(46., 39.),
            match self.step {
                Some(action) => format!("Record {} · Step {}", self.hand + 1, action + 1),
                None => format!("Record {}", self.hand + 1),
            },
            13.,
            MUTED,
        );
        if let Some(i) = self.decision {
            let d = &record.review.as_ref().unwrap().decisions[i];
            let seat = if d.hero == Position::Oop { "OOP" } else { "IP" };
            heading(
                ui,
                at(206., 17.),
                format!("Decision {} · {:?}", i + 1, d.observed.kind),
                15.,
                TEXT,
            );
            label(
                ui,
                at(206., 39.),
                format!(
                    "You · {seat} · Seat {} · {}",
                    d.observed.seat,
                    d.hero_cards.concat()
                ),
                14.,
                MUTED,
            );
            for (j, s) in d.board.iter().enumerate() {
                card(
                    ui,
                    Rect::from_min_size(at(414. + j as f32 * 33., 9.), vec2(27., 36.)),
                    parse_card(s).unwrap(),
                );
            }
        } else if let (Some(action), Outcome::Replayed { hand }) = (self.step, &record.outcome) {
            let a = &hand.streets[street as usize].actions[action];
            fit(
                ui,
                rect(tile.left() + 206., tile.top() + 5., 365., 46.),
                &replay::describe(a, hand.big_blind),
                15.,
                TEXT,
            );
        }
    }
}
