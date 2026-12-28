//! One record in the current import. Only a confirmed preview creates requests.
use super::*;
use history::Kind;
use selection::STREETS;

pub(super) struct Preview {
    index: usize,
    title: String,
    sample: bool,
    library: Result<models::Library, &'static str>,
    models: [Model; 3],
    rows: Vec<Row>,
    reset: bool,
}

#[derive(Default)]
struct Model {
    ranges: [String; 2],
    saved: Option<usize>,
    issue: Option<String>,
}

struct Row {
    street: Street,
    action: String,
    decision: Result<usize, &'static str>,
}

impl Preview {
    pub(super) fn new(
        index: usize,
        records: &[Record],
        filter: &filter::Filter,
        queue: &Queue,
        source: Source,
    ) -> Self {
        let record = &records[index];
        let Outcome::Replayed { hand } = &record.outcome else {
            unreachable!()
        };
        let review = record.review.as_ref().unwrap();
        let mut title = format!("{}    ·    Record {}", hand_id(record), index + 1);
        if let Some(n) = hand.hero {
            title.push_str(&format!("    ·    You in seat {n}"));
            if let Some(d) = review.decisions.first() {
                title.push_str(&format!("    ·    {}", d.hero_cards.join(" ")));
            }
        }
        let mut rows = Vec::new();
        for frame in &hand.streets {
            let street = frame.street;
            let omission = review
                .omissions
                .iter()
                .find(|o| o.street == street)
                .map(|o| selection::omission(o.reason));
            for (action, a) in frame.actions.iter().enumerate() {
                if Some(a.seat) != hand.hero
                    || matches!(a.kind, Kind::SmallBlind | Kind::BigBlind | Kind::Return)
                {
                    continue;
                }
                let cursor = Cursor {
                    street: street as usize,
                    action,
                };
                let decision = match review
                    .decisions
                    .iter()
                    .position(|d| Cursor::at(d) == cursor)
                {
                    Some(i) => selection::exclusion(filter, queue, index, i, &review.decisions[i])
                        .map_or(Ok(i), Err),
                    None => Err(omission.unwrap_or("Grading starts on the flop")),
                };
                let mut text = replay::describe(a, hand.big_blind);
                if matches!(a.kind, Kind::Fold)
                    && let Some(price) = a.to_call
                {
                    text.push_str(&format!(
                        " facing {} bb",
                        chips(price as f32 / hand.big_blind as f32)
                    ));
                }
                if matches!(a.kind, Kind::Call)
                    && let Some(history::Action {
                        kind: Kind::Raise { to },
                        ..
                    }) = frame.actions[..action].last()
                {
                    text.push_str(&format!(
                        " vs raise to {} bb",
                        chips(*to as f32 / hand.big_blind as f32)
                    ));
                }
                rows.push(Row {
                    street,
                    action: text,
                    decision,
                });
            }
        }
        Self {
            index,
            title,
            sample: source == Source::Examples && index == example().hand_index,
            library: models::Library::load(),
            models: Default::default(),
            rows,
            reset: true,
        }
    }

    // The modal excludes imports, queue edits and grading until confirmation.
    fn eligible(&self) -> impl Iterator<Item = (usize, &Model)> {
        self.rows.iter().filter_map(|row| {
            let i = row.decision.ok()?;
            let model = &self.models[row.street as usize - 1];
            model.issue.is_none().then_some((i, model))
        })
    }

    pub(super) fn requests(&self) -> impl Iterator<Item = Request> {
        self.eligible()
            .map(|(i, m)| request(self.index, i, &m.ranges))
    }

