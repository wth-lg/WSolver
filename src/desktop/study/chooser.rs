//! Browse live classes without changing Study until an exact hand is chosen.
use super::*;

const OPEN: &str = "Choose hand…";
const PAGE: usize = 10;

#[derive(Default)]
pub(super) struct Chooser {
    first: u64,
    last: u64,
    dialog: Option<Dialog>,
    returning: bool,
}

struct Dialog {
    filter: String,
    cell: usize,
    focus_filter: bool,
}

impl Chooser {
    // Index-based controls belong to one uninterrupted visit. A delayed accessibility
    // action must not select a different hand after navigation or dismissal.
    pub(super) fn controls(&mut self, ui: &mut Ui) -> Ui {
        let pass = ui.ctx().cumulative_pass_nr();
        if self.last + 1 != pass {
            *self = Self {
                first: pass,
                ..Default::default()
            };
        }
        self.last = pass;
        ui.new_child(
            UiBuilder::new()
                .id_salt(("study hands", self.first))
                .max_rect(ui.max_rect()),
        )
    }

    pub(super) fn show(&mut self, ui: &Ui, area: Rect, node: &Decision, selected: &mut usize) {
        let open = button_response(
            ui,
            rect(area.left(), area.top() - 2., 134., 32.),
            OPEN,
            None,
        );
        open.widget_info(|| WidgetInfo::labeled(Role::Button, true, OPEN));
        ui.ctx().accesskit_node_builder(open.id, |n| {
            let hand = &node.hands[*selected];
            n.set_has_popup(accesskit::HasPopup::Dialog);
            n.set_description(format!(
                "Selected {}. {}.",
                name(hand.cell()),
                card_names(&hand.cards)
            ));
        });
        if self.returning
            && !ui.input(|i| i.key_down(Key::Escape))
            && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        {
            open.request_focus();
            self.returning = false;
        }
        if open.clicked() && !Popup::is_any_open(ui.ctx()) && !repeating(ui) {
            self.dialog = Some(Dialog {
                filter: String::new(),
                cell: node.hands[*selected].cell(),
                focus_filter: true,
            });
            ui.ctx().request_discard("Open hand chooser");
        }
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        ui.ctx()
            .accesskit_node_builder(ui.unique_id(), |n| n.set_hidden());
        let modal = Modal::new(Id::unique("choose hand"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ui.ctx(), |ui| {
                ui.scope_builder(UiBuilder::new().id_salt(self.first), |ui| {
                    dialog.draw(ui, node, selected);
                });
            });
        if modal.should_close() {
            self.dialog = None;
            self.first = self.last + 1;
            self.returning = true;
            ui.ctx().request_discard("Return to Study");
        }
    }
}

pub(super) fn name(i: usize) -> String {
    let ranks = [
        "ace", "king", "queen", "jack", "ten", "nine", "eight", "seven", "six", "five", "four",
        "three", "two",
    ];
    let (a, b) = (i / 13, i % 13);
    if a == b {
        if ranks[a] == "six" {
            return "Pair of sixes".into();
        }
        return format!("Pair of {}s", ranks[a]);
    }
    let mut name = format!(
        "{} {} {}",
        ranks[a.min(b)],
        ranks[a.max(b)],
        if a < b { "suited" } else { "offsuit" }
    );
    name[..1].make_ascii_uppercase();
    name
}

fn repeating(ui: &Ui) -> bool {
    ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                Event::Key {
                    key: Key::Enter | Key::Space,
                    pressed: true,
                    repeat: true,
                    ..
                }
            )
        })
    })
}

