use super::*;

pub(super) const SEARCH_LIMIT: usize = 96;
pub(super) const MAX_STEPS: usize = 4;
const STEPS: [Step; 6] = [
    Step::Check,
    Step::Bet,
    Step::Fold,
    Step::Call,
    Step::Raise,
    Step::AllIn,
];

impl Step {
    fn name(&self) -> &'static str {
        match self {
            Self::Check => "Check",
            Self::Bet => "Bet",
            Self::Fold => "Fold",
            Self::Call => "Call",
            Self::Raise => "Raise",
            Self::AllIn => "All-in",
        }
    }
}

fn line_text(line: &[Step]) -> String {
    line.iter().map(Step::name).collect::<Vec<_>>().join(" › ")
}

#[derive(Clone, Copy)]
pub(super) struct Preview {
    matched: usize,
    total: usize,
}

impl Preview {
    pub(super) fn draw(self, ui: &mut Ui, r: Rect) {
        let text = format!("Matches   ·   {} of {} records", self.matched, self.total);
        let color = if self.matched == 0 { GOLD } else { MINT };
        let mut count = ui.new_child(
            UiBuilder::new()
                .max_rect(rect(r.right() - 240., r.top(), 240., 26.))
                .layout(Layout::right_to_left(Align::Center)),
        );
        count
            .add(Label::new(RichText::new(text).size(14.).strong().color(color)).selectable(false));
    }
}

impl Filter {
    pub fn dismiss(&mut self) {
        self.draft = None;
        self.editing_board = None;
        self.preview = None;
        self.calendar = None;
    }

    fn search(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let id = ui.make_persistent_id("review search");
        if std::mem::take(&mut self.reset_editor) {
            TextEdit::store_state(ui.ctx(), id, Default::default());
        }
        Self::query_field(ui, r, id, &mut self.query, "ID, table or hero cards")
            .on_hover_text("Search #103, Spruce, 8h 8d or 88")
            .changed()
    }

    pub(super) fn query_field(
        ui: &mut Ui,
        r: Rect,
        id: Id,
        query: &mut String,
        hint: &str,
    ) -> Response {
        // Reject a multiline paste before it reaches the text layout or undo buffer.
        if ui.memory(|m| m.has_focus(id)) {
            ui.input_mut(|input| {
                input.events.retain(|event| match event {
                    Event::Paste(s) | Event::Text(s) => {
                        s.len() <= 4 * SEARCH_LIMIT
                            && !s.contains(['\r', '\n'])
                            && s.chars().count() <= SEARCH_LIMIT
                    }
                    _ => true,
                })
            });
        }
        ui.painter().rect_filled(r, 7, WELL);
        let response = ui.put(
            r.shrink2(vec2(9., 3.)),
            TextEdit::singleline(query)
                .id(id)
                .char_limit(SEARCH_LIMIT)
                .frame(Frame::NONE)
                .margin(0)
                .font(FontId::proportional(14.))
                .desired_width(r.width() - 18.)
                .align(Align2::LEFT_CENTER)
                .hint_text(hint),
        );
        outline(ui, r, 7, if response.has_focus() { MINT } else { LINE });
        response
    }