    pub(super) fn show(&mut self, ui: &mut Ui, records: &[Record], queue: &Queue) -> Option<bool> {
        let review = records[self.index].review.as_ref().unwrap();
        let (_, r) = ui.allocate_space(vec2(800., 540.));
        let at = |x, y| r.min + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        heading(ui, at(0., 17.), "Whole hand", 23., TEXT);
        fit(ui, area(150., 0., 481., 34.), &self.title, 15., TEXT);
        if self.sample
            && button(ui, area(643., 0., 157., 34.), "Use example", Some(MINT))
            && !repeating(ui)
        {
            let a = &example().assumptions;
            let pairs = [["88", "KJs"], ["88", "KJs"], [&a.oop_range, &a.ip_range]];
            for (m, pair) in self.models.iter_mut().zip(pairs) {
                m.ranges = pair.map(String::from);
                m.saved = None;
            }
            self.reset = true;
        }
        label(
            ui,
            at(0., 47.),
            "Choose or enter street-start ranges. Each pair applies to all your decisions on that street only.",
            15.,
            TEXT,
        );
        label(ui, at(0., 67.), GRADE_NOTE, 14., GOLD);
        for (x, title) in [
            (0., "Street"),
            (104., "Saved on this Mac"),
            (270., "OOP · acts first"),
            (505., "IP · acts second"),
        ] {
            label(ui, at(x, 88.), title, 14., MUTED);
        }
        let reset = std::mem::take(&mut self.reset);
        for (i, street) in STREETS.into_iter().enumerate() {
            let y = 104. + i as f32 * 41.;
            heading(ui, at(0., y + 9.), format!("{street:?}"), 15., TEXT);
            if let Some(d) = review.decisions.iter().find(|d| d.street == street) {
                label(ui, at(0., y + 27.), d.board.join(" "), 12., MUTED);
                self.models[i].edit(ui, area(104., y, 696., 34.), d, &self.library, reset);
            } else {
                let reason = review
                    .omissions
                    .iter()
                    .find(|o| o.street == street)
                    .map_or("No decision to model", |o| selection::omission(o.reason));
                label(ui, at(104., y + 9.), reason, 14., MUTED);
            }
        }
        heading(ui, at(0., 248.), "Your decisions", 17., TEXT);
        label(
            ui,
            at(178., 248.),
            "Each grade uses recorded sizes and half pot, with no rake. Only exact matches count.",
            14.,
            MUTED,
        );
        self.timeline(ui, area(0., 267., 800., 198.), review, reset);
        self.footer(ui, r, queue)
    }