impl Dialog {
    fn draw(&mut self, ui: &mut Ui, node: &Decision, selected: &mut usize) {
        ui.ctx().accesskit_node_builder(ui.layer_id().id, |n| {
            n.set_modal();
            n.set_label("Choose hand");
        });
        // Size for the unfiltered decision so typing cannot move the controls.
        let mut classes: Vec<_> = (0..node.cells.len())
            .filter(|&i| !node.cells[i].indices.is_empty())
            .collect();
        let largest = classes
            .iter()
            .map(|&i| node.cells[i].indices.len())
            .max()
            .unwrap_or_default();
        let height = (166 + 35 * classes.len().min(PAGE)).max(122 + 33 * largest);
        let (_, r) = ui.allocate_space(vec2(830., height as f32 + 36.));
        let x = r.left();
        let y = r.top();
        let right_x = x + 398.;
        heading(ui, pos2(x, y + 15.), "Choose hand", 23., TEXT);
        heading(ui, pos2(x + 168., y + 15.), node.position, 16., MINT);
        if button(ui, rect(r.right() - 94., y, 94., 32.), "Cancel", None) && !repeating(ui) {
            ui.close();
        }
        let current = format!(
            "In Study   ·   {}",
            card_names(&node.hands[*selected].cards)
        );
        label(ui, pos2(right_x, y + 15.), &current, 14., TEXT);
        let guide = "Deal share is how often you hold these cards here. Frequency is how often you play a move with them.";
        label(ui, pos2(x, y + 54.), guide, 15., MUTED);
        readout(ui, r.with_max_y(y + 69.), "guide", || {
            format!("{}. {current}. {guide}", node.position)
        });

        let filter = ui.place(
            rect(x, y + 82., 370., 34.),
            TextEdit::singleline(&mut self.filter)
                .hint_text("Filter live classes   ·   QQ or queens")
                // Handle Return below. Repeats from opening the dialog must not blur the field.
                .return_key(None)
                .char_limit(32)
                .desired_width(370.)
                .margin(Margin::symmetric(10, 7)),
        );
        filter.widget_info(|| WidgetInfo::labeled(Role::TextInput, true, "Filter live classes"));
        let go = filter.has_focus() && ui.input(|i| i.key_pressed(Key::Enter)) && !repeating(ui);
        if self.focus_filter && !ui.is_sizing_pass() {
            filter.request_focus();
            self.focus_filter = false;
        }
        let text = self.filter.trim().to_ascii_lowercase();
        classes.retain(|&i| {
            text.is_empty()
                || class(i).to_ascii_lowercase().contains(&text)
                || name(i).to_ascii_lowercase().contains(&text)
        });
        let keys = "Up / Down to browse      Return to open a class or choose a hand      Left for classes      Esc to cancel";
        label(ui, pos2(x, r.bottom() - 16.), keys, 14., MUTED);
        readout(ui, r.with_min_y(r.bottom() - 32.), "shortcuts", || {
            keys.into()
        });
        if classes.is_empty() {
            let msg = "No live classes match. Try a shorter filter.";
            label(ui, pos2(x, y + 151.), msg, 15., GOLD);
            readout(ui, rect(x, y + 134., 370., 34.), "empty", || msg.into());
            return;
        }
        let (mut focus, clicked) = self.classes(ui, r, node, &classes, &filter);
        if let Some(target) = self.exact_hands(ui, pos2(right_x, y), node, selected, go || clicked)
        {
            focus = Some(target);
        }
        if let Some(target) = focus {
            ui.memory_mut(|m| {
                m.move_focus(FocusDirection::None);
                m.request_focus(target);
            });
        }
    }

    fn classes(
        &mut self,
        ui: &Ui,
        r: Rect,
        node: &Decision,
        classes: &[usize],
        filter: &Response,
    ) -> (Option<Id>, bool) {
        let x = r.left();
        let y = r.top();
        let mut index = classes.iter().position(|&i| i == self.cell).unwrap_or(0);
        let id = |i| ui.make_persistent_id(("class", i));
        let mut focus = None;
        if filter.has_focus()
            && ui.input_mut(|i| {
                i.consume_key(Modifiers::NONE, Key::ArrowDown)
                    || i.consume_key(Modifiers::NONE, Key::ArrowUp)
            })
        {
            focus = Some(id(classes[index]));
        }
        if let Some(next) = step(ui, classes, id) {
            index = next;
            focus = Some(id(classes[index]));
        }
        let start = index / PAGE * PAGE;
        let end = (start + PAGE).min(classes.len());
        let header = match classes.len() {
            1 => "1 live class".into(),
            n if n <= PAGE => format!("{n} live classes"),
            n => format!("Classes   {}–{} of {n}", start + 1, end),
        };
        heading(ui, pos2(x, y + 141.), &header, 15., TEXT);
        readout(ui, rect(x, y + 125., 216., 32.), "count", || header.clone());
        for (offset, width, title, target) in [
            (220., 78., "Previous", start.checked_sub(PAGE)),
            (306., 64., "Next", (end < classes.len()).then_some(end)),
        ] {
            if let Some(next) = target
                && button(ui, rect(x + offset, y + 126., width, 29.), title, None)
                && !repeating(ui)
            {
                self.cell = classes[next];
                ui.ctx().request_discard("Change class page");
                return (Some(id(self.cell)), false);
            }
        }
        self.cell = classes[index];
        for (j, &i) in classes[start..end].iter().enumerate() {
            let a = rect(x, y + 166. + 35. * j as f32, 370., 31.);
            let count = node.cells[i].indices.len();
            let title = name(i);
            let response = row(
                ui,
                a,
                ("class", i),
                i == self.cell,
                format!("{title}, {count} live"),
            );
            heading(ui, a.left_center() + vec2(12., 0.), class(i), 15., MINT);
            label(ui, a.left_center() + vec2(66., 0.), title, 15., TEXT);
            right(
                ui,
                a.right_center() - vec2(12., 0.),
                format!("{count} live"),
                14.,
                MUTED,
            );
            if response.clicked() && !repeating(ui) {
                self.cell = i;
                return (None, true);
            }
        }
        (focus, false)
    }