    pub fn header(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        records: &[Record],
        imported: bool,
    ) -> (f32, bool) {
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 15.), "Hands", 18., TEXT);
        let dates_changed = self.dates_button(ui, rect(r.right() - 118., y, 56., 31.), records);
        let filtered = self.criteria != Criteria::default();
        if button(
            ui,
            rect(r.right() - 56., y, 56., 31.),
            "Filter",
            filtered.then_some(MINT),
        ) {
            TextEdit::store_state(ui.ctx(), Id::unique("note search"), Default::default());
            self.editing_board = None;
            self.draft = Some(self.criteria.clone());
            self.preview = Some((self.criteria.clone(), self.hits.len()));
        }
        let mut changed = self.search(ui, rect(x, y + 40., r.width(), 34.));
        changed |= dates_changed;
        let mut clear =
            self.active() && editor_link(ui, pos2(r.right(), y + 94.), "Clear", "review clear");
        if let Some(mut draft) = self.draft.take() {
            let (prior, matched) = self.preview.take().unwrap_or_default();
            let preview = Preview {
                matched,
                total: records.len(),
            };
            let modal = Modal::new(Id::unique("review filters"))
                .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
                .backdrop_color(Color32::from_black_alpha(185))
                .show(ui.ctx(), |ui| {
                    let outcome = if self.editing_board.is_some() {
                        draft
                            .board
                            .show(ui, &mut draft.street, &mut self.editing_board, preview)
                    } else {
                        draft.show(ui, &self.marks.tags, &mut self.editing_board, preview)
                    };
                    if outcome == Some(true) {
                        draft.note = draft.note.trim().to_owned();
                    }
                    outcome
                });
            match modal.inner {
                Some(true) if draft != self.criteria => {
                    self.labels = draft.labels();
                    self.criteria = draft;
                    changed = true;
                }
                Some(false) => clear = self.active(),
                None if !modal.should_close() => {
                    self.preview = Some(if draft != prior || changed {
                        let matches = self.scan(records, &draft, |_| {}).matched;
                        if matches != matched {
                            ui.ctx().request_discard("Filter count changed");
                        }
                        (draft.clone(), matches)
                    } else {
                        (prior, matched)
                    });
                    self.draft = Some(draft);
                }
                _ => {}
            }
        }
        if clear {
            self.clear(records);
            changed = true;
        } else if changed {
            self.refresh(records);
        }
        if changed {
            ui.ctx().request_repaint();
        }
        let count = if self.active() {
            format!("{} of {}", self.hits.len(), records.len())
        } else if imported {
            format!("{} imported · In memory", records.len())
        } else {
            format!("{} examples", records.len())
        };
        label(ui, pos2(x, y + 94.), count, 14., MUTED);
        let mut top = y + 114.;
        if let Some(span) = self.dates {
            fit(
                ui,
                rect(x, top - 4., r.width(), 20.),
                &span.label(),
                13.,
                MINT,
            );
            top += 20.;
        }
        for text in &self.labels {
            fit(ui, rect(x, top - 4., r.width(), 20.), text, 13., MINT);
            top += 20.;
        }
        (top, changed)
    }
}

pub(super) fn options<T: Copy + PartialEq, const N: usize>(
    ui: &Ui,
    r: Rect,
    choice: &mut T,
    items: [(T, &str); N],
) {
    let step = (r.width() + 6.) / N as f32;
    for (i, (value, title)) in items.into_iter().enumerate() {
        if button(
            ui,
            rect(r.left() + step * i as f32, r.top(), step - 6., r.height()),
            title,
            (*choice == value).then_some(MINT),
        ) {
            *choice = value;
        }
    }
}

impl Scope {
    fn label(&self) -> String {
        match self {
            Self::Any => "Any hand".into(),
            Self::Marked => "Marked".into(),
            Self::Note => "Has a note".into(),
            Self::Tagged => "Has tags".into(),
            Self::Tag(name) => format!("Tag · {name}"),
        }
    }
}

impl Criteria {
    pub(super) fn labels(&self) -> Vec<String> {
        let mut tags = vec![];
        match self.records {
            Records::All => {}
            Records::Duplicates => tags.push("Duplicates".to_owned()),
            Records::Errors => tags.push("Errors".to_owned()),
        }
        if let Some(street) = self.street {
            tags.push(format!("{street:?}"));
        }
        if self.hero {
            tags.push("Hero last".into());
        }
        let mut marks = vec![];
        if self.scope != Scope::Any {
            marks.push(self.scope.label());
        }
        if !self.note.is_empty() {
            marks.push("Note search".into());
        }
        [
            tags.join(" · "),
            self.board.high_label(),
            self.board.label(),
            self.board.cards_label(),
            line_text(&self.line),
            marks.join(" · "),
        ]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect()
    }

    fn marks(&mut self, ui: &mut Ui, r: Rect, tags: &[annotations::Tag]) {
        heading(ui, r.left_top() + vec2(0., 9.), "Notes & tags", 15., TEXT);
        let mut child =
            ui.new_child(UiBuilder::new().max_rect(rect(r.left(), r.top() + 27., 214., 34.)));
        child.spacing_mut().interact_size.y = 34.;
        ComboBox::from_id_salt("match marks")
            .width(214.)
            .height(320.)
            .truncate()
            .selected_text(RichText::new(self.scope.label()).size(14.).color(TEXT))
            .show_ui(&mut child, |ui| {
                let choices = [Scope::Any, Scope::Marked, Scope::Note, Scope::Tagged];
                for choice in choices
                    .into_iter()
                    .chain(tags.iter().map(|t| Scope::Tag(t.name.clone())))
                {
                    let title = RichText::new(choice.label()).size(14.);
                    ui.selectable_value(&mut self.scope, choice, title);
                }
            });
        Filter::query_field(
            ui,
            rect(r.left() + 226., r.top() + 27., 274., 34.),
            Id::unique("note search"),
            &mut self.note,
            "Note contains…",
        );
    }