    fn timeline(&self, ui: &mut Ui, list: Rect, review: &Review, reset: bool) {
        if self.rows.is_empty() {
            label(
                ui,
                list.left_center(),
                "No recorded decisions for a dealt hero.",
                15.,
                MUTED,
            );
            return;
        }
        let mut inner = ui.new_child(
            UiBuilder::new()
                .id_salt("whole hand timeline")
                .max_rect(list),
        );
        inner.shrink_clip_rect(list);
        let mut scroll = ScrollArea::vertical();
        if reset {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        inner.spacing_mut().item_spacing.y = 2.;
        scroll.show_rows(&mut inner, 31., self.rows.len(), |ui, range| {
            for i in range {
                let row = &self.rows[i];
                let (_, tile) = ui.allocate_space(vec2(786., 31.));
                let pos = |x| pos2(tile.left() + x, tile.center().y);
                if i % 2 == 0 {
                    ui.painter().rect_filled(tile, 5, WELL);
                }
                label(ui, pos(9.), i + 1, 14., MUTED);
                label(ui, pos(44.), format!("{:?}", row.street), 15., TEXT);
                fit(
                    ui,
                    rect(tile.left() + 128., tile.top(), 200., 31.),
                    &row.action,
                    15.,
                    TEXT,
                );
                if let Some(d) = review.decisions.iter().find(|d| d.street == row.street) {
                    let (position, opponent) = if d.observed.seat == d.oop.seat {
                        ("OOP", d.ip.seat)
                    } else {
                        ("IP", d.oop.seat)
                    };
                    label(
                        ui,
                        pos(337.),
                        format!("You · {position}   vs seat {opponent}"),
                        14.,
                        MUTED,
                    );
                }
                let reason = match row.decision {
                    Err(msg) => Some(msg),
                    Ok(_) => self.models[row.street as usize - 1].issue.as_deref(),
                };
                fit(
                    ui,
                    rect(tile.left() + 502., tile.top(), 282., 31.),
                    reason.unwrap_or("Ready to queue"),
                    14.,
                    if reason.is_none() { MINT } else { GOLD },
                );
            }
        });
    }

    fn footer(&mut self, ui: &mut Ui, r: Rect, queue: &Queue) -> Option<bool> {
        let at = |x, y| r.min + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        let count = self.eligible().count();
        let left = CAPACITY - queue.requests.len();
        heading(
            ui,
            at(0., 482.),
            format!(
                "{count} ready   ·   {} skipped   ·   {left} places left",
                self.rows.len() - count
            ),
            16.,
            TEXT,
        );
        if self.rows.len() > 6 {
            right(ui, at(800., 482.), "Scroll for more decisions", 14., MUTED);
        }
        let note = if left == 0 {
            "Session full. Remove a queued decision to make room."
        } else if count > left {
            "Skip a street or remove queued choices to make room."
        } else if count == 0 {
            "Only heads-up decisions with both street-start ranges can be added."
        } else if queue.report.is_some() {
            "Adding clears prior grades. Grade the session again after adding."
        } else {
            "Only ready choices will be added. Choose Grade session to solve."
        };
        label(
            ui,
            at(0., 520.),
            note,
            14.,
            if count > left { GOLD } else { MUTED },
        );
        if button(ui, area(514., 501., 105., 38.), "Cancel", None) {
            return Some(false);
        }
        if count > 0
            && count <= left
            && button(ui, area(631., 501., 169., 38.), "Add to queue", Some(MINT))
            && !repeating(ui)
        {
            if self.eligible().any(|(_, m)| m.saved.is_some())
                && let Ok(lib) = &self.library
                && let Err(msg) = lib.current()
            {
                self.library = Err(msg);
                for m in &mut self.models {
                    if m.saved.take().is_some() {
                        *m = Model::default();
                    }
                }
                self.reset = true;
                return None;
            }
            return Some(true);
        }
        None
    }
}

impl Model {
    fn edit(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        d: &Decision,
        library: &Result<models::Library, &'static str>,
        mut reset: bool,
    ) {
        let mut row = ui.new_child(
            UiBuilder::new()
                .id_salt(("whole ranges", d.street as usize))
                .max_rect(area),
        );
        let picker = area.with_max_x(area.left() + 155.);
        match library {
            Ok(lib) if lib.rows.iter().any(|p| p.street == d.street) => {
                let mut menu = row.new_child(UiBuilder::new().max_rect(picker));
                menu.spacing_mut().interact_size.y = 34.;
                let name = self
                    .saved
                    .map_or("Choose pair", |i| lib.rows[i].name.as_str());
                ComboBox::from_id_salt("pair")
                    .width(155.)
                    .truncate()
                    .selected_text(RichText::new(name).size(14.).color(TEXT))
                    .show_ui(&mut menu, |ui| {
                        for (i, pair) in lib
                            .rows
                            .iter()
                            .enumerate()
                            .filter(|(_, p)| p.street == d.street)
                        {
                            if ui
                                .selectable_label(self.saved == Some(i), &pair.name)
                                .clicked()
                            {
                                self.ranges = [pair.oop.clone(), pair.ip.clone()];
                                self.saved = Some(i);
                                reset = true;
                            }
                        }
                    });
            }
            Ok(_) => label(&row, picker.left_center(), "None saved", 14., MUTED),
            Err(msg) => {
                label(&row, picker.left_center(), "Reopen to reload", 14., GOLD);
                row.interact(
                    picker,
                    row.make_persistent_id("saved error"),
                    Sense::hover(),
                )
                .on_hover_text(*msg);
            }
        }
        if button(&row, area.with_min_x(area.right() - 63.), "Skip", None) {
            self.ranges = Default::default();
            self.saved = None;
            reset = true;
        }
        let mut changed = false;
        for (i, range) in self.ranges.iter_mut().enumerate() {
            let id = row.make_persistent_id(i);
            let field = rect(area.left() + 166. + i as f32 * 235., area.top(), 224., 34.);
            changed |= grading::range_input(&mut row, field, id, reset, range) != Ok(false);
        }
        if changed {
            self.saved = None;
        }
        // Every decision here has the same board, seats and hole cards on this street.
        if reset || changed {
            self.issue = if self.ranges.iter().all(|s| s.trim().is_empty()) {
                Some("Skipped · enter both ranges".into())
            } else if self.ranges.iter().any(|s| s.trim().is_empty()) {
                Some("Enter both ranges".into())
            } else {
                match selection::parse(&self.ranges) {
                    Ok(pair) => selection::range_issue(d, &pair).map(String::from),
                    Err(msg) => Some(msg),
                }
            };
        }
    }
}