    fn exact_hands(
        &self,
        ui: &Ui,
        origin: Pos2,
        node: &Decision,
        selected: &mut usize,
        open_class: bool,
    ) -> Option<Id> {
        let Pos2 { x: right_x, y } = origin;
        let hands = &node.cells[self.cell].indices;
        let exact = |i| ui.make_persistent_id(("exact", i));
        let mut focus = step(ui, hands, exact).map(|next| exact(hands[next]));
        let title = format!("{}   ·   {}", class(self.cell), name(self.cell));
        heading(ui, pos2(right_x, y + 99.), &title, 17., TEXT);
        right(ui, pos2(right_x + 420., y + 99.), "Deal share", 14., MUTED);
        readout(ui, rect(right_x, y + 82., 432., 34.), "exact hands", || {
            format!("Exact hands for {title}")
        });
        for (j, &i) in hands.iter().enumerate() {
            let a = rect(right_x, y + 122. + 33. * j as f32, 432., 30.);
            let hand = &node.hands[i];
            let cards = card_names(&hand.cards);
            let share = grid::percent(hand.deal_share);
            let response = row(
                ui,
                a,
                ("exact", i),
                i == *selected,
                format!("{cards}, deal share {share}"),
            );
            combo(ui, a.with_max_x(right_x + 85.), hand.cards);
            label(ui, a.left_center() + vec2(90., 0.), cards, 14., TEXT);
            right(ui, a.right_center() - vec2(12., 0.), share, 14., MINT);
            if response.has_focus()
                && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft))
            {
                focus = Some(ui.make_persistent_id(("class", self.cell)));
            }
            if response.clicked() && !repeating(ui) {
                *selected = i;
                ui.close();
            }
        }
        if open_class {
            focus = Some(exact(if hands.contains(selected) {
                *selected
            } else {
                hands[0]
            }));
            ui.ctx().request_discard("Show exact hands");
        }
        focus
    }
}

fn step(ui: &Ui, list: &[usize], id: impl Fn(usize) -> Id) -> Option<usize> {
    let focused = ui.memory(|m| m.focused())?;
    let i = list.iter().position(|&i| id(i) == focused)?;
    ui.input_mut(|input| {
        if input.consume_key(Modifiers::NONE, Key::ArrowDown) {
            Some((i + 1) % list.len())
        } else if input.consume_key(Modifiers::NONE, Key::ArrowUp) {
            Some((i + list.len() - 1) % list.len())
        } else {
            None
        }
    })
}

fn row(ui: &Ui, a: Rect, key: (&str, usize), active: bool, title: String) -> Response {
    let response = hit(ui, a, key);
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, active, &title));
    ui.painter()
        .rect_filled(a, 6, if active { rgb(26, 65, 68) } else { WELL });
    if active || response.hovered() {
        outline(ui, a, 6, if active { MINT } else { MUTED });
    }
    if response.has_focus() {
        outline(ui, a.expand(1.), 7, TEXT);
    }
    response
}