    fn show(
        &mut self,
        ui: &mut Ui,
        tags: &[annotations::Tag],
        editing_board: &mut Option<String>,
        preview: Preview,
    ) -> Option<bool> {
        let height = if self.records == Records::Errors {
            196.
        } else {
            504.
        };
        let (_, r) = ui.allocate_space(vec2(500., height));
        let bottom = r.bottom() - 36.;
        let x = r.left();
        let y = r.top();
        let row = |offset| rect(x, y + offset, r.width(), 34.);
        heading(ui, pos2(x, y + 13.), "Filter hands", 22., TEXT);
        preview.draw(ui, r);
        options(
            ui,
            row(44.),
            &mut self.records,
            [
                (Records::All, "All records"),
                (Records::Errors, "Errors"),
                (Records::Duplicates, "Duplicate IDs"),
            ],
        );
        if self.records == Records::Errors {
            self.scope = Scope::Any;
            self.note.clear();
            self.line.clear();
            self.hero = false;
            self.street = None;
            self.board = Board::default();
            paragraph(
                ui,
                r.with_min_y(y + 101.),
                "Rejected records have no replay. Search by hand number and check the source line to distinguish records.",
                MUTED,
            );
        } else {
            heading(ui, pos2(x, y + 108.), "Street reached", 15., TEXT);
            if self.street != Some(Street::Preflop) {
                let active = !self.board.empty();
                let title = if active {
                    self.board.title()
                } else {
                    "Board filters".to_owned()
                };
                let width = if active { 322. } else { 132. };
                if button(
                    ui,
                    rect(r.right() - width, y + 90., width, 31.),
                    &title,
                    active.then_some(MINT),
                ) {
                    TextEdit::store_state(
                        ui.ctx(),
                        Id::unique("public board search"),
                        Default::default(),
                    );
                    *editing_board = Some(self.board.cards());
                }
            }
            if self.board.empty() {
                options(
                    ui,
                    row(128.),
                    &mut self.street,
                    [
                        (None, "Any street"),
                        (Some(Street::Preflop), "Preflop"),
                        (Some(Street::Flop), "Flop"),
                        (Some(Street::Turn), "Turn"),
                        (Some(Street::River), "River"),
                    ],
                );
            } else {
                options(
                    ui,
                    row(128.),
                    &mut self.street,
                    [
                        (None, "Any postflop"),
                        (Some(Street::Flop), "Flop"),
                        (Some(Street::Turn), "Turn"),
                        (Some(Street::River), "River"),
                    ],
                );
            }
            heading(ui, pos2(x, y + 192.), "Action line", 15., TEXT);
            let line = row(213.);
            ui.painter().rect_filled(line, 7, WELL);
            if self.line.is_empty() {
                label(
                    ui,
                    line.left_center() + vec2(12., 0.),
                    "Choose up to four actions in order",
                    14.,
                    MUTED,
                );
            } else {
                heading(
                    ui,
                    line.left_center() + vec2(12., 0.),
                    line_text(&self.line),
                    15.,
                    MINT,
                );
                if editor_link(
                    ui,
                    pos2(line.right() - 6., line.center().y),
                    "Undo",
                    "undo step",
                ) {
                    self.line.pop();
                    if self.line.is_empty() {
                        self.hero = false;
                    }
                }
            }
            let step = (r.width() + 6.) / STEPS.len() as f32;
            for (i, s) in STEPS.into_iter().enumerate() {
                let name = s.name();
                let b = rect(x + i as f32 * step, y + 255., step - 6., 34.);
                if self.line.len() == MAX_STEPS {
                    ui.painter()
                        .text(b.center(), Align2::CENTER_CENTER, name, bold(14.), MUTED);
                } else if button(ui, b, name, None) {
                    self.line.push(s);
                }
            }
            if !self.line.is_empty() {
                label(ui, pos2(x, y + 316.), "Final action by", 14., TEXT);
                options(
                    ui,
                    rect(x + 140., y + 300., 360., 32.),
                    &mut self.hero,
                    [(false, "Any player"), (true, "Hero")],
                );
            }
            paragraph(
                ui,
                rect(x, y + 341., r.width(), 40.),
                "Search includes later actions on the same street. Replay opens on the final step of the first matching sequence.",
                MUTED,
            );
            self.marks(ui, r.with_min_y(y + 386.), tags);
        }
        if button(ui, rect(x, bottom, 115., 36.), "Reset all", None) {
            return Some(false);
        }
        if button(
            ui,
            rect(r.right() - 222., bottom, 100., 36.),
            "Cancel",
            None,
        ) {
            ui.close();
        }
        if button(
            ui,
            rect(r.right() - 112., bottom, 112., 36.),
            "Apply",
            Some(MINT),
        ) {
            return Some(true);
        }
        None
    }
}
